use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use rpg_core::ids::{CharacterId, EntityId, LobbyId, ZoneId};
use rpg_core::protocol::{ClientIntent, JoinTokenClaims, ServerMessage};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::StatAllocationError;
use rpg_core::world::LobbyConfig;
use serde::Serialize;
use thiserror::Error;
use tokio::sync::{mpsc, oneshot, Mutex, RwLock};
use tokio::time::{interval, MissedTickBehavior};
use uuid::Uuid;

use crate::client_link::{ClientLink, Gone};
use crate::config::ServerConfig;
use crate::loot_flush::{LootBatch, LootSink, RoomInbox};
use crate::sim::{PlayerJoin, RoomSim, SimError};

/// Stable room ID for the Milestone 1 shared sandbox room (used when `Hello.room_id` is `None`).
pub const SANDBOX_ROOM_ID: LobbyId = LobbyId(Uuid::nil());

type Clients = HashMap<EntityId, ClientLink>;
const MAX_ACTIVE_ROOMS: usize = 64;
/// Practice and map runs share this limit so guests cannot occupy lobby slots.
const MAX_PRIVATE_ROOMS: usize = 16;
const ROOM_CMD_CHANNEL_CAP: usize = 256;
/// A lobby room nobody has been connected to for this long ends (its loot is flushed first).
pub const ROOM_IDLE_SECS: f32 = 90.0;
/// How often a lobby room tells Layer 1 it is alive (and learns whether the host closed it).
pub const ROOM_HEARTBEAT_SECS: f32 = 5.0;
/// How long shutdown waits for the final loot deliveries.
const SHUTDOWN_FLUSH_WAIT: Duration = Duration::from_secs(20);
/// How long an ending room waits for a slow client's queue to take its goodbye.
const GOODBYE_SEND_WAIT: Duration = Duration::from_secs(2);

#[derive(Debug, Error)]
pub enum RoomError {
    #[error("{0}")]
    Sim(#[from] SimError),
    #[error("maximum active rooms limit reached ({max_rooms})")]
    TooManyRooms { max_rooms: usize },
    #[error("room actor is no longer running")]
    RoomClosed,
    #[error("the game server is restarting; enter the world again in a moment")]
    Stopping,
}

impl RoomError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::Sim(SimError::NotPlayground) => "not_playground",
            Self::Sim(SimError::PlaygroundRestricted) => "playground_restricted",
            Self::Sim(SimError::InvalidPlayground) => "invalid_playground",
            Self::Sim(SimError::UnknownZone(_)) => "unknown_zone",
            Self::Sim(SimError::UnknownClass(_)) => "unknown_class",
            Self::Sim(SimError::RoomFull { .. }) => "room_full",
            Self::Sim(SimError::DuplicateClassDisallowed(_)) => "duplicate_class_disallowed",
            Self::Sim(SimError::UnknownEntity(_)) => "unknown_entity",
            Self::Sim(SimError::InvalidPosition) => "invalid_position",
            Self::Sim(SimError::InvalidAttackTarget(_)) => "invalid_attack_target",
            Self::Sim(SimError::IntentNotImplemented(_)) => "not_implemented",
            Self::Sim(SimError::Cast(err)) => err.code(),
            Self::Sim(SimError::Travel(err)) => err.code(),
            Self::Sim(SimError::Awaken(err)) => err.code(),
            Self::Sim(SimError::Consumable(err)) => err.code(),
            Self::Sim(SimError::AlreadyInRoom) => "already_in_room",
            Self::Sim(SimError::Bag(err)) => err.code(),
            Self::Sim(SimError::Allocation(StatAllocationError::ZeroAllocation)) => "zero_allocation",
            Self::Sim(SimError::Allocation(StatAllocationError::InsufficientPoints { .. })) => {
                "no_stat_points"
            }
            Self::TooManyRooms { .. } => "too_many_rooms",
            Self::RoomClosed => "room_closed",
            Self::Stopping => "server_stopping",
        }
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct RoomSummary {
    pub room_id: LobbyId,
    pub zone_id: ZoneId,
    pub player_count: usize,
    pub max_players: u8,
    pub tick: u64,
    pub tick_rate_hz: u16,
}

#[derive(Debug)]
pub struct JoinAck {
    pub entity_id: EntityId,
    /// The guaranteed first message for this client.
    pub welcome: ServerMessage,
}

