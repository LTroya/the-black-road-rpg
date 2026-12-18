use laravel::prelude::*;
use laravel::str::Uuid;
use rpg_core::registry::GameRegistry;

use crate::actions::inventory::{self, Inventory};
use crate::models::{Account, Character, CharacterPolicy, Slot};

#[laravel::input]
#[validate(authorize(CharacterPolicy::update, route))]
pub struct EquipItem {
    pub item_id: Uuid,
    pub slot: Option<Slot>,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<EquipItem>,
) -> laravel::Result<Json<Inventory>> {
    let character = inventory::equip(character.id, account.id, input.item_id, input.slot, &registry).await?;

    Ok(Json(inventory::load(&character, &registry).await?))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params((character_id, slot)): Params<(Uuid, Slot)>,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<Inventory>> {
    let character = inventory::unequip(character_id, account.id, slot, &registry).await?;

    Ok(Json(inventory::load(&character, &registry).await?))
}
