//! Potion belt: `ClientIntent::UseConsumable` checks the hero, its stock and the item's shared
//! cooldown group (`rpg_core::consumables`), heals / restores / buffs at once and queues the
//! spent item for an immediate checkpoint. Sandbox heroes drink from an unlimited belt of every
//! consumable in the catalog. Drinking is instant: it neither needs a target nor stops a cast.
//!
//! Join tokens can be reused and lag behind checkpoints, so the room keeps a `CarriedLedger` per
//! persisted hero: a rejoin never carries more potions or stones than the room last counted, and
//! group cooldowns survive the reconnect. Potions and stones looted mid-match join the ledger
//! (and the belt) at once.

use std::collections::BTreeMap;
use std::sync::Arc;

use rpg_core::casting::apply_status;
use rpg_core::consumables::{
    ConsumableError, DrinkerState, consumable_belt, validate_use_consumable,
};
use rpg_core::ids::{CharacterId, EntityId, ItemTemplateId};
use rpg_core::items::ItemKind;
use rpg_core::protocol::{CombatEvent, ItemCount, LootItem};
use rpg_core::stats::PrimaryStats;

use super::entity::EntityArchetype;
use super::{PersonalLoot, RoomSim, SimError};

/// What the room knows one persisted hero still carries.
#[derive(Debug, Default)]
pub(super) struct CarriedLedger {
    consumables: BTreeMap<ItemTemplateId, u32>,
    stones: BTreeMap<ItemTemplateId, u32>,
    /// `RoomSim::elapsed_secs` at which each cooldown group is ready again.
    ready_at: BTreeMap<String, f64>,
    /// Stat points the hero has allocated as far as this room knows (`sim::stat_points`).
    pub(super) allocated: Option<PrimaryStats>,
    /// Newest town change applied to this hero (`sim::town_sync`).
    pub(super) synced_through: i64,
}

/// A rejoining hero's loadout after the ledger has had its say.
pub(super) struct Carried {
    pub consumables: Vec<ItemCount>,
    pub stones: Vec<ItemCount>,
    pub cooldowns: BTreeMap<String, f32>,
}

/// The token's counts, never above what the room already counted for an item it has seen.
fn clamp(known: &mut BTreeMap<ItemTemplateId, u32>, token: Vec<ItemCount>) -> Vec<ItemCount> {
    let mut merged: BTreeMap<ItemTemplateId, u32> = BTreeMap::new();
    for count in token {
        *merged.entry(count.item_template_id).or_default() += count.quantity;
    }
    for (item, quantity) in known.iter() {
        let from_token = merged.entry(item.clone()).or_default();
        *from_token = (*from_token).min(*quantity);
    }
    *known = merged.clone();
    merged
        .into_iter()
        .filter(|(_, quantity)| *quantity > 0)
        .map(|(item_template_id, quantity)| ItemCount {
            item_template_id,
            quantity,
        })
        .collect()
}

impl RoomSim {
    pub(super) fn reconcile_carried(
        &mut self,
        character: CharacterId,
        consumables: Vec<ItemCount>,
        stones: Vec<ItemCount>,
    ) -> Carried {
        let now = self.elapsed_secs;
        let ledger = self.carried.entry(character).or_default();
        Carried {
            consumables: clamp(&mut ledger.consumables, consumables),
            stones: clamp(&mut ledger.stones, stones),
            cooldowns: ledger
                .ready_at
                .iter()
                .filter_map(|(group, at)| {
                    let left = (at - now) as f32;
                    (left > 0.0).then(|| (group.clone(), left))
                })
                .collect(),
        }
    }

    /// A summoning stone left the hero's bags (it woke a Titan).
    pub(super) fn ledger_spend_stone(&mut self, character: CharacterId, item: &ItemTemplateId) {
        if let Some(count) = self
            .carried
            .get_mut(&character)
            .and_then(|ledger| ledger.stones.get_mut(item))
        {
            *count = count.saturating_sub(1);
        }
    }

