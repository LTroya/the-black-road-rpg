//! The live town: a persisted hero's crafting, merchant, quest, gear and bank actions still happen
//! in Layer 1 mid-match; Layer 1 journals what changed (`RoomChange`) and the room collects the
//! journal with its heartbeat, one cursor per hero (`RoomReport.synced`). Each change is applied
//! once: a hero's cursor starts at its join token's `sync_head` (already in its loadout) and only
//! moves forward, also across reconnects (it lives in the hero's `CarriedLedger`).

use std::sync::Arc;

use rpg_core::ids::{CharacterId, EntityId};
use rpg_core::protocol::{CombatEvent, RoomChange, RoomSyncEntry, SyncCursor};
use rpg_core::quests::QuestProgress;

use super::RoomSim;

impl RoomSim {
    /// Where each persisted hero this room has seen stands in the town journal.
    pub fn sync_cursors(&self) -> Vec<SyncCursor> {
        self.carried
            .iter()
            .map(|(&character_id, ledger)| SyncCursor {
                character_id,
                through: ledger.synced_through,
            })
            .collect()
    }

    /// Mirrors town actions on the heroes they belong to (oldest first; repeats are skipped).
    pub fn apply_town_changes(&mut self, mut entries: Vec<RoomSyncEntry>) {
        entries.sort_by_key(|entry| entry.seq);
        for entry in entries {
            let Some(ledger) = self.carried.get_mut(&entry.character_id) else {
                continue;
            };
            if entry.seq <= ledger.synced_through {
                continue;
            }
            ledger.synced_through = entry.seq;
            let hero = self.hero_of(entry.character_id);
            match entry.change {
                RoomChange::Items {
                    item_template_id,
                    delta,
                } => self.town_items(entry.character_id, hero, &item_template_id, delta),
                RoomChange::Gear { modifiers } => {
                    if let Some(hero) = hero {
                        let registry = Arc::clone(&self.registry);
                        if let Some(entity) = self.entities.get_mut(&hero) {
                            entity.set_gear(modifiers, &registry);
                        }
                        self.push_stat_points(hero);
                    }
                }
                RoomChange::Quests { active } => {
                    if let Some(hero) = hero {
                        self.town_quests(hero, active);
                    }
                }
                RoomChange::Xp { amount } => {
                    if let Some(hero) = hero {
                        self.town_xp(hero, amount);
                    }
                }
            }
        }
    }

    fn hero_of(&self, character: CharacterId) -> Option<EntityId> {
        self.characters
            .iter()
            .find(|(_, c)| **c == character)
            .map(|(&entity, _)| entity)
    }

    /// The quest log after an accept / abandon / turn-in: quests the room already tracks keep
    /// its (newer) counters, new ones start from Layer 1's, dropped ones stop counting.
    fn town_quests(&mut self, hero: EntityId, active: Vec<QuestProgress>) {
        let tracked = self.quests.remove(&hero).unwrap_or_default();
        let merged: Vec<QuestProgress> = active
            .into_iter()
            .map(|quest| {
                tracked
                    .iter()
                    .find(|q| q.quest_id == quest.quest_id)
                    .cloned()
                    .unwrap_or(quest)
            })
            .collect();
        self.register_quests(hero, merged);
        self.record_quest_zone(hero);
        self.pending_events.push(CombatEvent::QuestsUpdated {
            entity: hero,
            quests: self.quest_views(hero),
        });
    }

    /// Experience Layer 1 already saved (a quest turn-in): the live hero levels with it.
    fn town_xp(&mut self, hero: EntityId, amount: u64) {
        let registry = Arc::clone(&self.registry);
        let Some(entity) = self.entities.get_mut(&hero) else {
            return;
        };
        let levels = entity.gain_xp(amount, &registry);
        let Some(progress) = entity.xp_progress() else {
            return;
        };
        self.pending_events.push(CombatEvent::XpGained {
            recipient: hero,
            source: hero,
            amount,
            progress,
            saved: true,
        });
        if levels > 0 {
            self.pending_events.push(CombatEvent::LevelUp {
                entity: hero,
                level: progress.level,
                max_hp: entity.stats.max_hp,
                max_resource: entity.stats.max_resource,
                stat_points: entity.unspent_stat_points(),
            });
            self.push_stat_points(hero);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::ids::{CharacterId, ClassId, EntityId, ItemTemplateId, LobbyId, QuestId, ZoneId};
    use rpg_core::progression::total_xp_for_level;
    use rpg_core::protocol::{CombatEvent, ItemCount, RoomChange, RoomSyncEntry};
    use rpg_core::quests::QuestProgress;
    use rpg_core::registry::GameRegistry;
    use rpg_core::stats::{ModifierOp, StatKind, StatModifier};
    use rpg_core::world::LobbyConfig;

    use crate::config::resolve_default_data_dir;
    use crate::sim::{PlayerJoin, RoomSim};

    const POTION: &str = "draught_minor_healing";

    fn town() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("sanctuary_town"),
            LobbyConfig::default(),
            registry,
            4,
        )
        .unwrap()
    }

