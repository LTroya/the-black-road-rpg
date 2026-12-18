use std::collections::BTreeSet;

use laravel::OrAbort;
use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::validation::invalid;
use rpg_core::items::{
    BACKPACK_SLOTS, BANK_SLOTS, ContainerKind, EquipSlot, EquipmentBonuses, InitialBinding, ItemKind, ItemTemplate,
    equipment_bonuses,
};
use rpg_core::ids::{ClassId, ZoneId};
use rpg_core::progression::XpProgress;
use rpg_core::protocol::{CharacterLoadout, ItemCount};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::{DerivedStats, PrimaryStats};
use serde::Serialize;

use crate::actions::characters::lock_owned_character;
use crate::models::{BindState, Character, Container, Item, Slot, from_chrono};

#[derive(Serialize)]
pub struct ItemView {
    #[serde(flatten)]
    pub item: Item,
    pub effective_bind_state: BindState,
    pub template: Option<ItemTemplate>,
    /// What the town merchant pays for one (`None`: it will not buy it).
    pub sell_value_gold: Option<u64>,
}

impl ItemView {
    pub fn new(item: Item, registry: &GameRegistry) -> Self {
        let template = registry.items.get(&item.template_key()).cloned();
        Self {
            effective_bind_state: item.effective_bind_state(),
            sell_value_gold: template.as_ref().and_then(|t| registry.economy.merchant.sell_value(t)),
            template,
            item,
        }
    }
}

#[derive(Serialize)]
pub struct PaperDollSlot {
    pub slot: Slot,
    pub item: Option<ItemView>,
}

#[derive(Serialize)]
pub struct Capacity {
    pub backpack: u16,
    pub backpack_used: usize,
    pub bank: u16,
    pub bank_used: usize,
}

#[derive(Serialize)]
pub struct Inventory {
    pub character_id: Uuid,
    pub gold: i64,
    pub level: i16,
    pub xp_progress: XpProgress,
    pub allocated: PrimaryStats,
    pub available_stat_points: u32,
    pub respec_cost_gold: u64,
    pub capacity: Capacity,
    pub equipment: Vec<PaperDollSlot>,
    pub backpack: Vec<ItemView>,
    pub bank: Vec<ItemView>,
    pub escrow: Vec<ItemView>,
    pub bonuses: EquipmentBonuses,
    pub base_stats: Option<DerivedStats>,
    pub derived_stats: Option<DerivedStats>,
}

