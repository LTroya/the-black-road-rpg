use laravel::prelude::*;
use rpg_core::ids::ItemTemplateId;
use rpg_core::registry::GameRegistry;

use crate::actions::inventory::{self, Inventory};
use crate::actions::merchant;
use crate::models::{Account, Character, CharacterPolicy};

#[laravel::input]
#[validate(authorize(CharacterPolicy::update, route))]
pub struct StorePurchase {
    #[validate(required, max_length(128))]
    pub item_template_id: String,
    #[validate(min_value(1), max_value(100))]
    pub quantity: u32,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<StorePurchase>,
) -> laravel::Result<Json<Inventory>> {
    let item = ItemTemplateId::new(input.item_template_id);
    let character = merchant::buy(character.id, account.id, &item, input.quantity, &registry).await?;

    Ok(Json(inventory::load(&character, &registry).await?))
}
