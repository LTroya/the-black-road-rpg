//! Personal loot: every player who fought a monster gets their own roll from its loot table.

use rpg_core::ids::{CharacterId, EntityId, MonsterId};
use rpg_core::monsters::MonsterRank;
use rpg_core::protocol::{CombatEvent, LootItem};

use super::RoomSim;

/// Loot earned by a persisted character, waiting to be checkpointed to Layer 1.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonalLoot {
    pub character_id: CharacterId,
    pub source_monster_id: MonsterId,
    pub items: Vec<LootItem>,
    pub gold: u64,
    /// Persisted characters present for the kill (seeds party trade windows).
    pub participants: Vec<CharacterId>,
    pub boss_kill: bool,
}

impl RoomSim {
    /// Rolls the dead monster's table once per participating player. Boss summons drop nothing so
    /// endless adds cannot be farmed.
    pub(super) fn award_loot(&mut self, monster: EntityId, participants: Vec<EntityId>) {
        let Some(state) = self.entities.get_mut(&monster).and_then(|e| e.enemy_mut()) else {
            return;
        };
        if state.looted || state.summoner.is_some() {
            return;
        }
        state.looted = true;
        let monster_id = state.monster_id.clone();
        let boss_kill = state.rank == MonsterRank::Boss;
        let Some(table) = self
            .registry
            .monsters
            .get(&monster_id)
            .map(|m| m.loot.clone())
        else {
            return;
        };
        if table.is_empty() {
            return;
        }

        let players: Vec<EntityId> = participants
            .into_iter()
            .filter(|id| self.entities.get(id).is_some_and(|e| e.is_player()))
            .collect();
        let party: Vec<CharacterId> = players
            .iter()
            .filter_map(|id| self.characters.get(id).copied())
            .collect();

        for recipient in players {
            let roll = table.roll(|| self.rng.next_unit_f32());
            if roll.items.is_empty() && roll.gold == 0 {
                continue;
            }
            let items: Vec<LootItem> = roll
                .items
                .into_iter()
                .map(|(item_template_id, quantity)| {
                    let template = self.registry.items.get(&item_template_id);
                    LootItem {
                        display_name: template.map_or_else(
                            || item_template_id.to_string(),
                            |t| t.display_name.clone(),
                        ),
                        rarity: template.map(|t| t.rarity),
                        item_template_id,
                        quantity,
                    }
                })
                .collect();
            let character_id = self.characters.get(&recipient).copied();
            self.pending_events.push(CombatEvent::LootDropped {
                recipient,
                source: monster,
                items: items.clone(),
                gold: roll.gold,
                saved: character_id.is_some(),
            });
            if let Some(character_id) = character_id {
                self.pending_loot.push(PersonalLoot {
                    character_id,
                    source_monster_id: monster_id.clone(),
                    items,
                    gold: roll.gold,
                    participants: party.clone(),
                    boss_kill,
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::ids::{CharacterId, ClassId, EntityId, LobbyId, ZoneId};
    use rpg_core::monsters::MonsterRank;
    use rpg_core::protocol::{ClientIntent, CombatEvent};
    use rpg_core::registry::GameRegistry;
    use rpg_core::stats::PrimaryStats;
    use rpg_core::world::LobbyConfig;

    use crate::config::resolve_default_data_dir;
    use crate::sim::{PlayerJoin, RoomSim};

    const DT: f32 = 1.0 / 30.0;

    fn room() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("ashen_road"),
            LobbyConfig::default(),
            registry,
            3,
        )
        .unwrap()
    }

    fn fight(sim: &mut RoomSim, heroes: &[EntityId], monster: EntityId) -> Vec<CombatEvent> {
        let pos = sim.entities[&monster].pos;
        sim.entities.get_mut(&monster).unwrap().hp = 1.0;
        for hero in heroes {
            // Every hero has already tagged the monster; whoever lands the killing blow, all share.
            if let Some(enemy) = sim.entities.get_mut(&monster).unwrap().enemy_mut() {
                enemy.add_threat(*hero, 1.0);
            }
            sim.entities.get_mut(hero).unwrap().pos = pos;
            sim.apply_intent(*hero, ClientIntent::AttackEntity { target: monster })
                .unwrap();
        }
        let mut events = Vec::new();
        for _ in 0..90 {
            events.extend(sim.step(DT).events);
        }
        events
    }

    fn grovekin(sim: &RoomSim) -> EntityId {
        sim.entities
            .values()
            .find(|e| {
                e.enemy().is_some_and(|s| {
                    s.rank == MonsterRank::Normal && s.monster_id.as_str() == "grovekin"
                })
            })
            .map(|e| e.id)
            .expect("ashen road spawns grovekin")
    }

    #[test]
    fn every_participant_gets_a_personal_roll_and_only_characters_are_saved() {
        let mut sim = room();
        let character = CharacterId::new_v4();
        let saved = sim
            .spawn_character(PlayerJoin {
                character_id: Some(character),
                allocated: PrimaryStats::default(),
                gear_modifiers: Vec::new(),
                ..PlayerJoin::sandbox("Saved".into(), ClassId::from("spartan_warlord"), 1)
            })
            .unwrap()
            .id;
        let guest = sim
            .spawn_player("Guest".into(), &ClassId::from("assassin"), 1)
            .unwrap()
            .id;
        let target = grovekin(&sim);

        let events = fight(&mut sim, &[saved, guest], target);
        let drops: Vec<(EntityId, bool, u64)> = events
            .iter()
            .filter_map(|e| match e {
                CombatEvent::LootDropped {
                    recipient,
                    source,
                    gold,
                    saved,
                    ..
                } if *source == target => Some((*recipient, *saved, *gold)),
                _ => None,
            })
            .collect();
        assert!(!sim.entities[&target].is_alive());
        assert_eq!(
            drops.len(),
            2,
            "one personal roll per participant: {drops:?}"
        );
        assert!(drops.iter().all(|(_, _, gold)| *gold >= 2));
        assert!(
            drops
                .iter()
                .any(|(who, is_saved, _)| *who == saved && *is_saved)
        );
        assert!(
            drops
                .iter()
                .any(|(who, is_saved, _)| *who == guest && !is_saved)
        );
        let named = events.iter().any(|e| {
            matches!(e, CombatEvent::LootDropped { items, .. }
                if items.iter().any(|i| i.item_template_id.as_str() == "mat_living_bark" && i.display_name == "Living Bark"))
        });
        assert!(named, "loot events carry catalog display names");

        let loot = sim.take_loot();
        assert_eq!(
            loot.len(),
            1,
            "only the persisted character is checkpointed"
        );
        assert_eq!(loot[0].character_id, character);
        assert_eq!(loot[0].participants, vec![character]);
        assert!(!loot[0].boss_kill);
        assert!(sim.take_loot().is_empty());

        // Hitting the corpse again never re-rolls.
        sim.award_loot(target, vec![saved]);
        assert!(sim.take_loot().is_empty());
    }

    #[test]
    fn boss_summons_drop_nothing() {
        let mut sim = room();
        let hero = sim
            .spawn_character(PlayerJoin {
                character_id: Some(CharacterId::new_v4()),
                ..PlayerJoin::sandbox("Saved".into(), ClassId::from("spartan_warlord"), 1)
            })
            .unwrap()
            .id;
        let target = grovekin(&sim);
        let boss = sim
            .entities
            .values()
            .find(|e| e.enemy().is_some_and(|s| s.rank == MonsterRank::Boss))
            .map(|e| e.id)
            .unwrap();
        sim.entities
            .get_mut(&target)
            .unwrap()
            .enemy_mut()
            .unwrap()
            .summoner = Some(boss);

        let events = fight(&mut sim, &[hero], target);
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, CombatEvent::LootDropped { .. }))
        );
        assert!(sim.take_loot().is_empty());
    }

    #[test]
    fn grovekin_rolls_follow_the_table_odds() {
        let registry = GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap();
        let table = &registry.monsters[&rpg_core::ids::MonsterId::from("grovekin")].loot;
        let mut rng = crate::sim::prng::RoomRng::from_seed(0xB1AC_0AD5);
        let rolls = 2000;
        let bark = (0..rolls)
            .filter(|_| {
                table
                    .roll(|| rng.next_unit_f32())
                    .items
                    .iter()
                    .any(|(id, _)| id.as_str() == "mat_living_bark")
            })
            .count();
        let rate = bark as f32 / rolls as f32;
        assert!((0.80..0.90).contains(&rate), "bark rate {rate}");
    }
}