pub async fn load(character: &Character, registry: &GameRegistry) -> laravel::Result<Inventory> {
    let items = Item::query()
        .filter(Item::owner_character_id.eq(character.id))
        .order_by(Item::slot_index.asc())
        .order_by(Item::id.asc())
        .get()
        .await?;

    let (mut equipped, mut backpack, mut bank, mut escrow) = (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for item in items {
        match item.container {
            Container::Equipped => equipped.push(item),
            Container::Backpack => backpack.push(ItemView::new(item, registry)),
            Container::Bank => bank.push(ItemView::new(item, registry)),
            Container::Escrow => escrow.push(ItemView::new(item, registry)),
        }
    }

    let bonuses = equipment_bonuses(
        equipped
            .iter()
            .filter_map(|item| registry.items.get(&item.template_key())),
        &registry.sets,
        &registry.abilities,
    );

    let equipment = EquipSlot::ALL
        .into_iter()
        .map(|slot| {
            let slot = Slot::from(slot);
            let position = equipped.iter().position(|item| item.equip_slot == Some(slot));
            PaperDollSlot {
                slot,
                item: position.map(|index| ItemView::new(equipped.swap_remove(index), registry)),
            }
        })
        .collect();

    Ok(Inventory {
        character_id: character.id,
        gold: character.gold,
        level: character.level,
        xp_progress: XpProgress::new(character.level_u8(), character.xp.max(0) as u64),
        allocated: character.allocated_stats(),
        available_stat_points: character.available_stat_points(),
        respec_cost_gold: character.respec_cost(registry),
        capacity: Capacity {
            backpack: BACKPACK_SLOTS,
            backpack_used: backpack.len(),
            bank: BANK_SLOTS,
            bank_used: bank.len(),
        },
        equipment,
        backpack,
        bank,
        escrow,
        base_stats: character.derived_stats(registry),
        derived_stats: character.derived_stats_with(registry, &bonuses.modifiers),
        bonuses,
    })
}

/// The signed build Layer 2 spawns: class, level, allocated points and Paper-Doll modifiers.
pub async fn loadout(
    character: &Character,
    registry: &GameRegistry,
) -> laravel::Result<CharacterLoadout> {
    let equipped = Item::query()
        .filter(
            Item::owner_character_id.eq(character.id) & Item::container.eq(Container::Equipped),
        )
        .get()
        .await?;
    let bonuses = equipment_bonuses(
        equipped
            .iter()
            .filter_map(|item| registry.items.get(&item.template_key())),
        &registry.sets,
        &registry.abilities,
    );

    Ok(CharacterLoadout {
        display_name: character.name.clone(),
        class_id: ClassId::new(&character.class_id),
        level: character.level_u8(),
        xp: character.xp.max(0) as u64,
        allocated: character.allocated_stats(),
        gear_modifiers: bonuses.modifiers,
        unlocked_waypoints: character.unlocked_waypoints.0.iter().map(ZoneId::new).collect(),
        quests: crate::actions::quests::loadout(character.id).await?,
        summoning_items: carried_items(
            character.id,
            registry,
            ItemKind::SummoningStone,
            &[Container::Backpack, Container::Bank],
        )
        .await?,
        consumables: carried_items(
            character.id,
            registry,
            ItemKind::Consumable,
            &[Container::Backpack],
        )
        .await?,
    })
}

/// Totals per template of one item kind in the given containers: summoning stones (backpack
/// and bank) so Titan altars can check them mid-match, and potions (backpack only) for the
/// potion belt.
async fn carried_items(
    character_id: Uuid,
    registry: &GameRegistry,
    kind: ItemKind,
    containers: &[Container],
) -> laravel::Result<Vec<ItemCount>> {
    let templates: Vec<String> = registry
        .items
        .values()
        .filter(|template| template.kind == kind)
        .map(|template| template.id.to_string())
        .collect();
    let stacks = Item::query()
        .filter(
            Item::owner_character_id.eq(character_id)
                & Item::container.is_in(containers.iter().copied())
                & Item::template_id.is_in(&templates),
        )
        .get()
        .await?;
    let mut counts: Vec<ItemCount> = Vec::new();
    for stack in stacks {
        let template = stack.template_key();
        match counts.iter_mut().find(|c| c.item_template_id == template) {
            Some(count) => count.quantity += stack.quantity_u32(),
            None => counts.push(ItemCount {
                item_template_id: template,
                quantity: stack.quantity_u32(),
            }),
        }
    }
    Ok(counts)
}

pub async fn equip(
    character_id: Uuid,
    account_id: Uuid,
    item_id: Uuid,
    slot: Option<Slot>,
    registry: &GameRegistry,
) -> laravel::Result<Character> {
    db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;
        ensure_outside_lobby(&character, "change equipment")?;

        let mut item = lock_owned_item(item_id, character.id).await?;
        if !matches!(item.container, Container::Backpack | Container::Bank) {
            laravel::abort!(409, "Only backpack or bank items can be equipped.");
        }
        if item.quantity != 1 {
            invalid!(item_id => "Split the stack before equipping a single item.");
        }

        let template = template_for(&item, registry)?;
        let base = character.derived_stats(registry).or_abort(409)?.primary;
        let template_slot = match item.to_core().can_equip(template, character.level_u8(), base) {
            Ok(slot) => slot,
            Err(error) => invalid!(item_id => error.to_string()),
        };

        let equipped: Vec<Item> = Item::query()
            .filter(Item::owner_character_id.eq(character.id) & Item::container.eq(Container::Equipped))
            .get()
            .await?;
        let target = match slot {
            Some(slot) if EquipSlot::from(slot).accepts(template_slot) => slot,
            Some(_) => invalid!(slot => "This item does not fit that Paper-Doll slot."),
            None => {
                let compatible = template_slot.compatible_slots();
                compatible
                    .iter()
                    .copied()
                    .map(Slot::from)
                    .find(|candidate| !equipped.iter().any(|i| i.equip_slot == Some(*candidate)))
                    .unwrap_or_else(|| Slot::from(compatible[0]))
            }
        };

        if let Some(mut occupant) = equipped.into_iter().find(|i| i.equip_slot == Some(target)) {
            update!(occupant {
                container: item.container,
                equip_slot: None::<Slot>,
                slot_index: item.slot_index,
            })
            .await?;
        }

        let bind_state = BindState::from(
            template
                .bind_policy
                .bind_state_after_equip(item.effective_bind_state().into()),
        );
        let (tradeable_until, eligible) = if bind_state == BindState::Soulbound {
            (None, Vec::new())
        } else {
            (item.tradeable_until, item.eligible_party_ids.0.clone())
        };
        update!(item {
            container: Container::Equipped,
            equip_slot: Some(target),
            slot_index: 0,
            bind_state,
            tradeable_until,
            eligible_party_ids: eligible,
        })
        .await?;

        Ok(character)
    })
    .await
}

