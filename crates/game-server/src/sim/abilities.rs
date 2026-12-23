//! Ability execution for `RoomSim`: target resolution, approach-to-range, cast times,
//! effects, synergies and statuses. Every rule comes from `rpg_core::casting` /
//! `data/abilities.toml`; this module only applies them to the in-RAM world.

use std::sync::Arc;

use rpg_core::abilities::{AbilityDef, HotkeySlot, SkillEffect, SynergyCondition, TargetType};
use rpg_core::casting::{
    CONE_HALF_ANGLE_RADIANS, CastError, DEFAULT_ABILITY_RANK, POINT_TARGET_PICK_RADIUS,
    PeriodicTick, ability_for_slot, absorb_damage, apply_periodic_status, apply_shield,
    apply_status, dash_behind_position, dispel_debuffs, is_in_cast_range, is_in_cone, is_in_line,
    remove_status, synergy_condition_met, validate_cast_readiness,
};
use rpg_core::combat::{CombatRolls, DamageRequest, resolve_damage};
use rpg_core::ids::EntityId;
use rpg_core::protocol::{CastTarget, CombatEvent, Vec2};

use super::entity::{ActiveCast, EntityArchetype, QueuedCast, ResolvedTarget};
use super::{POSITION_EPSILON, RoomSim, SimError};

/// While walking into range, stop this far inside max range so the cast never sits on the edge.
const APPROACH_MARGIN: f32 = 0.25;

impl RoomSim {
    /// Handles `ClientIntent::CastAbility`: validates, resolves the target and either starts the
    /// cast now or queues it until the caster has walked into range.
    pub(super) fn request_cast(
        &mut self,
        caster_id: EntityId,
        slot: HotkeySlot,
        target: CastTarget,
    ) -> Result<(), SimError> {
        let registry = Arc::clone(&self.registry);
        let caster = self
            .entities
            .get(&caster_id)
            .ok_or(SimError::UnknownEntity(caster_id))?;
        let ability = caster
            .player_class_id()
            .and_then(|class_id| registry.classes.get(class_id))
            .and_then(|class| ability_for_slot(class, &registry, slot))
            .ok_or(CastError::UnknownSlot)?;

        validate_cast_readiness(
            ability,
            caster.is_alive(),
            caster.casting.is_some(),
            caster.ability_cooldown(&ability.id),
            caster.resource,
        )?;
        let resolved = self
            .resolve_cast_target(caster_id, ability, &target)
            .ok_or(CastError::NoValidTarget)?;

        if self.target_in_range(caster_id, ability, resolved) {
            self.begin_cast(caster_id, ability, resolved);
        } else if let Some(caster) = self.entities.get_mut(&caster_id) {
            caster.queued_cast = Some(QueuedCast {
                ability_id: ability.id.clone(),
                target: resolved,
            });
            caster.move_target = None;
        }
        Ok(())
    }

    /// Cancels an in-progress cast (movement), refunding its cost and cooldown.
    pub(super) fn interrupt_cast(&mut self, caster_id: EntityId) {
        let registry = Arc::clone(&self.registry);
        let Some(caster) = self.entities.get_mut(&caster_id) else {
            return;
        };
        caster.queued_cast = None;
        let Some(cast) = caster.casting.take() else {
            return;
        };
        if let Some(ability) = registry.abilities.get(&cast.ability_id) {
            caster.resource =
                (caster.resource + ability.resource_cost).min(caster.stats.max_resource);
        }
        caster.ability_cooldowns.remove(&cast.ability_id);
        self.pending_events.push(CombatEvent::CastInterrupted {
            caster: caster_id,
            ability_id: cast.ability_id,
        });
    }

    /// Progresses a cast-time ability. Returns `true` while the caster is busy casting.
    pub(super) fn advance_cast(&mut self, caster_id: EntityId, dt: f32) -> bool {
        let registry = Arc::clone(&self.registry);
        let Some(caster) = self.entities.get_mut(&caster_id) else {
            return false;
        };
        let Some(cast) = caster.casting.as_mut() else {
            return false;
        };
        cast.remaining_secs -= dt;
        if cast.remaining_secs > 0.0 {
            return true;
        }
        let cast = caster.casting.take().expect("cast checked above");
        let Some(ability) = registry.abilities.get(&cast.ability_id) else {
            return true;
        };
        if self.target_still_valid(ability, cast.target) {
            self.resolve_ability(caster_id, ability, cast.target);
        } else {
            self.pending_events.push(CombatEvent::CastInterrupted {
                caster: caster_id,
                ability_id: cast.ability_id,
            });
        }
        true
    }

    /// Walks toward a queued cast's target and fires it once in range. Returns `true` while busy.
    pub(super) fn advance_queued_cast(&mut self, caster_id: EntityId, dt: f32) -> bool {
        let registry = Arc::clone(&self.registry);
        let Some(queued) = self
            .entities
            .get(&caster_id)
            .and_then(|c| c.queued_cast.clone())
        else {
            return false;
        };
        let Some(ability) = registry.abilities.get(&queued.ability_id) else {
            self.clear_queued_cast(caster_id);
            return false;
        };
        if !self.target_still_valid(ability, queued.target) {
            self.clear_queued_cast(caster_id);
            return false;
        }

        if self.target_in_range(caster_id, ability, queued.target) {
            self.clear_queued_cast(caster_id);
            let caster = &self.entities[&caster_id];
            let ready = validate_cast_readiness(
                ability,
                caster.is_alive(),
                caster.casting.is_some(),
                caster.ability_cooldown(&ability.id),
                caster.resource,
            );
            if ready.is_ok() {
                self.begin_cast(caster_id, ability, queued.target);
            }
            return true;
        }

        let caster = &self.entities[&caster_id];
        let (from, speed) = (caster.pos, caster.stats.move_speed);
        let to = self.target_pos(caster_id, queued.target);
        // Straight approaches stop just inside range; around scenery (or without line of sight)
        // walk the path at full speed until the target is in range and in sight.
        let step = if self.nav.segment_clear(from, to) {
            let needed =
                (from.distance_to(to) - (ability.range - APPROACH_MARGIN).max(0.0)).max(0.0);
            (speed * dt).min(needed)
        } else {
            speed * dt
        };
        let nav = &self.nav;
        if let Some(caster) = self.entities.get_mut(&caster_id) {
            let next = caster.path.advance(nav, from, to, step);
            caster.facing_radians = if next.distance_to(from) > 1e-4 {
                from.facing_angle_to(next)
            } else {
                from.facing_angle_to(to)
            };
            caster.pos = next;
        }
        true
    }

    fn clear_queued_cast(&mut self, caster_id: EntityId) {
        if let Some(caster) = self.entities.get_mut(&caster_id) {
            caster.queued_cast = None;
        }
    }