    /// Potions and stones a persisted hero just looted: counted at once, potions onto the belt.
    pub(super) fn stock_looted(
        &mut self,
        recipient: EntityId,
        character: CharacterId,
        items: &[LootItem],
    ) {
        let registry = Arc::clone(&self.registry);
        let mut belt_changed = false;
        for item in items {
            let Some(template) = registry.items.get(&item.item_template_id) else {
                continue;
            };
            let ledger = self.carried.entry(character).or_default();
            match template.kind {
                ItemKind::Consumable => {
                    *ledger
                        .consumables
                        .entry(item.item_template_id.clone())
                        .or_default() += item.quantity;
                    let Some(hero) = self.entities.get_mut(&recipient) else {
                        continue;
                    };
                    match hero
                        .belt
                        .iter_mut()
                        .find(|slot| slot.item_template_id == item.item_template_id)
                    {
                        Some(slot) => {
                            slot.quantity = Some(slot.quantity.unwrap_or(0) + item.quantity)
                        }
                        None => hero.belt.extend(consumable_belt(
                            [template],
                            Some(&[ItemCount {
                                item_template_id: item.item_template_id.clone(),
                                quantity: item.quantity,
                            }]),
                        )),
                    }
                    belt_changed = true;
                }
                ItemKind::SummoningStone => {
                    *ledger
                        .stones
                        .entry(item.item_template_id.clone())
                        .or_default() += item.quantity;
                    let carried = self.stones.entry(recipient).or_default();
                    match carried
                        .iter_mut()
                        .find(|c| c.item_template_id == item.item_template_id)
                    {
                        Some(count) => count.quantity += item.quantity,
                        None => carried.push(ItemCount {
                            item_template_id: item.item_template_id.clone(),
                            quantity: item.quantity,
                        }),
                    }
                }
                _ => {}
            }
        }
        if belt_changed && let Some(hero) = self.entities.get(&recipient) {
            self.pending_events.push(CombatEvent::BeltUpdated {
                entity: recipient,
                consumables: hero.belt.clone(),
            });
        }
    }

    /// Potions or stones a hero gained (+) or lost (-) through a town action mid-match
    /// (`RoomChange::Items`): the ledger always follows, the live hero's belt and stones too.
    pub(super) fn town_items(
        &mut self,
        character: CharacterId,
        hero: Option<EntityId>,
        item: &ItemTemplateId,
        delta: i64,
    ) {
        let registry = Arc::clone(&self.registry);
        let Some(template) = registry.items.get(item) else {
            return;
        };
        let shift = |count: u32| (i64::from(count) + delta).clamp(0, i64::from(u32::MAX)) as u32;
        let ledger = self.carried.entry(character).or_default();
        match template.kind {
            ItemKind::Consumable => {
                let count = ledger.consumables.entry(item.clone()).or_default();
                *count = shift(*count);
                let Some(entity) = hero.and_then(|id| self.entities.get_mut(&id)) else {
                    return;
                };
                match entity.belt.iter().position(|slot| &slot.item_template_id == item) {
                    Some(index) => {
                        let left = shift(entity.belt[index].quantity.unwrap_or(0));
                        if left == 0 {
                            entity.belt.remove(index);
                        } else {
                            entity.belt[index].quantity = Some(left);
                        }
                    }
                    None if delta > 0 => entity.belt.extend(consumable_belt(
                        [template],
                        Some(&[ItemCount {
                            item_template_id: item.clone(),
                            quantity: shift(0),
                        }]),
                    )),
                    None => return,
                }
                self.pending_events.push(CombatEvent::BeltUpdated {
                    entity: entity.id,
                    consumables: entity.belt.clone(),
                });
            }
            ItemKind::SummoningStone => {
                let count = ledger.stones.entry(item.clone()).or_default();
                *count = shift(*count);
                let Some(hero) = hero else {
                    return;
                };
                let carried = self.stones.entry(hero).or_default();
                match carried.iter().position(|c| &c.item_template_id == item) {
                    Some(index) => carried[index].quantity = shift(carried[index].quantity),
                    None if delta > 0 => carried.push(ItemCount {
                        item_template_id: item.clone(),
                        quantity: shift(0),
                    }),
                    None => {}
                }
            }
            _ => {}
        }
    }

