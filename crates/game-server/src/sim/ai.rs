//! Monster behaviour for `RoomSim`: aggro, social pulls, threat-based targeting, telegraphed
//! skills, leashing/evading, corpses, respawns, player death/respawn and out-of-combat regen.
//! Every number and rule comes from `data/monsters.toml` / `rpg_core::monsters`.

use std::sync::Arc;

use rpg_core::casting::apply_status;
use rpg_core::combat::DamageRequest;
use rpg_core::ids::{AbilityId, BossId, EntityId, MonsterId};
use rpg_core::monsters::{
    MonsterDef, MonsterSkillDef, OUT_OF_COMBAT_REGEN_DELAY_SECS, OUT_OF_COMBAT_REGEN_PER_SEC,
    PLAYER_RESPAWN_SECS, SOCIAL_AGGRO_RADIUS, SkillAim, SummonDef, phase_for_hp, phase_hp_floor,
    pick_threat_target, should_leash, spawn_group_positions,
};
use rpg_core::protocol::{CombatEvent, Vec2};
use rpg_core::registry::GameRegistry;

use super::entity::{EntityArchetype, PendingSkill, SimEntity};
use super::{POSITION_EPSILON, RoomSim};

/// Distance from home that counts as "back home" for an evading monster.
const HOME_EPSILON: f32 = 0.15;
/// Summoned monsters appear on a ring this far from their boss.
const SUMMON_RING_RADIUS: f32 = 3.5;

/// One monster placement of the zone. The entity respawns here after it dies.
#[derive(Debug, Clone)]
pub struct SpawnSlot {
    pub monster_id: MonsterId,
    pub boss_id: Option<BossId>,
    pub home: Vec2,
    pub entity: Option<EntityId>,
    pub respawn_in_secs: f32,
    /// A Titan: it never respawns on its own; heroes awaken it at its altar.
    pub summoned: bool,
}

impl RoomSim {
    /// Builds the zone's spawn slots (ambient groups + bosses with a `spawn_pos`) and spawns them.
    pub(super) fn populate_zone_spawns(&mut self) {
        let Some(zone) = self.registry.zones.get(&self.zone_id).cloned() else {
            return;
        };
        for group in &zone.spawns {
            for pos in spawn_group_positions(group.pos, group.count, group.spread) {
                self.spawn_slots.push(SpawnSlot {
                    monster_id: group.monster_id.clone(),
                    boss_id: None,
                    home: self.clamp_walkable_pos(pos),
                    entity: None,
                    respawn_in_secs: 0.0,
                    summoned: false,
                });
            }
        }
        for boss in &zone.bosses {
            if let (Some(monster_id), Some(pos)) = (&boss.monster_id, boss.spawn_pos) {
                self.spawn_slots.push(SpawnSlot {
                    monster_id: monster_id.clone(),
                    boss_id: Some(boss.id.clone()),
                    home: self.clamp_walkable_pos(pos),
                    entity: None,
                    respawn_in_secs: if boss.is_summoned() { f32::INFINITY } else { 0.0 },
                    summoned: boss.is_summoned(),
                });
            }
        }
        for slot in 0..self.spawn_slots.len() {
            if !self.spawn_slots[slot].summoned {
                self.spawn_from_slot(slot);
            }
        }
    }

    /// Level / HP / damage for a slot: the monster's own numbers, or its boss encounter's
    /// (HP scaled by the current party size).
    fn monster_numbers(&self, def: &MonsterDef, boss_id: Option<&BossId>) -> (u8, f32, f32) {
        let encounter = boss_id.and_then(|id| {
            self.registry
                .zones
                .get(&self.zone_id)
                .and_then(|z| z.bosses.iter().find(|b| &b.id == id))
        });
        match encounter {
            Some(boss) => {
                let players = self.player_count().clamp(1, u8::MAX as usize) as u8;
                (
                    boss.level,
                    boss.scaled_hp(players, &self.config),
                    boss.base_damage,
                )
            }
            None => (def.level, def.max_hp, def.damage),
        }
    }

    pub(super) fn spawn_from_slot(&mut self, slot_index: usize) {
        let registry = Arc::clone(&self.registry);
        let Some(slot) = self.spawn_slots.get(slot_index).cloned() else {
            return;
        };
        let Some(def) = registry.monsters.get(&slot.monster_id) else {
            return;
        };
        let (level, max_hp, damage) = self.monster_numbers(def, slot.boss_id.as_ref());
        let id = self.allocate_entity_id();
        let monster = SimEntity::new_monster(
            id,
            def,
            level,
            max_hp,
            damage,
            slot.home,
            slot.boss_id,
            Some(slot_index),
        );
        self.pending_spawned.push(monster.to_descriptor());
        self.entities.insert(id, monster);
        self.spawn_slots[slot_index].entity = Some(id);
    }

    /// Party size changed: bosses that are not fighting re-tune their HP to the new size.
    pub(super) fn rescale_idle_bosses(&mut self) {
        let registry = Arc::clone(&self.registry);
        let idle: Vec<(EntityId, MonsterId, BossId)> = self
            .entities
            .values()
            .filter(|e| e.is_alive() && e.hp >= e.stats.max_hp)
            .filter_map(|e| {
                let s = e.enemy()?;
                (!s.in_combat && !s.evading)
                    .then(|| Some((e.id, s.monster_id.clone(), s.boss_id.clone()?)))
                    .flatten()
            })
            .collect();
        for (id, monster_id, boss_id) in idle {
            let Some(def) = registry.monsters.get(&monster_id) else {
                continue;
            };
            let (level, max_hp, damage) = self.monster_numbers(def, Some(&boss_id));
            if let Some(e) = self.entities.get_mut(&id) {
                let modifiers = def.stat_modifiers(level, max_hp, damage);
                if let Some(state) = e.enemy_mut() {
                    state.base_modifiers = modifiers.clone();
                }
                e.stat_profile.modifiers = modifiers;
                e.refresh_stats(&registry);
                e.hp = e.stats.max_hp;
            }
        }
    }

    // -----------------------------------------------------------------------
    // Per-tick monster brains (run before the shared move/attack loop).
    // -----------------------------------------------------------------------

    pub(super) fn run_monster_ai(&mut self, dt: f32) {
        let registry = Arc::clone(&self.registry);
        let ids: Vec<EntityId> = self
            .entities
            .values()
            .filter(|e| e.is_enemy() && e.is_alive())
            .map(|e| e.id)
            .collect();
        for id in ids {
            self.think(id, dt, &registry);
        }
    }

    fn think(&mut self, id: EntityId, dt: f32, registry: &GameRegistry) {
        let Some(def) = self
            .entities
            .get(&id)
            .and_then(SimEntity::enemy)
            .and_then(|s| registry.monsters.get(&s.monster_id))
        else {
            return;
        };

        // Timers + forget players that died or left.
        let alive_players: Vec<EntityId> = self
            .entities
            .values()
            .filter(|e| e.is_player() && e.is_alive())
            .map(|e| e.id)
            .collect();
        if let Some(state) = self.entities.get_mut(&id).and_then(SimEntity::enemy_mut) {
            for cd in &mut state.skill_cooldowns {
                *cd = (*cd - dt).max(0.0);
            }
            if let Some((_, left)) = &mut state.taunt {
                *left -= dt;
            }
            if state
                .taunt
                .is_some_and(|(who, left)| left <= 0.0 || !alive_players.contains(&who))
            {
                state.taunt = None;
            }
            state.threat.retain(|(who, _)| alive_players.contains(who));
            state.hold_secs = (state.hold_secs - dt).max(0.0);
        }
        self.prune_summons(id);
        // Summon waves run on their own clock, even while the boss winds up a skill.
        if self.entities[&id]
            .enemy()
            .is_some_and(|s| s.in_combat && !s.evading)
        {
            self.tick_summon_waves(id, def, dt);
        }

        if self.advance_monster_skill(id, def, dt) {
            return;
        }

        let (pos, home, in_combat, evading, has_threat) = {
            let e = &self.entities[&id];
            let s = e.enemy().expect("enemy");
            (e.pos, s.home, s.in_combat, s.evading, !s.threat.is_empty())
        };

        if evading {
            self.continue_evade(id, pos, home, registry);
            return;
        }

        if !has_threat {
            if in_combat {
                // Every target died or left: give up and reset.
                self.start_evade(id);
                return;
            }
            if let Some(player) = self.nearest_player_within(pos, def.aggro_radius) {
                self.engage(id, player, def);
            } else {
                // Idle: drift back home if a previous fight moved us.
                if let Some(e) = self.entities.get_mut(&id)
                    && e.move_target.is_none()
                    && e.pos.distance_to(home) > HOME_EPSILON
                {
                    e.move_target = Some(home);
                }
                return;
            }
        } else if !in_combat {
            // Pulled by damage from outside aggro range.
            let top = self.entities[&id]
                .enemy()
                .and_then(|s| pick_threat_target(&s.threat, None, None));
            if let Some(player) = top {
                self.engage(id, player, def);
            }
        }

        if should_leash(home, pos, def.leash_radius) {
            self.start_evade(id);
            return;
        }

        // Multi-phase bosses: thresholds, summon waves, and roar / punish-window holds.
        if self.update_phase(id, def) {
            return;
        }

        let target = {
            let e = &self.entities[&id];
            let s = e.enemy().expect("enemy");
            pick_threat_target(&s.threat, e.attack_target, s.taunt.map(|(who, _)| who))
        };
        let Some(target) = target else {
            return;
        };

        if self.try_start_skill(id, def, target) {
            return;
        }
        if let Some(e) = self.entities.get_mut(&id) {
            e.attack_target = Some(target);
            e.move_target = None;
        }
    }