    fn begin_cast(&mut self, caster_id: EntityId, ability: &AbilityDef, target: ResolvedTarget) {
        let target_pos = self.target_pos(caster_id, target);
        let Some(caster) = self.entities.get_mut(&caster_id) else {
            return;
        };
        if !self.playground.as_ref().is_some_and(|p| p.free_cast) {
            caster.resource = (caster.resource - ability.resource_cost).max(0.0);
            if ability.cooldown_secs > 0.0 {
                caster
                    .ability_cooldowns
                    .insert(ability.id.clone(), ability.cooldown_secs);
            }
        }
        caster.move_target = None;
        caster.queued_cast = None;
        if caster.pos.distance_to(target_pos) > POSITION_EPSILON {
            caster.facing_radians = caster.pos.facing_angle_to(target_pos);
        }

        self.pending_events.push(CombatEvent::AbilityCastStarted {
            caster: caster_id,
            ability_id: ability.id.clone(),
            target: target.to_cast_target(),
            cast_time_secs: ability.cast_time_secs.max(0.0),
        });

        if ability.cast_time_secs > 0.0 {
            if let Some(caster) = self.entities.get_mut(&caster_id) {
                caster.casting = Some(ActiveCast {
                    ability_id: ability.id.clone(),
                    target,
                    remaining_secs: ability.cast_time_secs,
                    total_secs: ability.cast_time_secs,
                });
            }
        } else {
            self.resolve_ability(caster_id, ability, target);
        }
    }

    /// Lands an ability: picks every affected entity, applies effects + synergies, emits VFX info.
    fn resolve_ability(
        &mut self,
        caster_id: EntityId,
        ability: &AbilityDef,
        target: ResolvedTarget,
    ) {
        let Some(caster) = self.entities.get(&caster_id) else {
            return;
        };
        let origin = caster.pos;
        let caster_facing = caster.facing_radians;
        let center = self.target_pos(caster_id, target);

        let targets: Vec<EntityId> = match ability.target_type {
            TargetType::SelfOnly => vec![caster_id],
            TargetType::SingleEnemy | TargetType::SingleAlly => match target {
                ResolvedTarget::Entity(id) => vec![id],
                ResolvedTarget::Caster => vec![caster_id],
                ResolvedTarget::Point(_) => Vec::new(),
            },
            TargetType::GroundAoe => self
                .entities
                .values()
                .filter(|e| {
                    e.is_alive()
                        && ((e.is_attackable_by_player() && !ability.effects.is_empty())
                            || (e.is_player() && ability.ally_heal.is_some()))
                })
                .filter(|e| e.pos.distance_to(center) <= ability.radius)
                .map(|e| e.id)
                .collect(),
            TargetType::Cone | TargetType::SkillshotLine => {
                let facing = if origin.distance_to(center) > POSITION_EPSILON {
                    origin.facing_angle_to(center)
                } else {
                    caster_facing
                };
                let cone = ability.target_type == TargetType::Cone;
                let reach = if cone {
                    ability.range.max(ability.radius)
                } else {
                    ability.range
                };
                self.entities
                    .values()
                    .filter(|e| e.is_alive() && e.is_attackable_by_player())
                    .filter(|e| {
                        if cone {
                            is_in_cone(origin, facing, e.pos, reach, CONE_HALF_ANGLE_RADIANS)
                        } else {
                            is_in_line(origin, facing, e.pos, reach, ability.radius)
                        }
                    })
                    .map(|e| e.id)
                    .collect()
            }
            TargetType::Passive => Vec::new(),
        };

        let ally_heal = ability
            .ally_heal
            .map(|formula| formula.evaluate(DEFAULT_ABILITY_RANK, &caster.stats));
        for &target_id in &targets {
            if let Some(amount) = ally_heal
                && self.entities[&target_id].is_player()
            {
                self.heal(caster_id, target_id, amount);
            } else {
                self.apply_ability_to(caster_id, ability, target_id);
            }
        }

        self.pending_events.push(CombatEvent::AbilityResolved {
            caster: caster_id,
            ability_id: ability.id.clone(),
            vfx_id: ability.vfx_id.clone(),
            origin,
            pos: center,
            radius: ability.radius,
            targets,
        });
    }

    fn apply_ability_to(&mut self, caster_id: EntityId, ability: &AbilityDef, target_id: EntityId) {
        // Synergies are judged on the state before this ability's own effects land.
        let fired: Vec<_> = {
            let (Some(caster), Some(target)) =
                (self.entities.get(&caster_id), self.entities.get(&target_id))
            else {
                return;
            };
            ability
                .synergies
                .iter()
                .filter(|s| synergy_condition_met(&s.condition, &target.statuses, &caster.statuses))
                .collect()
        };

        for effect in &ability.effects {
            self.apply_effect(caster_id, target_id, effect, ability.threat_multiplier);
        }

        for synergy in fired {
            let consumed = match &synergy.condition {
                SynergyCondition::TargetHasStatus {
                    status_id,
                    consume: true,
                    ..
                } => Some((target_id, status_id)),
                SynergyCondition::CasterHasStatus {
                    status_id,
                    consume: true,
                    ..
                } => Some((caster_id, status_id)),
                _ => None,
            };
            if let Some((holder, status_id)) = consumed {
                self.mutate_statuses(holder, |statuses, _| {
                    remove_status(statuses, status_id);
                });
            }
            for effect in &synergy.bonus_effects {
                self.apply_effect(caster_id, target_id, effect, ability.threat_multiplier);
            }
        }
    }

    fn apply_effect(
        &mut self,
        caster_id: EntityId,
        target_id: EntityId,
        effect: &SkillEffect,
        threat_scale: f32,
    ) {
        let registry = Arc::clone(&self.registry);
        let Some(caster_stats) = self.entities.get(&caster_id).map(|c| c.stats) else {
            return;
        };

        match effect {
            SkillEffect::Damage {
                school,
                formula,
                can_crit,
                guaranteed_crit,
            } => {
                let hostile = self
                    .entities
                    .get(&target_id)
                    .is_some_and(|t| t.is_alive() && t.is_attackable_by_player());
                if hostile {
                    self.deal_damage(
                        caster_id,
                        target_id,
                        DamageRequest {
                            raw_damage: formula.evaluate(DEFAULT_ABILITY_RANK, &caster_stats),
                            school: *school,
                            can_crit: *can_crit,
                            guaranteed_crit: *guaranteed_crit,
                        },
                        threat_scale,
                    );
                }
            }
            SkillEffect::Heal {
                formula,
                chain_targets,
                chain_radius,
            } => {
                let amount = formula.evaluate(DEFAULT_ABILITY_RANK, &caster_stats);
                if *chain_targets == 0 {
                    self.heal(caster_id, target_id, amount);
                } else {
                    // Chain heals jump from the target to its nearest *other* allies.
                    for ally in self.nearest_allies(target_id, *chain_radius, *chain_targets) {
                        self.heal(caster_id, ally, amount);
                    }
                }
            }
            SkillEffect::ApplyShield { status_id, formula } => {
                if let Some(def) = registry.statuses.get(status_id) {
                    let amount = formula.evaluate(DEFAULT_ABILITY_RANK, &caster_stats);
                    self.mutate_statuses(target_id, |statuses, _| {
                        apply_shield(statuses, def, amount)
                    });
                }
            }
            SkillEffect::ApplyStatus { status_id, stacks } => {
                if let Some(def) = registry.statuses.get(status_id) {
                    match &def.tick_formula {
                        Some(tick) if def.is_periodic() => {
                            let amount = tick.evaluate(DEFAULT_ABILITY_RANK, &caster_stats);
                            self.mutate_statuses(target_id, |statuses, _| {
                                apply_periodic_status(statuses, def, *stacks, caster_id, amount)
                            });
                        }
                        _ => self.mutate_statuses(target_id, |statuses, _| {
                            apply_status(statuses, def, *stacks)
                        }),
                    }
                }
            }
            SkillEffect::Dispel { max_debuffs } => {
                self.mutate_statuses(target_id, |statuses, reg| {
                    dispel_debuffs(statuses, reg, *max_debuffs);
                });
            }
            SkillEffect::Resurrect { hp_percent } => {
                if let Some(target) = self.entities.get_mut(&target_id)
                    && target.is_player()
                    && !target.is_alive()
                {
                    let restored = target.stats.max_hp * hp_percent.clamp(0.01, 1.0);
                    target.hp = restored;
                    self.pending_events.push(CombatEvent::HealingDone {
                        source: caster_id,
                        target: target_id,
                        amount: restored,
                    });
                }
            }
            SkillEffect::Taunt {
                duration_secs,
                bonus_threat,
            } => self.taunt(caster_id, target_id, *duration_secs, *bonus_threat),
            SkillEffect::DashToTarget { behind_target } => {
                let Some((t_pos, t_facing)) = self
                    .entities
                    .get(&target_id)
                    .map(|t| (t.pos, t.facing_radians))
                else {
                    return;
                };
                let from = self.entities[&caster_id].pos;
                let dest = if *behind_target {
                    dash_behind_position(t_pos, t_facing)
                } else {
                    t_pos - (t_pos - from).normalized().scale(1.0)
                };
                let dest = self.clamp_walkable_pos(dest);
                if let Some(caster) = self.entities.get_mut(&caster_id) {
                    caster.pos = dest;
                    caster.facing_radians = dest.facing_angle_to(t_pos);
                    caster.move_target = None;
                }
            }
            SkillEffect::RestoreResource { flat } => {
                if let Some(caster) = self.entities.get_mut(&caster_id) {
                    caster.resource = (caster.resource + flat).min(caster.stats.max_resource);
                }
            }
        }
    }