    pub(super) fn use_consumable(
        &mut self,
        actor: EntityId,
        item: ItemTemplateId,
    ) -> Result<(), SimError> {
        let registry = Arc::clone(&self.registry);
        let (template, def) = registry
            .items
            .get(&item)
            .and_then(|t| Some((t, t.consumable.as_ref()?)))
            .ok_or_else(|| ConsumableError::NotConsumable(item.to_string()))?;
        let persisted = self.characters.get(&actor).copied();
        let hero = self
            .entities
            .get(&actor)
            .ok_or(SimError::UnknownEntity(actor))?;
        let EntityArchetype::Player { level, .. } = hero.archetype else {
            return Err(ConsumableError::NotConsumable(item.to_string()).into());
        };
        let carried = persisted.map(|_| {
            hero.belt
                .iter()
                .find(|slot| slot.item_template_id == item)
                .and_then(|slot| slot.quantity)
                .unwrap_or(0)
        });
        let status = def
            .status_id
            .as_ref()
            .and_then(|id| registry.statuses.get(id));
        let status_left = status.and_then(|def| {
            hero.statuses
                .iter()
                .find(|s| s.status_id == def.id)
                .map(|active| active.remaining_secs / def.duration_secs.max(f32::EPSILON))
        });
        validate_use_consumable(
            &template.display_name,
            def,
            DrinkerState {
                alive: hero.is_alive(),
                level,
                carried,
                cooldown_remaining: hero
                    .consumable_cooldowns
                    .get(&def.cooldown_group)
                    .copied()
                    .unwrap_or(0.0),
                hp: hero.hp,
                max_hp: hero.stats.max_hp,
                resource: hero.resource,
                max_resource: hero.stats.max_resource,
                status_left,
            },
        )?;

        let Some(hero) = self.entities.get_mut(&actor) else {
            return Err(SimError::UnknownEntity(actor));
        };
        let (heal, restore) = def.restore_amounts(hero.stats.max_hp, hero.stats.max_resource);
        let (hp_before, resource_before) = (hero.hp, hero.resource);
        hero.hp = (hero.hp + heal).min(hero.stats.max_hp);
        hero.resource = (hero.resource + restore).min(hero.stats.max_resource);
        if let Some(status) = status {
            apply_status(&mut hero.statuses, status, 1);
            hero.refresh_stats(&registry);
        }
        hero.consumable_cooldowns
            .insert(def.cooldown_group.clone(), def.cooldown_secs);
        let mut remaining = None;
        if persisted.is_some()
            && let Some(slot) = hero.belt.iter_mut().find(|s| s.item_template_id == item)
        {
            let left = slot.quantity.unwrap_or(1).saturating_sub(1);
            slot.quantity = Some(left);
            remaining = Some(left);
        }
        let event = CombatEvent::ConsumableUsed {
            entity: actor,
            item_template_id: item.clone(),
            display_name: template.display_name.clone(),
            hp_restored: hero.hp - hp_before,
            resource_restored: hero.resource - resource_before,
            status_id: def.status_id.clone(),
            remaining,
            cooldown_group: def.cooldown_group.clone(),
            cooldown_secs: def.cooldown_secs,
        };
        self.pending_events.push(event);
        if let Some(character_id) = persisted {
            let ready_at = self.elapsed_secs + f64::from(def.cooldown_secs);
            let ledger = self.carried.entry(character_id).or_default();
            if let Some(count) = ledger.consumables.get_mut(&item) {
                *count = count.saturating_sub(1);
            }
            ledger.ready_at.insert(def.cooldown_group.clone(), ready_at);
            self.pending_loot
                .push(PersonalLoot::consumed(character_id, item));
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::consumables::ConsumableError;
    use rpg_core::ids::{CharacterId, ClassId, EntityId, ItemTemplateId, LobbyId, ZoneId};
    use rpg_core::protocol::{ClientIntent, CombatEvent, ItemCount, LootItem};
    use rpg_core::registry::GameRegistry;
    use rpg_core::world::LobbyConfig;

    use crate::config::resolve_default_data_dir;
    use crate::sim::{PlayerJoin, RoomSim, SimError};

    const DT: f32 = 1.0 / 30.0;

    fn town() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("sanctuary_town"),
            LobbyConfig::default(),
            registry,
            9,
        )
        .unwrap()
    }

