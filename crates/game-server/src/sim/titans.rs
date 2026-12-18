//! Titan altars: a summoned boss is absent when the room opens. A hero carrying the encounter's
//! summoning stone stands at the altar and awakens it; the stone is consumed through the next
//! checkpoint (flushed at once). Sandbox heroes have no bags and awaken Titans for free. A slain
//! Titan, or one that wiped the party, leaves the altar ready again.

use rpg_core::ids::{BossId, EntityId, ItemTemplateId};
use rpg_core::protocol::{AltarView, CombatEvent, ItemCount};
use rpg_core::world::{ALTAR_USE_RADIUS, AwakenError};

use super::{PersonalLoot, RoomSim, SimError};

impl RoomSim {
    pub(super) fn register_stones(&mut self, entity: EntityId, carried: Vec<ItemCount>) {
        if self.characters.contains_key(&entity) {
            self.stones.insert(entity, carried);
        }
    }

    /// Stones of `item` the hero carries; `None` for sandbox heroes (no bags, free awakenings).
    fn stones_carried(&self, entity: EntityId, item: &ItemTemplateId) -> Option<u32> {
        self.characters.contains_key(&entity).then(|| {
            self.stones
                .get(&entity)
                .and_then(|list| list.iter().find(|c| &c.item_template_id == item))
                .map_or(0, |c| c.quantity)
        })
    }

    pub fn altar_views(&self, entity: EntityId) -> Vec<AltarView> {
        let Some(zone) = self.registry.zones.get(&self.zone_id) else {
            return Vec::new();
        };
        zone.bosses
            .iter()
            .filter_map(|boss| {
                let item = boss.summoning_item_id.clone()?;
                Some(AltarView {
                    boss_id: boss.id.clone(),
                    display_name: boss.display_name.clone(),
                    pos: boss.altar_pos?,
                    use_radius: ALTAR_USE_RADIUS,
                    summoning_item_name: self
                        .registry
                        .items
                        .get(&item)
                        .map_or_else(|| item.to_string(), |t| t.display_name.clone()),
                    ready: self
                        .titan_slot(&boss.id)
                        .is_some_and(|i| self.spawn_slots[i].entity.is_none()),
                    stones_carried: self.stones_carried(entity, &item),
                    summoning_item_id: item,
                })
            })
            .collect()
    }

    fn titan_slot(&self, boss_id: &BossId) -> Option<usize> {
        self.spawn_slots
            .iter()
            .position(|s| s.summoned && s.boss_id.as_ref() == Some(boss_id))
    }

