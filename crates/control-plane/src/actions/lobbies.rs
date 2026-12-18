use laravel::db::{self, col, values};
use laravel::model::{create, joined, update};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use rpg_core::ids::{AccountId, CharacterId, ClassId, LobbyId};
use rpg_core::protocol::{JoinTokenClaims, RoomReport, RoomReportReply, sign_join_token};
use rpg_core::registry::GameRegistry;
use rpg_core::world::{
    LobbyMemberSnapshot, LobbyValidationError, validate_lobby_join, validate_lobby_start,
};
use serde::Serialize;

use crate::actions::characters::{CharacterSheet, lock_owned_character};
use crate::actions::{inventory, room_sync};
use crate::config::rpg::Rpg;
use crate::models::{Account, Character, Lobby, LobbyMember, LobbyStatus};

pub struct CreateLobbyParams {
    pub name: String,
    pub max_players: i16,
    pub classic_raid_mode: bool,
    pub allow_duplicate_classes: bool,
    pub dynamic_scaling: bool,
    pub character_id: Option<Uuid>,
}

#[derive(Serialize)]
pub struct LobbyMemberDetail {
    pub character_id: Uuid,
    pub account_id: Uuid,
    pub name: String,
    pub class_id: String,
    pub level: i16,
    pub is_ready: bool,
    pub joined_at: Timestamp,
}

#[derive(Serialize)]
pub struct LobbyDetail {
    #[serde(flatten)]
    pub lobby: Lobby,
    pub host_username: String,
    /// The host closed the lobby mid-match; it finishes closing once the game-server room ends.
    pub closing: bool,
    pub member_count: usize,
    pub members: Vec<LobbyMemberDetail>,
}

#[derive(Serialize)]
pub struct JoinTokenPayload {
    pub token: String,
    pub lobby_id: Uuid,
    pub character_id: Uuid,
    pub game_server_addr: String,
    pub expires_at: i64,
}

#[derive(Serialize)]
pub struct StartedLobbyPayload {
    pub lobby: LobbyDetail,
    pub party: Vec<CharacterSheet>,
    pub join_token: Option<JoinTokenPayload>,
}

pub async fn load_detail(lobby_id: Uuid) -> laravel::Result<LobbyDetail> {
    let lobby = Lobby::query()
        .with(Lobby::host)
        .find_or_fail(lobby_id)
        .await?;

    let host_username = lobby.host.username.clone();
    let joined = lobby
        .members()
        .joined()
        .query(|query| query.order_by(LobbyMember::joined_at.asc()).order_by(Character::id.asc()))
        .get()
        .await?;

    let members: Vec<LobbyMemberDetail> = joined
        .into_iter()
        .map(|member| LobbyMemberDetail {
            character_id: member.id,
            account_id: member.account_id,
            name: member.name.clone(),
            class_id: member.class_id.clone(),
            level: member.level,
            is_ready: member.join.is_ready,
            joined_at: member.join.joined_at,
        })
        .collect();

    Ok(LobbyDetail {
        closing: lobby.status == LobbyStatus::InProgress && lobby.close_requested_at.is_some(),
        member_count: members.len(),
        lobby,
        host_username,
        members,
    })
}

pub async fn create(host: &Account, params: CreateLobbyParams) -> laravel::Result<LobbyDetail> {
    let lobby_id = db::transaction(async |_| {
        let lobby = create!(Lobby {
            name: &params.name,
            host,
            max_players: params.max_players,
            classic_raid_mode: params.classic_raid_mode,
            allow_duplicate_classes: params.allow_duplicate_classes,
            dynamic_scaling: params.dynamic_scaling,
        })
        .await?;

        if let Some(character_id) = params.character_id {
            let character = lock_owned_character(character_id, host.id).await?;
            if character.is_in_active_lobby() {
                laravel::abort!(409, "Character is already locked in another active lobby.");
            }

            lobby
                .members()
                .attach((&character, joined!(LobbyMember { is_ready: true })))
                .await?;
        }

        Ok(lobby.id)
    })
    .await?;

    load_detail(lobby_id).await
}

