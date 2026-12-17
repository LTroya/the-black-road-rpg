//! Quest progress: accepted quests arrive with the hero's loadout; kills and zone arrivals move
//! their counters here, the client sees `QuestProgressed`, and persisted heroes save the counters
//! through the next checkpoint (immediately when a quest completes). Layer 1 owns accepting,
//! abandoning and turning in.

use std::sync::Arc;

use rpg_core::ids::{EntityId, MonsterId};
use rpg_core::protocol::CombatEvent;
use rpg_core::quests::{QuestDef, QuestProgress, QuestView};

use super::{PersonalLoot, RoomSim};

impl RoomSim {
    /// Keeps the loadout's quests that still exist in the catalog, with sane counters.
    pub(super) fn register_quests(&mut self, entity: EntityId, quests: Vec<QuestProgress>) {
        let mut accepted: Vec<QuestProgress> = Vec::new();
        for quest in quests {
            let Some(def) = self.registry.quests.get(&quest.quest_id) else {
                continue;
            };
            if accepted.iter().any(|q| q.quest_id == quest.quest_id) {
                continue;
            }
            accepted.push(QuestProgress {
                progress: def.normalize(&quest.progress),
                quest_id: quest.quest_id,
            });
        }
        self.quests.insert(entity, accepted);
    }

    pub fn quest_views(&self, entity: EntityId) -> Vec<QuestView> {
        let Some(quests) = self.quests.get(&entity) else {
            return Vec::new();
        };
        quests
            .iter()
            .filter_map(|q| {
                let def = self.registry.quests.get(&q.quest_id)?;
                Some(def.view(&q.progress, &self.registry.monsters, &self.registry.zones))
            })
            .collect()
    }

    pub(super) fn record_quest_kill(&mut self, entity: EntityId, monster: &MonsterId) {
        self.advance_quests(entity, |def, progress| def.record_kill(progress, monster));
    }

    /// Counts arriving in the room's current zone.
    pub(super) fn record_quest_zone(&mut self, entity: EntityId) {
        let zone = self.zone_id.clone();
        self.advance_quests(entity, |def, progress| def.record_zone(progress, &zone));
    }

    fn advance_quests(
        &mut self,
        entity: EntityId,
        step: impl Fn(&QuestDef, &mut Vec<u32>) -> bool,
    ) {
        let registry = Arc::clone(&self.registry);
        let character_id = self.characters.get(&entity).copied();
        let Some(quests) = self.quests.get_mut(&entity) else {
            return;
        };
        for quest in quests.iter_mut() {
            let Some(def) = registry.quests.get(&quest.quest_id) else {
                continue;
            };
            if def.is_complete(&quest.progress) || !step(def, &mut quest.progress) {
                continue;
            }
            let view = def.view(&quest.progress, &registry.monsters, &registry.zones);
            if let Some(character_id) = character_id {
                self.pending_loot.push(PersonalLoot::quest(
                    character_id,
                    quest.clone(),
                    view.completed,
                ));
            }
            self.pending_events.push(CombatEvent::QuestProgressed {
                entity,
                quest: view,
                saved: character_id.is_some(),
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::ids::{CharacterId, ClassId, LobbyId, QuestId, ZoneId};
    use rpg_core::protocol::ServerMessage;
    use rpg_core::registry::GameRegistry;
    use rpg_core::world::LobbyConfig;

    use super::super::PlayerJoin;
    use super::*;
    use crate::config::resolve_default_data_dir;

    fn progress(id: &str, counters: Vec<u32>) -> QuestProgress {
        QuestProgress {
            quest_id: QuestId::from(id),
            progress: counters,
        }
    }

    #[test]
    fn kills_and_zone_arrivals_advance_accepted_quests_and_save_completions() {
        let registry =
            GameRegistry::load_from_dir(&resolve_default_data_dir()).expect("data loads");
        let mut sim = RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("ashen_road"),
            LobbyConfig::default(),
            Arc::new(registry),
            9,
        )
        .expect("room should initialize");
        let character = CharacterId::new_v4();
        let mut join = PlayerJoin::sandbox("Questor".into(), ClassId::from("spartan_warlord"), 3);
        join.character_id = Some(character);
        join.quests = vec![
            progress("q_the_black_road", vec![]),
            progress("q_thin_the_grove", vec![4]),
            progress("q_retired_quest", vec![1]),
        ];
        let hero = sim.spawn_character(join).unwrap().id;

        let views = sim.quest_views(hero);
        assert_eq!(views.len(), 2, "unknown quests are dropped");
        assert!(
            views[0].completed,
            "arriving on the Black Road finishes the first quest"
        );
        assert_eq!(
            (
                views[1].objectives[0].current,
                views[1].objectives[0].target
            ),
            (4, 6)
        );
        let ServerMessage::Welcome { quests, .. } = sim.welcome_for(hero, 30) else {
            panic!("expected a Welcome");
        };
        assert_eq!(quests, views, "the Welcome carries the quest tracker");
        let saved: Vec<PersonalLoot> = sim
            .take_loot()
            .into_iter()
            .filter(|l| l.quest.is_some())
            .collect();
        assert_eq!(saved.len(), 1);
        assert!(saved[0].quest_completed && saved[0].character_id == character);

        let grovekin: Vec<EntityId> = sim
            .entities
            .values()
            .filter(|e| {
                e.enemy()
                    .is_some_and(|s| s.monster_id == MonsterId::from("grovekin"))
            })
            .map(|e| e.id)
            .collect();
        assert!(grovekin.len() >= 3);
        for id in &grovekin[..3] {
            sim.award_loot(*id, vec![hero]);
        }
        let events = sim.step(1.0 / 30.0).events;
        let updates: Vec<&QuestView> = events
            .iter()
            .filter_map(|e| match e {
                CombatEvent::QuestProgressed {
                    entity,
                    quest,
                    saved: true,
                } if *entity == hero && quest.quest_id == QuestId::from("q_thin_the_grove") => {
                    Some(quest)
                }
                _ => None,
            })
            .collect();
        assert_eq!(updates.len(), 2, "the third kill no longer counts");
        assert!(updates[1].completed && updates[1].objectives[0].current == 6);
        let completions = sim
            .take_loot()
            .into_iter()
            .filter(|l| l.quest_completed)
            .count();
        assert_eq!(completions, 1);
    }
}