    fn drink(sim: &mut RoomSim, hero: EntityId, item: &str) -> Result<(), SimError> {
        sim.apply_intent(
            hero,
            ClientIntent::UseConsumable {
                item_template_id: ItemTemplateId::from(item),
            },
        )
    }

    fn persisted(
        sim: &mut RoomSim,
        level: u8,
        consumables: Vec<ItemCount>,
    ) -> (EntityId, CharacterId) {
        let character = CharacterId::new_v4();
        let desc = sim
            .spawn_character(PlayerJoin {
                character_id: Some(character),
                consumables,
                ..PlayerJoin::sandbox("Leonidas".into(), ClassId::from("spartan_warlord"), level)
            })
            .unwrap();
        (desc.id, character)
    }

    fn count(item: &str, quantity: u32) -> ItemCount {
        ItemCount {
            item_template_id: ItemTemplateId::from(item),
            quantity,
        }
    }

    #[test]
    fn a_potion_heals_a_share_of_max_hp_spends_one_and_starts_the_shared_cooldown() {
        let mut sim = town();
        let (hero, character) = persisted(
            &mut sim,
            5,
            vec![
                count("draught_minor_healing", 2),
                count("draught_restoration", 1),
            ],
        );
        let desc = sim.entity(hero).unwrap().to_descriptor();
        let belt: Vec<&str> = desc
            .consumables
            .iter()
            .map(|s| s.item_template_id.as_str())
            .collect();
        assert_eq!(
            belt,
            ["draught_minor_healing", "draught_restoration"],
            "only what the hero carries"
        );
        assert_eq!(desc.consumables[0].quantity, Some(2));

        let max_hp = sim.entity(hero).unwrap().stats.max_hp;
        sim.entities.get_mut(&hero).unwrap().hp = max_hp * 0.2;
        drink(&mut sim, hero, "draught_minor_healing").unwrap();
        let after = sim.entity(hero).unwrap();
        assert!((after.hp - max_hp * 0.5).abs() < 0.01, "+30% of max HP");
        assert_eq!(after.belt[0].quantity, Some(1));

        let snap = sim.step(DT);
        let used = snap.events.iter().find_map(|e| match e {
            CombatEvent::ConsumableUsed {
                entity,
                remaining,
                hp_restored,
                cooldown_group,
                ..
            } if *entity == hero => Some((*remaining, *hp_restored, cooldown_group.clone())),
            _ => None,
        });
        let (remaining, restored, group) = used.expect("ConsumableUsed is announced");
        assert_eq!((remaining, group.as_str()), (Some(1), "potion"));
        assert!((restored - max_hp * 0.3).abs() < 0.01);
        let cd = &snap
            .entities
            .iter()
            .find(|e| e.id == hero)
            .unwrap()
            .consumable_cooldowns;
        assert_eq!(cd.len(), 1);
        assert!(cd[0].remaining_secs > 19.0 && cd[0].remaining_secs <= 20.0);

        // The restoration draught shares the potion cooldown.
        sim.entities.get_mut(&hero).unwrap().resource = 0.0;
        assert!(matches!(
            drink(&mut sim, hero, "draught_restoration"),
            Err(SimError::Consumable(ConsumableError::OnCooldown { .. }))
        ));
        for _ in 0..(21 * 30) {
            sim.step(DT);
        }
        drink(&mut sim, hero, "draught_restoration").unwrap();
        assert!(sim.entity(hero).unwrap().resource > 0.0);

        let spent: Vec<(CharacterId, String)> = sim
            .take_loot()
            .into_iter()
            .filter(|l| !l.consumed.is_empty())
            .map(|l| {
                assert!(!l.titan_summoned, "a potion is not a Titan summons");
                (l.character_id, l.consumed[0].item_template_id.to_string())
            })
            .collect();
        assert_eq!(
            spent,
            [
                (character, "draught_minor_healing".to_owned()),
                (character, "draught_restoration".to_owned())
            ]
        );
    }