pub async fn join(
    lobby_id: Uuid,
    account: &Account,
    character_id: Uuid,
) -> laravel::Result<LobbyDetail> {
    db::transaction(async |_| {
        let lobby = lock_lobby(lobby_id).await?;
        let character = lock_owned_character(character_id, account.id).await?;
        let snapshots = load_member_snapshots(&lobby).await?;

        if let Err(error) = validate_lobby_join(
            lobby.status.into(),
            &lobby.config(),
            &snapshots,
            AccountId(account.id),
            CharacterId(character.id),
            &ClassId::new(&character.class_id),
            character.active_lobby_rpg_id(),
        ) {
            return Err(lobby_conflict(error));
        }

        lobby
            .members()
            .attach((&character, joined!(LobbyMember { is_ready: false })))
            .await?;

        Ok(())
    })
    .await?;

    load_detail(lobby_id).await
}

pub async fn set_ready(
    lobby_id: Uuid,
    account: &Account,
    character_id: Uuid,
    is_ready: bool,
) -> laravel::Result<LobbyDetail> {
    db::transaction(async |_| {
        let lobby = lock_lobby(lobby_id).await?;
        if lobby.status != LobbyStatus::Open {
            laravel::abort!(409, "Lobby is not open for ready state changes.");
        }

        let character = Character::find_or_fail(character_id).await?;
        if character.account_id != account.id {
            laravel::abort!(404);
        }

        let is_member = lobby
            .members()
            .query()
            .filter(Character::id.eq(character.id))
            .exists()
            .await?;
        if !is_member {
            laravel::abort!(404);
        }

        lobby
            .members()
            .update_join_row(&character, joined!(LobbyMember { is_ready }))
            .await?;

        Ok(())
    })
    .await?;

    load_detail(lobby_id).await
}

pub async fn leave(
    lobby_id: Uuid,
    actor: &Account,
    character_id: Uuid,
) -> laravel::Result<LobbyDetail> {
    db::transaction(async |_| {
        let lobby = lock_lobby(lobby_id).await?;
        if lobby.status != LobbyStatus::Open {
            laravel::abort!(409, "Cannot leave a locked or closed lobby.");
        }

        let character = Character::find_or_fail(character_id).await?;
        if character.account_id != actor.id && lobby.host_account_id != actor.id {
            laravel::abort!(403, "Only the character owner or lobby host can remove this member.");
        }

        let detached = lobby.members().detach(&character).await?;
        if detached == 0 {
            laravel::abort!(404);
        }

        Ok(())
    })
    .await?;

    load_detail(lobby_id).await
}

pub async fn start(
    lobby_id: Uuid,
    host: &Account,
    rpg_config: &Rpg,
    registry: &GameRegistry,
) -> laravel::Result<StartedLobbyPayload> {
    let (party_characters, game_server_addr, host_character_id) = db::transaction(async |_| {
        let mut lobby = lock_lobby(lobby_id).await?;
        if lobby.host_account_id != host.id {
            laravel::abort!(403, "Only the lobby host can start the match.");
        }

        let joined = lobby
            .members()
            .joined()
            .query(|query| query.order_by(Character::id.asc()))
            .get()
            .await?;

        let member_ids: Vec<Uuid> = joined.iter().map(|m| m.id).collect();
        if !member_ids.is_empty() {
            // Lock every participating character in deterministic UUID order to avoid deadlocks...
            db::table("characters")
                .filter(col("id").is_in(&member_ids))
                .order_by(col("id").asc())
                .lock_for_update()
                .pluck::<Uuid>("id")
                .await?;
        }

        let locked_characters = if member_ids.is_empty() {
            Vec::new()
        } else {
            Character::query()
                .filter(Character::id.is_in(&member_ids))
                .order_by(Character::id.asc())
                .get()
                .await?
        };

        if locked_characters.iter().any(Character::is_in_active_lobby) {
            laravel::abort!(
                409,
                "One or more party members are already locked in another active lobby."
            );
        }

        let snapshots: Vec<LobbyMemberSnapshot> = joined
            .iter()
            .map(|member| LobbyMemberSnapshot {
                account_id: AccountId(member.account_id),
                character_id: CharacterId(member.id),
                class_id: ClassId::new(&member.class_id),
                is_ready: member.join.is_ready,
            })
            .collect();

        if let Err(error) = validate_lobby_start(lobby.status.into(), &snapshots) {
            return Err(lobby_conflict(error));
        }

        let game_server_addr = rpg_config.resolved_game_server_addr();
        update!(lobby {
            status: LobbyStatus::InProgress,
            started_at: laravel::now(),
            game_server_addr: Some(game_server_addr.clone()),
        })
        .await?;

        db::table("characters")
            .filter(col("id").is_in(&member_ids))
            .update(values! { active_lobby_id: lobby.id })
            .await?;

        let refreshed_party = Character::query()
            .filter(Character::id.is_in(&member_ids))
            .order_by(Character::id.asc())
            .get()
            .await?;

        let host_character_id = refreshed_party
            .iter()
            .find(|c| c.account_id == host.id)
            .map(|c| c.id);

        Ok((refreshed_party, game_server_addr, host_character_id))
    })
    .await?;

    let lobby = load_detail(lobby_id).await?;
    let party = party_characters
        .into_iter()
        .map(|character| CharacterSheet::from_character(character, registry))
        .collect();

    let join_token = match host_character_id {
        Some(character_id) => Some(build_join_token(
            lobby_id,
            host.id,
            character_id,
            game_server_addr,
            rpg_config,
            registry,
        )
        .await?),
        None => None,
    };

    Ok(StartedLobbyPayload {
        lobby,
        party,
        join_token,
    })
}