enum RoomCommand {
    Join {
        join: PlayerJoin,
        outbound_tx: mpsc::Sender<Arc<ServerMessage>>,
        reply_tx: oneshot::Sender<Result<JoinAck, RoomError>>,
    },
    Leave {
        entity_id: EntityId,
    },
    Intent {
        entity_id: EntityId,
        intent: ClientIntent,
    },
    Ping {
        entity_id: EntityId,
        client_time_ms: u64,
    },
    Summary {
        reply_tx: oneshot::Sender<RoomSummary>,
    },
    /// The server is stopping: send everyone home, hand over the loot and end.
    Shutdown {
        done_tx: oneshot::Sender<()>,
    },
}

/// Both kinds end with the guest socket. Only the playground has practice commands.
pub(crate) enum PrivateRoom {
    Playground,
    Map(ZoneId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RoomKind {
    Sandbox,
    Lobby,
    Private,
}

/// Async handle to a live 30 Hz room actor.
#[derive(Debug, Clone)]
pub struct RoomHandle {
    pub room_id: LobbyId,
    kind: RoomKind,
    cmd_tx: mpsc::Sender<RoomCommand>,
}

impl RoomHandle {
    pub async fn join(
        &self,
        join: PlayerJoin,
        outbound_tx: mpsc::Sender<Arc<ServerMessage>>,
    ) -> Result<JoinAck, RoomError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.cmd_tx
            .send(RoomCommand::Join {
                join,
                outbound_tx,
                reply_tx,
            })
            .await
            .map_err(|_| RoomError::RoomClosed)?;
        reply_rx.await.map_err(|_| RoomError::RoomClosed)?
    }

    pub async fn leave(&self, entity_id: EntityId) {
        let _ = self.cmd_tx.send(RoomCommand::Leave { entity_id }).await;
    }

    pub async fn send_intent(&self, entity_id: EntityId, intent: ClientIntent) -> Result<(), RoomError> {
        self.cmd_tx
            .send(RoomCommand::Intent { entity_id, intent })
            .await
            .map_err(|_| RoomError::RoomClosed)
    }

    pub async fn ping(&self, entity_id: EntityId, client_time_ms: u64) -> Result<(), RoomError> {
        self.cmd_tx
            .send(RoomCommand::Ping {
                entity_id,
                client_time_ms,
            })
            .await
            .map_err(|_| RoomError::RoomClosed)
    }

    /// Ends the room and waits until its loop has handed over its last loot.
    pub async fn shutdown(&self) {
        let (done_tx, done_rx) = oneshot::channel();
        if self.cmd_tx.send(RoomCommand::Shutdown { done_tx }).await.is_ok() {
            let _ = done_rx.await;
        }
    }

    pub fn is_running(&self) -> bool {
        !self.cmd_tx.is_closed()
    }

    pub async fn summary(&self) -> Result<RoomSummary, RoomError> {
        let (reply_tx, reply_rx) = oneshot::channel();
        self.cmd_tx
            .send(RoomCommand::Summary { reply_tx })
            .await
            .map_err(|_| RoomError::RoomClosed)?;
        reply_rx.await.map_err(|_| RoomError::RoomClosed)
    }
}

/// Manages active in-RAM 30 Hz lobby rooms.
pub struct RoomManager {
    registry: Arc<GameRegistry>,
    config: ServerConfig,
    loot_sink: Option<LootSink>,
    rooms: RwLock<HashMap<LobbyId, RoomHandle>>,
    /// Join tokens already spent (hero, token id, issued_at) until they expire: one connection per
    /// token, so a reconnect always carries a fresh loadout from Layer 1.
    used_tokens: Mutex<HashMap<(CharacterId, Uuid, i64), i64>>,
    /// Set once shutdown starts: no new rooms or joins while the last loot is being flushed.
    stopping: AtomicBool,
    /// Tokens issued before this process started may describe bags that were emptied since.
    booted_at: i64,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TokenUseError {
    #[error("this join token was already used; request a new one")]
    AlreadyUsed,
    #[error("this join token predates a game server restart; request a new one")]
    BeforeRestart,
}

impl RoomManager {
    pub fn new(registry: Arc<GameRegistry>, config: ServerConfig) -> Result<Arc<Self>, RoomError> {
        let loot_sink = crate::loot_flush::spawn(&config);
        let default_handle = spawn_room_actor(
            SANDBOX_ROOM_ID,
            config.default_zone.clone(),
            LobbyConfig::default(),
            Arc::clone(&registry),
            config.tick_rate_hz,
            None,
        )?;

        let mut map = HashMap::new();
        map.insert(SANDBOX_ROOM_ID, default_handle);

        Ok(Arc::new(Self {
            registry,
            config,
            loot_sink,
            rooms: RwLock::new(map),
            used_tokens: Mutex::new(HashMap::new()),
            stopping: AtomicBool::new(false),
            booted_at: unix_now(),
        }))
    }

