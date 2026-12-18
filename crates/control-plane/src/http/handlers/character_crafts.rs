use laravel::http::Created;
use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

use crate::actions::crafting::{self, CraftResult};
use crate::models::{Account, Character, CharacterPolicy};

#[laravel::input]
#[validate(authorize(CharacterPolicy::update, route))]
pub struct StoreCraft {
    #[validate(required, max_length(128))]
    pub recipe_id: String,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<StoreCraft>,
) -> laravel::Result<Created<CraftResult>> {
    let result = crafting::craft(character.id, account.id, &input.recipe_id, &registry).await?;

    Ok(Created(result))
}
