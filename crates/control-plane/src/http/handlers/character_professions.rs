use laravel::http::Created;
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::actions::professions::{self, ProfessionSheet};
use crate::models::{Account, Character, CharacterPolicy, Profession};

#[laravel::input]
#[validate(authorize(CharacterPolicy::update, route))]
pub struct LearnProfession {
    pub profession: Profession,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    character: Character,
) -> laravel::Result<Json<ProfessionSheet>> {
    account.authorize(CharacterPolicy::view, &character).await?;

    Ok(Json(professions::sheet(character.id).await?))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    Valid(input): Valid<LearnProfession>,
) -> laravel::Result<Created<ProfessionSheet>> {
    let sheet = professions::learn(character.id, account.id, input.profession.into()).await?;

    Ok(Created(sheet))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params((character_id, profession)): Params<(Uuid, Profession)>,
) -> laravel::Result<Json<ProfessionSheet>> {
    Ok(Json(
        professions::forget(character_id, account.id, profession.into()).await?,
    ))
}
