use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

use crate::actions::inventory::{self, Inventory};
use crate::models::{Account, Character, CharacterPolicy};

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<Inventory>> {
    account.authorize(CharacterPolicy::view, &character).await?;

    Ok(Json(inventory::load(&character, &registry).await?))
}
