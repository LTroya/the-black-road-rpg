//! A disposable, single-connection combat room. Only the roster and encounter come
//! from the catalog. No account loadout, world travel, bags or rewards enter this room.

use std::sync::Arc;

use rpg_core::casting::apply_status;
use rpg_core::classes::ClassRole;
use rpg_core::ids::{ClassId, EntityId, LobbyId, ZoneId};
use rpg_core::monsters::MonsterDef;
use rpg_core::navigation::NavMap;
use rpg_core::protocol::{
    EntityDescriptor, PlaygroundAction, PlaygroundView, PracticeEncounter, Vec2,
};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::MAX_CHARACTER_LEVEL;
use rpg_core::world::LobbyConfig;

use super::{PlayerJoin, RoomSim, SimEntity, SimError};

pub(super) const HERO: EntityId = EntityId(1);
const START: Vec2 = Vec2::new(-2.8, -0.7);
const TARGET: Vec2 = Vec2::new(1.5, 0.35);

/// Spawning and returning home both restore the selected phase's opening health.
pub(super) fn starting_health(monster: &MonsterDef, phase: u8) -> f32 {
    monster
        .phases
        .get(usize::from(phase - 1))
        .map_or(1.0, |start| start.hp_below)
}

impl RoomSim {
    pub fn new_playground(
        room_id: LobbyId,
        registry: Arc<GameRegistry>,
        seed: u64,
    ) -> Result<Self, SimError> {
        let (boss, monster) = registry
            .playground_boss()
            .ok_or(SimError::InvalidPlayground)?;
        let view = PlaygroundView {
            encounter: PracticeEncounter::Targets,
            boss_name: boss.display_name.clone(),
            phases: monster
                .phases
                .iter()
                .map(|phase| phase.name.clone())
                .collect(),
            start_phase: 1,
            free_cast: true,
            death_protection: false,
        };
        let setup = registry
            .playground
            .as_ref()
            .ok_or(SimError::InvalidPlayground)?;
        let nav = NavMap::new(16.0, setup.obstacles.clone());
        let mut sim = Self::empty(
            room_id,
            ZoneId::from("playground"),
            LobbyConfig {
                max_players: 1,
                ..Default::default()
            },
            registry,
            seed,
            nav,
        );
        sim.playground = Some(view);
        sim.next_entity_id = HERO.0 + 1;
        Ok(sim)
    }

    pub fn is_playground(&self) -> bool {
        self.playground.is_some()
    }

    pub(super) fn protects_player(&self, id: EntityId) -> bool {
        id == HERO && self.playground.as_ref().is_some_and(|p| p.death_protection)
    }

    pub(super) fn join_playground(
        &mut self,
        join: PlayerJoin,
    ) -> Result<EntityDescriptor, SimError> {
        if join.character_id.is_some() {
            return Err(SimError::PlaygroundRestricted);
        }
        if self.entities.contains_key(&HERO) {
            return Err(SimError::RoomFull { max_players: 1 });
        }
        let support = self
            .registry
            .resolve_class(&join.class_id)
            .is_some_and(|class| class.role == ClassRole::Healer);
        let encounter = if support {
            PracticeEncounter::Allies
        } else {
            PracticeEncounter::Targets
        };
        self.restart_practice(&join.class_id, join.level, encounter, 1)?;
        // The join acknowledgement is already a full Welcome.
        self.zone_changed = false;
        Ok(self.entities[&HERO].to_descriptor())
    }

    pub(super) fn practice(
        &mut self,
        id: EntityId,
        command: PlaygroundAction,
    ) -> Result<(), SimError> {
        let Some(view) = self.playground.as_mut().filter(|_| id == HERO) else {
            return Err(SimError::NotPlayground);
        };
        match command {
            PlaygroundAction::Restart {
                class_id,
                level,
                encounter,
                phase,
            } => self.restart_practice(&class_id, level, encounter, phase),
            PlaygroundAction::Rules {
                free_cast,
                death_protection,
            } => {
                view.free_cast = free_cast;
                view.death_protection = death_protection;
                if free_cast && let Some(hero) = self.entities.get_mut(&HERO) {
                    hero.ability_cooldowns.clear();
                    hero.resource = hero.stats.max_resource;
                }
                Ok(())
            }
            PlaygroundAction::Refill => {
                let hero = self
                    .entities
                    .get_mut(&HERO)
                    .ok_or(SimError::UnknownEntity(HERO))?;
                if !hero.is_alive() {
                    return Err(SimError::PlaygroundRestricted);
                }
                hero.hp = hero.stats.max_hp;
                hero.resource = hero.stats.max_resource;
                hero.ability_cooldowns.clear();
                Ok(())
            }
        }
    }

