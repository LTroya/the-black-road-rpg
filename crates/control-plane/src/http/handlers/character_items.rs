use laravel::http::NoContent;
use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

use crate::actions::inventory::{self, Inventory};
use crate::models::{Account, Character, CharacterPolicy, Container, Item};

#[laravel::input]
#[validate(authorize(CharacterPolicy::update, route))]
pub struct MoveItem {
    #[validate(one_of([Container::Backpack, Container::Bank]))]
    pub container: Container,
    #[validate(min_value(0))]
    pub slot_index: Option<i16>,
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    item: Item,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<MoveItem>,
) -> laravel::Result<Json<Inventory>> {
    let character = inventory::move_item(character.id, account.id, item.id, input.container, input.slot_index, &registry).await?;

    Ok(Json(inventory::load(&character, &registry).await?))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    item: Item,
    registry: Inject<GameRegistry>,
) -> laravel::Result<NoContent> {
    account.authorize(CharacterPolicy::update, &character).await?;

    inventory::destroy(character.id, account.id, item.id, &registry).await?;

    Ok(NoContent)
}