    /// Resolves and applies one hit (crit/mitigation/block via `rpg_core::combat`, then shields).
    /// `threat_scale` is the ability's threat multiplier (1.0 for auto-attacks).
    pub(super) fn deal_damage(
        &mut self,
        source_id: EntityId,
        target_id: EntityId,
        req: DamageRequest,
        threat_scale: f32,
    ) {
        self.resolve_hit(source_id, target_id, req, threat_scale, false);
    }

    fn resolve_hit(
        &mut self,
        source_id: EntityId,
        target_id: EntityId,
        req: DamageRequest,
        threat_scale: f32,
        periodic: bool,
    ) {
        let (Some(attacker), Some(defender)) = (
            self.entities.get(&source_id).map(|e| e.stats),
            self.entities.get(&target_id).map(|e| e.stats),
        ) else {
            return;
        };
        let resolution = resolve_damage(
            req,
            &attacker,
            &defender,
            CombatRolls {
                crit_roll: self.rng.next_unit_f32(),
                block_roll: self.rng.next_unit_f32(),
            },
        );
        let floor = if self.protects_player(target_id) {
            1.0
        } else {
            self.phase_hp_floor(target_id)
        };
        let Some(target) = self.entities.get_mut(&target_id) else {
            return;
        };
        let (to_hp, absorbed) = absorb_damage(&mut target.statuses, resolution.final_damage);
        // A boss cannot be pushed past its next phase threshold before it enters that phase.
        let before = target.hp;
        target.hp = (before - to_hp).max(floor.min(before)).max(0.0);
        let to_hp = before - target.hp;
        if let EntityArchetype::TrainingDummy {
            idle_since_damaged_secs,
        } = &mut target.archetype
        {
            *idle_since_damaged_secs = 0.0;
        }
        self.pending_events.push(CombatEvent::DamageDealt {
            source: source_id,
            target: target_id,
            amount: to_hp,
            is_crit: resolution.is_crit,
            blocked: resolution.blocked,
            absorbed,
            periodic,
        });
        self.on_damage_taken(source_id, target_id, to_hp + absorbed, threat_scale);
    }

    /// Lands damage/heal-over-time ticks that came due this step on `target_id`. Damage ticks
    /// cannot crit and need a living target; a tick whose source has left the room fizzles.
    pub(super) fn apply_periodic_ticks(&mut self, target_id: EntityId, ticks: Vec<PeriodicTick>) {
        for tick in ticks {
            let Some(source_id) = tick.source.filter(|s| self.entities.contains_key(s)) else {
                continue;
            };
            if tick.heal {
                self.heal(source_id, target_id, tick.amount);
            } else if self.entities.get(&target_id).is_some_and(|t| t.is_alive()) {
                let req = DamageRequest {
                    raw_damage: tick.amount,
                    school: tick.school,
                    can_crit: false,
                    guaranteed_crit: false,
                };
                self.resolve_hit(source_id, target_id, req, 1.0, true);
            }
        }
    }

    /// Heals an alive player. The event reports the full heal (including overheal) for feedback.
    fn heal(&mut self, source_id: EntityId, target_id: EntityId, amount: f32) {
        let Some(target) = self.entities.get_mut(&target_id) else {
            return;
        };
        if !target.is_player() || !target.is_alive() || amount <= 0.0 {
            return;
        }
        let effective = amount.min(target.stats.max_hp - target.hp);
        target.hp = (target.hp + amount).min(target.stats.max_hp);
        self.pending_events.push(CombatEvent::HealingDone {
            source: source_id,
            target: target_id,
            amount,
        });
        self.on_player_healed(source_id, target_id, effective);
    }

    fn nearest_allies(&self, around: EntityId, radius: f32, count: u8) -> Vec<EntityId> {
        let Some(center) = self.entities.get(&around).map(|e| e.pos) else {
            return Vec::new();
        };
        let mut allies: Vec<(f32, EntityId)> = self
            .entities
            .values()
            .filter(|e| e.id != around && e.is_player() && e.is_alive())
            .map(|e| (e.pos.distance_to(center), e.id))
            .filter(|(d, _)| *d <= radius)
            .collect();
        allies.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        allies
            .into_iter()
            .take(count as usize)
            .map(|(_, id)| id)
            .collect()
    }

    fn mutate_statuses(
        &mut self,
        entity_id: EntityId,
        f: impl FnOnce(&mut Vec<rpg_core::casting::ActiveStatus>, &rpg_core::registry::GameRegistry),
    ) {
        let registry = Arc::clone(&self.registry);
        if let Some(entity) = self.entities.get_mut(&entity_id) {
            f(&mut entity.statuses, &registry);
            entity.refresh_stats(&registry);
        }
    }