pub async fn unequip(character_id: Uuid, account_id: Uuid, slot: Slot) -> laravel::Result<Character> {
    db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;
        ensure_outside_lobby(&character, "change equipment")?;

        let Some(mut item) = Item::query()
            .filter(
                Item::owner_character_id.eq(character.id)
                    & Item::container.eq(Container::Equipped)
                    & Item::equip_slot.eq(slot),
            )
            .first()
            .await?
        else {
            laravel::abort!(404);
        };

        let mut storage = Storage::load(character.id).await?;
        let Some(slot_index) = storage.take_free(Container::Backpack) else {
            laravel::abort!(409, "Backpack is full.");
        };

        update!(item {
            container: Container::Backpack,
            equip_slot: None::<Slot>,
            slot_index,
        })
        .await?;

        Ok(character)
    })
    .await
}

/// Moves gear whose requirements the hero no longer meets (after a respec refunded its stat points)
/// from the Paper-Doll back to the bags, spilling past a full backpack rather than failing.
pub(crate) async fn unequip_unwearable(character: &Character, registry: &GameRegistry) -> laravel::Result<usize> {
    let base = character.derived_stats(registry).or_abort(409)?.primary;
    let equipped_ids = Item::query()
        .filter(Item::owner_character_id.eq(character.id) & Item::container.eq(Container::Equipped))
        .pluck(Item::id)
        .await?;
    let mut unwearable = Vec::new();
    for item in lock_items(&equipped_ids).await? {
        if template_for(&item, registry)?.requirements.check(character.level_u8(), base).is_err() {
            unwearable.push(item);
        }
    }
    if unwearable.is_empty() {
        return Ok(0);
    }

    let mut storage = Storage::load(character.id).await?;
    let moved = unwearable.len();
    for mut item in unwearable {
        let (container, slot_index) = storage.take_any(true).or_abort(500)?;
        update!(item {
            container,
            equip_slot: None::<Slot>,
            slot_index,
        })
        .await?;
    }
    Ok(moved)
}

pub async fn move_item(
    character_id: Uuid,
    account_id: Uuid,
    item_id: Uuid,
    container: Container,
    slot_index: Option<i16>,
) -> laravel::Result<Character> {
    db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;
        let mut item = lock_owned_item(item_id, character.id).await?;

        if !matches!(item.container, Container::Backpack | Container::Bank) {
            laravel::abort!(409, "Only backpack or bank items can be moved.");
        }
        if (item.container == Container::Bank || container == Container::Bank) && character.is_in_active_lobby() {
            laravel::abort!(409, "The bank is only reachable outside an active lobby.");
        }

        let target_index = match slot_index {
            Some(index) => {
                if index < 0 || index as u16 >= capacity(container) {
                    invalid!(slot_index => "That slot is outside the container.");
                }
                let occupant = Item::query()
                    .filter(
                        Item::owner_character_id.eq(character.id)
                            & Item::container.eq(container)
                            & Item::slot_index.eq(index)
                            & Item::id.ne(item.id),
                    )
                    .first()
                    .await?;
                if let Some(mut occupant) = occupant {
                    update!(occupant {
                        container: item.container,
                        slot_index: item.slot_index,
                    })
                    .await?;
                }
                index
            }
            None if container == item.container => return Ok(character),
            None => {
                let mut storage = Storage::load(character.id).await?;
                storage
                    .take_free(container)
                    .ok_or_else(|| laravel::abort_with(409, "That container is full."))?
            }
        };

        update!(item {
            container,
            slot_index: target_index,
        })
        .await?;

        Ok(character)
    })
    .await
}

