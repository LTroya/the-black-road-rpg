use laravel::auth::policy;
use laravel::model::{
    BelongsTo, BelongsToMany, Faker, IntoCreate, create, factory, join_row, model,
};
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use rpg_core::world::{LobbyConfig, LobbyStatus as RpgLobbyStatus};
use serde::{Deserialize, Serialize};

use crate::models::{Account, Character};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum LobbyStatus {
    Open,
    InProgress,
    Closed,
}

impl From<LobbyStatus> for RpgLobbyStatus {
    fn from(status: LobbyStatus) -> Self {
        match status {
            LobbyStatus::Open => Self::Open,
            LobbyStatus::InProgress => Self::InProgress,
            LobbyStatus::Closed => Self::Closed,
        }
    }
}

#[join_row(table = "lobby_members")]
pub struct LobbyMember {
    #[default]
    pub is_ready: bool,
    #[default]
    pub joined_at: Timestamp,
}

#[model]
pub struct Lobby {
    pub id: Uuid,
    pub name: String,
    pub host_account_id: Uuid,
    #[default]
    pub status: LobbyStatus,
    #[default]
    pub max_players: i16,
    #[default]
    pub classic_raid_mode: bool,
    #[default]
    pub allow_duplicate_classes: bool,
    #[default]
    pub dynamic_scaling: bool,
    pub game_server_addr: Option<String>,
    pub started_at: Option<Timestamp>,
    /// Last heartbeat from the game-server room running this lobby; `None` once that room ended.
    pub room_seen_at: Option<Timestamp>,
    /// The host closed the lobby while its room was live: heroes stay locked until the room ends.
    pub close_requested_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to(foreign_key = "host_account_id")]
    pub host: BelongsTo<Account>,
    #[belongs_to_many(
        foreign_join_key = "lobby_id",
        related_join_key = "character_id"
    )]
    pub members: BelongsToMany<Character, LobbyMember>,
}

impl Lobby {
    pub fn config(&self) -> LobbyConfig {
        LobbyConfig {
            max_players: self.max_players.clamp(1, 8) as u8,
            classic_raid_mode: self.classic_raid_mode,
            allow_duplicate_classes: self.allow_duplicate_classes,
            dynamic_scaling: self.dynamic_scaling,
        }
    }
}

pub struct LobbyPolicy;

#[policy]
impl LobbyPolicy {
    pub fn update(account: &Account, lobby: &Lobby) -> bool {
        Self::is_host(account, lobby)
    }

    pub fn start(account: &Account, lobby: &Lobby) -> bool {
        Self::is_host(account, lobby)
    }

    pub fn close(account: &Account, lobby: &Lobby) -> bool {
        Self::is_host(account, lobby)
    }
}

impl LobbyPolicy {
    fn is_host(account: &Account, lobby: &Lobby) -> bool {
        account.id == lobby.host_account_id
    }
}

#[factory(Lobby)]
pub struct LobbyFactory;

impl LobbyFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Lobby> {
        create!(Lobby {
            name: format!("{}'s Raid", fake.first_name()),
            host: Account::factory(),
        })
    }

    pub fn in_progress(self) -> Self {
        self.state(|lobby, _| {
            lobby
                .status(LobbyStatus::InProgress)
                .started_at(laravel::now())
                .game_server_addr("ws://127.0.0.1:8100/ws")
        })
    }

    pub fn closed(self) -> Self {
        self.state(|lobby, _| lobby.status(LobbyStatus::Closed))
    }

    pub fn max_players(self, max_players: i16) -> Self {
        self.state(move |lobby, _| lobby.max_players(max_players))
    }

    pub fn no_duplicate_classes(self) -> Self {
        self.state(|lobby, _| lobby.allow_duplicate_classes(false))
    }

    pub fn classic_raid(self) -> Self {
        self.state(|lobby, _| lobby.classic_raid_mode(true).dynamic_scaling(false))
    }
}
