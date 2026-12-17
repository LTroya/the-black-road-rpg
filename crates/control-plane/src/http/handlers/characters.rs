use laravel::http::{Created, NoContent};
use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

use crate::actions::characters::{self, CharacterSheet};
use crate::models::{Account, Character, CharacterPolicy};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreCharacter {
    #[validate(
        bail,
        required,
        min_length(3),
        max_length(24),
        alpha_dash,
        unique(Character::name)
    )]
    pub name: String,
    #[validate(required, max_length(64))]
    pub class_id: String,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<Vec<CharacterSheet>>> {
    let characters = Character::query()
        .filter(Character::account_id.eq(account.id))
        .order_by(Character::created_at.asc())
        .order_by(Character::id.asc())
        .get()
        .await?;

    let sheets = characters
        .into_iter()
        .map(|character| CharacterSheet::from_character(character, &registry))
        .collect();

    Ok(Json(sheets))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<StoreCharacter>,
) -> laravel::Result<Created<CharacterSheet>> {
    let character = characters::create(&account, &input.name, &input.class_id, &registry).await?;

    Ok(Created(CharacterSheet::from_character(character, &registry)))
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<CharacterSheet>> {
    account.authorize(CharacterPolicy::view, &character).await?;

    Ok(Json(CharacterSheet::from_character(character, &registry)))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    character: Character,
) -> laravel::Result<NoContent> {
    account.authorize(CharacterPolicy::delete, &character).await?;

    characters::delete(character.id, account.id).await?;

    Ok(NoContent)
}
