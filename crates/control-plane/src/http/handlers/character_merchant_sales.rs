use laravel::prelude::*;
use laravel::str::Uuid;
use rpg_core::registry::GameRegistry;

use crate::actions::inventory::{self, Inventory};
use crate::actions::merchant;
use crate::models::{Account, Character, CharacterPolicy};

#[laravel::input]
#[validate(authorize(CharacterPolicy::update, route))]
pub struct StoreSale {
    pub item_id: Uuid,
    #[validate(min_value(1), max_value(10_000))]
    pub quantity: u32,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<StoreSale>,
) -> laravel::Result<Json<Inventory>> {
    let character = merchant::sell(character.id, account.id, input.item_id, input.quantity, &registry).await?;

    Ok(Json(inventory::load(&character, &registry).await?))
}