    /// Turns what the client asked for into what the ability will hit. Lenient on purpose:
    /// a single-target ability with no explicit target falls back to the clicked spot,
    /// the current auto-attack target, then the nearest enemy in range.
    fn resolve_cast_target(
        &self,
        caster_id: EntityId,
        ability: &AbilityDef,
        requested: &CastTarget,
    ) -> Option<ResolvedTarget> {
        let caster = self.entities.get(&caster_id)?;
        let is_enemy = |id: EntityId| {
            self.entities
                .get(&id)
                .is_some_and(|e| e.is_alive() && e.is_attackable_by_player())
        };
        let nearest_enemy = |to: Vec2, within: f32| {
            self.entities
                .values()
                .filter(|e| e.is_alive() && e.is_attackable_by_player())
                .map(|e| (e.pos.distance_to(to), e.id))
                .filter(|(d, _)| *d <= within)
                .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
                .map(|(_, id)| id)
        };

        match ability.target_type {
            TargetType::SelfOnly | TargetType::Passive => Some(ResolvedTarget::Caster),
            TargetType::SingleEnemy => {
                let picked = match requested {
                    CastTarget::Entity { entity_id } if is_enemy(*entity_id) => Some(*entity_id),
                    CastTarget::Point { pos } => nearest_enemy(*pos, POINT_TARGET_PICK_RADIUS),
                    _ => None,
                };
                picked
                    .or(caster.attack_target.filter(|id| is_enemy(*id)))
                    .or_else(|| nearest_enemy(caster.pos, ability.range.max(caster.attack_range)))
                    .map(ResolvedTarget::Entity)
            }
            TargetType::SingleAlly => {
                let wants_dead = ability
                    .effects
                    .iter()
                    .any(|e| matches!(e, SkillEffect::Resurrect { .. }));
                let ally_ok = |id: EntityId| {
                    self.entities
                        .get(&id)
                        .is_some_and(|e| e.is_player() && e.is_alive() != wants_dead)
                };
                match requested {
                    CastTarget::Entity { entity_id } if ally_ok(*entity_id) => {
                        Some(ResolvedTarget::Entity(*entity_id))
                    }
                    _ if !wants_dead => Some(ResolvedTarget::Entity(caster_id)),
                    _ => None,
                }
            }
            TargetType::GroundAoe => {
                if ability.range <= 0.0 {
                    return Some(ResolvedTarget::Caster);
                }
                let point = match requested {
                    CastTarget::Point { pos } if pos.is_finite() => *pos,
                    CastTarget::Entity { entity_id } => self.entities.get(entity_id)?.pos,
                    _ => caster
                        .attack_target
                        .and_then(|id| self.entities.get(&id))
                        .map_or(caster.pos, |t| t.pos),
                };
                Some(ResolvedTarget::Point(self.clamp_walkable_pos(point)))
            }
            TargetType::Cone | TargetType::SkillshotLine => match requested {
                CastTarget::Entity { entity_id } if is_enemy(*entity_id) => {
                    Some(ResolvedTarget::Entity(*entity_id))
                }
                CastTarget::Point { pos } if pos.is_finite() => Some(ResolvedTarget::Point(*pos)),
                _ => Some(
                    caster
                        .attack_target
                        .filter(|id| is_enemy(*id))
                        .map_or(ResolvedTarget::Caster, ResolvedTarget::Entity),
                ),
            },
        }
    }

    fn target_pos(&self, caster_id: EntityId, target: ResolvedTarget) -> Vec2 {
        match target {
            ResolvedTarget::Point(pos) => pos,
            ResolvedTarget::Entity(id) => self
                .entities
                .get(&id)
                .or_else(|| self.entities.get(&caster_id))
                .map_or(Vec2::ZERO, |e| e.pos),
            ResolvedTarget::Caster => self.entities.get(&caster_id).map_or(Vec2::ZERO, |e| e.pos),
        }
    }

    /// Range only gates targets the caster must reach; cones/lines aimed at a point are a direction.
    fn target_in_range(
        &self,
        caster_id: EntityId,
        ability: &AbilityDef,
        target: ResolvedTarget,
    ) -> bool {
        let aimed_cone = matches!(
            ability.target_type,
            TargetType::Cone | TargetType::SkillshotLine
        ) && !matches!(target, ResolvedTarget::Entity(_));
        if aimed_cone || matches!(target, ResolvedTarget::Caster) {
            return true;
        }
        let Some(caster) = self.entities.get(&caster_id) else {
            return false;
        };
        let target_pos = self.target_pos(caster_id, target);
        // Spells aimed at another entity also need a clear line of sight past scenery.
        let in_sight = !matches!(target, ResolvedTarget::Entity(id) if id != caster_id)
            || self.nav.line_of_sight(caster.pos, target_pos);
        in_sight && is_in_cast_range(ability, caster.pos.distance_to(target_pos))
    }

    fn target_still_valid(&self, ability: &AbilityDef, target: ResolvedTarget) -> bool {
        let ResolvedTarget::Entity(id) = target else {
            return true;
        };
        let wants_dead = ability
            .effects
            .iter()
            .any(|e| matches!(e, SkillEffect::Resurrect { .. }));
        self.entities
            .get(&id)
            .is_some_and(|e| e.is_alive() != wants_dead)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::abilities::HotkeySlot;
    use rpg_core::casting::{CastError, status_stacks};
    use rpg_core::ids::{ClassId, EntityId, LobbyId, ZoneId};
    use rpg_core::protocol::{CastTarget, ClientIntent, CombatEvent, ServerSnapshot, Vec2};
    use rpg_core::registry::GameRegistry;
    use rpg_core::world::LobbyConfig;

    use crate::config::resolve_default_data_dir;
    use crate::sim::{RoomSim, SimError};

    const DT: f32 = 1.0 / 30.0;

    fn room() -> (RoomSim, EntityId) {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        let sim = RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("sanctuary_town"),
            LobbyConfig::default(),
            registry,
            42,
        )
        .unwrap();
        let dummy = sim.descriptors()[0].id;
        (sim, dummy)
    }

    fn spawn(sim: &mut RoomSim, class: &str) -> EntityId {
        sim.spawn_player("Hero".into(), &ClassId::from(class), 1)
            .unwrap()
            .id
    }

    fn cast(
        sim: &mut RoomSim,
        who: EntityId,
        slot: HotkeySlot,
        target: CastTarget,
    ) -> Result<(), SimError> {
        sim.apply_intent(who, ClientIntent::CastAbility { slot, target })
    }

    fn run(sim: &mut RoomSim, ticks: usize) -> Vec<CombatEvent> {
        (0..ticks).flat_map(|_| sim.step(DT).events).collect()
    }

    fn damage_to(events: &[CombatEvent], target: EntityId) -> Vec<(f32, bool)> {
        events
            .iter()
            .filter_map(|e| match e {
                CombatEvent::DamageDealt {
                    target: t,
                    amount,
                    is_crit,
                    ..
                } if *t == target => Some((*amount, *is_crit)),
                _ => None,
            })
            .collect()
    }

