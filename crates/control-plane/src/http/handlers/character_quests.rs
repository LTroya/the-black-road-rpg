use laravel::http::Created;
use laravel::prelude::*;
use laravel::str::Uuid;
use rpg_core::registry::GameRegistry;

use crate::actions::quests::{self, QuestLog};
use crate::models::{Account, Character, CharacterPolicy};

#[laravel::input]
#[validate(authorize(CharacterPolicy::update, route))]
pub struct AcceptQuest {
    #[validate(required, max_length(64))]
    pub quest_id: String,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<QuestLog>> {
    account.authorize(CharacterPolicy::view, &character).await?;

    Ok(Json(quests::log(&character, &registry).await?))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    character: Character,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<AcceptQuest>,
) -> laravel::Result<Created<QuestLog>> {
    let log = quests::accept(character.id, account.id, &input.quest_id, &registry).await?;

    Ok(Created(log))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    Params((character_id, quest_id)): Params<(Uuid, String)>,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<QuestLog>> {
    Ok(Json(
        quests::abandon(character_id, account.id, &quest_id, &registry).await?,
    ))
}
