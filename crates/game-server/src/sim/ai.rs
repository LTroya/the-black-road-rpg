//! Monster behaviour for `RoomSim`: aggro, social pulls, threat-based targeting, telegraphed
//! skills, leashing/evading, corpses, respawns, player death/respawn and out-of-combat regen.
//! Every number and rule comes from `data/monsters.toml` / `rpg_core::monsters`.

use std::sync::Arc;

use rpg_core::combat::DamageRequest;
use rpg_core::ids::{AbilityId, BossId, EntityId, MonsterId};
use rpg_core::monsters::{
    MonsterDef, OUT_OF_COMBAT_REGEN_DELAY_SECS, OUT_OF_COMBAT_REGEN_PER_SEC, PLAYER_RESPAWN_SECS,
    SOCIAL_AGGRO_RADIUS, pick_threat_target, should_leash, spawn_group_positions,
};
use rpg_core::protocol::{CombatEvent, Vec2};
use rpg_core::registry::GameRegistry;

use super::entity::{EntityArchetype, PendingSkill, SimEntity};
use super::{POSITION_EPSILON, RoomSim};

/// Distance from home that counts as "back home" for an evading monster.
const HOME_EPSILON: f32 = 0.15;

/// One monster placement of the zone. The entity respawns here after it dies.
#[derive(Debug, Clone)]
pub struct SpawnSlot {
    pub monster_id: MonsterId,
    pub boss_id: Option<BossId>,
    pub home: Vec2,
    pub entity: Option<EntityId>,
    pub respawn_in_secs: f32,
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
                    respawn_in_secs: 0.0,
                });
            }
        }
        for slot in 0..self.spawn_slots.len() {
            self.spawn_from_slot(slot);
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

    fn spawn_from_slot(&mut self, slot_index: usize) {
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
            slot_index,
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
                e.stat_profile.modifiers = def.stat_modifiers(level, max_hp, damage);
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
        }
    }

    fn start_evade(&mut self, id: EntityId) {
        if let Some(e) = self.entities.get_mut(&id) {
            e.attack_target = None;
            if let Some(state) = e.enemy_mut() {
                state.evading = true;
                state.in_combat = false;
                state.threat.clear();
                state.taunt = None;
                state.pending_skill = None;
                e.move_target = Some(state.home);
            }
        }
    }

    fn continue_evade(&mut self, id: EntityId, pos: Vec2, home: Vec2, registry: &GameRegistry) {
        let Some(e) = self.entities.get_mut(&id) else {
            return;
        };
        if pos.distance_to(home) <= HOME_EPSILON {
            // Home: full reset.
            e.statuses.clear();
            e.refresh_stats(registry);
            e.hp = e.stats.max_hp;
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
        let ready = self.entities[&id]
            .enemy()
            .map_or(Vec::new(), |s| s.skill_cooldowns.clone());
        let Some((index, skill)) = def.skills.iter().enumerate().find(|(i, skill)| {
            ready.get(*i).is_some_and(|cd| *cd <= 0.0) && dist <= skill.trigger_range
        }) else {
            return false;
        };

        let dir = (target_pos - pos).normalized();
        let center = self.clamp_walkable_pos(pos + dir.scale(skill.forward_offset));
        let Some(e) = self.entities.get_mut(&id) else {
            return false;
        };
        if dist > POSITION_EPSILON {
            e.facing_radians = pos.facing_angle_to(target_pos);
        }
        e.attack_target = Some(target);
        e.move_target = None;
        if let Some(state) = e.enemy_mut() {
            state.skill_cooldowns[index] = skill.cooldown_secs;
            state.pending_skill = Some(PendingSkill {
                index,
                pos: center,
                remaining_secs: skill.windup_secs,
            });
        }
        self.pending_events.push(CombatEvent::BossTelegraph {
            boss: id,
            pos: center,
            radius: skill.radius,
            detonate_in_secs: skill.windup_secs,
            skill_id: skill.id.clone(),
        });
        true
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
        let pending = *pending;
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
        let targets: Vec<EntityId> = self
            .entities
            .values()
            .filter(|e| {
                e.is_player() && e.is_alive() && e.pos.distance_to(pending.pos) <= skill.radius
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
        if let Some(state) = self.entities.get_mut(&id).and_then(SimEntity::enemy_mut) {
            state.pending_skill = None;
        }
        self.pending_events.push(CombatEvent::AbilityResolved {
            caster: id,
            ability_id: AbilityId::new(skill.id.as_str()),
            vfx_id: skill.vfx_id.clone(),
            origin,
            pos: pending.pos,
            radius: skill.radius,
            targets,
        });
        true
    }

    // -----------------------------------------------------------------------
    // Death, corpses, respawns and regeneration (run after the shared loop).
    // -----------------------------------------------------------------------

    pub(super) fn update_lifecycle(&mut self, dt: f32) {
        let registry = Arc::clone(&self.registry);
        let mut expired_corpses = Vec::new();
        let mut respawn_players = Vec::new();

        for e in self.entities.values_mut() {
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
            if let Some(s) = self.spawn_slots.get_mut(slot) {
                s.entity = None;
                s.respawn_in_secs = registry
                    .monsters
                    .get(&monster_id)
                    .map_or(30.0, |d| d.respawn_secs);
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
            if died {
                state.threat.clear();
                state.taunt = None;
                state.pending_skill = None;
                state.in_combat = false;
            }
        }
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
            11
        );
        assert_eq!(
            enemies.iter().filter(|e| e.2 == MonsterRank::Elite).count(),
            2
        );
        let boss = enemies
            .iter()
            .find(|e| e.2 == MonsterRank::Boss)
            .expect("boss spawned");
        assert_eq!(boss.1, "rig_mossback_golem");
        assert_eq!(
            boss.3.as_ref().map(|b| b.as_str()),
            Some("boss_mossback_golem")
        );
        assert!(enemies.iter().all(|e| e.1.starts_with("rig_")));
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
    fn walking_into_aggro_pulls_the_whole_pack_and_they_hit_the_player() {
        let mut sim = ashen_room();
        let p = hero(&mut sim, "spartan_warlord");
        let pack_center = Vec2::new(-11.0, 12.0);
        teleport(&mut sim, p, Vec2::new(-11.0, 12.0 - 6.0));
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
}
