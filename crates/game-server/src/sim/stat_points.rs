//! Spending stat points mid-match: `ClientIntent::AllocateStats` runs the same
//! `rpg_core::stats::validate_stat_allocation` rule as Layer 1's Hero window, applies the points to
//! the live hero at once and, for persisted heroes, queues them for an immediate checkpoint.
//! Sandbox heroes keep them for the session only.
//!
//! Join tokens can lag behind checkpoints, so the room remembers each persisted hero's allocation
//! in its `CarriedLedger`: a rejoin never hands back points the room already saw spent.

use rpg_core::ids::{CharacterId, EntityId};
use rpg_core::protocol::CombatEvent;
use rpg_core::stats::PrimaryStats;

use super::{PersonalLoot, RoomSim, SimError};

impl RoomSim {
    pub(super) fn allocate_stats(
        &mut self,
        hero: EntityId,
        points: PrimaryStats,
    ) -> Result<(), SimError> {
        let registry = std::sync::Arc::clone(&self.registry);
        let entity = self
            .entities
            .get_mut(&hero)
            .filter(|e| e.is_player())
            .ok_or(SimError::UnknownEntity(hero))?;
        let allocated = entity.allocate_points(points, &registry)?;
        if let Some(&character) = self.characters.get(&hero) {
            self.carried.entry(character).or_default().allocated = Some(allocated);
            self.pending_loot
                .push(PersonalLoot::stats_allocated(character, points));
        }
        self.push_stat_points(hero);
        Ok(())
    }

    /// The allocation a rejoining hero starts from: the token's, never below what the room saw.
    pub(super) fn ledger_allocated(
        &mut self,
        character: CharacterId,
        token: PrimaryStats,
    ) -> PrimaryStats {
        let ledger = self.carried.entry(character).or_default();
        let known = ledger.allocated.unwrap_or_default();
        let merged = PrimaryStats {
            strength: token.strength.max(known.strength),
            agility: token.agility.max(known.agility),
            intelligence: token.intelligence.max(known.intelligence),
        };
        ledger.allocated = Some(merged);
        merged
    }

    pub(super) fn push_stat_points(&mut self, hero: EntityId) {
        let Some(entity) = self.entities.get(&hero).filter(|e| e.is_player()) else {
            return;
        };
        self.pending_events.push(CombatEvent::StatPointsUpdated {
            entity: hero,
            stat_points: entity.unspent_stat_points(),
            allocated: entity.allocated_points(),
            stats: entity.stats,
        });
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::ids::{CharacterId, ClassId, EntityId, LobbyId, ZoneId};
    use rpg_core::progression::total_xp_for_level;
    use rpg_core::protocol::{ClientIntent, CombatEvent};
    use rpg_core::registry::GameRegistry;
    use rpg_core::stats::{PrimaryStats, StatAllocationError};
    use rpg_core::world::LobbyConfig;

    use crate::config::resolve_default_data_dir;
    use crate::sim::{PlayerJoin, RoomSim, SimError};

    fn room() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("sanctuary_town"),
            LobbyConfig::default(),
            registry,
            3,
        )
        .unwrap()
    }

    fn points(strength: u32, agility: u32, intelligence: u32) -> PrimaryStats {
        PrimaryStats {
            strength,
            agility,
            intelligence,
        }
    }

    fn spend(sim: &mut RoomSim, hero: EntityId, p: PrimaryStats) -> Result<(), SimError> {
        sim.apply_intent(hero, ClientIntent::AllocateStats { points: p })
    }

    /// The newest point budget sent to `hero`: `(unspent, allocated, max_hp)`.
    fn budget(sim: &mut RoomSim, hero: EntityId) -> (u32, PrimaryStats, f32) {
        sim.pending_events
            .drain(..)
            .filter_map(|e| match e {
                CombatEvent::StatPointsUpdated {
                    entity,
                    stat_points,
                    allocated,
                    stats,
                } if entity == hero => Some((stat_points, allocated, stats.max_hp)),
                _ => None,
            })
            .next_back()
            .expect("a stat point update")
    }

    fn persisted(sim: &mut RoomSim, character: CharacterId, allocated: PrimaryStats) -> EntityId {
        sim.spawn_character(PlayerJoin {
            character_id: Some(character),
            allocated,
            ..PlayerJoin::sandbox("Leonidas".into(), ClassId::from("spartan_warlord"), 5)
        })
        .unwrap()
        .id
    }

    #[test]
    fn sandbox_heroes_spend_points_mid_match_and_keep_them_through_level_ups() {
        let mut sim = room();
        let hero = sim
            .spawn_player("Guest".into(), &ClassId::from("spartan_warlord"), 5)
            .unwrap()
            .id;
        let (unspent, allocated, hp_before) = budget(&mut sim, hero);
        assert_eq!((unspent, allocated), (20, PrimaryStats::default()));

        spend(&mut sim, hero, points(3, 0, 1)).unwrap();
        let (unspent, allocated, hp_after) = budget(&mut sim, hero);
        assert_eq!((unspent, allocated), (16, points(3, 0, 1)));
        assert!(hp_after > hp_before, "strength raises max HP live");
        assert!(sim.take_loot().is_empty(), "sandbox points are never saved");

        assert_eq!(
            spend(&mut sim, hero, points(0, 17, 0)),
            Err(SimError::Allocation(
                StatAllocationError::InsufficientPoints {
                    available: 16,
                    requested: 17
                }
            ))
        );
        assert_eq!(
            spend(&mut sim, hero, PrimaryStats::default()),
            Err(SimError::Allocation(StatAllocationError::ZeroAllocation))
        );

        let registry = Arc::clone(&sim.registry);
        let entity = sim.entities.get_mut(&hero).unwrap();
        let strength = entity.stats.primary.strength;
        entity.gain_xp(total_xp_for_level(6) - total_xp_for_level(5), &registry);
        assert!(entity.stats.primary.strength >= strength);
        assert_eq!(entity.allocated_points(), points(3, 0, 1));
        assert_eq!(entity.unspent_stat_points(), 21);
    }

    #[test]
    fn persisted_heroes_save_their_points_and_a_stale_rejoin_cannot_spend_them_twice() {
        let mut sim = room();
        let character = CharacterId::new_v4();
        let hero = persisted(&mut sim, character, points(2, 0, 0));
        spend(&mut sim, hero, points(0, 4, 0)).unwrap();
        let saved = sim.take_loot();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].character_id, character);
        assert_eq!(saved[0].allocated, points(0, 4, 0));

        // A reconnect with the join token issued before the spend keeps the spent points.
        sim.despawn_entity(hero);
        let back = persisted(&mut sim, character, points(2, 0, 0));
        let (unspent, allocated, _) = budget(&mut sim, back);
        assert_eq!((unspent, allocated), (14, points(2, 4, 0)));
        assert!(matches!(
            spend(&mut sim, back, points(15, 0, 0)),
            Err(SimError::Allocation(_))
        ));
    }
}