    fn nearest_player_within(&self, pos: Vec2, radius: f32) -> Option<EntityId> {
        self.entities
            .values()
            .filter(|e| e.is_player() && e.is_alive())
            .map(|e| (e.pos.distance_to(pos), e.id))
            .filter(|(d, _)| *d <= radius)
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, id)| id)
    }

    /// Starts a fight on purpose (a Titan rising against the hero who woke it).
    pub(super) fn provoke(&mut self, id: EntityId, player: EntityId) {
        let registry = Arc::clone(&self.registry);
        let Some(def) = self
            .entities
            .get(&id)
            .and_then(SimEntity::enemy)
            .and_then(|s| registry.monsters.get(&s.monster_id))
        else {
            return;
        };
        self.engage(id, player, def);
    }

    /// Enters combat against `player` and pulls idle monsters standing nearby (social aggro).
    fn engage(&mut self, id: EntityId, player: EntityId, def: &MonsterDef) {
        let Some(pos) = self.entities.get(&id).map(|e| e.pos) else {
            return;
        };
        let pack: Vec<EntityId> = self
            .entities
            .values()
            .filter(|e| e.id == id || e.pos.distance_to(pos) <= SOCIAL_AGGRO_RADIUS)
            .filter(|e| e.is_alive() && e.enemy().is_some_and(|s| !s.in_combat && !s.evading))
            .map(|e| e.id)
            .collect();
        let registry = Arc::clone(&self.registry);
        for member in pack {
            let Some(e) = self.entities.get_mut(&member) else {
                continue;
            };
            let member_def = e
                .enemy()
                .and_then(|s| registry.monsters.get(&s.monster_id))
                .unwrap_or(def);
            let Some(state) = e.enemy_mut() else {
                continue;
            };
            state.in_combat = true;
            if state.threat_of(player) <= 0.0 {
                state.add_threat(player, 1.0);
            }
            // Skills open half-way through their cooldown so a boss does not slam on the pull.
            for (cd, skill) in state.skill_cooldowns.iter_mut().zip(&member_def.skills) {
                *cd = skill.cooldown_secs * 0.5;
            }
            if !member_def.phases.is_empty() {
                let member_def = member_def.clone();
                let phase = self.playground.as_ref()
                    .filter(|_| state.boss_id.is_some())
                    .map_or(0, |p| usize::from(p.start_phase - 1));
                self.enter_phase(member, &member_def, phase);
            }
        }
    }

    fn start_evade(&mut self, id: EntityId) {
        let mut summons = Vec::new();
        let mut is_summon = false;
        if let Some(e) = self.entities.get_mut(&id) {
            e.attack_target = None;
            let mut base = None;
            if let Some(state) = e.enemy_mut() {
                state.evading = true;
                state.in_combat = false;
                state.threat.clear();
                state.contributors.clear();
                state.taunt = None;
                state.pending_skill = None;
                state.phase = 0;
                state.hold_secs = 0.0;
                state.summon_timers.clear();
                summons = std::mem::take(&mut state.summons);
                is_summon = state.summoner.is_some();
                base = Some((state.base_modifiers.clone(), state.home));
            }
            if let Some((modifiers, home)) = base {
                e.stat_profile.modifiers = modifiers;
                e.move_target = Some(home);
            }
        }
        // A reset boss takes its adds with it; a summon that lost every target crumbles.
        for summon in summons {
            self.dismiss_summon(summon);
        }
        if is_summon {
            self.dismiss_summon(id);
        }
    }

    /// Removes a summoned monster from the fight: it dies in place (no loot, no respawn slot).
    fn dismiss_summon(&mut self, id: EntityId) {
        if let Some(e) = self.entities.get_mut(&id) {
            e.hp = 0.0;
            e.attack_target = None;
            e.move_target = None;
            if let Some(state) = e.enemy_mut() {
                state.threat.clear();
                state.taunt = None;
                state.pending_skill = None;
                state.in_combat = false;
                state.evading = false;
            }
        }
    }

    fn prune_summons(&mut self, id: EntityId) {
        let alive: Vec<EntityId> = match self.entities.get(&id).and_then(SimEntity::enemy) {
            Some(s) if !s.summons.is_empty() => s
                .summons
                .iter()
                .copied()
                .filter(|m| self.entities.get(m).is_some_and(SimEntity::is_alive))
                .collect(),
            _ => return,
        };
        if let Some(state) = self.entities.get_mut(&id).and_then(SimEntity::enemy_mut) {
            state.summons = alive;
        }
    }

    // -----------------------------------------------------------------------
    // Boss phases
    // -----------------------------------------------------------------------

    /// HP that damage cannot take `id` below until it enters its next phase (0 for anything else).
    pub(super) fn phase_hp_floor(&self, id: EntityId) -> f32 {
        let Some(e) = self.entities.get(&id) else {
            return 0.0;
        };
        let Some(state) = e.enemy() else {
            return 0.0;
        };
        self.registry
            .monsters
            .get(&state.monster_id)
            .map_or(0.0, |def| phase_hp_floor(&def.phases, state.phase) * e.stats.max_hp)
    }

    /// Advances the phase when HP crosses a threshold.
    /// Returns true while the boss is holding (phase roar or post-skill punish window).
    fn update_phase(&mut self, id: EntityId, def: &MonsterDef) -> bool {
        if !def.phases.is_empty() {
            let (fraction, current) = {
                let e = &self.entities[&id];
                let phase = e.enemy().map_or(0, |s| s.phase);
                (e.hp / e.stats.max_hp.max(1.0), phase)
            };
            let next = phase_for_hp(&def.phases, fraction, current);
            if next != current {
                self.enter_phase(id, def, next);
            }
        }
        self.entities[&id]
            .enemy()
            .is_some_and(|s| s.hold_secs > 0.0)
    }

    /// Switches to `index`: new stat bonuses, newly unlocked skills half-ready, summon timers,
    /// the transition roar, the `BossPhaseChanged` announcement and any on-enter wave.
    fn enter_phase(&mut self, id: EntityId, def: &MonsterDef, index: usize) {
        let Some(phase) = def.phases.get(index) else {
            return;
        };
        let registry = Arc::clone(&self.registry);
        let Some(e) = self.entities.get_mut(&id) else {
            return;
        };
        let mut modifiers = None;
        if let Some(state) = e.enemy_mut() {
            let previous = (index > 0).then(|| &def.phases[state.phase.min(index - 1)]);
            for (cd, skill) in state.skill_cooldowns.iter_mut().zip(&def.skills) {
                let unlocked = phase.allows_skill(&skill.id)
                    && previous.is_some_and(|p| !p.allows_skill(&skill.id));
                if unlocked {
                    *cd = skill.cooldown_secs * phase.cooldown_scale * 0.5;
                }
            }
            state.phase = index;
            state.hold_secs = state.hold_secs.max(phase.transition_secs);
            state.summon_timers = phase
                .summons
                .iter()
                .map(|w| {
                    if w.every_secs > 0.0 {
                        w.every_secs
                    } else {
                        f32::INFINITY
                    }
                })
                .collect();
            let mut m = state.base_modifiers.clone();
            m.extend(phase.stat_modifiers());
            modifiers = Some(m);
        }
        if let Some(m) = modifiers {
            let hp_fraction = e.hp / e.stats.max_hp.max(1.0);
            e.stat_profile.modifiers = m;
            e.refresh_stats(&registry);
            e.hp = (e.stats.max_hp * hp_fraction).min(e.stats.max_hp);
            e.move_target = None;
        }
        let reborn = e.stats.max_hp * phase.rebirth_hp - e.hp;
        if e.is_alive() && reborn > 0.0 {
            e.hp += reborn;
            self.pending_events.push(CombatEvent::HealingDone {
                source: id,
                target: id,
                amount: reborn,
            });
        }
        self.pending_events.push(CombatEvent::BossPhaseChanged {
            boss: id,
            phase: (index + 1).min(u8::MAX as usize) as u8,
            name: phase.name.clone(),
        });
        for wave in phase.summons.iter().filter(|w| w.on_enter) {
            self.summon_wave(id, wave);
        }
    }

    fn tick_summon_waves(&mut self, id: EntityId, def: &MonsterDef, dt: f32) {
        let Some((phase, timers)) = self
            .entities
            .get_mut(&id)
            .and_then(SimEntity::enemy_mut)
            .map(|s| (s.phase, &mut s.summon_timers))
        else {
            return;
        };
        let Some(phase) = def.phases.get(phase) else {
            return;
        };
        let mut due = Vec::new();
        for (i, (timer, wave)) in timers.iter_mut().zip(&phase.summons).enumerate() {
            *timer -= dt;
            if *timer <= 0.0 {
                *timer = wave.every_secs;
                due.push(i);
            }
        }
        for i in due {
            self.summon_wave(id, &phase.summons[i]);
        }
    }

    /// Spawns up to `wave.count` monsters around the boss (capped by `max_alive`),
    /// already fighting the boss's current target.
    fn summon_wave(&mut self, boss: EntityId, wave: &SummonDef) {
        let registry = Arc::clone(&self.registry);
        let Some(def) = registry.monsters.get(&wave.monster_id) else {
            return;
        };
        let Some((boss_pos, target, alive, summoned_total)) =
            self.entities.get(&boss).and_then(|e| {
                let s = e.enemy()?;
                let target = e
                    .attack_target
                    .or_else(|| pick_threat_target(&s.threat, None, None))?;
                let alive = s
                    .summons
                    .iter()
                    .filter(|m| {
                        self.entities
                            .get(m)
                            .and_then(SimEntity::enemy)
                            .is_some_and(|ms| ms.monster_id == wave.monster_id)
                    })
                    .count();
                Some((e.pos, target, alive, s.summons.len()))
            })
        else {
            return;
        };
        let room = (wave.max_alive as usize).saturating_sub(alive);
        for i in 0..(wave.count as usize).min(room) {
            let angle = std::f32::consts::TAU * ((summoned_total + i) as f32) * 0.381_966;
            let pos = self.clamp_walkable_pos(Vec2::new(
                boss_pos.x + angle.sin() * SUMMON_RING_RADIUS,
                boss_pos.z + angle.cos() * SUMMON_RING_RADIUS,
            ));
            let id = self.allocate_entity_id();
            let mut minion =
                SimEntity::new_monster(id, def, def.level, def.max_hp, def.damage, pos, None, None);
            if let Some(state) = minion.enemy_mut() {
                state.summoner = Some(boss);
            }
            minion.facing_radians = pos.facing_angle_to(boss_pos);
            self.pending_spawned.push(minion.to_descriptor());
            self.entities.insert(id, minion);
            if let Some(state) = self.entities.get_mut(&boss).and_then(SimEntity::enemy_mut) {
                state.summons.push(id);
            }
            self.engage(id, target, def);
        }
    }

    fn continue_evade(&mut self, id: EntityId, pos: Vec2, home: Vec2, registry: &GameRegistry) {
        let Some(e) = self.entities.get_mut(&id) else {
            return;
        };
        if pos.distance_to(home) <= HOME_EPSILON {
            if let Some(slot) = e
                .enemy()
                .and_then(|s| s.slot)
                .filter(|slot| self.spawn_slots.get(*slot).is_some_and(|s| s.summoned))
            {
                // A Titan that wiped the party sinks back under its altar.
                let monster_id = e.enemy().map(|s| s.monster_id.clone());
                self.despawn_entity(id);
                self.pending_despawned.push(id);
                if let Some(monster_id) = monster_id {
                    self.vacate_slot(slot, registry, &monster_id);
                }
                return;
            }
            // A playground that starts partway through a fight resets to the same breakpoint.
            e.statuses.clear();
            e.refresh_stats(registry);
            e.hp = e.stats.max_hp;
            if let Some(practice) = &self.playground
                && let Some(state) = e.enemy()
                && state.boss_id.is_some()
                && let Some(def) = registry.monsters.get(&state.monster_id)
            {
                e.hp *= super::playground::starting_health(def, practice.start_phase);
            }
            e.move_target = None;
            if let Some(state) = e.enemy_mut() {
                state.evading = false;
            }
        } else {
            e.attack_target = None;
            e.move_target = Some(home);
        }
    }

    /// Starts the first ready skill whose trigger range covers the target.
    fn try_start_skill(&mut self, id: EntityId, def: &MonsterDef, target: EntityId) -> bool {
        let (Some(pos), Some(target_pos)) = (
            self.entities.get(&id).map(|e| e.pos),
            self.entities.get(&target).map(|e| e.pos),
        ) else {
            return false;
        };
        let dist = pos.distance_to(target_pos);
        let (ready, phase) = self.entities[&id]
            .enemy()
            .map_or((Vec::new(), 0), |s| (s.skill_cooldowns.clone(), s.phase));
        let phase = def.phases.get(phase);
        let Some((index, skill)) = def.skills.iter().enumerate().find(|(i, skill)| {
            ready.get(*i).is_some_and(|cd| *cd <= 0.0)
                && dist <= skill.trigger_range
                && phase.is_none_or(|p| p.allows_skill(&skill.id))
        }) else {
            return false;
        };
        let windup = skill.windup_secs * phase.map_or(1.0, |p| p.windup_scale);
        let cooldown = skill.cooldown_secs * phase.map_or(1.0, |p| p.cooldown_scale);

        let centers = self.skill_centers(skill, pos, target_pos);
        let Some(e) = self.entities.get_mut(&id) else {
            return false;
        };
        if dist > POSITION_EPSILON {
            e.facing_radians = pos.facing_angle_to(target_pos);
        }
        e.attack_target = Some(target);
        e.move_target = None;
        if let Some(state) = e.enemy_mut() {
            state.skill_cooldowns[index] = cooldown;
            state.pending_skill = Some(PendingSkill {
                index,
                centers: centers.clone(),
                remaining_secs: windup,
                hits_left: skill.repeats,
            });
        }
        self.telegraph(id, skill, &centers, windup);
        true
    }

    fn telegraph(&mut self, boss: EntityId, skill: &MonsterSkillDef, centers: &[Vec2], secs: f32) {
        for &pos in centers {
            self.pending_events.push(CombatEvent::BossTelegraph {
                boss,
                pos,
                radius: skill.radius,
                detonate_in_secs: secs,
                skill_id: skill.id.clone(),
                safe_inside: skill.safe_inside,
            });
        }
    }

    fn skill_centers(&self, skill: &MonsterSkillDef, pos: Vec2, target_pos: Vec2) -> Vec<Vec2> {
        let centers = match skill.aim {
            SkillAim::Front => vec![pos + (target_pos - pos).normalized().scale(skill.forward_offset)],
            SkillAim::Target => vec![target_pos],
            SkillAim::Caster => vec![pos],
            SkillAim::EachPlayer => self
                .entities
                .values()
                .filter(|e| e.is_player() && e.is_alive())
                .map(|e| e.pos)
                .collect(),
        };
        centers.into_iter().map(|c| self.clamp_walkable_pos(c)).collect()
    }

    /// Counts a wind-up down (standing still) and lands it. Returns true while a skill owns the tick.
    fn advance_monster_skill(&mut self, id: EntityId, def: &MonsterDef, dt: f32) -> bool {
        let Some(pending) = self
            .entities
            .get_mut(&id)
            .and_then(SimEntity::enemy_mut)
            .and_then(|s| s.pending_skill.as_mut())
        else {
            return false;
        };
        pending.remaining_secs -= dt;
        let pending = pending.clone();
        if pending.remaining_secs > 0.0 {
            // Hold still; the shared loop sees no move target and attack timers keep ticking.
            if let Some(e) = self.entities.get_mut(&id) {
                e.move_target = None;
                e.attack_cooldown_secs = e.attack_cooldown_secs.max(0.2);
            }
            return true;
        }

        let Some(skill) = def.skills.get(pending.index) else {
            return false;
        };
        let (origin, damage) = {
            let e = &self.entities[&id];
            (e.pos, e.stats.attack_power * skill.damage_multiplier)
        };
        // Inverted (safe-zone) skills hit whoever is outside every circle; normal ones whoever
        // stands in any of them. Each player is hit at most once per landing.
        let targets: Vec<EntityId> = self
            .entities
            .values()
            .filter(|e| e.is_player() && e.is_alive())
            .filter(|e| {
                let distances = pending.centers.iter().map(|c| e.pos.distance_to(*c));
                if skill.safe_inside {
                    distances.into_iter().all(|d| skill.hits_at(d))
                } else {
                    distances.into_iter().any(|d| skill.hits_at(d))
                }
            })
            .map(|e| e.id)
            .collect();
        for &target in &targets {
            self.deal_damage(
                id,
                target,
                DamageRequest {
                    raw_damage: damage,
                    school: skill.school,
                    can_crit: false,
                    guaranteed_crit: false,
                },
                1.0,
            );
        }
        for (i, &pos) in pending.centers.iter().enumerate() {
            self.pending_events.push(CombatEvent::AbilityResolved {
                caster: id,
                ability_id: AbilityId::new(skill.id.as_str()),
                vfx_id: skill.vfx_id.clone(),
                origin,
                pos,
                radius: skill.radius,
                targets: if i == 0 { targets.clone() } else { Vec::new() },
            });
        }

        // Combo: re-aim at the target and telegraph the next hit.
        let follow_target = self
            .entities
            .get(&id)
            .and_then(|e| e.attack_target)
            .and_then(|t| {
                self.entities
                    .get(&t)
                    .filter(|t| t.is_alive())
                    .map(|t| t.pos)
            });
        if pending.hits_left > 0
            && let Some(target_pos) = follow_target
            && self.entities.get(&id).is_some_and(SimEntity::is_alive)
        {
            let centers = self.skill_centers(skill, origin, target_pos);
            if let Some(e) = self.entities.get_mut(&id) {
                if (target_pos - origin).length() > POSITION_EPSILON {
                    e.facing_radians = origin.facing_angle_to(target_pos);
                }
                if let Some(state) = e.enemy_mut() {
                    state.pending_skill = Some(PendingSkill {
                        index: pending.index,
                        centers: centers.clone(),
                        remaining_secs: skill.repeat_windup_secs,
                        hits_left: pending.hits_left - 1,
                    });
                }
            }
            self.telegraph(id, skill, &centers, skill.repeat_windup_secs);
            return true;
        }

        if let Some(state) = self.entities.get_mut(&id).and_then(SimEntity::enemy_mut) {
            state.pending_skill = None;
        }
        self.start_recovery(id, def);
        true
    }

    /// The punish window after a skill: the boss holds still with the phase's recovery status.
    fn start_recovery(&mut self, id: EntityId, def: &MonsterDef) {
        let Some(phase) = self
            .entities
            .get(&id)
            .and_then(SimEntity::enemy)
            .and_then(|s| def.phases.get(s.phase))
        else {
            return;
        };
        if phase.recovery_secs <= 0.0 {
            return;
        }
        let registry = Arc::clone(&self.registry);
        let Some(e) = self.entities.get_mut(&id) else {
            return;
        };
        if let Some(state) = e.enemy_mut() {
            state.hold_secs = state.hold_secs.max(phase.recovery_secs);
        }
        if let Some(status) = phase
            .recovery_status
            .as_ref()
            .and_then(|s| registry.statuses.get(s))
        {
            apply_status(&mut e.statuses, status, 1);
            if let Some(active) = e.statuses.iter_mut().find(|a| a.status_id == status.id) {
                active.remaining_secs = phase.recovery_secs;
            }
            e.refresh_stats(&registry);
        }
    }

    // -----------------------------------------------------------------------
    // Death, corpses, respawns and regeneration (run after the shared loop).
    // -----------------------------------------------------------------------

    pub(super) fn update_lifecycle(&mut self, dt: f32) {
        let registry = Arc::clone(&self.registry);
        let mut expired_corpses = Vec::new();
        let mut respawn_players = Vec::new();

        for e in self.entities.values_mut() {
            // Practice patients stay wounded or down until the player intervenes. A defeat
            // in the boss arena waits for a deliberate retry, not a timed respawn.
            if self.playground.is_some() && e.is_player()
                && (e.id != super::playground::HERO || !e.is_alive())
            {
                continue;
            }
            if e.is_alive() {
                e.dead_secs = 0.0;
                e.since_damaged_secs += dt;
                if e.is_player()
                    && e.since_damaged_secs >= OUT_OF_COMBAT_REGEN_DELAY_SECS
                    && e.hp < e.stats.max_hp
                {
                    e.hp = (e.hp + e.stats.max_hp * OUT_OF_COMBAT_REGEN_PER_SEC * dt)
                        .min(e.stats.max_hp);
                }
                continue;
            }
            e.dead_secs += dt;
            match &e.archetype {
                EntityArchetype::Enemy(state) => {
                    let corpse = registry
                        .monsters
                        .get(&state.monster_id)
                        .map_or(4.0, |d| d.corpse_secs);
                    if e.dead_secs >= corpse {
                        expired_corpses.push((e.id, state.slot, state.monster_id.clone()));
                    }
                }
                EntityArchetype::Player { .. } if e.dead_secs >= PLAYER_RESPAWN_SECS => {
                    respawn_players.push(e.id);
                }
                _ => {}
            }
        }

        for (id, slot, monster_id) in expired_corpses {
            self.despawn_entity(id);
            self.pending_despawned.push(id);
            if let Some(slot) = slot {
                self.vacate_slot(slot, &registry, &monster_id);
            }
        }

        for id in respawn_players {
            self.respawn_player(id);
        }

        let mut due = Vec::new();
        for (i, slot) in self.spawn_slots.iter_mut().enumerate() {
            if slot.entity.is_none() {
                slot.respawn_in_secs -= dt;
                if slot.respawn_in_secs <= 0.0 {
                    due.push(i);
                }
            }
        }
        for i in due {
            self.spawn_from_slot(i);
        }
    }

    /// The slot's monster is gone: ambient monsters queue a respawn, Titans re-arm their altar.
    fn vacate_slot(&mut self, slot: usize, registry: &GameRegistry, monster_id: &MonsterId) {
        let Some(s) = self.spawn_slots.get_mut(slot) else {
            return;
        };
        s.entity = None;
        if s.summoned {
            s.respawn_in_secs = f32::INFINITY;
            if let Some(boss_id) = s.boss_id.clone() {
                self.pending_events.push(CombatEvent::AltarReady { boss_id });
            }
        } else {
            s.respawn_in_secs = registry.monsters.get(monster_id).map_or(30.0, |d| d.respawn_secs);
        }
    }

    fn respawn_player(&mut self, id: EntityId) {
        let registry = Arc::clone(&self.registry);
        let spawn = self.next_player_spawn_pos(0);
        let Some(e) = self.entities.get_mut(&id) else {
            return;
        };
        e.statuses.clear();
        e.refresh_stats(&registry);
        e.hp = e.stats.max_hp;
        e.resource = match e.archetype {
            EntityArchetype::Player {
                resource_type: rpg_core::classes::ResourceType::Rage,
                ..
            } => 0.0,
            _ => e.stats.max_resource,
        };
        e.pos = spawn;
        e.move_target = None;
        e.attack_target = None;
        e.casting = None;
        e.queued_cast = None;
        e.dead_secs = 0.0;
        e.since_damaged_secs = 0.0;
    }

    /// Called when `target` takes `amount` damage from `source`: threat, pulls, death cleanup.
    pub(super) fn on_damage_taken(
        &mut self,
        source: EntityId,
        target: EntityId,
        amount: f32,
        threat_scale: f32,
    ) {
        let source_is_player = self.entities.get(&source).is_some_and(SimEntity::is_player);
        let source_threat_mult = self
            .entities
            .get(&source)
            .map_or(1.0, |e| e.stats.threat_multiplier);
        let Some(t) = self.entities.get_mut(&target) else {
            return;
        };
        t.since_damaged_secs = 0.0;
        let died = !t.is_alive();
        let mut loot_participants: Option<Vec<EntityId>> = None;

        if let Some(state) = t.enemy_mut() {
            if source_is_player && !state.evading {
                state.add_threat(
                    source,
                    rpg_core::monsters::threat_from_damage(
                        amount,
                        source_threat_mult,
                        threat_scale,
                    )
                    .max(0.01),
                );
            }
            if died && !state.looted {
                loot_participants = Some(std::mem::take(&mut state.contributors));
            }
            if died {
                state.threat.clear();
                state.contributors.clear();
                state.taunt = None;
                state.pending_skill = None;
                state.in_combat = false;
                state.hold_secs = 0.0;
            }
        }
        let orphaned = if died {
            t.enemy_mut()
                .map(|s| std::mem::take(&mut s.summons))
                .unwrap_or_default()
        } else {
            Vec::new()
        };
        if died {
            let had_cast = t.casting.take().map(|c| c.ability_id);
            t.queued_cast = None;
            t.attack_target = None;
            t.move_target = None;
            if let Some(ability_id) = had_cast {
                self.pending_events.push(CombatEvent::CastInterrupted {
                    caster: target,
                    ability_id,
                });
            }
        }
        // The boss falls: its summons crumble with it.
        for summon in orphaned {
            self.dismiss_summon(summon);
        }
        if let Some(participants) = loot_participants && !self.is_playground() {
            self.award_loot(target, participants);
        }
    }

    /// Healing a player is threatening to every monster already fighting that player.
    pub(super) fn on_player_healed(&mut self, healer: EntityId, patient: EntityId, amount: f32) {
        let threat = amount.max(0.0) * rpg_core::monsters::HEAL_THREAT_FACTOR;
        for e in self.entities.values_mut() {
            if let Some(state) = e.enemy_mut()
                && state.in_combat
                && state.threat_of(patient) > 0.0
            {
                state.add_threat(healer, threat);
            }
        }
    }

    /// `SkillEffect::Taunt`: forced target for `duration`, and top threat plus a bonus.
    pub(super) fn taunt(&mut self, taunter: EntityId, target: EntityId, duration: f32, bonus: f32) {
        if !self
            .entities
            .get(&taunter)
            .is_some_and(SimEntity::is_player)
        {
            return;
        }
        let Some(state) = self
            .entities
            .get_mut(&target)
            .and_then(SimEntity::enemy_mut)
        else {
            return;
        };
        if state.evading {
            return;
        }
        let top = state.highest_threat();
        state.set_threat(taunter, rpg_core::monsters::taunt_threat(top, bonus));
        state.taunt = Some((taunter, duration.max(0.0)));
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::abilities::HotkeySlot;
    use rpg_core::ids::{ClassId, EntityId, LobbyId, ZoneId};
    use rpg_core::monsters::MonsterRank;
    use rpg_core::protocol::{CastTarget, ClientIntent, CombatEvent, EntityKind, Vec2};
    use rpg_core::registry::GameRegistry;
    use rpg_core::world::LobbyConfig;

    use crate::config::resolve_default_data_dir;
    use crate::sim::RoomSim;

    const DT: f32 = 1.0 / 30.0;

    fn ashen_room() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("ashen_road"),
            LobbyConfig::default(),
            registry,
            9,
        )
        .unwrap()
    }

    fn hero(sim: &mut RoomSim, class: &str) -> EntityId {
        sim.spawn_player("Hero".into(), &ClassId::from(class), 1)
            .unwrap()
            .id
    }

    fn monsters(sim: &RoomSim, rank: MonsterRank) -> Vec<(EntityId, Vec2)> {
        sim.entities
            .values()
            .filter(|e| e.enemy().is_some_and(|s| s.rank == rank))
            .map(|e| (e.id, e.pos))
            .collect()
    }

    fn run(sim: &mut RoomSim, secs: f32) -> Vec<CombatEvent> {
        let mut events = Vec::new();
        for _ in 0..(secs / DT).round() as usize {
            events.extend(sim.step(DT).events);
        }
        events
    }

    /// Puts the player right next to `pos` (tests skip the walk).
    fn teleport(sim: &mut RoomSim, who: EntityId, pos: Vec2) {
        let e = sim.entities.get_mut(&who).unwrap();
        e.pos = pos;
        e.move_target = None;
    }

    #[test]
    fn attack_move_fights_each_foe_it_meets_then_finishes_the_walk() {
        let mut sim = ashen_room();
        let p = sim
            .spawn_player("Hero".into(), &ClassId::from("spartan_warlord"), 30)
            .unwrap()
            .id;
        let (_, home) = monsters(&sim, MonsterRank::Normal)[0];
        teleport(&mut sim, p, Vec2::new(home.x, home.z - 6.0));
        let dest = sim.nav().resolve(Vec2::new(home.x, home.z + 9.0));
        sim.apply_intent(p, ClientIntent::AttackMove { pos: dest })
            .unwrap();
        let first = sim
            .entity(p)
            .unwrap()
            .attack_target
            .expect("engages at once");
        assert_eq!(Some(first), sim.nearest_hostile_in_sight(p, 9.0));
        assert!(sim.entity(first).unwrap().enemy().is_some());

        let mut fought = vec![first];
        for _ in 0..(60.0 / DT) as usize {
            sim.step(DT);
            let hero = sim.entity(p).unwrap();
            if let Some(t) = hero.attack_target
                && !fought.contains(&t)
            {
                fought.push(t);
            }
            if hero.attack_move.is_none() {
                break;
            }
        }
        let hero = sim.entity(p).unwrap();
        assert!(fought.len() >= 2, "moved on to the next foe ({fought:?})");
        assert!(hero.attack_move.is_none() && hero.attack_target.is_none());
        assert!(
            hero.pos.distance_to(dest) < 0.5,
            "finished the walk at {:?}",
            hero.pos
        );
    }

    #[test]
    fn attack_move_with_no_foe_in_reach_is_a_walk_and_any_order_replaces_it() {
        let mut sim = ashen_room();
        let p = hero(&mut sim, "magician");
        // Somewhere quiet: no monster within 12 m of the walk.
        let start = (-30..=30)
            .flat_map(|x| (-30..=30).map(move |z| Vec2::new(x as f32, z as f32)))
            .find(|&c| {
                sim.nav().is_walkable(c)
                    && sim.nav().segment_clear(c, c + Vec2::new(0.0, 2.0))
                    && sim
                        .entities
                        .values()
                        .all(|e| e.enemy().is_none() || e.pos.distance_to(c) > 12.0)
            })
            .expect("a quiet spot");
        teleport(&mut sim, p, start);
        let dest = start + Vec2::new(0.0, 2.0);
        assert!(sim.nearest_hostile_in_sight(p, 9.0).is_none());
        sim.apply_intent(p, ClientIntent::AttackMove { pos: dest })
            .unwrap();
        run(&mut sim, 1.0);
        let hero_now = sim.entity(p).unwrap();
        assert!(
            hero_now.pos.distance_to(dest) < 1e-3 && hero_now.attack_move.is_none(),
            "{:?} {:?} {:?} {:?}",
            hero_now.pos,
            dest,
            hero_now.attack_move,
            hero_now.attack_target
        );

        sim.apply_intent(p, ClientIntent::AttackMove { pos: start })
            .unwrap();
        sim.apply_intent(p, ClientIntent::MoveTo { pos: dest })
            .unwrap();
        assert!(sim.entity(p).unwrap().attack_move.is_none());
        sim.apply_intent(p, ClientIntent::AttackMove { pos: start })
            .unwrap();
        sim.apply_intent(p, ClientIntent::Stop).unwrap();
        assert!(sim.entity(p).unwrap().attack_move.is_none());
        assert_eq!(
            sim.apply_intent(
                p,
                ClientIntent::AttackMove {
                    pos: Vec2::new(f32::NAN, 0.0)
                }
            ),
            Err(crate::sim::SimError::InvalidPosition)
        );
    }

    #[test]
    fn ashen_road_spawns_zone_monsters_and_boss_with_rigs() {
        let sim = ashen_room();
        let descs = sim.descriptors();
        let enemies: Vec<_> = descs
            .iter()
            .filter_map(|d| match &d.kind {
                EntityKind::Enemy {
                    monster_id,
                    visual_rig_id,
                    rank,
                    boss_id,
                    ..
                } => Some((
                    monster_id.as_str().to_owned(),
                    visual_rig_id.clone(),
                    *rank,
                    boss_id.clone(),
                )),
                _ => None,
            })
            .collect();
        assert_eq!(
            enemies
                .iter()
                .filter(|e| e.2 == MonsterRank::Normal)
                .count(),
            43
        );
        assert_eq!(
            enemies.iter().filter(|e| e.2 == MonsterRank::Elite).count(),
            6
        );
        let boss = enemies
            .iter()
            .find(|e| e.2 == MonsterRank::Boss)
            .expect("boss spawned");
        for (id, rig, rank, _) in &enemies {
            let expected = match rank {
                MonsterRank::Normal => ("grovekin", "rig_cap_stalker"),
                MonsterRank::Elite => ("grovekin_elite", "rig_gillblade"),
                MonsterRank::Boss => ("mossback_golem", "rig_cathedral_morel"),
            };
            assert_eq!((id.as_str(), rig.as_str()), expected);
        }
        assert_eq!(
            boss.3.as_ref().map(|b| b.as_str()),
            Some("boss_mossback_golem")
        );
        // Solo scaling: 4000 * 0.45.
        let boss_hp = descs
            .iter()
            .find(|d| {
                matches!(
                    &d.kind,
                    EntityKind::Enemy {
                        rank: MonsterRank::Boss,
                        ..
                    }
                )
            })
            .unwrap()
            .max_hp;
        assert!((boss_hp - 1800.0).abs() < 1.0, "boss hp {boss_hp}");
        // A town never spawns monsters.
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        let town = RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("sanctuary_town"),
            LobbyConfig::default(),
            registry,
            1,
        )
        .unwrap();
        assert!(town.entities.values().all(|e| !e.is_enemy()));
    }

    #[test]
    fn each_ashen_camp_can_be_pulled_on_its_own() {
        let template = ashen_room();
        let zone = &template.registry.zones[&template.zone_id];
        for camp in zone.spawns.iter().filter(|s| s.count > 1) {
            let mut sim = RoomSim::open_zone(
                LobbyId::new_v4(),
                zone.id.clone(),
                LobbyConfig::default(),
                Arc::clone(&template.registry),
                9,
                None,
            )
            .unwrap();
            let player = hero(&mut sim, "spartan_warlord");
            teleport(&mut sim, player, camp.pos);
            run(&mut sim, 0.5);
            let expected = zone
                .spawns
                .iter()
                .filter(|s| s.camp == camp.camp)
                .map(|s| usize::from(s.count))
                .sum::<usize>();
            let fighting: Vec<_> = sim
                .entities
                .values()
                .filter_map(|e| e.enemy())
                .filter(|enemy| enemy.in_combat)
                .collect();
            assert_eq!(fighting.len(), expected, "pull at {:?}", camp.camp);
            assert!(fighting.iter().all(|s| s.home.distance_to(camp.pos) < 5.0));
        }
    }

    #[test]
    fn walking_into_aggro_pulls_the_whole_pack_and_they_hit_the_player() {
        let mut sim = ashen_room();
        let p = hero(&mut sim, "spartan_warlord");
        let pack_center = sim.registry.zones[&sim.zone_id].spawns[0].pos;
        teleport(&mut sim, p, pack_center - Vec2::new(0.0, 6.0));
        let events = run(&mut sim, 4.0);

        let pack: Vec<_> = sim
            .entities
            .values()
            .filter(|e| {
                e.enemy()
                    .is_some_and(|s| s.home.distance_to(pack_center) < 3.0)
            })
            .collect();
        assert_eq!(pack.len(), 3);
        assert!(
            pack.iter().all(|e| e.enemy().unwrap().in_combat),
            "social aggro pulls all 3"
        );
        let hits_on_player = events
            .iter()
            .filter(|ev| matches!(ev, CombatEvent::DamageDealt { target, .. } if *target == p))
            .count();
        assert!(
            hits_on_player >= 3,
            "pack should be hitting the player ({hits_on_player})"
        );
        assert!(sim.entity(p).unwrap().hp < sim.entity(p).unwrap().stats.max_hp);
        // A pack across the map stays idle.
        assert!(
            sim.entities
                .values()
                .filter(|e| e.enemy().is_some_and(|s| s.in_combat))
                .count()
                == 3
        );
    }

    #[test]
    fn running_past_the_leash_sends_monsters_home_fully_healed() {
        let mut sim = ashen_room();
        let p = hero(&mut sim, "magician");
        let (mob, home) = monsters(&sim, MonsterRank::Normal)[0];
        teleport(&mut sim, p, Vec2::new(home.x, home.z - 7.0));
        sim.apply_intent(p, ClientIntent::AttackEntity { target: mob })
            .unwrap();
        run(&mut sim, 1.0);
        assert!(sim.entity(mob).unwrap().hp < sim.entity(mob).unwrap().stats.max_hp);

        // Kite it far away: the player is faster, the monster leashes.
        sim.apply_intent(
            p,
            ClientIntent::MoveTo {
                pos: Vec2::new(home.x + 39.0, home.z - 39.0),
            },
        )
        .unwrap();
        run(&mut sim, 18.0);
        let m = sim.entity(mob).unwrap();
        assert!(
            m.pos.distance_to(home) < 0.5,
            "monster walked home ({:?} vs {:?})",
            m.pos,
            home
        );
        assert_eq!(m.hp, m.stats.max_hp, "reset to full HP");
        assert!(!m.enemy().unwrap().in_combat && m.enemy().unwrap().threat.is_empty());
    }

    #[test]
    fn dead_monsters_leave_a_corpse_then_respawn_with_a_new_id() {
        let mut sim = ashen_room();
        sim.take_lifecycle();
        let (mob, home) = monsters(&sim, MonsterRank::Normal)[0];
        sim.entities.get_mut(&mob).unwrap().hp = 0.0;
        run(&mut sim, 3.0);
        assert!(
            sim.entity(mob).is_some(),
            "corpse stays for the death animation"
        );
        run(&mut sim, 1.5);
        let (_, despawned) = sim.take_lifecycle();
        assert_eq!(despawned, vec![mob]);
        assert!(sim.entity(mob).is_none());

        run(&mut sim, 25.5);
        let (spawned, _) = sim.take_lifecycle();
        assert_eq!(spawned.len(), 1);
        assert_ne!(spawned[0].id, mob);
        assert_eq!(spawned[0].pos, home);
    }

    #[test]
    fn war_cry_taunt_steals_aggro_from_a_higher_threat_mage() {
        let mut sim = ashen_room();
        let mage = hero(&mut sim, "magician");
        let tank = hero(&mut sim, "spartan_warlord");
        let (elite, home) = monsters(&sim, MonsterRank::Elite)[0];
        teleport(&mut sim, mage, Vec2::new(home.x, home.z - 7.5));
        teleport(&mut sim, tank, Vec2::new(home.x + 1.0, home.z - 5.0));
        sim.apply_intent(mage, ClientIntent::AttackEntity { target: elite })
            .unwrap();
        run(&mut sim, 3.0);
        let target_before = sim.entity(elite).unwrap().attack_target;
        assert_eq!(target_before, Some(mage), "mage dealt the damage");

        let elite_pos = sim.entity(elite).unwrap().pos;
        teleport(&mut sim, tank, elite_pos + Vec2::new(1.0, 0.0));
        sim.entities.get_mut(&tank).unwrap().resource = 100.0; // War Cry costs Rage
        sim.apply_intent(
            tank,
            ClientIntent::CastAbility {
                slot: HotkeySlot::E,
                target: CastTarget::SelfTarget,
            },
        )
        .unwrap();
        run(&mut sim, 0.2);
        let e = sim.entity(elite).unwrap();
        assert_eq!(e.attack_target, Some(tank), "War Cry taunt");
        let s = e.enemy().unwrap();
        assert!(s.threat_of(tank) > s.threat_of(mage));
    }

    #[test]
    fn boss_telegraphs_ground_slam_then_hits_only_players_inside() {
        let mut sim = ashen_room();
        let near = hero(&mut sim, "spartan_warlord");
        let far = hero(&mut sim, "cleric");
        let (boss, home) = monsters(&sim, MonsterRank::Boss)[0];
        teleport(&mut sim, near, Vec2::new(home.x, home.z - 2.5));
        teleport(&mut sim, far, Vec2::new(home.x + 9.0, home.z - 9.0));
        sim.apply_intent(far, ClientIntent::Stop).unwrap();

        let events = run(&mut sim, 9.0);
        let telegraph = events
            .iter()
            .position(|ev| matches!(ev, CombatEvent::BossTelegraph { boss: b, .. } if *b == boss));
        let telegraph = telegraph.expect("boss should telegraph its slam");
        let CombatEvent::BossTelegraph {
            skill_id,
            detonate_in_secs,
            ..
        } = &events[telegraph]
        else {
            unreachable!()
        };
        assert_eq!(skill_id, "mossback_ground_slam");
        assert!((*detonate_in_secs - 1.6).abs() < 1e-3);
        let landed = events[telegraph..]
            .iter()
            .find_map(|ev| match ev {
                CombatEvent::AbilityResolved {
                    caster,
                    targets,
                    vfx_id,
                    ..
                } if *caster == boss => Some((targets.clone(), vfx_id.clone())),
                _ => None,
            })
            .expect("slam lands");
        assert_eq!(landed.1, "vfx_ground_slam");
        assert!(landed.0.contains(&near));
        assert!(!landed.0.contains(&far));
    }

    #[test]
    fn players_die_and_respawn_at_the_entrance() {
        let mut sim = ashen_room();
        let p = hero(&mut sim, "magician");
        let (_, home) = monsters(&sim, MonsterRank::Elite)[0];
        teleport(&mut sim, p, Vec2::new(home.x, home.z - 2.0));
        sim.entities.get_mut(&p).unwrap().hp = 5.0;
        run(&mut sim, 4.0);
        assert!(
            !sim.entity(p).unwrap().is_alive(),
            "elite finishes the player"
        );
        assert!(
            sim.entities
                .values()
                .filter_map(|e| e.enemy())
                .all(|s| s.threat_of(p) == 0.0),
            "dead players drop off every threat table"
        );
        run(&mut sim, 8.5);
        let hero = sim.entity(p).unwrap();
        assert!(hero.is_alive());
        assert_eq!(hero.hp, hero.stats.max_hp);
        assert_eq!(hero.pos, Vec2::ZERO);
    }

    #[test]
    fn boss_hp_follows_party_size_while_idle() {
        let mut sim = ashen_room();
        let (boss, _) = monsters(&sim, MonsterRank::Boss)[0];
        let solo = sim.entity(boss).unwrap().stats.max_hp;
        hero(&mut sim, "magician");
        hero(&mut sim, "cleric");
        let duo = sim.entity(boss).unwrap().stats.max_hp;
        assert!(
            (solo - 1800.0).abs() < 1.0 && (duo - 2600.0).abs() < 1.0,
            "solo {solo} duo {duo}"
        );
        assert_eq!(sim.entity(boss).unwrap().hp, duo);
    }

    /// Like `run`, but keeps `heroes` at full HP so long boss tests are about the boss.
    fn run_immortal(sim: &mut RoomSim, secs: f32, heroes: &[EntityId]) -> Vec<CombatEvent> {
        let mut events = Vec::new();
        for _ in 0..(secs / DT).round() as usize {
            for h in heroes {
                let e = sim.entities.get_mut(h).unwrap();
                e.hp = e.stats.max_hp;
            }
            events.extend(sim.step(DT).events);
        }
        events
    }

    fn set_hp_fraction(sim: &mut RoomSim, id: EntityId, fraction: f32) {
        let e = sim.entities.get_mut(&id).unwrap();
        e.hp = e.stats.max_hp * fraction;
    }

    fn phase_events(events: &[CombatEvent], boss: EntityId) -> Vec<(u8, String)> {
        events
            .iter()
            .filter_map(|ev| match ev {
                CombatEvent::BossPhaseChanged {
                    boss: b,
                    phase,
                    name,
                } if *b == boss => Some((*phase, name.clone())),
                _ => None,
            })
            .collect()
    }

    fn summons_of(sim: &RoomSim, boss: EntityId) -> Vec<(EntityId, String)> {
        sim.entities
            .values()
            .filter(|e| e.is_alive())
            .filter_map(|e| {
                let s = e.enemy()?;
                (s.summoner == Some(boss)).then(|| (e.id, s.monster_id.as_str().to_owned()))
            })
            .collect()
    }

    fn pull_boss(sim: &mut RoomSim) -> (EntityId, EntityId, Vec2) {
        let tank = hero(sim, "spartan_warlord");
        let (boss, home) = monsters(sim, MonsterRank::Boss)[0];
        teleport(sim, tank, Vec2::new(home.x, home.z - 2.5));
        (boss, tank, home)
    }

    #[test]
    fn boss_phases_change_moveset_tells_and_call_adds() {
        let mut sim = ashen_room();
        let (boss, tank, _) = pull_boss(&mut sim);

        let events = run_immortal(&mut sim, 0.5, &[tank]);
        assert_eq!(
            phase_events(&events, boss),
            vec![(1, "Stirring".to_owned())]
        );
        assert!(summons_of(&sim, boss).is_empty(), "phase 1 has no adds");

        set_hp_fraction(&mut sim, boss, 0.49);
        let events = run_immortal(&mut sim, 0.2, &[tank]);
        assert_eq!(
            phase_events(&events, boss),
            vec![(2, "Rootbound".to_owned())]
        );
        assert!(
            sim.entity(boss).unwrap().is_holding(),
            "phase change roars in place"
        );
        let adds = summons_of(&sim, boss);
        assert_eq!(adds.len(), 2);
        assert!(adds.iter().all(|(_, m)| m == "grovekin"));
        assert!(
            adds.iter()
                .all(|(id, _)| sim.entity(*id).unwrap().enemy().unwrap().threat_of(tank) > 0.0),
            "adds arrive already fighting"
        );
        assert!(
            sim.take_lifecycle()
                .0
                .iter()
                .filter(|d| adds.iter().any(|(id, _)| *id == d.id))
                .count()
                == 2,
            "clients are told about the adds"
        );

        // Phase 2 tells are 75% as long and new skills come out.
        let events = run_immortal(&mut sim, 25.0, &[tank]);
        let tells: Vec<(String, f32)> = events
            .iter()
            .filter_map(|ev| match ev {
                CombatEvent::BossTelegraph {
                    boss: b,
                    skill_id,
                    detonate_in_secs,
                    ..
                } if *b == boss => Some((skill_id.clone(), *detonate_in_secs)),
                _ => None,
            })
            .collect();
        assert!(
            tells.iter().any(|(id, _)| id != "mossback_ground_slam"),
            "new moves: {tells:?}"
        );
        assert!(
            tells.iter().all(|(id, _)| id != "mossback_triple_slam"),
            "no phase 3 combo yet"
        );
        if let Some((_, secs)) = tells.iter().find(|(id, _)| id == "mossback_ground_slam") {
            assert!((secs - 1.2).abs() < 1e-3, "1.6 s x 0.75 = {secs}");
        }
        let waves = summons_of(&sim, boss).len();
        assert!(
            waves > 2 && waves <= 4,
            "a second wave, capped at 4: {waves}"
        );

        set_hp_fraction(&mut sim, boss, 0.2);
        let events = run_immortal(&mut sim, 0.2, &[tank]);
        assert_eq!(
            phase_events(&events, boss),
            vec![(3, "Earthshatter".to_owned())]
        );
        assert!(
            summons_of(&sim, boss)
                .iter()
                .any(|(_, m)| m == "grovekin_elite")
        );
        let fast = sim.entity(boss).unwrap().stats;
        assert!(
            fast.move_speed > 3.6 * 1.2,
            "phase 3 is faster: {}",
            fast.move_speed
        );

        // Healing the boss never rewinds the phase.
        set_hp_fraction(&mut sim, boss, 0.9);
        let events = run_immortal(&mut sim, 1.0, &[tank]);
        assert!(phase_events(&events, boss).is_empty());
        assert_eq!(sim.entity(boss).unwrap().enemy().unwrap().phase, 2);
    }

    #[test]
    fn after_each_skill_the_boss_is_staggered_and_holds_still() {
        let mut sim = ashen_room();
        let (boss, tank, _) = pull_boss(&mut sim);
        let armor = sim.entity(boss).unwrap().stats.armor;
        let mut events = Vec::new();
        for _ in 0..(12.0 / DT) as usize {
            sim.entities.get_mut(&tank).unwrap().hp = 1e3;
            let step = sim.step(DT).events;
            let landed = step.iter().any(
                |ev| matches!(ev, CombatEvent::AbilityResolved { caster, .. } if *caster == boss),
            );
            events.extend(step);
            if landed {
                break;
            }
        }
        assert!(events.iter().any(
            |ev| matches!(ev, CombatEvent::AbilityResolved { caster, .. } if *caster == boss)
        ));
        let b = sim.entity(boss).unwrap();
        assert!(
            b.statuses
                .iter()
                .any(|s| s.status_id.as_str() == "staggered")
        );
        assert!(
            b.stats.armor < armor * 0.1,
            "guard broken: {} -> {}",
            armor,
            b.stats.armor
        );
        assert!(b.is_holding());

        // The tank walks away: a staggered boss neither chases nor swings.
        let pos = b.pos;
        teleport(&mut sim, tank, Vec2::new(pos.x + 4.5, pos.z));
        let events = run_immortal(&mut sim, 2.5, &[tank]);
        assert_eq!(sim.entity(boss).unwrap().pos, pos);
        assert!(
            !events
                .iter()
                .any(|ev| matches!(ev, CombatEvent::DamageDealt { source, .. } if *source == boss))
        );
        run_immortal(&mut sim, 1.0, &[tank]);
        let b = sim.entity(boss).unwrap();
        assert!(
            !b.is_holding()
                && !b
                    .statuses
                    .iter()
                    .any(|s| s.status_id.as_str() == "staggered")
        );
        assert!((b.stats.armor - armor).abs() < 1e-3);
    }

    #[test]
    fn phase_three_combo_chains_three_telegraphed_slams() {
        let mut sim = ashen_room();
        let (boss, tank, _) = pull_boss(&mut sim);
        run_immortal(&mut sim, 0.2, &[tank]);
        set_hp_fraction(&mut sim, boss, 0.2);
        let events = run_immortal(&mut sim, 20.0, &[tank]);
        let combo_tells = events
            .iter()
            .filter(|ev| matches!(ev, CombatEvent::BossTelegraph { boss: b, skill_id, .. } if *b == boss && skill_id == "mossback_triple_slam"))
            .count();
        let combo_hits = events
            .iter()
            .filter(|ev| matches!(ev, CombatEvent::AbilityResolved { caster, ability_id, .. } if *caster == boss && ability_id.as_str() == "mossback_triple_slam"))
            .count();
        assert!(combo_hits >= 3, "at least one full combo: {combo_hits}");
        assert!(
            combo_tells - combo_hits <= 1,
            "every telegraph lands (one may still be pending): {combo_tells} vs {combo_hits}"
        );
        // The three hits of a combo come back to back, nothing else in between.
        let boss_tells: Vec<&str> = events
            .iter()
            .filter_map(|ev| match ev {
                CombatEvent::BossTelegraph {
                    boss: b, skill_id, ..
                } if *b == boss => Some(skill_id.as_str()),
                _ => None,
            })
            .collect();
        let first = boss_tells
            .iter()
            .position(|id| *id == "mossback_triple_slam")
            .unwrap();
        assert_eq!(boss_tells[first..first + 3], ["mossback_triple_slam"; 3]);
    }

    #[test]
    fn resetting_or_killing_the_boss_clears_its_adds_and_phase() {
        let mut sim = ashen_room();
        let (boss, tank, home) = pull_boss(&mut sim);
        run_immortal(&mut sim, 0.2, &[tank]);
        set_hp_fraction(&mut sim, boss, 0.4);
        run_immortal(&mut sim, 0.2, &[tank]);
        assert_eq!(summons_of(&sim, boss).len(), 2);

        // Run far past the leash: the boss resets and its adds crumble.
        teleport(&mut sim, tank, Vec2::new(0.0, -30.0));
        run(&mut sim, 30.0);
        assert!(summons_of(&sim, boss).is_empty());
        let b = sim.entity(boss).unwrap();
        assert_eq!(b.enemy().unwrap().phase, 0);
        assert_eq!(b.hp, b.stats.max_hp);
        assert!(b.pos.distance_to(home) < 0.5);
        assert!(
            (b.stats.move_speed - 3.6).abs() < 1e-3,
            "phase bonuses removed"
        );

        // Pull again, reach phase 2, then kill it: adds die with it and never respawn.
        teleport(&mut sim, tank, Vec2::new(home.x, home.z - 2.5));
        run_immortal(&mut sim, 0.2, &[tank]);
        set_hp_fraction(&mut sim, boss, 0.4);
        run_immortal(&mut sim, 0.2, &[tank]);
        let adds: Vec<EntityId> = summons_of(&sim, boss)
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        assert_eq!(adds.len(), 2);
        sim.entities.get_mut(&boss).unwrap().hp = 1.0;
        sim.apply_intent(tank, ClientIntent::AttackEntity { target: boss })
            .unwrap();
        run_immortal(&mut sim, 3.0, &[tank]);
        assert!(!sim.entity(boss).unwrap().is_alive());
        assert!(
            adds.iter()
                .all(|id| sim.entity(*id).is_none_or(|e| !e.is_alive()))
        );
        run(&mut sim, 60.0);
        assert!(
            adds.iter().all(|id| sim.entity(*id).is_none()),
            "summon corpses vanish for good"
        );
    }

    // --- Sunken Temple of Echoes ---------------------------------------------------------------

    fn temple_room() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("sunken_temple"),
            LobbyConfig::default(),
            registry,
            11,
        )
        .unwrap()
    }

    /// Every playable class in `data/classes.toml`, sorted, so level-band checks cover new classes.
    fn all_classes() -> Vec<String> {
        let registry = GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap();
        let mut ids: Vec<String> = registry
            .classes
            .keys()
            .map(|c| c.as_str().to_owned())
            .collect();
        ids.sort();
        ids
    }

    fn hero_at(sim: &mut RoomSim, class: &str, level: u8) -> EntityId {
        sim.spawn_player("Hero".into(), &ClassId::from(class), level)
            .unwrap()
            .id
    }

    fn monster_ids(sim: &RoomSim, monster_id: &str) -> Vec<(EntityId, Vec2)> {
        sim.entities
            .values()
            .filter(|e| {
                e.is_alive()
                    && e.enemy()
                        .is_some_and(|s| s.monster_id.as_str() == monster_id)
            })
            .map(|e| (e.id, e.pos))
            .collect()
    }

    #[test]
    fn the_sunken_temple_holds_votaries_their_elites_and_the_echo_warden() {
        let sim = temple_room();
        assert_eq!(monster_ids(&sim, "drowned_votary").len(), 11);
        assert_eq!(monster_ids(&sim, "abyssal_votary").len(), 2);
        let (warden, home) = monsters(&sim, MonsterRank::Boss)[0];
        assert!(
            home.z < -20.0,
            "the boss waits up the nave, ahead of the entrance"
        );
        assert_eq!(
            sim.entity(warden)
                .unwrap()
                .enemy()
                .unwrap()
                .monster_id
                .as_str(),
            "echo_warden"
        );
        assert!((sim.entity(warden).unwrap().stats.max_hp - 18_000.0).abs() < 1.0);
        let entrance = Vec2::new(0.0, 0.0);
        let registry = sim.registry();
        assert!(
            sim.entities
                .values()
                .filter_map(|e| e.enemy().map(|s| (e, s)))
                .all(|(e, s)| {
                    e.pos.distance_to(entrance)
                        > registry.monsters[&s.monster_id].aggro_radius + 2.0
                }),
            "nothing aggroes a hero standing at the entrance"
        );
    }

    #[test]
    fn abyssal_votaries_telegraph_an_undertow_sweep_in_front_of_them() {
        let mut sim = temple_room();
        let tank = hero_at(&mut sim, "spartan_warlord", 34);
        let (elite, pos) = monster_ids(&sim, "abyssal_votary")[0];
        teleport(&mut sim, tank, Vec2::new(pos.x, pos.z + 1.8));
        let events = run_immortal(&mut sim, 8.0, &[tank]);
        assert!(
            events.iter().any(|ev| matches!(ev,
                CombatEvent::BossTelegraph { boss, skill_id, .. }
                    if *boss == elite && skill_id == "abyssal_undertow_sweep")),
            "elites use their telegraphed skill"
        );
    }

    #[test]
    fn the_echo_warden_rings_in_new_phases_and_calls_its_choir() {
        let mut sim = temple_room();
        let tank = hero_at(&mut sim, "spartan_warlord", 40);
        let (warden, home) = monsters(&sim, MonsterRank::Boss)[0];
        teleport(&mut sim, tank, Vec2::new(home.x, home.z + 2.5));

        let events = run_immortal(&mut sim, 0.5, &[tank]);
        assert_eq!(phase_events(&events, warden), vec![(1, "Vigil".to_owned())]);

        set_hp_fraction(&mut sim, warden, 0.59);
        let events = run_immortal(&mut sim, 0.2, &[tank]);
        assert_eq!(
            phase_events(&events, warden),
            vec![(2, "Tolling".to_owned())]
        );
        let adds = summons_of(&sim, warden);
        assert_eq!(adds.len(), 2);
        assert!(adds.iter().all(|(_, m)| m == "drowned_votary"));

        // Hold it inside phase 2 (the tank's own hits would otherwise push it into phase 3).
        let mut events = Vec::new();
        for _ in 0..30 {
            set_hp_fraction(&mut sim, warden, 0.55);
            events.extend(run_immortal(&mut sim, 1.0, &[tank]));
        }
        assert!(phase_events(&events, warden).is_empty());
        let tells: Vec<String> = events
            .iter()
            .filter_map(|ev| match ev {
                CombatEvent::BossTelegraph { boss, skill_id, .. } if *boss == warden => {
                    Some(skill_id.clone())
                }
                _ => None,
            })
            .collect();
        assert!(
            tells
                .iter()
                .any(|id| id == "warden_resounding_toll" || id == "warden_echo_wave"),
            "phase 2 rings the bell: {tells:?}"
        );

        // A skill already winding up finishes first, then the phase turns.
        set_hp_fraction(&mut sim, warden, 0.29);
        let events = run_immortal(&mut sim, 4.0, &[tank]);
        assert_eq!(
            phase_events(&events, warden),
            vec![(3, "Drowned Choir".to_owned())]
        );
        assert!(
            summons_of(&sim, warden)
                .iter()
                .any(|(_, m)| m == "abyssal_votary"),
            "an Abyssal Votary joins the choir"
        );
    }

    /// Level-band sanity check: a hero at the bottom of the band beats a votary in a few hits
    /// and survives it; a level-30 hero alone does not out-trade an elite for free.
    #[test]
    fn votaries_are_tuned_for_the_temple_level_band() {
        for class in all_classes() {
            let class = class.as_str();
            let mut sim = temple_room();
            let p = hero_at(&mut sim, class, 30);
            let (votary, pos) = monster_ids(&sim, "drowned_votary")[0];
            teleport(&mut sim, p, Vec2::new(pos.x + 1.5, pos.z));
            sim.apply_intent(p, ClientIntent::AttackEntity { target: votary })
                .unwrap();
            let mut secs = 0.0;
            while sim.entity(votary).is_some_and(|e| e.is_alive()) && secs < 90.0 {
                sim.step(DT);
                secs += DT;
                // The rest of its pack is not part of this duel.
                for (id, _) in monster_ids(&sim, "drowned_votary") {
                    if id != votary {
                        sim.entities.get_mut(&id).unwrap().hp = 0.0;
                    }
                }
            }
            let hero = sim.entity(p).unwrap();
            assert!(hero.is_alive(), "{class} survives a single votary");
            assert!(
                (6.0..60.0).contains(&secs),
                "{class} kills a votary in {secs:.1}s"
            );
            let left = hero.hp / hero.stats.max_hp;
            assert!(left < 0.98, "{class} takes real damage ({left:.2} hp left)");
        }
    }

    // --- The Cinderwood ------------------------------------------------------------------------

    fn cinderwood_room() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("cinderwood"),
            LobbyConfig::default(),
            registry,
            13,
        )
        .unwrap()
    }

    #[test]
    fn the_cinderwood_holds_cinderlings_harpies_broodmothers_and_the_phoenix() {
        let sim = cinderwood_room();
        assert_eq!(monster_ids(&sim, "cinderling").len(), 9);
        assert_eq!(monster_ids(&sim, "ashwing_harpy").len(), 7);
        assert_eq!(monster_ids(&sim, "ashwing_broodmother").len(), 2);
        let (phoenix, home) = monsters(&sim, MonsterRank::Boss)[0];
        assert!(home.z < -20.0, "the pyre lies up the trail");
        let boss = sim.entity(phoenix).unwrap();
        assert_eq!(boss.enemy().unwrap().monster_id.as_str(), "cinder_phoenix");
        assert!((boss.stats.max_hp - 9_000.0).abs() < 1.0);
        let entrance = Vec2::new(0.0, 0.0);
        let registry = sim.registry();
        assert!(
            sim.entities
                .values()
                .filter_map(|e| e.enemy().map(|s| (e, s)))
                .all(|(e, s)| {
                    e.pos.distance_to(entrance)
                        > registry.monsters[&s.monster_id].aggro_radius + 2.0
                }),
            "nothing aggroes a hero standing at the entrance"
        );
    }

    #[test]
    fn broodmothers_dive_onto_their_target() {
        let mut sim = cinderwood_room();
        let hero = hero_at(&mut sim, "magician", 20);
        let (elite, pos) = monster_ids(&sim, "ashwing_broodmother")[0];
        teleport(&mut sim, hero, Vec2::new(pos.x, pos.z + 6.0));
        sim.apply_intent(hero, ClientIntent::AttackEntity { target: elite })
            .unwrap();
        let events = run_immortal(&mut sim, 8.0, &[hero]);
        assert!(
            events.iter().any(|ev| matches!(ev,
                CombatEvent::BossTelegraph { boss, skill_id, .. }
                    if *boss == elite && skill_id == "broodmother_cinder_dive")),
            "the Broodmother telegraphs its dive"
        );
    }

    #[test]
    fn the_cinder_phoenix_burns_down_and_is_reborn() {
        let mut sim = cinderwood_room();
        let tank = hero_at(&mut sim, "spartan_warlord", 24);
        let (phoenix, home) = monsters(&sim, MonsterRank::Boss)[0];
        teleport(&mut sim, tank, Vec2::new(home.x, home.z + 2.5));

        let events = run_immortal(&mut sim, 0.5, &[tank]);
        assert_eq!(
            phase_events(&events, phoenix),
            vec![(1, "Kindling".to_owned())]
        );

        set_hp_fraction(&mut sim, phoenix, 0.59);
        let events = run_immortal(&mut sim, 0.2, &[tank]);
        assert_eq!(
            phase_events(&events, phoenix),
            vec![(2, "Wildfire".to_owned())]
        );
        let adds = summons_of(&sim, phoenix);
        assert_eq!(adds.len(), 3);
        assert!(adds.iter().all(|(_, m)| m == "cinderling"));

        set_hp_fraction(&mut sim, phoenix, 0.29);
        let events = run_immortal(&mut sim, 4.0, &[tank]);
        assert_eq!(
            phase_events(&events, phoenix),
            vec![(3, "Rebirth".to_owned())]
        );
        assert!(
            events.iter().any(|ev| matches!(ev,
                CombatEvent::HealingDone { source, target, amount }
                    if *source == phoenix && *target == phoenix && *amount > 2_000.0)),
            "the rebirth is announced as a heal"
        );
        let boss = sim.entity(phoenix).unwrap();
        let fraction = boss.hp / boss.stats.max_hp;
        assert!(
            (0.45..=0.55).contains(&fraction),
            "it rises again at ~55% HP (now {fraction:.2})"
        );
        assert!(
            summons_of(&sim, phoenix)
                .iter()
                .any(|(_, m)| m == "ashwing_broodmother"),
            "a Broodmother answers the reborn phoenix"
        );

        // Rebirth happens once: dropping under 30% again does not heal it.
        set_hp_fraction(&mut sim, phoenix, 0.2);
        let events = run_immortal(&mut sim, 2.0, &[tank]);
        assert!(phase_events(&events, phoenix).is_empty());
        assert!(!events.iter().any(|ev| matches!(ev,
            CombatEvent::HealingDone { source, .. } if *source == phoenix)));
    }

    /// No burst skips a phase: a killing blow on a fresh phoenix stops at each threshold, so it
    /// still announces every phase, calls its adds and rises once before it can die.
    #[test]
    fn a_burst_cannot_skip_the_phoenix_phases_or_its_rebirth() {
        let mut sim = cinderwood_room();
        let tank = hero_at(&mut sim, "spartan_warlord", 24);
        let (phoenix, home) = monsters(&sim, MonsterRank::Boss)[0];
        teleport(&mut sim, tank, Vec2::new(home.x, home.z + 2.5));
        run_immortal(&mut sim, 0.5, &[tank]);
        let one_shot = rpg_core::combat::DamageRequest {
            raw_damage: 1.0e9,
            school: rpg_core::abilities::DamageSchool::True,
            can_crit: false,
            guaranteed_crit: false,
        };
        let fraction = |sim: &RoomSim| {
            let boss = sim.entity(phoenix).unwrap();
            boss.hp / boss.stats.max_hp
        };

        let mut seen = Vec::new();
        for expected_floor in [0.6, 0.3] {
            sim.deal_damage(tank, phoenix, one_shot, 1.0);
            assert!((fraction(&sim) - expected_floor).abs() < 1e-3, "held at {expected_floor}");
            sim.deal_damage(tank, phoenix, one_shot, 1.0);
            assert!(
                (fraction(&sim) - expected_floor).abs() < 1e-3,
                "the threshold holds until the phase begins"
            );
            seen.extend(phase_events(&run_immortal(&mut sim, 0.2, &[tank]), phoenix));
        }
        assert_eq!(
            seen,
            vec![(2, "Wildfire".to_owned()), (3, "Rebirth".to_owned())]
        );
        assert!(fraction(&sim) > 0.5, "it rose again before it could die");

        sim.deal_damage(tank, phoenix, one_shot, 1.0);
        assert!(!sim.entity(phoenix).unwrap().is_alive(), "the last phase dies");
    }

    /// Level-band sanity check for the mid-level zone: each class beats a Cinderling at 12 and
    /// a harpy at 17 in a few hits and survives.
    #[test]
    fn cinderwood_monsters_are_tuned_for_their_level_band() {
        for (monster_id, level) in [("cinderling", 12), ("ashwing_harpy", 17)] {
            for class in all_classes() {
                let class = class.as_str();
                let mut sim = cinderwood_room();
                let p = hero_at(&mut sim, class, level);
                let (foe, pos) = monster_ids(&sim, monster_id)[0];
                teleport(&mut sim, p, Vec2::new(pos.x + 1.5, pos.z));
                sim.apply_intent(p, ClientIntent::AttackEntity { target: foe })
                    .unwrap();
                let mut secs = 0.0;
                while sim.entity(foe).is_some_and(|e| e.is_alive()) && secs < 90.0 {
                    sim.step(DT);
                    secs += DT;
                    for (id, _) in monster_ids(&sim, monster_id) {
                        if id != foe {
                            sim.entities.get_mut(&id).unwrap().hp = 0.0;
                        }
                    }
                }
                let hero = sim.entity(p).unwrap();
                assert!(hero.is_alive(), "{class} {level} survives a {monster_id}");
                assert!(
                    (5.0..60.0).contains(&secs),
                    "{class} {level} kills a {monster_id} in {secs:.1}s"
                );
                let left = hero.hp / hero.stats.max_hp;
                assert!(
                    left < 0.98,
                    "{class} takes real damage from a {monster_id} ({left:.2})"
                );
            }
        }
    }
}