    fn restart_practice(
        &mut self,
        class_id: &ClassId,
        level: u8,
        encounter: PracticeEncounter,
        phase: u8,
    ) -> Result<(), SimError> {
        let registry = Arc::clone(&self.registry);
        let class = registry
            .resolve_class(class_id)
            .ok_or_else(|| SimError::UnknownClass(class_id.clone()))?;
        let setup = registry
            .playground
            .as_ref()
            .ok_or(SimError::InvalidPlayground)?;
        let (boss, monster) = registry
            .playground_boss()
            .ok_or(SimError::InvalidPlayground)?;
        let view = self.playground.as_mut().ok_or(SimError::NotPlayground)?;
        if !(1..=MAX_CHARACTER_LEVEL).contains(&level)
            || phase == 0
            || usize::from(phase) > monster.phases.len().max(1)
            || (encounter != PracticeEncounter::Boss && phase != 1)
        {
            return Err(SimError::InvalidPlayground);
        }

        // Only replace the world after validating the entire request. Keep tick and
        // entity allocation monotonic so a late attack can never hit a new target.
        if view.encounter != encounter {
            view.free_cast = encounter != PracticeEncounter::Boss;
            view.death_protection = false;
        }
        view.encounter = encounter;
        view.start_phase = phase;
        self.entities.clear();
        self.pending_events.clear();
        self.pending_spawned.clear();
        self.pending_despawned.clear();
        let mut hero = SimEntity::new_player(
            HERO,
            class.display_name.clone(),
            class,
            level,
            START,
            &registry,
        );
        hero.facing_radians = START.facing_angle_to(TARGET);
        if view.free_cast {
            hero.resource = hero.stats.max_resource;
        }
        self.entities.insert(HERO, hero);

        match encounter {
            PracticeEncounter::Targets => {
                for (label, pos) in [
                    ("Target I", TARGET),
                    ("Target II", Vec2::new(4.55, 1.10)),
                    ("Target III", Vec2::new(0.3, -2.45)),
                ] {
                    self.spawn_training_dummy(label.into(), pos);
                }
            }
            PracticeEncounter::Allies => {
                let ally = &registry.classes[&setup.ally_class];
                for (name, pos, health) in [
                    ("Wounded", TARGET, 0.35),
                    ("Guard", Vec2::new(-0.4, -2.5), 0.45),
                    ("Fallen", Vec2::new(3.8, 2.5), 0.0),
                ] {
                    let id = self.allocate_entity_id();
                    let mut patient =
                        SimEntity::new_player(id, name.into(), ally, level, pos, &registry);
                    patient.facing_radians = pos.facing_angle_to(START);
                    patient.hp *= health;
                    if health > 0.0 {
                        apply_status(
                            &mut patient.statuses,
                            &registry.statuses[&setup.ally_debuff],
                            1,
                        );
                        // Leave the dispel target ready while the tester inspects the spell.
                        patient.statuses[0].remaining_secs = 3600.0;
                        patient.refresh_stats(&registry);
                    }
                    self.entities.insert(id, patient);
                }
                // One ground cast on Wounded can reach both patients, the caster and this
                // hostile. The healer can practise the whole kit without resetting the room.
                self.spawn_training_dummy("Target".into(), Vec2::new(4.35, -1.5));
            }
            PracticeEncounter::Boss => {
                let id = self.allocate_entity_id();
                let pos = Vec2::new(3.2, 0.5);
                let mut enemy = SimEntity::new_monster(
                    id,
                    monster,
                    boss.level,
                    boss.scaled_hp(1, &self.config),
                    boss.base_damage,
                    pos,
                    Some(boss.id.clone()),
                    None,
                );
                enemy.facing_radians = pos.facing_angle_to(START);
                enemy.hp = enemy.stats.max_hp * starting_health(monster, phase);
                self.entities.insert(id, enemy);
            }
        }
        self.zone_changed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::resolve_default_data_dir;
    use rpg_core::abilities::{HotkeySlot, SkillEffect, TargetType};
    use rpg_core::casting::CastError;
    use rpg_core::protocol::{CastTarget, ClientIntent, CombatEvent};

    fn arena(class: &str) -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        let mut sim = RoomSim::new_playground(LobbyId::new_v4(), registry, 42).unwrap();
        assert_eq!(
            sim.spawn_player("Tester".into(), &ClassId::from(class), 10)
                .unwrap()
                .id,
            HERO
        );
        sim
    }

    fn restart(sim: &mut RoomSim, class: &str, encounter: PracticeEncounter, phase: u8) {
        let command = PlaygroundAction::Restart {
            class_id: class.into(),
            level: 10,
            encounter,
            phase,
        };
        sim.apply_intent(HERO, ClientIntent::Playground { command })
            .unwrap();
        assert!(sim.take_zone_change());
    }

