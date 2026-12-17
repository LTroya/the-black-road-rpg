use laravel::http::Created;
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::actions::lobbies::{self, LobbyDetail};
use crate::models::{Account, Character, Lobby};

#[laravel::input]
#[validate(authenticated)]
pub struct JoinLobby {
    pub character_id: Uuid,
}

#[laravel::input]
#[validate(authenticated)]
pub struct UpdateLobbyMember {
    pub is_ready: bool,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    lobby: Lobby,
    Valid(input): Valid<JoinLobby>,
) -> laravel::Result<Created<LobbyDetail>> {
    let detail = lobbies::join(lobby.id, &account, input.character_id).await?;

    Ok(Created(detail))
}

pub async fn update(
    Authenticated(account): Authenticated<Account>,
    lobby: Lobby,
    character: Character,
    Valid(input): Valid<UpdateLobbyMember>,
) -> laravel::Result<Json<LobbyDetail>> {
    let detail = lobbies::set_ready(lobby.id, &account, character.id, input.is_ready).await?;

    Ok(Json(detail))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    lobby: Lobby,
    character: Character,
) -> laravel::Result<Json<LobbyDetail>> {
    let detail = lobbies::leave(lobby.id, &account, character.id).await?;

    Ok(Json(detail))
}