    #[test]
    fn drinking_is_refused_without_stock_at_full_health_below_level_or_dead() {
        let mut sim = town();
        let (hero, _) = persisted(
            &mut sim,
            3,
            vec![
                count("draught_minor_healing", 1),
                count("elixir_of_the_grove", 1),
            ],
        );
        assert!(
            matches!(
                drink(&mut sim, hero, "draught_minor_healing"),
                Err(SimError::Consumable(ConsumableError::NoEffect(_)))
            ),
            "full HP: nothing wasted"
        );
        assert!(matches!(
            drink(&mut sim, hero, "draught_restoration"),
            Err(SimError::Consumable(ConsumableError::NoneLeft(_)))
        ));
        assert!(matches!(
            drink(&mut sim, hero, "elixir_of_the_grove"),
            Err(SimError::Consumable(ConsumableError::LevelTooLow(5)))
        ));
        assert!(matches!(
            drink(&mut sim, hero, "mat_living_bark"),
            Err(SimError::Consumable(ConsumableError::NotConsumable(_)))
        ));
        sim.entities.get_mut(&hero).unwrap().hp = 0.0;
        assert!(matches!(
            drink(&mut sim, hero, "draught_minor_healing"),
            Err(SimError::Consumable(ConsumableError::Dead))
        ));
        assert!(
            sim.take_loot().iter().all(|l| l.consumed.is_empty()),
            "nothing was spent"
        );
    }

    #[test]
    fn sandbox_heroes_drink_any_consumable_for_free_and_elixirs_buff() {
        let mut sim = town();
        let hero = sim
            .spawn_player("Arwen".into(), &ClassId::from("ranger"), 10)
            .unwrap();
        assert!(
            hero.consumables.len() >= 4 && hero.consumables.iter().all(|s| s.quantity.is_none())
        );
        let base_hp = sim.entity(hero.id).unwrap().stats.max_hp;
        drink(&mut sim, hero.id, "elixir_of_the_grove").unwrap();
        let buffed = sim.entity(hero.id).unwrap();
        assert!(
            buffed
                .statuses
                .iter()
                .any(|s| s.status_id.as_str() == "elixir_of_the_grove")
        );
        assert!(
            (buffed.stats.max_hp - base_hp * 1.08).abs() < 0.5,
            "+8% max HP"
        );
        // Elixirs and potions keep separate cooldowns.
        sim.entities.get_mut(&hero.id).unwrap().hp = 10.0;
        drink(&mut sim, hero.id, "draught_minor_healing").unwrap();
        assert!(
            sim.take_loot().is_empty(),
            "sandbox heroes have nothing to save"
        );
    }

