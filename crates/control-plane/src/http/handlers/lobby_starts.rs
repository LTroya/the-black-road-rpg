use laravel::config::Section;
use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

use crate::actions::lobbies::{self, StartedLobbyPayload};
use crate::config::rpg::Rpg;
use crate::models::{Account, Lobby, LobbyPolicy};

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    lobby: Lobby,
    rpg_config: Section<Rpg>,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<StartedLobbyPayload>> {
    account.authorize(LobbyPolicy::start, &lobby).await?;

    let started = lobbies::start(lobby.id, &account, &rpg_config, &registry).await?;

    Ok(Json(started))
}
