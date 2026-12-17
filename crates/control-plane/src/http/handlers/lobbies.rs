use laravel::http::Created;
use laravel::prelude::*;
use laravel::str::Uuid;
use serde::Serialize;

use crate::actions::lobbies::{self, CreateLobbyParams, LobbyDetail};
use crate::models::{Account, Lobby, LobbyPolicy, LobbyStatus};

#[laravel::query]
pub struct LobbyFilters {
    pub status: Option<LobbyStatus>,
}

#[laravel::input]
#[validate(authenticated)]
pub struct StoreLobby {
    #[validate(required, min_length(3), max_length(64))]
    pub name: String,
    #[serde(default = "default_max_players")]
    #[validate(min_value(1), max_value(8))]
    pub max_players: i16,
    #[serde(default)]
    pub classic_raid_mode: bool,
    #[serde(default = "default_true")]
    pub allow_duplicate_classes: bool,
    #[serde(default = "default_true")]
    pub dynamic_scaling: bool,
    pub character_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct LobbySummary {
    #[serde(flatten)]
    pub lobby: Lobby,
    pub host_username: String,
    pub member_count: u64,
}

fn default_max_players() -> i16 {
    8
}

fn default_true() -> bool {
    true
}

pub async fn index(Query(filters): Query<LobbyFilters>) -> laravel::Result<Json<Vec<LobbySummary>>> {
    let status = filters.status.unwrap_or(LobbyStatus::Open);

    let lobbies = Lobby::query()
        .filter(Lobby::status.eq(status))
        .with(Lobby::host)
        .with_count(Lobby::members)
        .order_by(Lobby::created_at.desc())
        .order_by(Lobby::id.desc())
        .get()
        .await?;

    let summaries = lobbies
        .into_iter()
        .map(|lobby| {
            let host_username = lobby.host.username.clone();
            let member_count = lobby.members.count();
            LobbySummary {
                lobby,
                host_username,
                member_count,
            }
        })
        .collect();

    Ok(Json(summaries))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    Valid(input): Valid<StoreLobby>,
) -> laravel::Result<Created<LobbyDetail>> {
    let detail = lobbies::create(
        &account,
        CreateLobbyParams {
            name: input.name,
            max_players: input.max_players,
            classic_raid_mode: input.classic_raid_mode,
            allow_duplicate_classes: input.allow_duplicate_classes,
            dynamic_scaling: input.dynamic_scaling,
            character_id: input.character_id,
        },
    )
    .await?;

    Ok(Created(detail))
}

pub async fn show(lobby: Lobby) -> laravel::Result<Json<LobbyDetail>> {
    let detail = lobbies::load_detail(lobby.id).await?;

    Ok(Json(detail))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    lobby: Lobby,
) -> laravel::Result<Json<LobbyDetail>> {
    account.authorize(LobbyPolicy::close, &lobby).await?;

    let detail = lobbies::close(lobby.id, &account).await?;

    Ok(Json(detail))
}