    #[test]
    fn a_rejoin_with_a_stale_token_never_refills_the_belt_or_resets_cooldowns() {
        let mut sim = town();
        let token = vec![count("draught_minor_healing", 3)];
        let character = CharacterId::new_v4();
        let join = |consumables: Vec<ItemCount>| PlayerJoin {
            character_id: Some(character),
            consumables,
            ..PlayerJoin::sandbox("Leonidas".into(), ClassId::from("spartan_warlord"), 5)
        };
        let hero = sim.spawn_character(join(token.clone())).unwrap().id;
        assert!(
            matches!(
                sim.spawn_character(join(token.clone())),
                Err(SimError::AlreadyInRoom)
            ),
            "one live entity per hero"
        );
        sim.entities.get_mut(&hero).unwrap().hp = 10.0;
        drink(&mut sim, hero, "draught_minor_healing").unwrap();
        for _ in 0..(5 * 30) {
            sim.step(DT);
        }
        assert!(sim.despawn_entity(hero));

        let again = sim.spawn_character(join(token)).unwrap();
        assert_eq!(
            again.consumables[0].quantity,
            Some(2),
            "the drunk potion stays drunk"
        );
        let cooldown = sim.entity(again.id).unwrap().consumable_cooldowns["potion"];
        assert!(
            cooldown > 14.0 && cooldown < 15.5,
            "cooldown kept ticking: {cooldown}"
        );
        sim.entities.get_mut(&again.id).unwrap().hp = 10.0;
        assert!(matches!(
            drink(&mut sim, again.id, "draught_minor_healing"),
            Err(SimError::Consumable(ConsumableError::OnCooldown { .. }))
        ));

        // A newer token after the checkpoint landed agrees with the ledger; potions the hero
        // gained outside the match (none counted yet) come from the token.
        assert!(sim.despawn_entity(again.id));
        let fresh = sim
            .spawn_character(join(vec![
                count("draught_minor_healing", 2),
                count("draught_restoration", 4),
            ]))
            .unwrap();
        let belt: Vec<(String, Option<u32>)> = fresh
            .consumables
            .iter()
            .map(|s| (s.item_template_id.to_string(), s.quantity))
            .collect();
        assert_eq!(
            belt,
            [
                ("draught_minor_healing".to_owned(), Some(2)),
                ("draught_restoration".to_owned(), Some(4))
            ]
        );
    }

    #[test]
    fn looted_potions_join_the_belt_at_once() {
        let mut sim = town();
        let (hero, character) = persisted(&mut sim, 5, vec![count("draught_minor_healing", 1)]);
        let loot = |id: &str, quantity: u32| LootItem {
            item_template_id: ItemTemplateId::from(id),
            display_name: id.to_owned(),
            rarity: None,
            quantity,
        };
        sim.stock_looted(
            hero,
            character,
            &[
                loot("draught_minor_healing", 2),
                loot("draught_restoration", 1),
                loot("mat_living_bark", 3),
            ],
        );
        let belt: Vec<(String, Option<u32>)> = sim
            .entity(hero)
            .unwrap()
            .belt
            .iter()
            .map(|s| (s.item_template_id.to_string(), s.quantity))
            .collect();
        assert_eq!(
            belt,
            [
                ("draught_minor_healing".to_owned(), Some(3)),
                ("draught_restoration".to_owned(), Some(1))
            ]
        );
        let snap = sim.step(DT);
        assert!(snap.events.iter().any(|e| matches!(
            e,
            CombatEvent::BeltUpdated { entity, consumables } if *entity == hero && consumables.len() == 2
        )));
    }

    #[test]
    fn an_elixir_is_not_wasted_on_a_fresh_buff() {
        let mut sim = town();
        let (hero, _) = persisted(&mut sim, 10, vec![count("elixir_of_the_grove", 2)]);
        drink(&mut sim, hero, "elixir_of_the_grove").unwrap();
        for _ in 0..(31 * 30) {
            sim.step(DT);
        }
        assert!(matches!(
            drink(&mut sim, hero, "elixir_of_the_grove"),
            Err(SimError::Consumable(ConsumableError::NoEffect(_)))
        ));
        assert_eq!(sim.entity(hero).unwrap().belt[0].quantity, Some(1));
    }
}