    fn cast(sim: &mut RoomSim, slot: HotkeySlot, target: EntityId) -> Result<(), SimError> {
        sim.apply_intent(
            HERO,
            ClientIntent::CastAbility {
                slot,
                target: CastTarget::Entity { entity_id: target },
            },
        )
    }

    fn advance(sim: &mut RoomSim, ticks: usize) -> Vec<CombatEvent> {
        (0..ticks)
            .flat_map(|_| sim.step(1.0 / 30.0).events)
            .collect()
    }

    #[test]
    fn all_catalog_hotbars_can_land_and_produce_their_own_effects() {
        let mut sim = arena("warlock");
        let registry = Arc::clone(&sim.registry);
        for class in registry.classes.values() {
            for id in &class.active_abilities {
                let def = &registry.abilities[id];
                let ally = def.target_type == TargetType::SingleAlly;
                let revive = def
                    .effects
                    .iter()
                    .any(|e| matches!(e, SkillEffect::Resurrect { .. }));
                let encounter = if ally {
                    PracticeEncounter::Allies
                } else {
                    PracticeEncounter::Targets
                };
                restart(&mut sim, class.id.as_str(), encounter, 1);
                let target = sim
                    .entities
                    .values()
                    .find(|e| e.id != HERO && e.is_alive() != revive)
                    .unwrap()
                    .id;
                cast(&mut sim, def.slot, target).unwrap();
                let events = advance(&mut sim, 120);
                assert!(
                    events
                        .iter()
                        .any(|ev| matches!(ev, CombatEvent::AbilityResolved {
                    caster: HERO, ability_id, vfx_id, ..
                } if ability_id == id && vfx_id == &def.vfx_id)),
                    "missing effect for {id}"
                );
                assert!(sim.entities[&HERO].ability_cooldowns.is_empty());
                assert_eq!(
                    sim.entities[&HERO].resource,
                    sim.entities[&HERO].stats.max_resource
                );
            }
        }
    }

    #[test]
    fn support_patients_wait_for_cleanse_healing_and_revival() {
        let mut sim = arena("cleric");
        assert_eq!(sim.player_count(), 1);
        advance(&mut sim, 900);
        let patients: Vec<_> = sim
            .entities
            .values()
            .filter(|e| e.id != HERO)
            .map(|e| e.id)
            .collect();
        let [wounded, guard, fallen, dummy] = patients[..] else {
            panic!()
        };
        let guard_hp = sim.entities[&guard].hp;
        assert!(!sim.entities[&fallen].is_alive());
        assert!(guard_hp < sim.entities[&guard].stats.max_hp);
        assert_eq!(sim.entities[&wounded].statuses.len(), 1);
        let before = sim.entities[&dummy].hp;
        cast(&mut sim, HotkeySlot::Q, wounded).unwrap();
        let pulse = sim.entities[&dummy].hp;
        assert!(pulse < before);
        assert!(sim.entities[&guard].hp > guard_hp);
        let after = sim.entities[&guard].hp;
        cast(&mut sim, HotkeySlot::W, wounded).unwrap();
        advance(&mut sim, 45);
        assert!(sim.entities[&wounded].statuses.is_empty());
        assert_eq!(sim.entities[&guard].hp, after, "Mend has only one patient");
        assert_eq!(sim.entities[&guard].statuses.len(), 1);
        cast(&mut sim, HotkeySlot::E, dummy).unwrap();
        assert!(sim.entities[&dummy].hp < pulse);
        cast(&mut sim, HotkeySlot::R, fallen).unwrap();
        advance(&mut sim, 75);
        assert_eq!(
            sim.entities[&fallen].hp,
            sim.entities[&fallen].stats.max_hp * 0.65
        );
    }

    #[test]
    fn restart_is_atomic_and_clears_pending_casts_without_reusing_targets() {
        let mut sim = arena("magician");
        let dummy = sim.descriptors()[1].id;
        cast(&mut sim, HotkeySlot::W, dummy).unwrap();
        assert!(sim.entities[&HERO].casting.is_some());
        let before = sim.descriptors();
        for (class, level, phase) in [("unknown", 1, 1), ("warlock", 0, 1), ("warlock", 10, 4)] {
            assert!(
                sim.restart_practice(&class.into(), level, PracticeEncounter::Boss, phase)
                    .is_err()
            );
            assert_eq!(sim.descriptors(), before);
        }
        restart(&mut sim, "assassin", PracticeEncounter::Targets, 1);
        assert!(!sim.entities.contains_key(&dummy));
        assert!(advance(&mut sim, 120).is_empty());
        assert_eq!(sim.entities[&HERO].pos, START);
        assert!(sim.entities[&HERO].casting.is_none());
        assert!(matches!(
            sim.apply_intent(
                HERO,
                ClientIntent::TravelWaypoint {
                    destination_zone: "ashen_road".into(),
                }
            ),
            Err(SimError::PlaygroundRestricted)
        ));
    }

