use laravel::prelude::*;
use rpg_core::registry::GameRegistry;
use rpg_core::stats::PrimaryStats;

use crate::actions::characters::{self, CharacterSheet};
use crate::models::{Account, Character, CharacterPolicy};

#[laravel::input]
#[validate(authorize(CharacterPolicy::update, route))]
pub struct AllocateStats {
    #[serde(default)]
    pub strength: u32,
    #[serde(default)]
    pub agility: u32,
    #[serde(default)]
    pub intelligence: u32,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<AllocateStats>,
) -> laravel::Result<Json<CharacterSheet>> {
    let delta = PrimaryStats {
        strength: input.strength,
        agility: input.agility,
        intelligence: input.intelligence,
    };

    let updated = characters::allocate_stats(character.id, account.id, delta).await?;

    Ok(Json(CharacterSheet::from_character(updated, &registry)))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<CharacterSheet>> {
    account.authorize(CharacterPolicy::update, &character).await?;

    let updated = characters::respec_stats(character.id, account.id, &registry).await?;

    Ok(Json(CharacterSheet::from_character(updated, &registry)))
}
