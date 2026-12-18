//! Sandbox bags: heroes without a Layer 1 character keep the loot they find in the room, can wear
//! it and see their stats change. Nothing here is saved; the bag is gone when the hero leaves.
//! Equip rules (slots, requirements, set bonuses) come from `rpg_core::items`, the same ones
//! Layer 1 applies to persisted heroes.

use std::sync::Arc;

use rpg_core::ids::{EntityId, ItemTemplateId};
use rpg_core::items::{
    BACKPACK_SLOTS, EquipError, EquipSlot, ItemKind, ItemTemplate, equipment_bonuses,
};
use rpg_core::protocol::{BagItemView, BagSlotView, CombatEvent, LootItem};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::PrimaryStats;
use thiserror::Error;

use super::{RoomSim, SimError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BagItem {
    pub uid: u32,
    pub item_template_id: ItemTemplateId,
    pub quantity: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SandboxBag {
    next_uid: u32,
    pub backpack: Vec<BagItem>,
    /// Worn items in `EquipSlot::ALL` order.
    pub equipped: Vec<(EquipSlot, BagItem)>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum BagError {
    #[error("only sandbox heroes have a sandbox bag; change saved gear in the Hero window")]
    NotSandbox,
    #[error("that item is not in the bag")]
    UnknownItem,
    #[error("nothing is worn in that slot")]
    EmptySlot,
    #[error("the bag is full")]
    BagFull,
    #[error("that item does not fit that slot")]
    WrongSlot,
    #[error(transparent)]
    Equip(#[from] EquipError),
}

impl BagError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotSandbox => "not_sandbox",
            Self::UnknownItem => "unknown_bag_item",
            Self::EmptySlot => "empty_slot",
            Self::BagFull => "bag_full",
            Self::WrongSlot => "wrong_slot",
            Self::Equip(_) => "equip_requirements",
        }
    }
}

impl SandboxBag {
    /// Adds loot: stackable items top up an existing stack first. Returns what did not fit.
    pub fn stow(&mut self, registry: &GameRegistry, item: &LootItem) -> u32 {
        let max_stack = registry
            .items
            .get(&item.item_template_id)
            .map_or(1, |t| t.max_stack.max(1));
        let mut left = item.quantity;
        for stack in self
            .backpack
            .iter_mut()
            .filter(|s| s.item_template_id == item.item_template_id)
        {
            let room = max_stack.saturating_sub(stack.quantity);
            let moved = room.min(left);
            stack.quantity += moved;
            left -= moved;
        }
        while left > 0 && self.backpack.len() < usize::from(BACKPACK_SLOTS) {
            let quantity = left.min(max_stack);
            let uid = self.fresh_uid();
            self.backpack.push(BagItem {
                uid,
                item_template_id: item.item_template_id.clone(),
                quantity,
            });
            left -= quantity;
        }
        left
    }

    fn fresh_uid(&mut self) -> u32 {
        self.next_uid += 1;
        self.next_uid
    }

    pub fn worn_templates<'a>(&self, registry: &'a GameRegistry) -> Vec<&'a ItemTemplate> {
        self.equipped
            .iter()
            .filter_map(|(_, item)| registry.items.get(&item.item_template_id))
            .collect()
    }

    fn put_on(&mut self, slot: EquipSlot, item: BagItem) {
        self.equipped.retain(|(s, _)| *s != slot);
        self.equipped.push((slot, item));
        self.equipped
            .sort_by_key(|(s, _)| EquipSlot::ALL.iter().position(|x| x == s));
    }
}

impl RoomSim {
    /// Keeps a sandbox hero's drops in its room bag (persisted heroes' loot goes to Layer 1).
    pub(super) fn stow_sandbox_loot(&mut self, hero: EntityId, items: &[LootItem]) {
        if items.is_empty() {
            return;
        }
        let registry = Arc::clone(&self.registry);
        let bag = self.sandbox_bags.entry(hero).or_default();
        for item in items {
            bag.stow(&registry, item);
        }
        self.push_bag_update(hero);
    }