    #[test]
    fn normal_costs_and_cooldowns_refill_and_practice_only_rule_switches() {
        let mut sim = arena("magician");
        let dummy = sim.descriptors()[1].id;
        sim.practice(
            HERO,
            PlaygroundAction::Rules {
                free_cast: false,
                death_protection: false,
            },
        )
        .unwrap();
        cast(&mut sim, HotkeySlot::Q, dummy).unwrap();
        assert!(sim.entities[&HERO].resource < sim.entities[&HERO].stats.max_resource);
        assert!(matches!(
            cast(&mut sim, HotkeySlot::Q, dummy),
            Err(SimError::Cast(CastError::OnCooldown))
        ));
        sim.practice(HERO, PlaygroundAction::Refill).unwrap();
        cast(&mut sim, HotkeySlot::Q, dummy).unwrap();
        sim.practice(
            HERO,
            PlaygroundAction::Rules {
                free_cast: true,
                death_protection: false,
            },
        )
        .unwrap();
        cast(&mut sim, HotkeySlot::Q, dummy).unwrap();
        assert_eq!(
            sim.entities[&HERO].resource,
            sim.entities[&HERO].stats.max_resource
        );
        assert!(sim.entities[&HERO].ability_cooldowns.is_empty());
    }

    #[test]
    fn a_wipe_keeps_the_player_down_and_the_chosen_boss_phase_ready_to_retry() {
        let mut sim = arena("warlock");
        restart(&mut sim, "warlock", PracticeEncounter::Boss, 3);
        let boss = sim.descriptors()[1].id;
        let opening_health = sim.entities[&boss].hp;
        advance(&mut sim, 1800);
        assert!(!sim.entities[&HERO].is_alive());
        assert_eq!(sim.entities[&boss].hp, opening_health);
        assert!(!sim.entities[&boss].enemy().unwrap().in_combat);
        assert!(sim.practice(HERO, PlaygroundAction::Refill).is_err());
        restart(&mut sim, "warlock", PracticeEncounter::Boss, 3);
        assert!(sim.entities[&HERO].is_alive());
        assert_eq!(sim.entities[&sim.descriptors()[1].id].hp, opening_health);
    }

    #[test]
    fn boss_shortcuts_use_real_telegraphs_summons_and_solo_health_without_loot() {
        let mut sim = arena("warlock");
        for phase in 1..=3 {
            restart(&mut sim, "warlock", PracticeEncounter::Boss, phase);
            let boss = sim.descriptors()[1].id;
            let (encounter, monster) = sim.registry.playground_boss().unwrap();
            let maximum = encounter.scaled_hp(1, &sim.config);
            assert_eq!(sim.entities[&boss].stats.max_hp, maximum);
            assert_eq!(
                sim.entities[&boss].hp,
                maximum * monster.phases[usize::from(phase - 1)].hp_below
            );
            let events = advance(&mut sim, 240);
            assert!(events.iter().any(
                |ev| matches!(ev, CombatEvent::BossPhaseChanged {phase: n,..} if *n == phase)
            ));
            assert!(
                events
                    .iter()
                    .any(|ev| matches!(ev, CombatEvent::BossTelegraph { .. }))
            );
            if phase > 1 {
                assert!(sim.entities.len() > 2);
            }
        }
        sim.practice(
            HERO,
            PlaygroundAction::Rules {
                free_cast: true,
                death_protection: true,
            },
        )
        .unwrap();
        advance(&mut sim, 1800);
        assert_eq!(sim.entities[&HERO].hp, 1.0);
        let boss = sim
            .entities
            .values()
            .find(|e| e.enemy().is_some_and(|m| m.boss_id.is_some()))
            .unwrap()
            .id;
        let mut result = Vec::new();
        for _ in 0..25 {
            if !sim.entities[&boss].is_alive() {
                break;
            }
            cast(&mut sim, HotkeySlot::Q, boss).unwrap();
            result.extend(advance(&mut sim, 5));
        }
        assert!(!sim.entities[&boss].is_alive());
        assert!(!result.iter().any(|ev| matches!(
            ev,
            CombatEvent::LootDropped { .. } | CombatEvent::XpGained { .. }
        )));
        assert!(sim.take_loot().is_empty());
        assert!(sim.sandbox_bags.is_empty());
        restart(&mut sim, "cleric", PracticeEncounter::Allies, 1);
        assert!(!sim.entities.values().any(|e| e.is_enemy()));
        assert_eq!(sim.entities.values().filter(|e| !e.is_player()).count(), 1);
        assert!(sim.take_lifecycle().0.is_empty());
    }
}
