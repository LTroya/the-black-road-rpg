use chrono::{DateTime, Utc};
use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use rpg_core::ids::{CharacterId, ItemInstanceId, ItemTemplateId};
use rpg_core::items::{self, ContainerKind, EquipSlot, ItemInstance};
use serde::{Deserialize, Serialize};

use crate::models::Character;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Container {
    Equipped,
    Backpack,
    Bank,
    Escrow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Slot {
    Weapon,
    Offhand,
    Helm,
    Chest,
    Boots,
    Amulet,
    Ring1,
    Ring2,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum BindState {
    Unbound,
    PartyWindow,
    Soulbound,
}

#[model(table = "item_instances")]
pub struct Item {
    pub id: Uuid,
    pub template_id: String,
    pub owner_character_id: Uuid,
    pub container: Container,
    pub equip_slot: Option<Slot>,
    #[default]
    pub slot_index: i16,
    #[default]
    pub quantity: i32,
    pub bind_state: BindState,
    pub tradeable_until: Option<Timestamp>,
    #[default]
    pub eligible_party_ids: Json<Vec<Uuid>>,
    pub crafted_by_character_id: Option<Uuid>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "owner_character_id")]
    pub owner: BelongsTo<Character>,
}

impl Item {
    pub fn template_key(&self) -> ItemTemplateId {
        ItemTemplateId::new(&self.template_id)
    }

    pub fn quantity_u32(&self) -> u32 {
        self.quantity.max(0) as u32
    }

    pub fn to_core(&self) -> ItemInstance {
        ItemInstance {
            id: ItemInstanceId(self.id),
            template_id: self.template_key(),
            owner_character_id: CharacterId(self.owner_character_id),
            container: self.container.into(),
            equip_slot: self.equip_slot.map(Into::into),
            slot_index: self.slot_index.max(0) as u16,
            quantity: self.quantity_u32(),
            bind_state: self.bind_state.into(),
            tradeable_until: self.tradeable_until.map(to_chrono),
            eligible_party_ids: self.eligible_party_ids.iter().copied().map(CharacterId).collect(),
            crafted_by_character_id: self.crafted_by_character_id.map(CharacterId),
        }
    }

    pub fn effective_bind_state(&self) -> BindState {
        items::effective_bind_state(self.bind_state.into(), self.tradeable_until.map(to_chrono), rpg_now()).into()
    }
}

/// The application clock as chrono, so tests that travel in time move rpg-core rules too.
pub fn rpg_now() -> DateTime<Utc> {
    to_chrono(laravel::now().timestamp())
}

pub fn to_chrono(timestamp: Timestamp) -> DateTime<Utc> {
    DateTime::from_timestamp_micros(timestamp.as_microsecond()).unwrap_or_default()
}

pub fn from_chrono(at: DateTime<Utc>) -> Timestamp {
    Timestamp::from_microsecond(at.timestamp_micros()).unwrap_or(Timestamp::UNIX_EPOCH)
}

impl From<Container> for ContainerKind {
    fn from(container: Container) -> Self {
        match container {
            Container::Equipped => Self::Equipped,
            Container::Backpack => Self::Backpack,
            Container::Bank => Self::Bank,
            Container::Escrow => Self::Escrow,
        }
    }
}

impl From<ContainerKind> for Container {
    fn from(container: ContainerKind) -> Self {
        match container {
            ContainerKind::Equipped => Self::Equipped,
            ContainerKind::Backpack => Self::Backpack,
            ContainerKind::Bank => Self::Bank,
            ContainerKind::Escrow => Self::Escrow,
        }
    }
}

impl From<Slot> for EquipSlot {
    fn from(slot: Slot) -> Self {
        match slot {
            Slot::Weapon => Self::Weapon,
            Slot::Offhand => Self::Offhand,
            Slot::Helm => Self::Helm,
            Slot::Chest => Self::Chest,
            Slot::Boots => Self::Boots,
            Slot::Amulet => Self::Amulet,
            Slot::Ring1 => Self::Ring1,
            Slot::Ring2 => Self::Ring2,
        }
    }
}

impl From<EquipSlot> for Slot {
    fn from(slot: EquipSlot) -> Self {
        match slot {
            EquipSlot::Weapon => Self::Weapon,
            EquipSlot::Offhand => Self::Offhand,
            EquipSlot::Helm => Self::Helm,
            EquipSlot::Chest => Self::Chest,
            EquipSlot::Boots => Self::Boots,
            EquipSlot::Amulet => Self::Amulet,
            EquipSlot::Ring1 => Self::Ring1,
            EquipSlot::Ring2 => Self::Ring2,
        }
    }
}

impl From<BindState> for items::BindState {
    fn from(state: BindState) -> Self {
        match state {
            BindState::Unbound => Self::Unbound,
            BindState::PartyWindow => Self::PartyWindow,
            BindState::Soulbound => Self::Soulbound,
        }
    }
}

impl From<items::BindState> for BindState {
    fn from(state: items::BindState) -> Self {
        match state {
            items::BindState::Unbound => Self::Unbound,
            items::BindState::PartyWindow => Self::PartyWindow,
            items::BindState::Soulbound => Self::Soulbound,
        }
    }
}

#[factory(Item)]
pub struct ItemFactory;

impl ItemFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<Item> {
        create!(Item {
            owner: Character::factory(),
            template_id: "mat_adamantium_ingot",
            container: Container::Backpack,
            bind_state: BindState::Unbound,
        })
    }

    pub fn template(self, template_id: impl Into<String>) -> Self {
        let template_id = template_id.into();
        self.state(move |item, _| item.template_id(&template_id))
    }

    pub fn quantity(self, quantity: i32) -> Self {
        self.state(move |item, _| item.quantity(quantity))
    }

    pub fn slot_index(self, slot_index: i16) -> Self {
        self.state(move |item, _| item.slot_index(slot_index))
    }

    pub fn in_bank(self) -> Self {
        self.state(|item, _| item.container(Container::Bank))
    }

    pub fn equipped(self, slot: Slot) -> Self {
        self.state(move |item, _| item.container(Container::Equipped).equip_slot(Some(slot)))
    }

    pub fn soulbound(self) -> Self {
        self.state(|item, _| item.bind_state(BindState::Soulbound))
    }

    pub fn party_window(self, until: Timestamp, eligible: Vec<Uuid>) -> Self {
        self.state(move |item, _| {
            item.bind_state(BindState::PartyWindow)
                .tradeable_until(Some(until))
                .eligible_party_ids(eligible.clone())
        })
    }
}