pub async fn destroy(
    character_id: Uuid,
    account_id: Uuid,
    item_id: Uuid,
    registry: &GameRegistry,
) -> laravel::Result<()> {
    db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;
        let item = lock_owned_item(item_id, character.id).await?;

        if !matches!(item.container, Container::Backpack | Container::Bank) {
            laravel::abort!(409, "Unequip or release the item before destroying it.");
        }
        if character.is_in_active_lobby() && template_for(&item, registry)?.kind.tracked_mid_match() {
            laravel::abort!(409, "Potions and Titan stones can be destroyed after the match.");
        }

        item.delete().await?;

        Ok(())
    })
    .await
}

/// Occupied backpack/bank grid cells of one character whose row is already locked.
pub(crate) struct Storage {
    backpack: BTreeSet<i16>,
    bank: BTreeSet<i16>,
}

impl Storage {
    pub(crate) async fn load(character_id: Uuid) -> laravel::Result<Self> {
        let items = Item::query()
            .filter(
                Item::owner_character_id.eq(character_id)
                    & Item::container.is_in([Container::Backpack, Container::Bank]),
            )
            .get()
            .await?;

        let mut storage = Self {
            backpack: BTreeSet::new(),
            bank: BTreeSet::new(),
        };
        for item in items {
            storage.occupy(item.container, item.slot_index);
        }
        Ok(storage)
    }

    pub(crate) fn release(&mut self, container: Container, slot_index: i16) {
        if let Some(cells) = self.cells(container) {
            cells.remove(&slot_index);
        }
    }

    fn occupy(&mut self, container: Container, slot_index: i16) {
        if let Some(cells) = self.cells(container) {
            cells.insert(slot_index);
        }
    }

    pub(crate) fn take_free(&mut self, container: Container) -> Option<i16> {
        let limit = capacity(container) as i16;
        let cells = self.cells(container)?;
        let free = (0..limit).find(|index| !cells.contains(index))?;
        cells.insert(free);
        Some(free)
    }

    /// Backpack first, then bank; with `overflow` a full inventory spills past the backpack grid
    /// so earned loot is never lost.
    pub(crate) fn take_any(&mut self, overflow: bool) -> Option<(Container, i16)> {
        if let Some(index) = self.take_free(Container::Backpack) {
            return Some((Container::Backpack, index));
        }
        if let Some(index) = self.take_free(Container::Bank) {
            return Some((Container::Bank, index));
        }
        if !overflow {
            return None;
        }
        let index = self
            .backpack
            .last()
            .map_or(BACKPACK_SLOTS as i16, |last| (*last + 1).max(BACKPACK_SLOTS as i16));
        self.backpack.insert(index);
        Some((Container::Backpack, index))
    }

    fn cells(&mut self, container: Container) -> Option<&mut BTreeSet<i16>> {
        match container {
            Container::Backpack => Some(&mut self.backpack),
            Container::Bank => Some(&mut self.bank),
            Container::Equipped | Container::Escrow => None,
        }
    }
}

pub(crate) struct NewItems<'a> {
    pub owner_id: Uuid,
    pub template: &'a ItemTemplate,
    pub quantity: u32,
    pub binding: InitialBinding,
    pub crafted_by: Option<Uuid>,
    pub overflow: bool,
}