    pub(super) fn equip_sandbox_item(
        &mut self,
        hero: EntityId,
        uid: u32,
        slot: Option<EquipSlot>,
    ) -> Result<(), SimError> {
        let (level, primary) = self.sandbox_hero(hero)?;
        let registry = Arc::clone(&self.registry);
        let bag = self.sandbox_bags.entry(hero).or_default();
        let index = bag
            .backpack
            .iter()
            .position(|i| i.uid == uid)
            .ok_or(BagError::UnknownItem)?;
        let template = registry
            .items
            .get(&bag.backpack[index].item_template_id)
            .ok_or(BagError::UnknownItem)?;
        let template_slot = template
            .equip_slot
            .ok_or(BagError::Equip(EquipError::NotEquippable))?;
        template
            .requirements
            .check(level, primary)
            .map_err(BagError::from)?;
        let target = match slot {
            Some(slot) if slot.accepts(template_slot) => slot,
            Some(_) => return Err(BagError::WrongSlot.into()),
            None => template_slot.default_target(|s| bag.equipped.iter().any(|(e, _)| *e == s)),
        };

        let mut item = bag.backpack.remove(index);
        if item.quantity > 1 {
            // Wear one; the rest of the stack stays in the bag.
            let rest = BagItem {
                quantity: item.quantity - 1,
                ..item.clone()
            };
            bag.backpack.insert(index, rest);
            item.quantity = 1;
            item.uid = bag.fresh_uid();
        }
        if let Some(pos) = bag.equipped.iter().position(|(s, _)| *s == target) {
            let (_, old) = bag.equipped.remove(pos);
            bag.backpack.insert(index.min(bag.backpack.len()), old);
        }
        bag.put_on(target, item);
        self.apply_sandbox_gear(hero);
        Ok(())
    }

    pub(super) fn unequip_sandbox_item(
        &mut self,
        hero: EntityId,
        slot: EquipSlot,
    ) -> Result<(), SimError> {
        self.sandbox_hero(hero)?;
        let bag = self.sandbox_bags.entry(hero).or_default();
        let pos = bag
            .equipped
            .iter()
            .position(|(s, _)| *s == slot)
            .ok_or(BagError::EmptySlot)?;
        if bag.backpack.len() >= usize::from(BACKPACK_SLOTS) {
            return Err(BagError::BagFull.into());
        }
        let (_, item) = bag.equipped.remove(pos);
        bag.backpack.push(item);
        self.apply_sandbox_gear(hero);
        Ok(())
    }

    /// The hero's level and primary stats (what equip requirements are checked against, as in
    /// Layer 1: base, growth and gear, without temporary statuses).
    fn sandbox_hero(&self, hero: EntityId) -> Result<(u8, PrimaryStats), SimError> {
        let entity = self
            .entities
            .get(&hero)
            .ok_or(SimError::UnknownEntity(hero))?;
        if !entity.is_player() || self.characters.contains_key(&hero) {
            return Err(BagError::NotSandbox.into());
        }
        Ok((
            entity.stat_profile.level,
            entity.stat_profile.derive(&[]).primary,
        ))
    }

    /// Re-derives the hero's stats from what it now wears and tells its client.
    fn apply_sandbox_gear(&mut self, hero: EntityId) {
        let registry = Arc::clone(&self.registry);
        let Some(bag) = self.sandbox_bags.get(&hero) else {
            return;
        };
        let bonuses = equipment_bonuses(
            bag.worn_templates(&registry),
            &registry.sets,
            &registry.abilities,
        );
        if let Some(entity) = self.entities.get_mut(&hero) {
            entity.set_gear(bonuses.modifiers, &registry);
        }
        self.push_bag_update(hero);
    }