pub async fn issue_join_token(
    lobby_id: Uuid,
    account: &Account,
    rpg_config: &Rpg,
    registry: &GameRegistry,
) -> laravel::Result<JoinTokenPayload> {
    let lobby = Lobby::find_or_fail(lobby_id).await?;
    if lobby.status != LobbyStatus::InProgress {
        laravel::abort!(409, "Join tokens are only issued for in-progress lobbies.");
    }
    if lobby.close_requested_at.is_some() {
        laravel::abort!(409, "This lobby is closing.");
    }

    let Some(character) = lobby
        .members()
        .query()
        .filter(Character::account_id.eq(account.id))
        .first()
        .await?
    else {
        laravel::abort!(403, "You are not a member of this locked lobby.");
    };

    let game_server_addr = lobby
        .game_server_addr
        .unwrap_or_else(|| rpg_config.resolved_game_server_addr());

    build_join_token(
        lobby.id,
        account.id,
        character.id,
        game_server_addr,
        rpg_config,
        registry,
    )
    .await
}

/// A room heartbeat older than this means no game server is running the lobby any more. Rooms
/// report every 5 s, so a slow control plane misses many heartbeats before a live room looks dead.
const ROOM_LIVENESS_SECS: i64 = 60;

fn room_is_live(lobby: &Lobby) -> bool {
    lobby
        .room_seen_at
        .is_some_and(|seen| laravel::now().timestamp().as_second() - seen.as_second() <= ROOM_LIVENESS_SECS)
}

/// Closing a lobby whose match is still running would free its heroes while the game server keeps
/// spending their potions and stones, so the room is asked to end first; its `ended` report (queued
/// behind its last loot) or a silent room finishes the close.
pub async fn close(lobby_id: Uuid, host: &Account) -> laravel::Result<LobbyDetail> {
    db::transaction(async |_| {
        let mut lobby = lock_lobby(lobby_id).await?;
        if lobby.host_account_id != host.id {
            laravel::abort!(403, "Only the lobby host can close this lobby.");
        }

        if lobby.status == LobbyStatus::InProgress && room_is_live(&lobby) {
            if lobby.close_requested_at.is_none() {
                update!(lobby {
                    close_requested_at: Some(laravel::now()),
                })
                .await?;
            }
            return Ok(());
        }

        finish_close(&mut lobby).await
    })
    .await?;

    load_detail(lobby_id).await
}

/// Finishes every close whose room went silent (game server down, `ended` report lost): nothing
/// else would ever release those heroes. Runs before each authenticated API request, so a player
/// never acts on a lock that should already be gone.
pub async fn finish_stale_closes() -> laravel::Result<()> {
    let closing = Lobby::query()
        .filter(Lobby::status.eq(LobbyStatus::InProgress) & Lobby::close_requested_at.is_not_null())
        .get()
        .await?;
    for lobby in closing.iter().filter(|lobby| !room_is_live(lobby)) {
        db::transaction(async |_| {
            let mut lobby = lock_lobby(lobby.id).await?;
            if lobby.status == LobbyStatus::InProgress && lobby.close_requested_at.is_some() && !room_is_live(&lobby) {
                tracing::warn!(lobby_id = %lobby.id, "Finishing the close of a lobby whose room went silent");
                finish_close(&mut lobby).await?;
            }
            Ok(())
        })
        .await?;
    }
    Ok(())
}