    pub fn registry(&self) -> &Arc<GameRegistry> {
        &self.registry
    }

    pub fn config(&self) -> &ServerConfig {
        &self.config
    }

    /// Spends a verified join token: refused when it was used before or predates this process.
    pub async fn claim_token(&self, claims: &JoinTokenClaims) -> Result<(), TokenUseError> {
        if claims.issued_at < self.booted_at {
            return Err(TokenUseError::BeforeRestart);
        }
        let now = unix_now();
        let mut used = self.used_tokens.lock().await;
        used.retain(|_, expiry| *expiry >= now);
        if used.insert(token_key(claims), claims.expires_at).is_some() {
            return Err(TokenUseError::AlreadyUsed);
        }
        Ok(())
    }

    /// Gives a claimed token back when its hero never got in (room full, server stopping), so the
    /// player can retry with it.
    pub async fn release_token(&self, claims: &JoinTokenClaims) {
        self.used_tokens.lock().await.remove(&token_key(claims));
    }

    pub fn is_stopping(&self) -> bool {
        self.stopping.load(Ordering::Acquire)
    }

    /// Stops every room (their loot is queued for delivery) and waits for the flusher.
    pub async fn shutdown(&self) {
        if self.stopping.swap(true, Ordering::AcqRel) {
            return;
        }
        let handles: Vec<RoomHandle> = self.rooms.write().await.drain().map(|(_, h)| h).collect();
        for handle in handles {
            handle.shutdown().await;
        }
        if let Some(sink) = &self.loot_sink {
            sink.shutdown(SHUTDOWN_FLUSH_WAIT).await;
        }
    }

    /// Returns an existing room handle or spawns a new one. A lobby room adopts the signed
    /// `LobbyConfig` of the first join token that opens it (sandbox rooms use the defaults).
    pub async fn get_or_create_room(
        &self,
        room_id: LobbyId,
        lobby_config: Option<LobbyConfig>,
    ) -> Result<RoomHandle, RoomError> {
        if self.is_stopping() {
            return Err(RoomError::Stopping);
        }
        {
            let rooms = self.rooms.read().await;
            if let Some(handle) = rooms.get(&room_id).filter(|h| h.is_running() && h.kind != RoomKind::Private) {
                return Ok(handle.clone());
            }
        }

        let mut rooms = self.rooms.write().await;
        // `shutdown` drains the map under this lock: re-check so no room is born after it.
        if self.is_stopping() {
            return Err(RoomError::Stopping);
        }
        // Rooms end on their own (idle, lobby closed); forget their handles.
        rooms.retain(|_, handle| handle.is_running());
        if let Some(handle) = rooms.get(&room_id) {
            if handle.kind == RoomKind::Private {
                return Err(RoomError::RoomClosed);
            }
            return Ok(handle.clone());
        }
        if rooms.values().filter(|h| h.kind != RoomKind::Private).count() >= MAX_ACTIVE_ROOMS {
            return Err(RoomError::TooManyRooms {
                max_rooms: MAX_ACTIVE_ROOMS,
            });
        }

        let handle = spawn_room_actor(
            room_id,
            self.config.default_zone.clone(),
            lobby_config.unwrap_or_default(),
            Arc::clone(&self.registry),
            self.config.tick_rate_hz,
            self.loot_sink.clone(),
        )?;
        rooms.insert(room_id, handle.clone());
        Ok(handle)
    }

    /// A fresh, unaddressable room for exactly one guest socket. It never gets a loot sink.
    pub async fn open_playground(&self) -> Result<RoomHandle, RoomError> {
        self.open_private(PrivateRoom::Playground).await
    }