    #[test]
    fn hotbar_and_cooldowns_are_exposed_to_clients() {
        let (mut sim, dummy) = room();
        let mage = spawn(&mut sim, "magician");
        let desc = sim.entity(mage).unwrap().to_descriptor();
        let names: Vec<_> = desc
            .abilities
            .iter()
            .map(|a| a.ability_id.as_str())
            .collect();
        assert_eq!(
            names,
            ["magician_frost_nova", "magician_meteor_strike", "magician_ice_lance", "magician_arcane_overload"]
        );

        cast(
            &mut sim,
            mage,
            HotkeySlot::Q,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        let ServerSnapshot { entities, .. } = sim.step(DT);
        let snap = entities.iter().find(|e| e.id == mage).unwrap();
        assert_eq!(snap.cooldowns.len(), 1);
        assert_eq!(snap.cooldowns[0].slot, HotkeySlot::Q);
        assert_eq!(
            cast(&mut sim, mage, HotkeySlot::Q, CastTarget::SelfTarget),
            Err(SimError::Cast(CastError::OnCooldown))
        );
        assert_eq!(
            cast(&mut sim, mage, HotkeySlot::D, CastTarget::SelfTarget),
            Err(SimError::Cast(CastError::UnknownSlot))
        );
    }

    #[test]
    fn shield_bash_needs_rage_walks_into_range_and_sunders() {
        let (mut sim, dummy) = room();
        let spartan = spawn(&mut sim, "spartan_warlord");
        assert_eq!(
            cast(
                &mut sim,
                spartan,
                HotkeySlot::Q,
                CastTarget::Entity { entity_id: dummy }
            ),
            Err(SimError::Cast(CastError::NotEnoughResource)),
            "Spartan starts with 0 Rage"
        );

        sim.entities.get_mut(&spartan).unwrap().resource = 40.0;
        let armor_before = sim.entity(dummy).unwrap().stats.armor;
        cast(
            &mut sim,
            spartan,
            HotkeySlot::Q,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        let events = run(&mut sim, 45);

        let hero = sim.entity(spartan).unwrap();
        assert!(
            hero.pos.distance_to(sim.entity(dummy).unwrap().pos) <= 2.6 + 0.4,
            "walked into range"
        );
        assert!((hero.resource - 25.0).abs() < 1e-3, "paid 15 Rage");
        assert_eq!(damage_to(&events, dummy).len(), 1);
        assert!(events.iter().any(|e| matches!(e, CombatEvent::AbilityResolved { vfx_id, .. } if vfx_id == "vfx_shield_bash")));
        let target = sim.entity(dummy).unwrap();
        assert_eq!(status_stacks(&target.statuses, &"sundered".into()), 1);
        assert!(target.stats.armor < armor_before, "Sundered lowers armor");
    }

    #[test]
    fn phalanx_strike_synergy_restores_rage_and_adds_bonus_damage_on_sundered() {
        let (mut sim, dummy) = room();
        let spartan = spawn(&mut sim, "spartan_warlord");
        sim.entities.get_mut(&spartan).unwrap().pos = Vec2::new(4.5, 0.0);
        sim.entities.get_mut(&spartan).unwrap().resource = 100.0;

        cast(
            &mut sim,
            spartan,
            HotkeySlot::Q,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        run(&mut sim, 1);
        cast(
            &mut sim,
            spartan,
            HotkeySlot::W,
            CastTarget::Point {
                pos: Vec2::new(6.0, 0.0),
            },
        )
        .unwrap();
        let events = run(&mut sim, 1);
        assert_eq!(
            damage_to(&events, dummy).len(),
            2,
            "base hit + Sundered bonus hit"
        );
        // 100 - 15 (bash) - 25 (strike) + 15 (synergy)
        assert!((sim.entity(spartan).unwrap().resource - 75.0).abs() < 1e-3);
    }

    #[test]
    fn ice_lance_hits_chilled_targets_harder_and_leaves_the_chill_for_meteor() {
        let (mut sim, dummy) = room();
        let mage = spawn(&mut sim, "magician");
        let at_dummy = CastTarget::Entity { entity_id: dummy };
        cast(&mut sim, mage, HotkeySlot::E, at_dummy.clone()).unwrap();
        let plain = damage_to(&run(&mut sim, 1), dummy);
        assert_eq!(plain.len(), 1, "one hit on an unchilled target");

        cast(&mut sim, mage, HotkeySlot::Q, CastTarget::Point { pos: Vec2::new(6.0, 0.5) }).unwrap();
        run(&mut sim, 1);
        run(&mut sim, (5.0 / DT) as usize); // Ice Lance cooldown
        cast(&mut sim, mage, HotkeySlot::E, at_dummy).unwrap();
        let chilled = damage_to(&run(&mut sim, 1), dummy);
        assert_eq!(chilled.len(), 2, "the chill adds a bonus hit");
        assert_eq!(
            status_stacks(&sim.entity(dummy).unwrap().statuses, &"chilled".into()),
            1,
            "the chill is still there for Meteor"
        );
    }

    #[test]
    fn shadow_dance_speeds_up_the_assassin_for_a_while() {
        let (mut sim, _) = room();
        let assassin = spawn(&mut sim, "assassin");
        let before = sim.entity(assassin).unwrap().stats;
        cast(&mut sim, assassin, HotkeySlot::R, CastTarget::SelfTarget).unwrap();
        run(&mut sim, 1);
        let during = sim.entity(assassin).unwrap().stats;
        assert!(during.attack_speed > before.attack_speed * 1.2);
        assert!(during.crit_chance > before.crit_chance + 0.1);
        run(&mut sim, (8.5 / DT) as usize);
        let after = sim.entity(assassin).unwrap().stats;
        assert!((after.attack_speed - before.attack_speed).abs() < 1e-4, "the dance ends");
    }

    #[test]
    fn frost_nova_chills_and_meteor_shatters_after_its_cast_time() {
        let (mut sim, dummy) = room();
        let mage = spawn(&mut sim, "magician");
        cast(
            &mut sim,
            mage,
            HotkeySlot::Q,
            CastTarget::Point {
                pos: Vec2::new(6.0, 0.5),
            },
        )
        .unwrap();
        let nova = run(&mut sim, 1);
        assert_eq!(damage_to(&nova, dummy).len(), 1);
        assert_eq!(
            status_stacks(&sim.entity(dummy).unwrap().statuses, &"chilled".into()),
            1
        );

        cast(
            &mut sim,
            mage,
            HotkeySlot::W,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        let started = run(&mut sim, 30); // 1.0 s < 1.1 s cast time
        assert!(started.iter().any(|e| matches!(e, CombatEvent::AbilityCastStarted { cast_time_secs, .. } if (*cast_time_secs - 1.1).abs() < 1e-4)));
        assert!(
            damage_to(&started, dummy).is_empty(),
            "meteor still casting"
        );
        assert!(sim.entity(mage).unwrap().casting.is_some());

        let landed = run(&mut sim, 5);
        assert_eq!(damage_to(&landed, dummy).len(), 2, "meteor + shatter bonus");
        assert_eq!(
            status_stacks(&sim.entity(dummy).unwrap().statuses, &"chilled".into()),
            0,
            "Chilled consumed"
        );
    }

    #[test]
    fn moving_interrupts_a_cast_and_refunds_it() {
        let (mut sim, dummy) = room();
        let mage = spawn(&mut sim, "magician");
        let mana = sim.entity(mage).unwrap().resource;
        cast(
            &mut sim,
            mage,
            HotkeySlot::W,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        run(&mut sim, 10);
        sim.apply_intent(
            mage,
            ClientIntent::MoveTo {
                pos: Vec2::new(0.0, -5.0),
            },
        )
        .unwrap();
        let events = run(&mut sim, 40);
        assert!(
            damage_to(&events, dummy).is_empty(),
            "interrupted meteor never lands"
        );
        assert!(
            events
                .iter()
                .any(|e| matches!(e, CombatEvent::CastInterrupted { .. }))
        );
        let hero = sim.entity(mage).unwrap();
        assert!(hero.casting.is_none());
        assert!((hero.resource - mana).abs() < 1e-3, "mana refunded");
        assert_eq!(hero.ability_cooldown(&"magician_meteor_strike".into()), 0.0);
    }

    #[test]
    fn shadowstep_blinks_behind_and_eviscerate_consumes_exposed_for_a_guaranteed_crit() {
        let (mut sim, dummy) = room();
        let assassin = spawn(&mut sim, "assassin");
        cast(
            &mut sim,
            assassin,
            HotkeySlot::Q,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        run(&mut sim, 1);
        let (hero_pos, dummy_pos) = (
            sim.entity(assassin).unwrap().pos,
            sim.entity(dummy).unwrap().pos,
        );
        assert!(
            hero_pos.distance_to(dummy_pos) < 1.5,
            "blinked next to the target"
        );
        assert!(hero_pos.z < dummy_pos.z, "landed behind a +Z-facing dummy");
        assert_eq!(
            status_stacks(&sim.entity(dummy).unwrap().statuses, &"exposed".into()),
            1
        );

        cast(
            &mut sim,
            assassin,
            HotkeySlot::W,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        let hits = damage_to(&run(&mut sim, 1), dummy);
        assert_eq!(hits.len(), 2);
        assert!(hits[1].1, "bonus hit is a guaranteed crit");
        assert_eq!(
            status_stacks(&sim.entity(dummy).unwrap().statuses, &"exposed".into()),
            0
        );
    }

    #[test]
    fn sanctuary_separates_living_allies_from_marked_foes_and_light_refunds_once() {
        let (mut sim, dummy) = room();
        let cleric = spawn(&mut sim, "cleric");
        let ally = spawn(&mut sim, "spartan_warlord");
        let far = spawn(&mut sim, "ranger");
        let dead = spawn(&mut sim, "magician");
        let center = Vec2::ZERO;
        let second = sim
            .spawn_training_dummy("In".into(), Vec2::new(-4.0, 0.0))
            .id;
        let outside = sim
            .spawn_training_dummy("Out".into(), Vec2::new(-5.1, 0.0))
            .id;
        sim.entities.get_mut(&dummy).unwrap().pos = center;
        for (id, distance) in [(cleric, 1.0), (ally, 5.0), (far, 5.1), (dead, 2.0)] {
            let player = sim.entities.get_mut(&id).unwrap();
            player.pos = Vec2::new(distance, 0.0);
            player.hp = if id == dead { 0.0 } else { 50.0 };
        }
        let mark = "sanctuary_mark".into();
        cast(
            &mut sim,
            cleric,
            HotkeySlot::Q,
            CastTarget::Point { pos: center },
        )
        .unwrap();
        let pulse = run(&mut sim, 1);
        for id in [cleric, ally] {
            let target = &sim.entities[&id];
            assert!(target.hp > 50.0 && target.statuses.is_empty());
            assert!(damage_to(&pulse, id).is_empty());
        }
        for id in [dummy, second] {
            assert_eq!(damage_to(&pulse, id).len(), 1);
            assert_eq!(status_stacks(&sim.entities[&id].statuses, &mark), 1);
        }
        assert_eq!(sim.entities[&far].hp, 50.0);
        assert_eq!(sim.entities[&dead].hp, 0.0);
        assert!(damage_to(&pulse, outside).is_empty());
        let mut expected = vec![cleric, ally, dummy, second];
        expected.sort();
        assert!(pulse.iter().any(|event| matches!(event,
            CombatEvent::AbilityResolved { targets, pos, radius, .. }
            if *targets == expected && *pos == center && *radius == 5.0
        )));

        let mana = sim.entities[&cleric].resource;
        let aim = CastTarget::Entity { entity_id: dummy };
        cast(&mut sim, cleric, HotkeySlot::E, aim.clone()).unwrap();
        let flash = run(&mut sim, 1);
        assert_eq!(sim.entities[&cleric].resource, mana);
        assert_eq!(status_stacks(&sim.entities[&dummy].statuses, &mark), 0);
        assert_eq!(status_stacks(&sim.entities[&second].statuses, &mark), 1);
        assert_eq!(damage_to(&flash, dummy).len(), 1);
        assert!(damage_to(&flash, second).is_empty());
        run(&mut sim, 91);
        cast(&mut sim, cleric, HotkeySlot::E, aim).unwrap();
        assert_eq!(sim.entities[&cleric].resource, mana - 20.0);
    }

    #[test]
    fn single_heal_defaults_to_self_and_never_chains() {
        let (mut sim, dummy) = room();
        let cleric = spawn(&mut sim, "cleric");
        let ally = spawn(&mut sim, "spartan_warlord");
        for id in [cleric, ally] {
            sim.entities.get_mut(&id).unwrap().hp = 40.0;
        }
        cast(
            &mut sim,
            cleric,
            HotkeySlot::W,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        run(&mut sim, 20);
        assert_eq!(sim.entities[&cleric].hp, 40.0, "no premature heal");
        run(&mut sim, 10);
        assert!(sim.entities[&cleric].hp > 40.0);
        assert_eq!(sim.entities[&ally].hp, 40.0);
    }

    /// Use only player intents, with one input opportunity every two thirds of a second.
    /// No teleports, consumables, bonus gear, stat allocation, or free practice casts.
    fn solo_cleric_run(seed: u64, seconds: u32, stop_at_level_two: bool) {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        let mut sim = RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("ashen_road"),
            LobbyConfig::default(),
            registry,
            seed,
        )
        .unwrap();
        let hero = spawn(&mut sim, "cleric");
        let mut casts = [0; 3];
        let mut minimum_mana = 1.0_f32;
        let mut first_level = None;

        for tick in 0..seconds * 30 {
            let player = &sim.entities[&hero];
            assert!(player.is_alive(), "Cleric died on tick {tick}, seed {seed}");
            minimum_mana = minimum_mana.min(player.resource / player.stats.max_resource);
            if tick % 20 == 0 && player.casting.is_none() {
                let pos = player.pos;
                let wounded = player.hp < player.stats.max_hp * 0.55;
                let nearest = sim
                    .entities
                    .values()
                    .filter(|e| e.is_enemy() && e.is_alive())
                    .min_by(|a, b| pos.distance_sq(a.pos).total_cmp(&pos.distance_sq(b.pos)));
                if let Some(enemy) = nearest {
                    let (id, at) = (enemy.id, enemy.pos);
                    if player.attack_target != Some(id) {
                        sim.apply_intent(hero, ClientIntent::AttackEntity { target: id })
                            .unwrap();
                    }
                    // Aim between both combatants so the same pulse can heal and burn.
                    let field = CastTarget::Point {
                        pos: pos + (at - pos).scale(0.53),
                    };
                    let target = CastTarget::Entity { entity_id: id };
                    if wounded
                        && cast(&mut sim, hero, HotkeySlot::W, CastTarget::SelfTarget).is_ok()
                    {
                        casts[1] += 1;
                    } else if pos.distance_to(at) <= 8.0 {
                        if cast(&mut sim, hero, HotkeySlot::Q, field).is_ok() {
                            casts[0] += 1;
                        } else if cast(&mut sim, hero, HotkeySlot::E, target).is_ok() {
                            casts[2] += 1;
                        }
                    }
                }
            }
            let events = sim.step(DT).events;
            if first_level.is_none()
                && events.iter().any(|event| {
                    matches!(
                        event, CombatEvent::LevelUp { entity, level: 2, .. } if *entity == hero
                    )
                })
            {
                first_level = Some(tick as f32 * DT);
                if stop_at_level_two {
                    break;
                }
            }
        }
        let player = &sim.entities[&hero];
        let xp = player.xp_progress().unwrap();
        assert!(player.is_alive() && casts[0] > 0 && casts[2] > 0);
        assert!(xp.total_xp >= rpg_core::progression::xp_to_next_level(1));
        let first = first_level.expect("a solo Cleric can reach level two");
        println!(
            "Seed {seed}: level 2 after {first:.1}s, finished L{} with {} XP, minimum mana {:.0}%, Q/W/E {casts:?}",
            xp.level,
            xp.total_xp,
            minimum_mana * 100.0
        );
    }

    #[test]
    fn solo_cleric_earns_a_level_from_normal_ashen_road_combat() {
        solo_cleric_run(42, 90, true);
    }

    #[test]
    #[ignore = "ten four-minute field runs for balancing the healer"]
    fn solo_cleric_field_probe() {
        for run in 1..=10 {
            solo_cleric_run(run * 41 + 1, 240, false);
        }
    }

    #[test]
    fn aegis_wall_shield_absorbs_damage_before_hp() {
        let (mut sim, dummy) = room();
        let spartan = spawn(&mut sim, "spartan_warlord");
        sim.entities.get_mut(&spartan).unwrap().resource = 30.0;
        cast(&mut sim, spartan, HotkeySlot::R, CastTarget::SelfTarget).unwrap();
        run(&mut sim, 1);
        let hp = sim.entity(spartan).unwrap().hp;
        sim.deal_damage(
            dummy,
            spartan,
            rpg_core::combat::DamageRequest {
                raw_damage: 50.0,
                school: rpg_core::abilities::DamageSchool::True,
                can_crit: false,
                guaranteed_crit: false,
            },
            1.0,
        );
        assert_eq!(sim.entity(spartan).unwrap().hp, hp, "shield soaked the hit");
        assert!(sim.entity(spartan).unwrap().statuses[0].shield > 0.0);
    }

    /// `(amount, is_crit, periodic)` for every hit on `target`.
    fn hits_on(events: &[CombatEvent], target: EntityId) -> Vec<(f32, bool, bool)> {
        events
            .iter()
            .filter_map(|e| match e {
                CombatEvent::DamageDealt {
                    target: t,
                    amount,
                    is_crit,
                    periodic,
                    ..
                } if *t == target => Some((*amount, *is_crit, *periodic)),
                _ => None,
            })
            .collect()
    }

    fn refill(sim: &mut RoomSim, who: EntityId) {
        let hero = sim.entities.get_mut(&who).unwrap();
        hero.resource = hero.stats.max_resource;
    }

    #[test]
    fn withering_hex_stacks_ticks_every_second_and_reap_consumes_three_stacks() {
        let (mut sim, dummy) = room();
        let hex = spawn(&mut sim, "warlock");
        sim.entities.get_mut(&hex).unwrap().pos = Vec2::new(0.0, 0.0);
        let on_dummy = CastTarget::Entity { entity_id: dummy };

        cast(&mut sim, hex, HotkeySlot::Q, on_dummy.clone()).unwrap();
        let first = hits_on(&run(&mut sim, 1), dummy);
        assert_eq!(first.len(), 1, "the curse lands with a direct hit");
        assert!(!first[0].2, "the direct hit is not a periodic tick");

        let ticks = hits_on(&run(&mut sim, 92), dummy);
        assert_eq!(ticks.len(), 3, "one tick per second");
        assert!(
            ticks
                .iter()
                .all(|&(amount, crit, periodic)| periodic && !crit && amount > 0.0)
        );

        for _ in 0..2 {
            refill(&mut sim, hex);
            cast(&mut sim, hex, HotkeySlot::Q, on_dummy.clone()).unwrap();
            run(&mut sim, 92);
        }
        let stacks = |sim: &RoomSim| {
            status_stacks(
                &sim.entity(dummy).unwrap().statuses,
                &"withering_hex".into(),
            )
        };
        assert_eq!(stacks(&sim), 3);
        let three = hits_on(&run(&mut sim, 30), dummy);
        let tick = three.iter().find(|h| h.2).unwrap().0;
        assert!(
            (tick - 3.0 * ticks[0].0).abs() < 0.5,
            "a 3-stack tick hits three times as hard ({tick} vs {})",
            ticks[0].0
        );

        refill(&mut sim, hex);
        cast(&mut sim, hex, HotkeySlot::R, on_dummy).unwrap();
        let reap = run(&mut sim, 30);
        let direct: Vec<_> = hits_on(&reap, dummy).into_iter().filter(|h| !h.2).collect();
        assert_eq!(direct.len(), 2, "Reap + the 3-stack bonus");
        assert_eq!(stacks(&sim), 0, "Reap consumed the hex");
        assert!(
            hits_on(&run(&mut sim, 60), dummy).iter().all(|h| !h.2),
            "no more ticks once the hex is gone"
        );
    }

    #[test]
    fn dark_mending_heals_an_ally_each_second_and_dots_fizzle_when_their_caster_leaves() {
        let (mut sim, dummy) = room();
        let hex = spawn(&mut sim, "warlock");
        let ally = spawn(&mut sim, "spartan_warlord");
        sim.entities.get_mut(&hex).unwrap().pos = Vec2::new(0.0, 0.0);
        sim.entities.get_mut(&ally).unwrap().pos = Vec2::new(1.0, 1.0);
        let max_hp = sim.entity(ally).unwrap().stats.max_hp;
        sim.entities.get_mut(&ally).unwrap().hp = max_hp * 0.3;

        cast(
            &mut sim,
            hex,
            HotkeySlot::E,
            CastTarget::Entity { entity_id: ally },
        )
        .unwrap();
        let events = run(&mut sim, 30 * 8 + 5);
        let heals = events
            .iter()
            .filter(|e| matches!(e, CombatEvent::HealingDone { source, target, .. } if *source == hex && *target == ally))
            .count();
        assert_eq!(heals, 8, "8 ticks over 8 seconds");
        assert!(sim.entity(ally).unwrap().hp > max_hp * 0.3);

        cast(
            &mut sim,
            hex,
            HotkeySlot::Q,
            CastTarget::Entity { entity_id: dummy },
        )
        .unwrap();
        run(&mut sim, 1);
        assert!(sim.despawn_entity(hex));
        assert!(
            hits_on(&run(&mut sim, 90), dummy).is_empty(),
            "a hex without its caster stops ticking"
        );
    }

    #[test]
    fn heartseeker_consumes_hunters_mark_for_a_guaranteed_crit() {
        let (mut sim, dummy) = room();
        let ranger = spawn(&mut sim, "ranger");
        sim.entities.get_mut(&ranger).unwrap().pos = Vec2::new(-2.0, 0.0);
        let on_dummy = CastTarget::Entity { entity_id: dummy };
        let armor_before = sim.entity(dummy).unwrap().stats.armor;

        cast(&mut sim, ranger, HotkeySlot::W, on_dummy.clone()).unwrap();
        run(&mut sim, 1);
        let marked = sim.entity(dummy).unwrap();
        assert_eq!(status_stacks(&marked.statuses, &"hunters_mark".into()), 1);
        assert!(marked.stats.armor < armor_before, "the mark shreds armor");

        refill(&mut sim, ranger);
        cast(&mut sim, ranger, HotkeySlot::R, on_dummy).unwrap();
        let hits = hits_on(&run(&mut sim, 32), dummy);
        assert_eq!(hits.len(), 2, "Heartseeker + the mark bonus");
        assert!(hits[1].1, "the bonus is a guaranteed crit");
        assert_eq!(
            status_stacks(&sim.entity(dummy).unwrap().statuses, &"hunters_mark".into()),
            0
        );
    }

    #[test]
    fn piercing_arrow_hits_every_enemy_in_its_line() {
        let (mut sim, dummy) = room();
        let behind = sim
            .spawn_training_dummy("Behind".into(), Vec2::new(9.0, 0.0))
            .id;
        let aside = sim
            .spawn_training_dummy("Aside".into(), Vec2::new(6.0, 4.0))
            .id;
        let ranger = spawn(&mut sim, "ranger");
        sim.entities.get_mut(&ranger).unwrap().pos = Vec2::new(0.0, 0.0);

        cast(
            &mut sim,
            ranger,
            HotkeySlot::Q,
            CastTarget::Point {
                pos: Vec2::new(12.0, 0.0),
            },
        )
        .unwrap();
        let events = run(&mut sim, 1);
        assert_eq!(hits_on(&events, dummy).len(), 1);
        assert_eq!(
            hits_on(&events, behind).len(),
            1,
            "the arrow passes through"
        );
        assert!(hits_on(&events, aside).is_empty(), "off the line");
    }

    /// Sustained damage of `class` at `level` on a training dummy over `secs`, casting every
    /// ability the moment it is ready on top of auto-attacks.
    pub(crate) fn class_dps(class: &str, level: u8, secs: f32) -> f32 {
        class_dps_with(class, level, secs, &[HotkeySlot::Q, HotkeySlot::W, HotkeySlot::E, HotkeySlot::R])
    }

    pub(crate) fn class_dps_with(class: &str, level: u8, secs: f32, slots: &[HotkeySlot]) -> f32 {
        let (mut sim, dummy) = room();
        let hero = sim.spawn_player("Hero".into(), &ClassId::from(class), level).unwrap().id;
        sim.apply_intent(hero, ClientIntent::AttackEntity { target: dummy }).unwrap();
        let dummy_pos = sim.entity(dummy).unwrap().pos;
        // A dummy that never drops (resets would wipe marks and cap overkill).
        let registry = Arc::clone(&sim.registry);
        let d = sim.entities.get_mut(&dummy).unwrap();
        d.stat_profile.modifiers.push(rpg_core::stats::StatModifier {
            stat: rpg_core::stats::StatKind::MaxHp,
            op: rpg_core::stats::ModifierOp::Flat,
            value: 1.0e8,
        });
        d.refresh_stats(&registry);
        d.hp = d.stats.max_hp;
        let targets = [
            CastTarget::Entity { entity_id: dummy },
            CastTarget::Point { pos: dummy_pos },
            CastTarget::SelfTarget,
            CastTarget::Entity { entity_id: hero },
        ];
        let ticks = (secs / DT) as usize;
        let mut total = 0.0;
        for _ in 0..ticks {
            for &slot in slots {
                for t in &targets {
                    if cast(&mut sim, hero, slot, t.clone()).is_ok() {
                        break;
                    }
                }
            }
            total += damage_to(&sim.step(DT).events, dummy).iter().map(|(d, _)| d).sum::<f32>();
        }
        total / secs
    }

    /// Single-target damage dealers stay within ±25% of each other at mid and high levels
    /// (the Magician trades some single-target damage for its AoE, the Assassin gets a melee
    /// premium). Run `balance_probe` with `--ignored --nocapture` for the full table.
    #[test]
    fn damage_dealers_stay_within_a_band() {
        for level in [20u8, 40] {
            let dps: Vec<(&str, f32)> = ["assassin", "magician", "ranger", "warlock"]
                .iter()
                .map(|c| (*c, class_dps(c, level, 60.0)))
                .collect();
            let mean = dps.iter().map(|(_, d)| d).sum::<f32>() / dps.len() as f32;
            for (class, d) in &dps {
                let ratio = d / mean;
                assert!((0.75..=1.25).contains(&ratio), "L{level} {class}: {d:.0} vs mean {mean:.0} ({dps:?})");
            }
        }
    }

    #[test]
    fn cleric_solo_rotation_beats_basics_but_leaves_a_damage_specialist_a_lead() {
        for level in [10, 20, 40, 100] {
            let solo = class_dps_with("cleric", level, 90.0, &[HotkeySlot::Q, HotkeySlot::E]);
            let basics = class_dps_with("cleric", level, 90.0, &[]);
            let specialist = class_dps("magician", level, 90.0);
            assert!(
                solo > 2.0 * basics && (0.35..0.85).contains(&(solo / specialist)),
                "L{level} Cleric: {solo:.0} vs basics {basics:.0} and Magician {specialist:.0}"
            );
        }
    }

    #[test]
    #[ignore]
    fn balance_probe() {
        for level in [1u8, 6, 10, 20, 30, 40, 100] {
            let classes = [
                "spartan_warlord",
                "cleric",
                "assassin",
                "magician",
                "ranger",
                "warlock",
            ];
            let row: Vec<String> = classes
                .iter()
                .map(|c| format!("{c}={:.0}", class_dps(c, level, 120.0)))
                .collect();
            let solo = class_dps_with("cleric", level, 120.0, &[HotkeySlot::Q, HotkeySlot::E]);
            println!("L{level}: {}  cleric_solo={solo:.0}", row.join("  "));
            let autos: Vec<String> = classes
                .iter()
                .map(|c| format!("{c}={:.0}", class_dps_with(c, level, 120.0, &[])))
                .collect();
            println!("  autos only: {}", autos.join("  "));
            for c in ["assassin", "magician", "ranger"] {
                let all = [HotkeySlot::Q, HotkeySlot::W, HotkeySlot::E, HotkeySlot::R];
                let without: Vec<String> = all
                    .iter()
                    .map(|skip| {
                        let rest: Vec<_> = all.iter().copied().filter(|s| s != skip).collect();
                        format!("-{skip:?}={:.0}", class_dps_with(c, level, 120.0, &rest))
                    })
                    .collect();
                println!("  {c} without: {}", without.join("  "));
            }
        }
    }
}
