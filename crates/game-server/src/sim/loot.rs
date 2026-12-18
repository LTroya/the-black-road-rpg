//! Kill rewards: every player who fought a monster earns XP and their own roll from its loot table.

use std::sync::Arc;

use rpg_core::ids::{CharacterId, EntityId, ItemTemplateId, MonsterId, ZoneId};
use rpg_core::monsters::MonsterRank;
use rpg_core::progression::kill_xp;
use rpg_core::protocol::{CombatEvent, ItemCount, LootItem};
use rpg_core::quests::QuestProgress;
use rpg_core::stats::PrimaryStats;

use super::RoomSim;

/// Loot earned by a persisted character, waiting to be checkpointed to Layer 1.
#[derive(Debug, Clone, PartialEq)]
pub struct PersonalLoot {
    pub character_id: CharacterId,
    pub source_monster_id: Option<MonsterId>,
    pub items: Vec<LootItem>,
    pub gold: u64,
    pub xp: u64,
    /// Persisted characters present for the kill (seeds party trade windows).
    pub participants: Vec<CharacterId>,
    pub boss_kill: bool,
    /// A waypoint this character discovered (saved right away).
    pub waypoint: Option<ZoneId>,
    /// An accepted quest's counters after they moved.
    pub quest: Option<QuestProgress>,
    /// The quest update finished the quest (saved right away so it can be turned in).
    pub quest_completed: bool,
    /// Items spent mid-match (a Titan's summoning stone, potions and elixirs).
    pub consumed: Vec<ItemCount>,
    /// A summoning stone was spent on an altar (saved right away).
    pub titan_summoned: bool,
    /// Stat points spent mid-match (saved right away, after the XP that earned them).
    pub allocated: PrimaryStats,
}

impl PersonalLoot {
    pub fn empty(character_id: CharacterId) -> Self {
        Self {
            character_id,
            source_monster_id: None,
            items: Vec::new(),
            gold: 0,
            xp: 0,
            participants: Vec::new(),
            boss_kill: false,
            waypoint: None,
            quest: None,
            quest_completed: false,
            consumed: Vec::new(),
            titan_summoned: false,
            allocated: PrimaryStats::default(),
        }
    }

    pub fn stats_allocated(character_id: CharacterId, points: PrimaryStats) -> Self {
        Self {
            allocated: points,
            ..Self::empty(character_id)
        }
    }

    pub fn stone_spent(character_id: CharacterId, item_template_id: ItemTemplateId) -> Self {
        Self {
            titan_summoned: true,
            ..Self::consumed(character_id, item_template_id)
        }
    }

    /// One potion or elixir drunk (flushed at once, `CheckpointReason::ItemsConsumed`).
    pub fn consumed(character_id: CharacterId, item_template_id: ItemTemplateId) -> Self {
        Self {
            consumed: vec![ItemCount {
                item_template_id,
                quantity: 1,
            }],
            ..Self::empty(character_id)
        }
    }

    pub fn waypoint(character_id: CharacterId, zone_id: ZoneId) -> Self {
        Self {
            waypoint: Some(zone_id),
            ..Self::empty(character_id)
        }
    }

    pub fn quest(character_id: CharacterId, progress: QuestProgress, completed: bool) -> Self {
        Self {
            quest: Some(progress),
            quest_completed: completed,
            ..Self::empty(character_id)
        }
    }
}

impl RoomSim {
    /// Rewards a kill: every participating player earns XP (live level-ups) and rolls the dead
    /// monster's loot table once. Boss summons give nothing so endless adds cannot be farmed.
    pub(super) fn award_loot(&mut self, monster: EntityId, participants: Vec<EntityId>) {
        let Some(state) = self.entities.get_mut(&monster).and_then(|e| e.enemy_mut()) else {
            return;
        };
        if state.looted || state.summoner.is_some() {
            return;
        }
        state.looted = true;
        let monster_id = state.monster_id.clone();
        let monster_level = state.level;
        let boss_kill = state.rank == MonsterRank::Boss;
        let registry = Arc::clone(&self.registry);
        let Some(def) = registry.monsters.get(&monster_id) else {
            return;
        };
        let base_xp = def.base_xp(monster_level);

        let players: Vec<EntityId> = participants
            .into_iter()
            .filter(|id| self.entities.get(id).is_some_and(|e| e.is_player()))
            .collect();
        let party: Vec<CharacterId> = players
            .iter()
            .filter_map(|id| self.characters.get(id).copied())
            .collect();

        for recipient in players {
            self.record_quest_kill(recipient, &monster_id);
            let character_id = self.characters.get(&recipient).copied();
            let xp = self.grant_xp(recipient, monster, base_xp, monster_level, character_id);
            let (items, gold) = if def.loot.is_empty() {
                (Vec::new(), 0)
            } else {
                let roll = def.loot.roll(|| self.rng.next_unit_f32());
                (self.loot_items(roll.items), roll.gold)
            };
            if !items.is_empty() || gold > 0 {
                self.pending_events.push(CombatEvent::LootDropped {
                    recipient,
                    source: monster,
                    items: items.clone(),
                    gold,
                    saved: character_id.is_some(),
                });
            }
            if character_id.is_none() {
                self.stow_sandbox_loot(recipient, &items);
            }
            if let Some(character_id) = character_id
                && (!items.is_empty() || gold > 0 || xp > 0)
            {
                self.stock_looted(recipient, character_id, &items);
                self.pending_loot.push(PersonalLoot {
                    source_monster_id: Some(monster_id.clone()),
                    items,
                    gold,
                    xp,
                    participants: party.clone(),
                    boss_kill,
                    ..PersonalLoot::empty(character_id)
                });
            }
        }
    }