/// Grants items to a locked character: tops up matching stacks, then opens new cells.
pub(crate) async fn grant(storage: &mut Storage, new: NewItems<'_>) -> laravel::Result<Vec<Uuid>> {
    let bind_state = BindState::from(new.binding.bind_state);
    let max_stack = new.template.max_stack.max(1);
    let mut remaining = new.quantity;
    let mut touched = Vec::new();

    if new.template.stacks_with(new.binding.bind_state, new.binding.bind_state) {
        let stacks = Item::query()
            .filter(
                Item::owner_character_id.eq(new.owner_id)
                    & Item::template_id.eq(new.template.id.as_str())
                    & Item::bind_state.eq(bind_state)
                    & Item::container.is_in([Container::Backpack, Container::Bank])
                    & Item::quantity.lt(max_stack as i32),
            )
            .order_by(Item::container.asc())
            .order_by(Item::slot_index.asc())
            .get()
            .await?;

        for mut stack in stacks {
            if remaining == 0 {
                break;
            }
            let added = remaining.min(max_stack - stack.quantity_u32());
            update!(stack { quantity += added as i32 }).await?;
            remaining -= added;
            touched.push(stack.id);
        }
    }

    while remaining > 0 {
        let quantity = remaining.min(max_stack);
        let Some((container, slot_index)) = storage.take_any(new.overflow) else {
            laravel::abort!(409, "Inventory is full.");
        };
        let item = create!(Item {
            template_id: new.template.id.as_str(),
            owner_character_id: new.owner_id,
            container,
            slot_index,
            quantity: quantity as i32,
            bind_state,
            tradeable_until: new.binding.tradeable_until.map(from_chrono),
            eligible_party_ids: new.binding.eligible_party_ids.iter().map(|id| id.0).collect::<Vec<_>>(),
            crafted_by_character_id: new.crafted_by,
        })
        .await?;
        remaining -= quantity;
        touched.push(item.id);
    }

    Ok(touched)
}

/// Locks item rows in UUID order; callers must already hold the owners' character locks.
pub(crate) async fn lock_items(ids: &[Uuid]) -> laravel::Result<Vec<Item>> {
    let mut ids = ids.to_vec();
    ids.sort();
    ids.dedup();
    if ids.is_empty() {
        return Ok(Vec::new());
    }

    let locked: Vec<Uuid> = db::table("item_instances")
        .filter(col("id").is_in(&ids))
        .order_by(col("id").asc())
        .lock_for_update()
        .pluck("id")
        .await?;
    if locked.len() != ids.len() {
        laravel::abort!(409, "One or more items no longer exist.");
    }

    Item::query()
        .filter(Item::id.is_in(&ids))
        .order_by(Item::id.asc())
        .get()
        .await
}

/// Locks character rows in UUID order so concurrent economy transactions never deadlock.
pub(crate) async fn lock_characters(ids: &[Uuid]) -> laravel::Result<Vec<Character>> {
    let mut ids = ids.to_vec();
    ids.sort();
    ids.dedup();

    let locked: Vec<Uuid> = db::table("characters")
        .filter(col("id").is_in(&ids))
        .order_by(col("id").asc())
        .lock_for_update()
        .pluck("id")
        .await?;
    if locked.len() != ids.len() {
        laravel::abort!(404);
    }

    Character::query()
        .filter(Character::id.is_in(&ids))
        .order_by(Character::id.asc())
        .get()
        .await
}

pub(crate) fn template_for<'a>(item: &Item, registry: &'a GameRegistry) -> laravel::Result<&'a ItemTemplate> {
    registry
        .items
        .get(&item.template_key())
        .ok_or_else(|| laravel::abort_with(409, "Item template is no longer in the catalog."))
}

pub(crate) async fn lock_owned_item(item_id: Uuid, character_id: Uuid) -> laravel::Result<Item> {
    let exists = db::table("item_instances")
        .filter(col("id").eq(item_id) & col("owner_character_id").eq(character_id))
        .lock_for_update()
        .exists()
        .await?;
    if !exists {
        laravel::abort!(404);
    }

    Item::find_or_fail(item_id).await
}

pub(crate) fn ensure_outside_lobby(character: &Character, action: &str) -> laravel::Result<()> {
    if character.is_in_active_lobby() {
        laravel::abort!(409, "Cannot {action} while in an active lobby.");
    }
    Ok(())
}

fn capacity(container: Container) -> u16 {
    ContainerKind::from(container).capacity().unwrap_or(0)
}

/// Splits two locked characters back into the order the caller asked for.
pub(crate) fn pair(
    characters: Vec<Character>,
    first_id: Uuid,
    second_id: Uuid,
) -> laravel::Result<(Character, Character)> {
    let mut first = None;
    let mut second = None;
    for character in characters {
        if character.id == first_id {
            first = Some(character);
        } else if character.id == second_id {
            second = Some(character);
        }
    }
    match (first, second) {
        (Some(first), Some(second)) => Ok((first, second)),
        _ => laravel::abort!(404),
    }
}