    pub(crate) async fn open_private(&self, request: PrivateRoom) -> Result<RoomHandle, RoomError> {
        let mut rooms = self.rooms.write().await;
        if self.is_stopping() {
            return Err(RoomError::Stopping);
        }
        rooms.retain(|_, handle| handle.is_running());
        if rooms.values().filter(|h| h.kind == RoomKind::Private).count() >= MAX_PRIVATE_ROOMS {
            return Err(RoomError::TooManyRooms { max_rooms: MAX_PRIVATE_ROOMS });
        }
        let id = LobbyId::new_v4();
        let seed = seed_from_lobby_id(id);
        let registry = Arc::clone(&self.registry);
        let sim = match request {
            PrivateRoom::Playground => RoomSim::new_playground(id, registry, seed)?,
            PrivateRoom::Map(zone_id) => RoomSim::open_zone(
                id,
                zone_id,
                LobbyConfig { max_players: 1, ..Default::default() },
                registry,
                seed,
                None,
            )?,
        };
        let handle = start_room(sim, RoomKind::Private, self.config.tick_rate_hz, None);
        rooms.insert(id, handle.clone());
        Ok(handle)
    }

    pub async fn list_rooms(&self) -> Vec<RoomSummary> {
        let handles: Vec<RoomHandle> = {
            let rooms = self.rooms.read().await;
            rooms.values().filter(|h| h.is_running()).cloned().collect()
        };

        let mut summaries = Vec::with_capacity(handles.len());
        for handle in handles {
            if let Ok(summary) = handle.summary().await {
                summaries.push(summary);
            }
        }
        summaries.sort_by_key(|s| s.room_id);
        summaries
    }
}

fn spawn_room_actor(
    room_id: LobbyId,
    zone_id: ZoneId,
    lobby_config: LobbyConfig,
    registry: Arc<GameRegistry>,
    tick_rate_hz: u16,
    loot_sink: Option<LootSink>,
) -> Result<RoomHandle, RoomError> {
    let seed = seed_from_lobby_id(room_id);
    let sim = RoomSim::new(room_id, zone_id, lobby_config, registry, seed)?;
    let kind = if room_id == SANDBOX_ROOM_ID { RoomKind::Sandbox } else { RoomKind::Lobby };
    Ok(start_room(sim, kind, tick_rate_hz, loot_sink))
}

fn start_room(sim: RoomSim, kind: RoomKind, tick_rate_hz: u16, loot_sink: Option<LootSink>) -> RoomHandle {
    let room_id = sim.room_id;
    let (cmd_tx, cmd_rx) = mpsc::channel(ROOM_CMD_CHANNEL_CAP);

    tokio::spawn(run_room_loop(sim, kind, tick_rate_hz, cmd_rx, loot_sink));

    RoomHandle { room_id, kind, cmd_tx }
}

fn seed_from_lobby_id(room_id: LobbyId) -> u64 {
    let bytes = room_id.0.as_bytes();
    let hi = u64::from_le_bytes(bytes[0..8].try_into().unwrap());
    let lo = u64::from_le_bytes(bytes[8..16].try_into().unwrap());
    hi ^ lo ^ 0x517C_C1B7_2722_0A95
}

async fn run_room_loop(
    mut sim: RoomSim,
    kind: RoomKind,
    tick_rate_hz: u16,
    mut cmd_rx: mpsc::Receiver<RoomCommand>,
    loot_sink: Option<LootSink>,
) {
    let dt_secs = 1.0 / (tick_rate_hz.max(1) as f32);
    let tick_duration = Duration::from_secs_f64(1.0 / (tick_rate_hz.max(1) as f64));
    let mut ticker = interval(tick_duration);
    ticker.set_missed_tick_behavior(MissedTickBehavior::Skip);

    let mut clients: Clients = HashMap::new();
    let home_zone = sim.zone_id.clone();
    // The shared sandbox reopens fresh (home zone, camps, dummy) whenever its last player leaves.
    let mut sandbox_visited = false;
    // Lobby rooms report to Layer 1, end when the host closes the lobby or when they sit empty.
    let is_private = kind == RoomKind::Private;
    let is_lobby = kind == RoomKind::Lobby;
    let inbox = Arc::new(RoomInbox::default());
    let mut since_heartbeat = ROOM_HEARTBEAT_SECS;
    let mut idle_secs = 0.0_f32;

    tracing::info!(
        room_id = %sim.room_id,
        zone_id = %sim.zone_id,
        tick_rate_hz,
        "Started 30 Hz room simulation loop"
    );

    loop {
        tokio::select! {
            biased;
            maybe_cmd = cmd_rx.recv() => {
                let Some(cmd) = maybe_cmd else {
                    tracing::info!(room_id = %sim.room_id, "Room command channel closed; stopping loop");
                    end_room(&mut sim, &mut clients, loot_sink.as_ref(), is_lobby, "server_stopping");
                    break;
                };
                if let RoomCommand::Shutdown { done_tx } = cmd {
                    end_room(&mut sim, &mut clients, loot_sink.as_ref(), is_lobby, "server_stopping");
                    let _ = done_tx.send(());
                    break;
                }
                let ends_if_empty = is_private && matches!(cmd, RoomCommand::Join { .. } | RoomCommand::Leave { .. });
                handle_room_command(&mut sim, tick_rate_hz, &mut clients, cmd);
                if ends_if_empty && clients.is_empty() {
                    break;
                }
            }
            _ = ticker.tick() => {
                if is_private && clients.is_empty() {
                    // A cancelled handshake or a dropped writer must release its slot too.
                    idle_secs += dt_secs;
                    if sandbox_visited || idle_secs >= 5.0 {
                        break;
                    }
                    continue;
                }
                let town_changes = inbox.take_changes();
                if !town_changes.is_empty() {
                    sim.apply_town_changes(town_changes);
                }
                let snapshot = sim.step(dt_secs);
                hand_over_loot(&mut sim, loot_sink.as_ref());
                if is_lobby {
                    if inbox.close.load(Ordering::Acquire) {
                        tracing::info!(room_id = %sim.room_id, "Lobby closed by its host; ending the room");
                        end_room(&mut sim, &mut clients, loot_sink.as_ref(), is_lobby, "lobby_closed");
                        break;
                    }
                    idle_secs = if clients.is_empty() { idle_secs + dt_secs } else { 0.0 };
                    if idle_secs >= ROOM_IDLE_SECS {
                        tracing::info!(room_id = %sim.room_id, "Lobby room sat empty; ending it");
                        end_room(&mut sim, &mut clients, loot_sink.as_ref(), is_lobby, "room_idle");
                        break;
                    }
                    since_heartbeat += dt_secs;
                    if since_heartbeat >= ROOM_HEARTBEAT_SECS
                        && let Some(sink) = &loot_sink
                    {
                        since_heartbeat = 0.0;
                        sink.heartbeat(
                            sim.room_id,
                            clients.len() as u32,
                            sim.sync_cursors(),
                            Arc::clone(&inbox),
                        );
                    }
                }
                // Always drained (even with nobody connected) so the queues never grow.
                let (spawned, despawned) = sim.take_lifecycle();
                if clients.is_empty() {
                    if kind == RoomKind::Sandbox
                        && std::mem::take(&mut sandbox_visited)
                        && let Err(err) = sim.reset_empty_room(home_zone.clone())
                    {
                        tracing::warn!(%err, "Could not reopen the empty sandbox in its home zone");
                    }
                    continue;
                }
                sandbox_visited = true;
                // Lifecycle first: a snapshot must never mention an entity the client has no
                // descriptor for (it would render as a placeholder).
                let lifecycle: Vec<Arc<ServerMessage>> = spawned
                    .into_iter()
                    .map(|entity| ServerMessage::EntitySpawned { entity })
                    .chain(despawned.into_iter().map(|entity_id| ServerMessage::EntityDespawned { entity_id }))
                    .map(Arc::new)
                    .collect();
                let shared = Arc::new(ServerMessage::Snapshot(snapshot));
                let ServerMessage::Snapshot(snapshot) = shared.as_ref() else { unreachable!() };
                let mut dropped = Vec::new();
                for (&entity_id, link) in clients.iter_mut() {
                    // A client that lost a state frame gets the whole world again instead
                    // (which already holds this tick's spawns and despawns).
                    let mut welcomed = false;
                    if link.needs_welcome() {
                        let welcome = || sim.welcome_for(entity_id, tick_rate_hz);
                        if link.send_welcome(welcome, dt_secs).is_err() {
                            dropped.push(entity_id);
                            continue;
                        }
                        welcomed = !link.needs_welcome();
                    }
                    let sent = lifecycle
                        .iter()
                        .filter(|_| !welcomed)
                        .try_for_each(|msg| link.send_state(Arc::clone(msg)))
                        .and_then(|()| link.send_snapshot(&shared, snapshot, dt_secs));
                    if sent.is_err() {
                        dropped.push(entity_id);
                    } else if link.gave_up() {
                        let room_id = sim.room_id;
                        tracing::warn!(%room_id, entity_id = entity_id.0, "Client fell too far behind; dropping it");
                        dropped.push(entity_id);
                    }
                }
                for entity_id in dropped {
                    remove_client(&mut sim, &mut clients, entity_id);
                }
            }
        }
    }
}

fn hand_over_loot(sim: &mut RoomSim, loot_sink: Option<&LootSink>) {
    let loot = sim.take_loot();
    if loot.is_empty() {
        return;
    }
    match loot_sink {
        Some(sink) => sink.send(LootBatch {
            room_id: sim.room_id,
            loot,
        }),
        None => tracing::warn!(room_id = %sim.room_id, drops = loot.len(), "No control-plane configured; personal loot not saved"),
    }
}

/// Sends every client home with `reason`, hands over the last loot and, for lobby rooms, queues
/// the `ended` report behind it.
fn end_room(
    sim: &mut RoomSim,
    clients: &mut Clients,
    loot_sink: Option<&LootSink>,
    is_lobby: bool,
    reason: &str,
) {
    let goodbye = Arc::new(ServerMessage::Error {
        code: reason.to_owned(),
        message: match reason {
            "lobby_closed" => "The host closed the lobby; the match is over.".to_owned(),
            "server_stopping" => "The game server is restarting; enter the world again in a moment.".to_owned(),
            _ => "The match room closed.".to_owned(),
        },
    });
    // A slow client's queue may be full of snapshots: wait (briefly) for room rather than drop
    // the goodbye. Each task owns the last sender, so the socket closes right after it.
    for (id, link) in clients.drain() {
        let tx = link.into_sender();
        let goodbye = Arc::clone(&goodbye);
        tokio::spawn(async move {
            let _ = tokio::time::timeout(GOODBYE_SEND_WAIT, tx.send(goodbye)).await;
        });
        sim.despawn_entity(id);
    }
    hand_over_loot(sim, loot_sink);
    if is_lobby && let Some(sink) = loot_sink {
        sink.ended(sim.room_id);
    }
}

fn token_key(claims: &JoinTokenClaims) -> (CharacterId, Uuid, i64) {
    (claims.character_id, claims.token_id, claims.issued_at)
}

fn unix_now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

fn handle_room_command(
    sim: &mut RoomSim,
    tick_rate_hz: u16,
    clients: &mut Clients,
    cmd: RoomCommand,
) {
    match cmd {
        RoomCommand::Join {
            join,
            outbound_tx,
            reply_tx,
        } => {
            match sim.spawn_character(join) {
                Ok(descriptor) => {
                    let entity_id = descriptor.id;
                    let spawned_msg = Arc::new(ServerMessage::EntitySpawned {
                        entity: descriptor,
                    });
                    broadcast_state(sim, clients, spawned_msg);

                    clients.insert(entity_id, ClientLink::new(outbound_tx));

                    let ack = JoinAck {
                        entity_id,
                        welcome: sim.welcome_for(entity_id, tick_rate_hz),
                    };
                    if reply_tx.send(Ok(ack)).is_err() {
                        // Caller dropped before receiving Welcome; clean up immediately.
                        remove_client(sim, clients, entity_id);
                    }
                }
                Err(err) => {
                    let _ = reply_tx.send(Err(RoomError::Sim(err)));
                }
            }
        }
        RoomCommand::Leave { entity_id } => {
            remove_client(sim, clients, entity_id);
        }
        RoomCommand::Intent { entity_id, intent } => {
            let result = sim.apply_intent(entity_id, intent);
            if sim.take_zone_change() {
                resend_welcomes(sim, tick_rate_hz, clients);
            }
            if let Err(err) = result {
                let room_err = RoomError::Sim(err);
                if let Some(link) = clients.get(&entity_id) {
                    let err_msg = Arc::new(ServerMessage::Error {
                        code: room_err.code().to_owned(),
                        message: room_err.to_string(),
                    });
                    let _ = link.send_lossy(err_msg);
                }
            }
        }
        RoomCommand::Ping {
            entity_id,
            client_time_ms,
        } => {
            if let Some(link) = clients.get(&entity_id) {
                let pong = Arc::new(ServerMessage::Pong {
                    client_time_ms,
                    server_tick: sim.tick,
                });
                let _ = link.send_lossy(pong);
            }
        }
        RoomCommand::Shutdown { done_tx } => {
            let _ = done_tx.send(());
        }
        RoomCommand::Summary { reply_tx } => {
            let _ = reply_tx.send(RoomSummary {
                room_id: sim.room_id,
                zone_id: sim.zone_id.clone(),
                player_count: sim.player_count(),
                max_players: sim.config.max_players,
                tick: sim.tick,
                tick_rate_hz,
            });
        }
    }
}

/// After the party changed zone every client reloads from a fresh `Welcome` (new zone, entities
/// and waypoint stone); the lifecycle queues were already reset by the travel. A client whose
/// queue is full gets its `Welcome` as soon as there is room (see `ClientLink`).
fn resend_welcomes(sim: &mut RoomSim, tick_rate_hz: u16, clients: &mut Clients) {
    let mut dead = Vec::new();
    for (&entity_id, link) in clients.iter_mut() {
        let welcome = Arc::new(sim.welcome_for(entity_id, tick_rate_hz));
        if link.send_state(welcome) == Err(Gone) {
            dead.push(entity_id);
        }
    }
    for entity_id in dead {
        remove_client(sim, clients, entity_id);
    }
}

/// A state frame (spawn/despawn) to every client; a client that cannot take it is resynced.
fn broadcast_state(sim: &mut RoomSim, clients: &mut Clients, msg: Arc<ServerMessage>) {
    let dead: Vec<EntityId> = clients
        .iter_mut()
        .filter_map(|(&id, link)| link.send_state(Arc::clone(&msg)).is_err().then_some(id))
        .collect();
    for entity_id in dead {
        remove_client(sim, clients, entity_id);
    }
}

fn remove_client(
    sim: &mut RoomSim,
    clients: &mut Clients,
    entity_id: EntityId,
) {
    clients.remove(&entity_id);
    if sim.despawn_entity(entity_id) {
        broadcast_state(sim, clients, Arc::new(ServerMessage::EntityDespawned { entity_id }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::resolve_default_data_dir;

    #[tokio::test]
    async fn private_maps_and_playgrounds_share_a_pool_separate_from_lobbies_and_sandbox() {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        let rooms = RoomManager::new(registry, ServerConfig::default()).unwrap();
        rooms.open_private(PrivateRoom::Map(ZoneId::from("ashen_road"))).await.unwrap();
        for _ in 1..MAX_PRIVATE_ROOMS {
            rooms.open_playground().await.unwrap();
        }
        assert!(matches!(
            rooms.open_playground().await,
            Err(RoomError::TooManyRooms { max_rooms: MAX_PRIVATE_ROOMS })
        ));
        assert!(matches!(
            rooms.open_private(PrivateRoom::Map(ZoneId::from("ashen_road"))).await,
            Err(RoomError::TooManyRooms { max_rooms: MAX_PRIVATE_ROOMS })
        ));
        rooms.get_or_create_room(LobbyId::new_v4(), None).await.unwrap();
        rooms.get_or_create_room(SANDBOX_ROOM_ID, None).await.unwrap();
        rooms.shutdown().await;
        assert!(matches!(rooms.open_playground().await, Err(RoomError::Stopping)));
    }

    #[tokio::test]
    async fn no_room_opens_once_shutdown_starts() {
        let registry = Arc::new(GameRegistry::load_from_dir(&resolve_default_data_dir()).unwrap());
        let rooms = RoomManager::new(registry, ServerConfig::default()).unwrap();
        let lobby = LobbyId::new_v4();
        rooms.get_or_create_room(lobby, None).await.unwrap();

        rooms.shutdown().await;

        assert!(rooms.list_rooms().await.is_empty(), "every room ended");
        assert!(matches!(
            rooms.get_or_create_room(lobby, None).await,
            Err(RoomError::Stopping)
        ));
        assert!(matches!(
            rooms.get_or_create_room(SANDBOX_ROOM_ID, None).await,
            Err(RoomError::Stopping)
        ));
    }
}