    /// Credits kill XP to one player and announces the gain (and any level-up).
    fn grant_xp(
        &mut self,
        recipient: EntityId,
        monster: EntityId,
        base_xp: u64,
        monster_level: u8,
        character_id: Option<CharacterId>,
    ) -> u64 {
        let registry = Arc::clone(&self.registry);
        let Some(player) = self.entities.get_mut(&recipient) else {
            return 0;
        };
        let Some(before) = player.xp_progress() else {
            return 0;
        };
        if before.to_next == 0 {
            return 0;
        }
        let amount = kill_xp(base_xp, monster_level, before.level);
        if amount == 0 {
            return 0;
        }
        let levels = player.gain_xp(amount, &registry);
        let progress = player.xp_progress().unwrap_or(before);
        let level_up = (levels > 0).then(|| CombatEvent::LevelUp {
            entity: recipient,
            level: progress.level,
            max_hp: player.stats.max_hp,
            max_resource: player.stats.max_resource,
            stat_points: player.unspent_stat_points(),
        });
        self.pending_events.push(CombatEvent::XpGained {
            recipient,
            source: monster,
            amount,
            progress,
            saved: character_id.is_some(),
        });
        self.pending_events.extend(level_up);
        amount
    }

    fn loot_items(&self, rolled: Vec<(ItemTemplateId, u32)>) -> Vec<LootItem> {
        rolled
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
            .collect()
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
        sim.take_loot(); // the entrance waypoint discovery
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
    fn boss_kills_grant_xp_and_level_heroes_up_live() {
        use rpg_core::progression::total_xp_for_level;

        let mut sim = room();
        let character = CharacterId::new_v4();
        let hero = sim
            .spawn_character(PlayerJoin {
                character_id: Some(character),
                xp: Some(40),
                ..PlayerJoin::sandbox("Saved".into(), ClassId::from("spartan_warlord"), 1)
            })
            .unwrap()
            .id;
        sim.take_loot(); // the entrance waypoint discovery
        let boss = sim
            .entities
            .values()
            .find(|e| e.enemy().is_some_and(|s| s.rank == MonsterRank::Boss))
            .map(|e| e.id)
            .unwrap();
        let max_hp_before = sim.entities[&hero].stats.max_hp;
        sim.entities.get_mut(&hero).unwrap().hp = 1.0;

        sim.award_loot(boss, vec![hero]);

        let events = std::mem::take(&mut sim.pending_events);
        let (amount, progress) = events
            .iter()
            .find_map(|e| match e {
                CombatEvent::XpGained {
                    recipient,
                    amount,
                    progress,
                    saved: true,
                    ..
                } if *recipient == hero => Some((*amount, *progress)),
                _ => None,
            })
            .expect("the boss pays XP");
        assert!(progress.level > 1, "a level 6 boss levels a fresh hero");
        assert_eq!(progress.total_xp, 40 + amount);
        assert!(progress.total_xp >= total_xp_for_level(progress.level));
        let level_up = events.iter().find_map(|e| match e {
            CombatEvent::LevelUp {
                entity,
                level,
                stat_points,
                ..
            } if *entity == hero => Some((*level, *stat_points)),
            _ => None,
        });
        assert_eq!(
            level_up,
            Some((progress.level, (progress.level as u32 - 1) * 5))
        );

        let player = &sim.entities[&hero];
        assert!(player.stats.max_hp > max_hp_before);
        assert_eq!(player.hp, player.stats.max_hp, "level-up refills HP");
        assert_eq!(player.stat_profile.level, progress.level);
        assert!(matches!(
            player.to_descriptor().kind,
            rpg_core::protocol::EntityKind::Player { level, .. } if level == progress.level
        ));

        let loot = sim.take_loot();
        assert_eq!(loot.len(), 1);
        assert_eq!(loot[0].xp, amount);
    }

    #[test]
    fn heroes_who_die_mid_fight_still_share_the_kill() {
        let mut sim = room();
        let mut join = |name: &str| {
            sim.spawn_character(PlayerJoin {
                character_id: Some(CharacterId::new_v4()),
                ..PlayerJoin::sandbox(name.into(), ClassId::from("spartan_warlord"), 1)
            })
            .unwrap()
            .id
        };
        let fallen = join("Fallen");
        let survivor = join("Survivor");
        sim.take_loot();
        let boss = sim
            .entities
            .values()
            .find(|e| e.enemy().is_some_and(|s| s.rank == MonsterRank::Boss))
            .map(|e| e.id)
            .unwrap();

        sim.on_damage_taken(fallen, boss, 5.0, 1.0);
        sim.on_damage_taken(survivor, boss, 5.0, 1.0);
        sim.entities.get_mut(&fallen).unwrap().hp = 0.0;
        sim.run_monster_ai(DT); // the boss forgets the dead hero's threat...
        assert!(
            sim.entities[&boss].enemy().unwrap().threat.iter().all(|(who, _)| *who != fallen)
        );

        sim.entities.get_mut(&boss).unwrap().hp = 0.0;
        sim.on_damage_taken(survivor, boss, 5.0, 1.0);

        // ...but not that it fought.
        let paid: Vec<EntityId> = sim
            .pending_events
            .iter()
            .filter_map(|e| match e {
                CombatEvent::XpGained { recipient, .. } => Some(*recipient),
                _ => None,
            })
            .collect();
        assert!(paid.contains(&fallen), "the fallen hero shares the boss kill");
        assert!(paid.contains(&survivor));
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
        sim.take_loot(); // the entrance waypoint discovery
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
