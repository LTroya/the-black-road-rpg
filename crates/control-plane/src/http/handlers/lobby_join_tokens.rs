use laravel::config::Section;
use laravel::prelude::*;

use rpg_core::registry::GameRegistry;

use crate::actions::lobbies::{self, JoinTokenPayload};
use crate::config::rpg::Rpg;
use crate::models::{Account, Lobby};

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    lobby: Lobby,
    rpg_config: Section<Rpg>,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<JoinTokenPayload>> {
    let payload = lobbies::issue_join_token(lobby.id, &account, &rpg_config, &registry).await?;

    Ok(Json(payload))
}