    /// `ClientIntent::AwakenTitan`: checks the altar, the hero's position and stone, consumes
    /// the stone and raises the Titan already fighting the hero who woke it.
    pub(super) fn awaken_titan(
        &mut self,
        actor: EntityId,
        boss_id: BossId,
    ) -> Result<(), SimError> {
        let boss = self
            .registry
            .zones
            .get(&self.zone_id)
            .and_then(|z| z.bosses.iter().find(|b| b.id == boss_id && b.is_summoned()))
            .cloned()
            .ok_or_else(|| AwakenError::UnknownAltar(boss_id.clone()))?;
        let (Some(item), Some(altar)) = (boss.summoning_item_id.clone(), boss.altar_pos) else {
            return Err(AwakenError::UnknownAltar(boss_id).into());
        };
        let slot = self
            .titan_slot(&boss_id)
            .ok_or_else(|| AwakenError::UnknownAltar(boss_id.clone()))?;
        if self.spawn_slots[slot].entity.is_some() {
            return Err(AwakenError::AlreadyAwake.into());
        }
        let hero = self
            .entities
            .get(&actor)
            .ok_or(SimError::UnknownEntity(actor))?;
        if !hero.is_alive() {
            return Err(AwakenError::Dead.into());
        }
        if hero.pos.distance_to(altar) > ALTAR_USE_RADIUS {
            return Err(AwakenError::TooFarFromAltar.into());
        }
        let carried = self.stones_carried(actor, &item);
        if carried == Some(0) {
            let name = self
                .registry
                .items
                .get(&item)
                .map_or_else(|| item.to_string(), |t| t.display_name.clone());
            return Err(AwakenError::MissingStone(name).into());
        }

        if carried.is_some() {
            if let Some(count) = self
                .stones
                .get_mut(&actor)
                .and_then(|list| list.iter_mut().find(|c| c.item_template_id == item))
            {
                count.quantity -= 1;
            }
            if let Some(character_id) = self.characters.get(&actor).copied() {
                self.ledger_spend_stone(character_id, &item);
                self.pending_loot
                    .push(PersonalLoot::stone_spent(character_id, item.clone()));
            }
        }

        self.spawn_from_slot(slot);
        let Some(titan) = self.spawn_slots[slot].entity else {
            return Ok(());
        };
        self.pending_events.push(CombatEvent::TitanAwakened {
            boss: titan,
            boss_id,
            display_name: boss.display_name.clone(),
            awakened_by: actor,
            stone_consumed: carried.is_some(),
        });
        self.provoke(titan, actor);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::ids::{BossId, CharacterId, ClassId, EntityId, ItemTemplateId, LobbyId, ZoneId};
    use rpg_core::monsters::MonsterRank;
    use rpg_core::protocol::{ClientIntent, CombatEvent, ItemCount, Vec2};
    use rpg_core::registry::GameRegistry;
    use rpg_core::stats::PrimaryStats;
    use rpg_core::world::LobbyConfig;

    use crate::config::resolve_default_data_dir;
    use crate::sim::{PlayerJoin, RoomSim, SimError};

    const DT: f32 = 1.0 / 30.0;
    const ALTAR: Vec2 = Vec2 { x: 0.0, z: -14.0 };

    fn sanctum() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("titan_sanctum"),
            LobbyConfig::default(),
            registry,
            5,
        )
        .unwrap()
    }

    fn boss_id() -> BossId {
        BossId::from("boss_shattered_colossus")
    }

    fn awaken(sim: &mut RoomSim, hero: EntityId) -> Result<(), SimError> {
        sim.apply_intent(hero, ClientIntent::AwakenTitan { boss_id: boss_id() })
    }

    fn titan(sim: &RoomSim) -> Option<EntityId> {
        sim.entities
            .values()
            .find(|e| e.is_alive() && e.enemy().is_some_and(|s| s.rank == MonsterRank::Boss))
            .map(|e| e.id)
    }

    fn teleport(sim: &mut RoomSim, who: EntityId, pos: Vec2) {
        let e = sim.entities.get_mut(&who).unwrap();
        e.pos = pos;
        e.move_target = None;
    }

    fn run(sim: &mut RoomSim, secs: f32) -> Vec<CombatEvent> {
        let mut events = Vec::new();
        for _ in 0..(secs / DT).round() as usize {
            events.extend(sim.step(DT).events);
        }
        events
    }

    fn persisted(sim: &mut RoomSim, stones: u32) -> (EntityId, CharacterId) {
        let character = CharacterId::new_v4();
        let id = sim
            .spawn_character(PlayerJoin {
                character_id: Some(character),
                allocated: PrimaryStats::default(),
                summoning_items: vec![ItemCount {
                    item_template_id: ItemTemplateId::from("stone_kronos_echo"),
                    quantity: stones,
                }],
                ..PlayerJoin::sandbox("Bearer".into(), ClassId::from("spartan_warlord"), 50)
            })
            .unwrap()
            .id;
        sim.take_loot();
        (id, character)
    }

    #[test]
    fn the_titan_sleeps_until_a_stone_bearer_uses_the_altar() {
        let mut sim = sanctum();
        assert!(titan(&sim).is_none(), "the sanctum opens without its Titan");
        let (bearer, character) = persisted(&mut sim, 1);
        let altar = &sim.altar_views(bearer)[0];
        assert!(altar.ready && altar.stones_carried == Some(1));
        assert_eq!(altar.pos, ALTAR);

        assert!(
            matches!(awaken(&mut sim, bearer), Err(SimError::Awaken(_))),
            "too far away"
        );
        teleport(&mut sim, bearer, Vec2::new(0.0, -12.0));
        awaken(&mut sim, bearer).unwrap();

        let events = run(&mut sim, DT);
        let titan = titan(&sim).expect("the Titan rises");
        assert!(events.iter().any(|ev| matches!(ev,
            CombatEvent::TitanAwakened { boss, stone_consumed: true, .. } if *boss == titan)));
        assert_eq!(
            sim.entity(titan).unwrap().stats.max_hp,
            81_000.0,
            "solo = 0.45 x 180k"
        );
        assert!(
            sim.entity(titan)
                .unwrap()
                .enemy()
                .unwrap()
                .threat_of(bearer)
                > 0.0,
            "it fights its waker"
        );
        let spent = sim.take_loot();
        assert_eq!(spent.len(), 1);
        assert_eq!(spent[0].character_id, character);
        assert_eq!(
            spent[0].consumed[0].item_template_id.as_str(),
            "stone_kronos_echo"
        );

        assert!(!sim.altar_views(bearer)[0].ready);
        assert!(
            matches!(awaken(&mut sim, bearer), Err(SimError::Awaken(_))),
            "already awake"
        );
    }

    #[test]
    fn heroes_without_a_stone_are_refused_but_sandbox_heroes_awaken_for_free() {
        let mut sim = sanctum();
        let (empty, _) = persisted(&mut sim, 0);
        teleport(&mut sim, empty, ALTAR);
        let err = awaken(&mut sim, empty).unwrap_err();
        assert!(err.to_string().contains("Echo of the Titan Stone"), "{err}");

        let guest = sim
            .spawn_player("Guest".into(), &ClassId::from("cleric"), 50)
            .unwrap()
            .id;
        assert_eq!(sim.altar_views(guest)[0].stones_carried, None);
        teleport(&mut sim, guest, ALTAR);
        awaken(&mut sim, guest).unwrap();
        assert!(titan(&sim).is_some());
        assert!(
            sim.take_loot().is_empty(),
            "nothing to consume for a sandbox hero"
        );
    }

    #[test]
    fn a_wipe_sends_the_titan_back_under_the_altar_and_a_kill_rearms_it() {
        let mut sim = sanctum();
        let hero = sim
            .spawn_player("Hero".into(), &ClassId::from("spartan_warlord"), 50)
            .unwrap()
            .id;
        teleport(&mut sim, hero, ALTAR);
        awaken(&mut sim, hero).unwrap();
        let first = titan(&sim).unwrap();

        // The hero dies: the Titan walks home and sinks back.
        sim.entities.get_mut(&hero).unwrap().hp = 0.0;
        let events = run(&mut sim, 12.0);
        assert!(sim.entity(first).is_none(), "the Titan left the room");
        assert!(
            events
                .iter()
                .any(|ev| matches!(ev, CombatEvent::AltarReady { .. }))
        );
        assert!(sim.altar_views(hero)[0].ready);

        run(&mut sim, 8.0); // respawn
        teleport(&mut sim, hero, ALTAR);
        awaken(&mut sim, hero).unwrap();
        let second = titan(&sim).unwrap();
        assert_ne!(first, second);
        sim.entities.get_mut(&second).unwrap().hp = 0.0;
        let events = run(&mut sim, 16.0);
        assert!(
            events
                .iter()
                .any(|ev| matches!(ev, CombatEvent::AltarReady { .. }))
        );
        assert!(
            sim.altar_views(hero)[0].ready,
            "a slain Titan can be summoned again"
        );
    }

    #[test]
    fn shard_rain_marks_every_hero_and_gravity_collapse_spares_only_those_close_in() {
        let mut sim = sanctum();
        let heroes: Vec<EntityId> = ["spartan_warlord", "cleric", "magician"]
            .iter()
            .map(|c| {
                sim.spawn_player("H".into(), &ClassId::from(*c), 50)
                    .unwrap()
                    .id
            })
            .collect();
        teleport(&mut sim, heroes[0], ALTAR);
        awaken(&mut sim, heroes[0]).unwrap();
        let titan = titan(&sim).unwrap();
        let home = sim.entity(titan).unwrap().pos;
        teleport(&mut sim, heroes[1], Vec2::new(home.x - 12.0, home.z));
        teleport(&mut sim, heroes[2], Vec2::new(home.x + 3.0, home.z - 3.0));

        // Gravity Collapse (phase 3, inverted circle around the Titan).
        sim.entities.get_mut(&titan).unwrap().hp = sim.entity(titan).unwrap().stats.max_hp * 0.39;
        let gravity = sim.registry.monsters[&rpg_core::ids::MonsterId::from("shattered_colossus")]
            .skills
            .iter()
            .position(|s| s.id == "colossus_gravity_collapse")
            .unwrap();
        let mut events = Vec::new();
        for _ in 0..(40.0 / DT) as usize {
            for h in &heroes {
                let e = sim.entities.get_mut(h).unwrap();
                e.hp = e.stats.max_hp;
                e.move_target = None;
                e.attack_target = None;
            }
            if let Some(s) = sim.entities.get_mut(&titan).and_then(|e| e.enemy_mut())
                && s.pending_skill.is_none()
            {
                for (i, cd) in s.skill_cooldowns.iter_mut().enumerate() {
                    *cd = if i == gravity { 0.0 } else { 99.0 };
                }
            }
            events.extend(sim.step(DT).events);
            if events.iter().any(|ev| matches!(ev, CombatEvent::AbilityResolved { ability_id, .. } if ability_id.as_str() == "colossus_gravity_collapse")) {
                break;
            }
        }
        let telegraph = events.iter().find_map(|ev| match ev {
            CombatEvent::BossTelegraph {
                skill_id,
                safe_inside,
                ..
            } if skill_id == "colossus_gravity_collapse" => Some(*safe_inside),
            _ => None,
        });
        assert_eq!(
            telegraph,
            Some(true),
            "clients are told the circle is the safe zone"
        );
        let hit = events
            .iter()
            .find_map(|ev| match ev {
                CombatEvent::AbilityResolved {
                    ability_id,
                    targets,
                    ..
                } if ability_id.as_str() == "colossus_gravity_collapse" => Some(targets.clone()),
                _ => None,
            })
            .expect("gravity collapse lands");
        assert!(hit.contains(&heroes[1]), "the far hero is crushed");
        assert!(
            !hit.contains(&heroes[2]),
            "the hero hugging the Titan is safe"
        );

        // Shard Rain: one circle under every living hero.
        let rain = sim.registry.monsters[&rpg_core::ids::MonsterId::from("shattered_colossus")]
            .skills
            .iter()
            .position(|s| s.id == "colossus_shard_rain")
            .unwrap();
        let mut events = Vec::new();
        for _ in 0..(20.0 / DT) as usize {
            if let Some(s) = sim.entities.get_mut(&titan).and_then(|e| e.enemy_mut())
                && s.pending_skill.is_none()
            {
                for (i, cd) in s.skill_cooldowns.iter_mut().enumerate() {
                    *cd = if i == rain { 0.0 } else { 99.0 };
                }
            }
            events.extend(sim.step(DT).events);
            if events.iter().any(|ev| matches!(ev, CombatEvent::BossTelegraph { skill_id, .. } if skill_id == "colossus_shard_rain")) {
                break;
            }
        }
        let circles = events
            .iter()
            .filter(|ev| matches!(ev, CombatEvent::BossTelegraph { skill_id, .. } if skill_id == "colossus_shard_rain"))
            .count();
        assert_eq!(circles, heroes.len(), "one telegraph per living hero");
    }
}