/// Records a game-server room heartbeat (or its end) and tells the room whether to wind down.
pub async fn record_room_report(report: RoomReport) -> laravel::Result<RoomReportReply> {
    db::transaction(async |_| {
        let mut lobby = lock_lobby(report.lobby_id.0).await?;

        if report.ended {
            if lobby.close_requested_at.is_some() && lobby.status != LobbyStatus::Closed {
                finish_close(&mut lobby).await?;
            } else if lobby.room_seen_at.is_some() {
                update!(lobby {
                    room_seen_at: None,
                })
                .await?;
            }
            return Ok(RoomReportReply::default());
        }

        if lobby.status != LobbyStatus::InProgress {
            return Ok(RoomReportReply {
                close: true,
                ..RoomReportReply::default()
            });
        }

        update!(lobby {
            room_seen_at: Some(laravel::now()),
        })
        .await?;

        let changes = room_sync::changes_after(lobby.id, &report.synced).await?;
        Ok(RoomReportReply {
            close: lobby.close_requested_at.is_some(),
            changes,
        })
    })
    .await
}

async fn finish_close(lobby: &mut Lobby) -> laravel::Result<()> {
    let member_ids: Vec<Uuid> = lobby
        .members()
        .query()
        .order_by(Character::id.asc())
        .pluck(Character::id)
        .await?;

    if !member_ids.is_empty() {
        db::table("characters")
            .filter(col("id").is_in(&member_ids))
            .order_by(col("id").asc())
            .lock_for_update()
            .pluck::<Uuid>("id")
            .await?;

        db::table("characters")
            .filter(col("id").is_in(&member_ids) & col("active_lobby_id").eq(lobby.id))
            .update(values! { active_lobby_id: None::<Uuid> })
            .await?;
    }

    if lobby.status != LobbyStatus::Closed {
        update!(lobby {
            status: LobbyStatus::Closed,
            room_seen_at: None,
        })
        .await?;
    }

    Ok(())
}

async fn build_join_token(
    lobby_id: Uuid,
    account_id: Uuid,
    character_id: Uuid,
    game_server_addr: String,
    rpg_config: &Rpg,
    registry: &GameRegistry,
) -> laravel::Result<JoinTokenPayload> {
    // Under the row lock no town action is half-committed, so the loadout and its `sync_head`
    // describe the same moment.
    let loadout = db::transaction(async |_| {
        let character = inventory::lock_characters(&[character_id]).await?.remove(0);
        inventory::loadout(&character, registry).await
    })
    .await?;
    let lobby_config = Lobby::find_or_fail(lobby_id).await?.config();
    let issued_at = laravel::now().timestamp().as_second();
    let expires_at = issued_at + rpg_config.resolved_join_token_ttl_secs();
    let claims = JoinTokenClaims {
        lobby_id: LobbyId(lobby_id),
        account_id: AccountId(account_id),
        character_id: CharacterId(character_id),
        game_server_addr: game_server_addr.clone(),
        issued_at,
        expires_at,
        token_id: laravel::str::uuid7(),
        loadout: Some(loadout),
        lobby_config: Some(lobby_config),
    };

    let token = sign_join_token(&claims, &rpg_config.resolved_join_token_secret())?;

    Ok(JoinTokenPayload {
        token,
        lobby_id,
        character_id,
        game_server_addr,
        expires_at,
    })
}

async fn lock_lobby(lobby_id: Uuid) -> laravel::Result<Lobby> {
    let exists = db::table("lobbies")
        .filter(col("id").eq(lobby_id))
        .lock_for_update()
        .exists()
        .await?;

    if !exists {
        laravel::abort!(404);
    }

    Lobby::find_or_fail(lobby_id).await
}

async fn load_member_snapshots(lobby: &Lobby) -> laravel::Result<Vec<LobbyMemberSnapshot>> {
    let joined = lobby.members().joined().get().await?;

    Ok(joined
        .into_iter()
        .map(|member| LobbyMemberSnapshot {
            account_id: AccountId(member.account_id),
            character_id: CharacterId(member.id),
            class_id: ClassId::new(&member.class_id),
            is_ready: member.join.is_ready,
        })
        .collect())
}

fn lobby_conflict(error: LobbyValidationError) -> laravel::Error {
    laravel::abort_with(409, error.to_string())
}