    fn push_bag_update(&mut self, hero: EntityId) {
        let registry = Arc::clone(&self.registry);
        let (Some(bag), Some(entity)) = (self.sandbox_bags.get(&hero), self.entities.get(&hero))
        else {
            return;
        };
        let level = entity.stat_profile.level;
        let primary = entity.stat_profile.derive(&[]).primary;
        let view = |item: &BagItem| bag_item_view(&registry, item, level, primary);
        let sets = equipment_bonuses(
            bag.worn_templates(&registry),
            &registry.sets,
            &registry.abilities,
        )
        .sets;
        self.pending_events.push(CombatEvent::SandboxBagUpdated {
            recipient: hero,
            backpack: bag.backpack.iter().map(view).collect(),
            equipped: bag
                .equipped
                .iter()
                .map(|(slot, item)| BagSlotView {
                    slot: *slot,
                    item: view(item),
                })
                .collect(),
            sets,
            stats: entity.stat_profile.derive(&[]),
        });
    }
}

fn bag_item_view(
    registry: &GameRegistry,
    item: &BagItem,
    level: u8,
    primary: PrimaryStats,
) -> BagItemView {
    let template = registry.items.get(&item.item_template_id);
    BagItemView {
        uid: item.uid,
        item_template_id: item.item_template_id.clone(),
        quantity: item.quantity,
        display_name: template.map_or_else(
            || item.item_template_id.to_string(),
            |t| t.display_name.clone(),
        ),
        description: template.map(|t| t.description.clone()).unwrap_or_default(),
        rarity: template.map_or(rpg_core::items::ItemRarity::Common, |t| t.rarity),
        kind: template.map_or(ItemKind::Material, |t| t.kind),
        equip_slot: template.and_then(|t| t.equip_slot),
        requirements: template.map(|t| t.requirements).unwrap_or_default(),
        stat_modifiers: template
            .map(|t| t.stat_modifiers.clone())
            .unwrap_or_default(),
        set_id: template.and_then(|t| t.set_id.clone()),
        can_equip: template.is_some_and(|t| {
            t.equip_slot.is_some() && t.requirements.check(level, primary).is_ok()
        }),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::ids::{CharacterId, ClassId, EntityId, ItemTemplateId, LobbyId, ZoneId};
    use rpg_core::items::EquipSlot;
    use rpg_core::protocol::{BagItemView, ClientIntent, CombatEvent, LootItem};
    use rpg_core::registry::GameRegistry;
    use rpg_core::stats::PrimaryStats;
    use rpg_core::world::LobbyConfig;

    use super::BagError;
    use crate::config::resolve_default_data_dir;
    use crate::sim::{PlayerJoin, RoomSim, SimError};

    fn room() -> RoomSim {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("ashen_road"),
            LobbyConfig::default(),
            registry,
            5,
        )
        .unwrap()
    }

    fn loot(id: &str, quantity: u32) -> LootItem {
        LootItem {
            item_template_id: ItemTemplateId::from(id),
            quantity,
            display_name: String::new(),
            rarity: None,
        }
    }

    /// The newest bag the hero's client was sent: `(backpack, worn)`.
    fn last_bag(sim: &mut RoomSim, hero: EntityId) -> (Vec<BagItemView>, Vec<(EquipSlot, String)>) {
        sim.pending_events
            .drain(..)
            .filter_map(|e| match e {
                CombatEvent::SandboxBagUpdated {
                    recipient,
                    backpack,
                    equipped,
                    ..
                } if recipient == hero => Some((
                    backpack,
                    equipped
                        .into_iter()
                        .map(|s| (s.slot, s.item.item_template_id.to_string()))
                        .collect(),
                )),
                _ => None,
            })
            .next_back()
            .expect("a bag update")
    }

    fn uid_of(backpack: &[BagItemView], id: &str) -> u32 {
        backpack
            .iter()
            .find(|i| i.item_template_id.as_str() == id)
            .unwrap()
            .uid
    }

    #[test]
    fn sandbox_heroes_wear_their_loot_and_their_stats_follow() {
        let mut sim = room();
        let hero = sim
            .spawn_player("Guest".into(), &ClassId::from("spartan_warlord"), 5)
            .unwrap()
            .id;
        let before = sim.entity(hero).unwrap().stats;
        sim.stow_sandbox_loot(
            hero,
            &[loot("grovewarden_barkmail", 1), loot("grovewarden_hood", 1)],
        );
        let (backpack, worn) = last_bag(&mut sim, hero);
        assert_eq!(backpack.len(), 2);
        assert!(worn.is_empty() && backpack.iter().all(|i| i.can_equip));

        let chest = uid_of(&backpack, "grovewarden_barkmail");
        sim.apply_intent(
            hero,
            ClientIntent::EquipSandboxItem {
                uid: chest,
                slot: None,
            },
        )
        .unwrap();
        let after_one = sim.entity(hero).unwrap().stats;
        assert_eq!(after_one.max_hp, before.max_hp + 60.0);
        assert_eq!(after_one.armor, before.armor + 40.0);
        let (backpack, worn) = last_bag(&mut sim, hero);
        assert_eq!(
            worn,
            vec![(EquipSlot::Chest, "grovewarden_barkmail".to_owned())]
        );

        // Two Grovewarden pieces: the 2-piece set bonus (+80 HP, +25 armor) joins in.
        let hood = uid_of(&backpack, "grovewarden_hood");
        sim.apply_intent(
            hero,
            ClientIntent::EquipSandboxItem {
                uid: hood,
                slot: None,
            },
        )
        .unwrap();
        let both = sim.entity(hero).unwrap().stats;
        assert_eq!(both.max_hp, after_one.max_hp + 80.0);
        assert_eq!(both.armor, after_one.armor + 20.0 + 25.0);

        sim.apply_intent(
            hero,
            ClientIntent::UnequipSandboxItem {
                slot: EquipSlot::Chest,
            },
        )
        .unwrap();
        sim.apply_intent(
            hero,
            ClientIntent::UnequipSandboxItem {
                slot: EquipSlot::Helm,
            },
        )
        .unwrap();
        let bare = sim.entity(hero).unwrap().stats;
        assert_eq!(bare.max_hp, before.max_hp);
        assert_eq!(bare.armor, before.armor);
        let (backpack, worn) = last_bag(&mut sim, hero);
        assert!(worn.is_empty() && backpack.len() == 2);

        // Gear survives a level-up (the stat profile is rebuilt with the worn modifiers).
        let chest = uid_of(&backpack, "grovewarden_barkmail");
        sim.apply_intent(
            hero,
            ClientIntent::EquipSandboxItem {
                uid: chest,
                slot: None,
            },
        )
        .unwrap();
        let registry = Arc::clone(&sim.registry);
        let hero_entity = sim.entities.get_mut(&hero).unwrap();
        let level_up = hero_entity.xp_progress().unwrap().to_next;
        hero_entity.gain_xp(level_up, &registry);
        let leveled = sim.entity(hero).unwrap().stats;
        assert!(
            leveled.max_hp > after_one.max_hp,
            "still wearing the barkmail after the level-up"
        );
    }

    #[test]
    fn rings_fill_both_fingers_and_requirements_and_ownership_are_checked() {
        let mut sim = room();
        let hero = sim
            .spawn_player("Guest".into(), &ClassId::from("assassin"), 1)
            .unwrap()
            .id;
        sim.stow_sandbox_loot(
            hero,
            &[
                loot("amber_signet", 1),
                loot("amber_signet", 1),
                loot("cinderborn_talon", 1),
            ],
        );
        let (backpack, _) = last_bag(&mut sim, hero);
        let rings: Vec<u32> = backpack
            .iter()
            .filter(|i| i.item_template_id.as_str() == "amber_signet")
            .map(|i| i.uid)
            .collect();
        for uid in &rings {
            sim.apply_intent(
                hero,
                ClientIntent::EquipSandboxItem {
                    uid: *uid,
                    slot: None,
                },
            )
            .unwrap();
        }
        let (backpack, worn) = last_bag(&mut sim, hero);
        let slots: Vec<EquipSlot> = worn.iter().map(|(s, _)| *s).collect();
        assert_eq!(slots, vec![EquipSlot::Ring1, EquipSlot::Ring2]);

        // A level-16 weapon on a level-1 hero is refused and stays in the bag.
        let talon = backpack
            .iter()
            .find(|i| i.item_template_id.as_str() == "cinderborn_talon")
            .unwrap();
        assert!(!talon.can_equip);
        assert!(matches!(
            sim.apply_intent(
                hero,
                ClientIntent::EquipSandboxItem {
                    uid: talon.uid,
                    slot: None
                }
            ),
            Err(SimError::Bag(BagError::Equip(_)))
        ));
        assert_eq!(
            sim.apply_intent(
                hero,
                ClientIntent::EquipSandboxItem {
                    uid: talon.uid,
                    slot: Some(EquipSlot::Helm)
                }
            )
            .unwrap_err()
            .to_string(),
            SimError::Bag(BagError::Equip(rpg_core::items::EquipError::LevelTooLow {
                required: 16,
                actual: 1
            }))
            .to_string()
        );
        assert!(matches!(
            sim.apply_intent(
                hero,
                ClientIntent::EquipSandboxItem {
                    uid: 999,
                    slot: None
                }
            ),
            Err(SimError::Bag(BagError::UnknownItem))
        ));

        // Saved heroes change gear in Layer 1, never here.
        let saved = sim
            .spawn_character(PlayerJoin {
                character_id: Some(CharacterId::new_v4()),
                allocated: PrimaryStats::default(),
                gear_modifiers: Vec::new(),
                ..PlayerJoin::sandbox("Saved".into(), ClassId::from("cleric"), 1)
            })
            .unwrap()
            .id;
        assert!(matches!(
            sim.apply_intent(saved, ClientIntent::EquipSandboxItem { uid: 1, slot: None }),
            Err(SimError::Bag(BagError::NotSandbox))
        ));
    }

    #[test]
    fn stackable_loot_tops_up_one_stack_and_kills_fill_the_bag() {
        let mut sim = room();
        let hero = sim
            .spawn_player("Guest".into(), &ClassId::from("ranger"), 20)
            .unwrap()
            .id;
        let registry = Arc::clone(&sim.registry);
        let material = registry
            .items
            .values()
            .find(|t| t.max_stack >= 10 && t.equip_slot.is_none())
            .unwrap()
            .id
            .clone();
        sim.stow_sandbox_loot(
            hero,
            &[loot(material.as_str(), 3), loot(material.as_str(), 4)],
        );
        let (backpack, _) = last_bag(&mut sim, hero);
        assert_eq!(backpack.len(), 1);
        assert_eq!(backpack[0].quantity, 7);

        // Kill rewards: a sandbox hero's drops land in its bag.
        let mut sim = room();
        let hero = sim
            .spawn_player("Guest".into(), &ClassId::from("ranger"), 20)
            .unwrap()
            .id;
        let monsters: Vec<EntityId> = sim
            .entities
            .values()
            .filter(|e| e.enemy().is_some())
            .map(|e| e.id)
            .collect();
        let mut stowed = false;
        for mob in monsters {
            sim.award_loot(mob, vec![hero]);
            if sim
                .sandbox_bags
                .get(&hero)
                .is_some_and(|b| !b.backpack.is_empty())
            {
                stowed = true;
                break;
            }
        }
        assert!(stowed, "some kill dropped loot into the sandbox bag");
    }
}