    fn join(sim: &mut RoomSim, character: CharacterId, sync_head: i64) -> EntityId {
        sim.spawn_character(PlayerJoin {
            character_id: Some(character),
            consumables: vec![ItemCount {
                item_template_id: ItemTemplateId::from(POTION),
                quantity: 2,
            }],
            quests: vec![QuestProgress {
                quest_id: QuestId::from("q_thin_the_grove"),
                progress: vec![4],
            }],
            sync_head,
            ..PlayerJoin::sandbox("Leonidas".into(), ClassId::from("spartan_warlord"), 3)
        })
        .unwrap()
        .id
    }

    fn entry(seq: i64, character: CharacterId, change: RoomChange) -> RoomSyncEntry {
        RoomSyncEntry {
            seq,
            character_id: character,
            change,
        }
    }

    fn potions(change: i64) -> RoomChange {
        RoomChange::Items {
            item_template_id: ItemTemplateId::from(POTION),
            delta: change,
        }
    }

    fn belt(sim: &RoomSim, hero: EntityId) -> Option<u32> {
        sim.entities[&hero]
            .belt
            .iter()
            .find(|slot| slot.item_template_id.as_str() == POTION)
            .and_then(|slot| slot.quantity)
    }

    #[test]
    fn potions_crafted_bought_or_banked_in_town_reach_the_belt_once() {
        let mut sim = town();
        let character = CharacterId::new_v4();
        let hero = join(&mut sim, character, 10);
        assert_eq!(sim.sync_cursors()[0].through, 10);

        // Older than the loadout: already counted in the join token.
        sim.apply_town_changes(vec![entry(9, character, potions(5))]);
        assert_eq!(belt(&sim, hero), Some(2));

        sim.apply_town_changes(vec![entry(11, character, potions(3))]);
        assert_eq!(belt(&sim, hero), Some(5));
        assert!(sim.pending_events.iter().any(|e| matches!(
            e,
            CombatEvent::BeltUpdated { entity, .. } if *entity == hero
        )));
        // A heartbeat answer that arrives twice changes nothing the second time.
        sim.apply_town_changes(vec![entry(11, character, potions(3))]);
        assert_eq!(belt(&sim, hero), Some(5));

        sim.apply_town_changes(vec![entry(12, character, potions(-5))]);
        assert_eq!(
            belt(&sim, hero),
            None,
            "selling the last ones empties the slot"
        );
        assert_eq!(sim.sync_cursors()[0].through, 12);

        // A reconnect with an older ticket keeps the cursor (and the ledger) where they are.
        sim.despawn_entity(hero);
        sim.apply_town_changes(vec![entry(13, character, potions(1))]);
        let back = join(&mut sim, character, 12);
        assert_eq!(sim.sync_cursors()[0].through, 13);
        assert_eq!(
            belt(&sim, back),
            Some(1),
            "the token's 2 potions are capped by the room's 1"
        );
    }

    #[test]
    fn gear_quests_and_quest_xp_from_town_apply_to_the_live_hero() {
        let mut sim = town();
        let character = CharacterId::new_v4();
        let hero = join(&mut sim, character, 0);
        let hp = sim.entities[&hero].stats.max_hp;

        sim.apply_town_changes(vec![entry(
            1,
            character,
            RoomChange::Gear {
                modifiers: vec![StatModifier {
                    stat: StatKind::MaxHp,
                    op: ModifierOp::Flat,
                    value: 100.0,
                }],
            },
        )]);
        assert_eq!(sim.entities[&hero].stats.max_hp, hp + 100.0);

        // Accepting the Black Road while standing in town: the grove counter keeps the room's 4.
        sim.apply_town_changes(vec![entry(
            2,
            character,
            RoomChange::Quests {
                active: vec![
                    QuestProgress {
                        quest_id: QuestId::from("q_thin_the_grove"),
                        progress: vec![0],
                    },
                    QuestProgress {
                        quest_id: QuestId::from("q_the_black_road"),
                        progress: vec![0],
                    },
                ],
            },
        )]);
        let quests = &sim.quests[&hero];
        assert_eq!(quests.len(), 2);
        assert_eq!(quests[0].progress, vec![4]);
        assert!(sim.pending_events.iter().any(|e| matches!(
            e,
            CombatEvent::QuestsUpdated { entity, quests } if *entity == hero && quests.len() == 2
        )));

        // Turning one in pays XP that Layer 1 already saved: the live hero levels with it.
        let to_four = total_xp_for_level(4) - total_xp_for_level(3);
        sim.apply_town_changes(vec![entry(
            3,
            character,
            RoomChange::Xp { amount: to_four },
        )]);
        assert_eq!(sim.entities[&hero].xp_progress().unwrap().level, 4);
        assert!(
            sim.take_loot().is_empty(),
            "town XP is never sent back to Layer 1"
        );
        assert!(sim.entities[&hero].stats.max_hp > hp + 100.0);
    }
}
