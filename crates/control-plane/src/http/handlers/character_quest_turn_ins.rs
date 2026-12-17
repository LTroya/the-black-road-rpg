use laravel::prelude::*;
use laravel::str::Uuid;
use rpg_core::registry::GameRegistry;

use crate::actions::quests::{self, TurnInReceipt};
use crate::models::Account;

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Params((character_id, quest_id)): Params<(Uuid, String)>,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<TurnInReceipt>> {
    Ok(Json(
        quests::turn_in(character_id, account.id, &quest_id, &registry).await?,
    ))
}
