//! Personal-loot checkpointing: rooms hand earned loot to this background task, which signs it
//! (`rpg_core::protocol::sign_loot_checkpoint`) and posts it to Layer 1. Boss kills, Titan
//! summons, quests, waypoints and drinks flush at once; everything else is batched. Checkpoint ids
//! stay stable across retries, so Layer 1 stores each batch exactly once even if a response is
//! lost.
//!
//! Deliveries are ordered per room: a checkpoint waiting for a retry holds back the later ones
//! (a drink must never land before the drop that put the potion in the bag). Lobby rooms also
//! report here: a heartbeat every few seconds (Layer 1 may answer "close") and, once a room is
//! gone, an `ended` report queued behind its last checkpoints. On shutdown every room's loot is
//! flushed before the process exits.
//!
//! The control plane is reached over the private Docker network, so this is a plain-HTTP client
//! with no TLS stack (and no crypto-provider setup to get wrong).

use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use http_body_util::{BodyExt, Full};
use hyper::body::Bytes;
use hyper::header::{ACCEPT, CONTENT_TYPE, HOST};
use hyper_util::client::legacy::Client;
use hyper_util::client::legacy::connect::HttpConnector;
use hyper_util::rt::TokioExecutor;
use rpg_core::ids::{CharacterId, ItemTemplateId, LobbyId};
use rpg_core::protocol::{
    CheckpointReason, GoldAward, ItemConsumption, LOOT_CHECKPOINT_MAX_DROPS,
    LOOT_CHECKPOINT_SIGNATURE_HEADER, LootCheckpoint, LootDrop, QuestUpdate, RoomReport,
    RoomReportReply, RoomSyncEntry, StatAllocation, SyncCursor, WaypointUnlock, XpAward, sign_loot_checkpoint,
    sign_room_report,
};
use rpg_core::progression::XP_MAX_PER_AWARD;
use rpg_core::quests::QuestProgress;
use rpg_core::stats::PrimaryStats;
use tokio::sync::{mpsc, oneshot};
use tokio::time::{Instant, MissedTickBehavior, interval};
use uuid::Uuid;

use crate::config::ServerConfig;
use crate::sim::PersonalLoot;

/// Give up on a checkpoint after this many failed deliveries. A room retries at most once per
/// flush interval however often it loots, so this spans ~10 min at the default 15 s.
const MAX_ATTEMPTS: u32 = 40;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
/// Heartbeats are cheap and frequent; a slow control plane must not stall the checkpoint queue.
const HEARTBEAT_TIMEOUT: Duration = Duration::from_secs(3);

type HttpClient = Client<HttpConnector, Full<Bytes>>;

#[derive(Debug)]
pub struct LootBatch {
    pub room_id: LobbyId,
    pub loot: Vec<PersonalLoot>,
}

#[derive(Debug)]
enum Message {
    Loot(LootBatch),
    /// A lobby room is alive with `players` connected; Layer 1's answer lands in `inbox`.
    Heartbeat {
        room_id: LobbyId,
        players: u32,
        synced: Vec<SyncCursor>,
        inbox: Arc<RoomInbox>,
    },
    /// The room is gone: its remaining loot is flushed, then Layer 1 hears that it ended.
    Ended(LobbyId),
    /// The server is stopping: flush every room, try each queued delivery once more, then stop.
    Shutdown(oneshot::Sender<()>),
}

/// Layer 1's latest heartbeat answers for one room, read by its tick loop.
#[derive(Debug, Default)]
pub struct RoomInbox {
    /// Raised when the host closed the lobby.
    pub close: AtomicBool,
    changes: Mutex<Vec<RoomSyncEntry>>,
}

impl RoomInbox {
    /// Town changes received since the last call.
    pub fn take_changes(&self) -> Vec<RoomSyncEntry> {
        self.changes
            .lock()
            .map(|mut changes| std::mem::take(&mut *changes))
            .unwrap_or_default()
    }

    fn deliver(&self, reply: RoomReportReply) {
        if reply.close {
            self.close.store(true, Ordering::Release);
        }
        if let Ok(mut changes) = self.changes.lock() {
            changes.extend(reply.changes);
        }
    }
}

/// Cheap, cloneable handle rooms use to hand off loot without blocking their tick.
#[derive(Debug, Clone)]
pub struct LootSink {
    tx: mpsc::UnboundedSender<Message>,
}

impl LootSink {
    pub fn send(&self, batch: LootBatch) {
        self.push(Message::Loot(batch));
    }

    pub fn heartbeat(
        &self,
        room_id: LobbyId,
        players: u32,
        synced: Vec<SyncCursor>,
        inbox: Arc<RoomInbox>,
    ) {
        self.push(Message::Heartbeat {
            room_id,
            players,
            synced,
            inbox,
        });
    }

    pub fn ended(&self, room_id: LobbyId) {
        self.push(Message::Ended(room_id));
    }

    /// Flushes everything still pending and waits (at most `wait`) for the deliveries.
    pub async fn shutdown(&self, wait: Duration) {
        let (done_tx, done_rx) = oneshot::channel();
        self.push(Message::Shutdown(done_tx));
        if tokio::time::timeout(wait, done_rx).await.is_err() {
            tracing::error!("Loot flusher did not finish before shutdown; some loot may be unsaved");
        }
    }

    fn push(&self, message: Message) {
        if self.tx.send(message).is_err() {
            tracing::error!("Loot flusher stopped; personal loot dropped");
        }
    }
}

/// Starts the flusher when `RPG_CONTROL_PLANE_URL` is configured.
pub fn spawn(config: &ServerConfig) -> Option<LootSink> {
    let Some(base_url) = config.control_plane_url.clone() else {
        tracing::warn!("RPG_CONTROL_PLANE_URL is not set; personal loot will not be saved");
        return None;
    };
    let parse = |path: &str| format!("{base_url}{path}").parse::<hyper::Uri>();
    let (checkpoints, rooms) = match (parse("/api/game-server/checkpoints"), parse("/api/game-server/rooms")) {
        (Ok(checkpoints), Ok(rooms)) => (checkpoints, rooms),
        (Err(err), _) | (_, Err(err)) => {
            tracing::error!(%base_url, error = %err, "Invalid RPG_CONTROL_PLANE_URL; personal loot will not be saved");
            return None;
        }
    };
    if checkpoints.scheme_str() != Some("http") {
        tracing::error!(%base_url, "RPG_CONTROL_PLANE_URL must be an internal http:// address; personal loot will not be saved");
        return None;
    }
    let (tx, rx) = mpsc::unbounded_channel();
    let flusher = Flusher {
        checkpoints,
        rooms,
        host: config.control_plane_host.clone(),
        secret: config.join_token_secret.clone(),
        client: Client::builder(TokioExecutor::new()).build_http(),
        pending: BTreeMap::new(),
        queues: BTreeMap::new(),
        retry_at: BTreeMap::new(),
        // A hair under the interval, so the periodic tick that follows a failure retries it.
        retry_every: config.loot_flush_interval.mul_f32(0.9),
        final_flush: false,
    };
    tracing::info!(endpoint = %flusher.checkpoints, "Personal loot checkpoints enabled");
    tokio::spawn(flusher.run(rx, config.loot_flush_interval));
    Some(LootSink { tx })
}

/// Groups loot into checkpoints: one drop per item stack, gold and XP summed per character, at most
/// `LOOT_CHECKPOINT_MAX_DROPS` drops each. Items and stat points spent mid-match go in a checkpoint
/// of their own, after every drop and XP award: a potion looted and drunk in the same batch is in
/// the bag before it is taken, and a level is reached before its points are spent.
pub fn build_checkpoints(
    room_id: LobbyId,
    loot: Vec<PersonalLoot>,
    reason: CheckpointReason,
    issued_at: i64,
) -> Vec<LootCheckpoint> {
    let mut drops = Vec::new();
    let mut gold: BTreeMap<CharacterId, u64> = BTreeMap::new();
    let mut xp: BTreeMap<CharacterId, u64> = BTreeMap::new();
    let mut waypoints: Vec<WaypointUnlock> = Vec::new();
    // Counters only grow, so the latest update per (hero, quest) supersedes earlier ones.
    let mut quests: BTreeMap<(CharacterId, String), QuestProgress> = BTreeMap::new();
    let mut consumed: BTreeMap<(CharacterId, String), u32> = BTreeMap::new();
    let mut allocated: BTreeMap<CharacterId, PrimaryStats> = BTreeMap::new();
    for earned in loot {
        if earned.allocated.total() > 0 {
            let total = allocated.entry(earned.character_id).or_default();
            *total = *total + earned.allocated;
        }
        for item in &earned.consumed {
            *consumed
                .entry((earned.character_id, item.item_template_id.to_string()))
                .or_default() += item.quantity;
        }
        if let Some(progress) = earned.quest {
            let key = (earned.character_id, progress.quest_id.to_string());
            let entry = quests.entry(key).or_insert_with(|| progress.clone());
            for (slot, value) in entry.progress.iter_mut().zip(&progress.progress) {
                *slot = (*slot).max(*value);
            }
        }
        if let Some(zone_id) = earned.waypoint {
            let unlock = WaypointUnlock {
                character_id: earned.character_id,
                zone_id,
            };
            if !waypoints.contains(&unlock) {
                waypoints.push(unlock);
            }
        }
        if earned.gold > 0 {
            *gold.entry(earned.character_id).or_default() += earned.gold;
        }
        if earned.xp > 0 {
            *xp.entry(earned.character_id).or_default() += earned.xp;
        }
        for item in earned.items {
            drops.push(LootDrop {
                recipient: earned.character_id,
                item_template_id: item.item_template_id,
                quantity: item.quantity,
                source_monster_id: earned.source_monster_id.clone(),
                participants: earned.participants.clone(),
            });
        }
    }
    let gold: Vec<GoldAward> = gold
        .into_iter()
        .map(|(character_id, amount)| GoldAward {
            character_id,
            amount,
        })
        .collect();
    let xp: Vec<XpAward> = xp
        .into_iter()
        .map(|(character_id, amount)| XpAward {
            character_id,
            amount: amount.min(XP_MAX_PER_AWARD),
        })
        .collect();

    let mut checkpoints = Vec::new();
    let mut chunks = drops.chunks(LOOT_CHECKPOINT_MAX_DROPS).peekable();
    let quests: Vec<QuestUpdate> = quests
        .into_iter()
        .map(|((character_id, _), progress)| QuestUpdate { character_id, progress })
        .collect();
    let consumed: Vec<ItemConsumption> = consumed
        .into_iter()
        .map(|((character_id, item), quantity)| ItemConsumption {
            character_id,
            item_template_id: ItemTemplateId::new(&item),
            quantity,
        })
        .collect();
    let allocations: Vec<StatAllocation> = allocated
        .into_iter()
        .map(|(character_id, points)| StatAllocation {
            character_id,
            points,
        })
        .collect();
    let checkpoint = |drops, gold, xp, waypoints, quests, consumed, allocations| LootCheckpoint {
        checkpoint_id: Uuid::new_v4(),
        lobby_id: room_id,
        reason,
        issued_at,
        drops,
        gold,
        xp,
        waypoints,
        quests,
        consumed,
        allocations,
    };
    let mut totals = Some((gold, xp, waypoints, quests));
    loop {
        let chunk = chunks.next().map(<[LootDrop]>::to_vec).unwrap_or_default();
        let (gold_awards, xp_awards, unlocks, quest_updates) = totals.take().unwrap_or_default();
        if chunk.is_empty()
            && gold_awards.is_empty()
            && xp_awards.is_empty()
            && unlocks.is_empty()
            && quest_updates.is_empty()
        {
            break;
        }
        checkpoints.push(checkpoint(
            chunk,
            gold_awards,
            xp_awards,
            unlocks,
            quest_updates,
            Vec::new(),
            Vec::new(),
        ));
        if chunks.peek().is_none() {
            break;
        }
    }
    if !consumed.is_empty() || !allocations.is_empty() {
        checkpoints.push(checkpoint(
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            Vec::new(),
            consumed,
            allocations,
        ));
    }
    checkpoints
}

enum Delivery {
    Stored(String),
    Retry(String),
    Rejected(String),
}

/// One delivery waiting in a room's queue.
enum Outgoing {
    Checkpoint(Box<LootCheckpoint>),
    Ended,
}

struct Queued {
    item: Outgoing,
    attempts: u32,
}

struct Flusher {
    checkpoints: hyper::Uri,
    rooms: hyper::Uri,
    host: Option<String>,
    secret: Vec<u8>,
    client: HttpClient,
    pending: BTreeMap<LobbyId, Vec<PersonalLoot>>,
    queues: BTreeMap<LobbyId, VecDeque<Queued>>,
    /// Rooms whose head delivery failed wait until then before trying again.
    retry_at: BTreeMap<LobbyId, Instant>,
    retry_every: Duration,
    /// Shutting down: every queue gets one last attempt now, backoff or not.
    final_flush: bool,
}

impl Flusher {
    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<Message>, every: Duration) {
        let mut ticker = interval(every);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                message = rx.recv() => match message {
                    None => {
                        self.final_flush = true;
                        self.flush_all(CheckpointReason::LobbyClosed).await;
                        break;
                    }
                    Some(Message::Loot(batch)) => self.take_loot(batch).await,
                    Some(Message::Heartbeat { room_id, players, synced, inbox }) => {
                        if let Some(reply) = self.heartbeat(room_id, players, synced).await {
                            inbox.deliver(reply);
                        }
                    }
                    Some(Message::Ended(room_id)) => {
                        self.queue_pending(room_id, CheckpointReason::LobbyClosed);
                        self.queues.entry(room_id).or_default().push_back(Queued {
                            item: Outgoing::Ended,
                            attempts: 0,
                        });
                        self.drain(room_id).await;
                    }
                    Some(Message::Shutdown(done)) => {
                        self.final_flush = true;
                        self.flush_all(CheckpointReason::LobbyClosed).await;
                        let _ = done.send(());
                        break;
                    }
                },
                _ = ticker.tick() => {
                    self.flush_all(CheckpointReason::Periodic).await;
                }
            }
        }
    }

    async fn take_loot(&mut self, batch: LootBatch) {
        let boss_kill = batch.loot.iter().any(|l| l.boss_kill);
        let waypoint = batch.loot.iter().any(|l| l.waypoint.is_some());
        let quest_done = batch.loot.iter().any(|l| l.quest_completed);
        let stone_spent = batch.loot.iter().any(|l| l.titan_summoned);
        let drunk = batch.loot.iter().any(|l| !l.consumed.is_empty());
        let allocated = batch.loot.iter().any(|l| l.allocated.total() > 0);
        self.pending.entry(batch.room_id).or_default().extend(batch.loot);
        let reason = if stone_spent {
            CheckpointReason::TitanSummoned
        } else if boss_kill {
            CheckpointReason::BossKill
        } else if quest_done {
            CheckpointReason::QuestCompleted
        } else if waypoint {
            CheckpointReason::Waypoint
        } else if drunk {
            CheckpointReason::ItemsConsumed
        } else if allocated {
            CheckpointReason::StatsAllocated
        } else {
            return;
        };
        self.queue_pending(batch.room_id, reason);
        self.drain(batch.room_id).await;
    }

    async fn flush_all(&mut self, reason: CheckpointReason) {
        let rooms: Vec<LobbyId> = self.pending.keys().copied().collect();
        for room_id in rooms {
            self.queue_pending(room_id, reason);
        }
        let queued: Vec<LobbyId> = self.queues.keys().copied().collect();
        for room_id in queued {
            self.drain(room_id).await;
        }
    }

    fn queue_pending(&mut self, room_id: LobbyId, reason: CheckpointReason) {
        let Some(loot) = self.pending.remove(&room_id) else {
            return;
        };
        let queue = self.queues.entry(room_id).or_default();
        for checkpoint in build_checkpoints(room_id, loot, reason, unix_now()) {
            queue.push_back(Queued {
                item: Outgoing::Checkpoint(Box::new(checkpoint)),
                attempts: 0,
            });
        }
    }

    /// Delivers a room's queue in order, stopping at the first delivery that must be retried.
    async fn drain(&mut self, room_id: LobbyId) {
        if !self.final_flush && self.retry_at.get(&room_id).is_some_and(|at| Instant::now() < *at) {
            return;
        }
        self.retry_at.remove(&room_id);
        while let Some(mut next) = self.queues.get_mut(&room_id).and_then(VecDeque::pop_front) {
            let delivery = match &mut next.item {
                Outgoing::Checkpoint(checkpoint) => {
                    checkpoint.issued_at = unix_now();
                    self.post_checkpoint(checkpoint).await
                }
                Outgoing::Ended => {
                    let report = RoomReport {
                        lobby_id: room_id,
                        players: 0,
                        ended: true,
                        issued_at: unix_now(),
                        synced: Vec::new(),
                    };
                    self.post_report(&report, REQUEST_TIMEOUT).await
                }
            };
            let label = match &next.item {
                Outgoing::Checkpoint(checkpoint) => checkpoint.checkpoint_id.to_string(),
                Outgoing::Ended => "room ended report".to_owned(),
            };
            match delivery {
                Delivery::Stored(_) => {
                    if let Outgoing::Checkpoint(checkpoint) = &next.item {
                        tracing::info!(
                            checkpoint_id = %checkpoint.checkpoint_id,
                            lobby_id = %checkpoint.lobby_id,
                            drops = checkpoint.drops.len(),
                            gold_awards = checkpoint.gold.len(),
                            xp_awards = checkpoint.xp.len(),
                            consumed = checkpoint.consumed.len(),
                            "Personal loot checkpoint saved"
                        );
                    }
                }
                Delivery::Rejected(reason) => {
                    tracing::error!(delivery = %label, %reason, "Control plane rejected the delivery");
                }
                Delivery::Retry(reason) if next.attempts + 1 >= MAX_ATTEMPTS => {
                    tracing::error!(delivery = %label, %reason, "Giving up on the delivery");
                }
                Delivery::Retry(reason) => {
                    tracing::warn!(
                        delivery = %label,
                        %reason,
                        attempts = next.attempts,
                        "Delivery will be retried; later ones for this room wait"
                    );
                    next.attempts += 1;
                    if let Some(queue) = self.queues.get_mut(&room_id) {
                        queue.push_front(next);
                    }
                    self.retry_at.insert(room_id, Instant::now() + self.retry_every);
                    return;
                }
            }
        }
        self.queues.remove(&room_id);
    }

    /// Tells Layer 1 the room is alive and where its heroes stand in the town journal; the
    /// answer says whether the lobby is closing and carries their newer town changes.
    async fn heartbeat(
        &self,
        room_id: LobbyId,
        players: u32,
        synced: Vec<SyncCursor>,
    ) -> Option<RoomReportReply> {
        let report = RoomReport {
            lobby_id: room_id,
            players,
            ended: false,
            issued_at: unix_now(),
            synced,
        };
        match self.post_report(&report, HEARTBEAT_TIMEOUT).await {
            Delivery::Stored(text) => serde_json::from_str::<RoomReportReply>(&text).ok(),
            Delivery::Retry(reason) | Delivery::Rejected(reason) => {
                tracing::debug!(lobby_id = %room_id, %reason, "Room heartbeat not delivered");
                None
            }
        }
    }

    async fn post_checkpoint(&self, checkpoint: &LootCheckpoint) -> Delivery {
        match sign_loot_checkpoint(checkpoint, &self.secret) {
            Ok((body, signature)) => {
                self.post(&self.checkpoints, body, signature, REQUEST_TIMEOUT)
                    .await
            }
            Err(err) => Delivery::Rejected(err.to_string()),
        }
    }

    async fn post_report(&self, report: &RoomReport, timeout: Duration) -> Delivery {
        match sign_room_report(report, &self.secret) {
            Ok((body, signature)) => self.post(&self.rooms, body, signature, timeout).await,
            Err(err) => Delivery::Rejected(err.to_string()),
        }
    }

    async fn post(
        &self,
        uri: &hyper::Uri,
        body: Vec<u8>,
        signature: String,
        timeout: Duration,
    ) -> Delivery {
        let mut request = hyper::Request::post(uri.clone());
        if let Some(host) = &self.host {
            request = request.header(HOST, host.as_str());
        }
        let request = request
            .header(CONTENT_TYPE, "application/json")
            .header(ACCEPT, "application/json")
            .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, signature)
            .body(Full::new(Bytes::from(body)));
        let request = match request {
            Ok(request) => request,
            Err(err) => return Delivery::Rejected(err.to_string()),
        };
        let response = match tokio::time::timeout(timeout, self.client.request(request)).await {
            Err(_) => return Delivery::Retry("request timed out".into()),
            Ok(Err(err)) => return Delivery::Retry(err.to_string()),
            Ok(Ok(response)) => response,
        };
        let status = response.status();
        let text = match tokio::time::timeout(timeout, response.into_body().collect()).await {
            Ok(Ok(body)) => String::from_utf8_lossy(&body.to_bytes()).into_owned(),
            _ => String::new(),
        };
        if status.is_success() {
            Delivery::Stored(text)
        } else if is_final_rejection(status.as_u16()) {
            Delivery::Rejected(format!("{status}: {text}"))
        } else {
            Delivery::Retry(format!("{status}: {text}"))
        }
    }
}

/// Only business-rule answers are final (409 lobby no longer accepts loot, 422 invalid drops).
/// Everything else — 400/401 from a host or secret misconfiguration, 404 during a deploy, 5xx — is
/// retried, so a fixable outage never silently destroys loot.
fn is_final_rejection(status: u16) -> bool {
    matches!(status, 409 | 422)
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use rpg_core::ids::{ItemTemplateId, MonsterId};
    use rpg_core::protocol::ItemCount;
    use rpg_core::protocol::LootItem;

    use super::*;

    fn earned(character: CharacterId, items: usize, gold: u64) -> PersonalLoot {
        PersonalLoot {
            character_id: character,
            source_monster_id: Some(MonsterId::from("grovekin")),
            items: (0..items)
                .map(|_| LootItem {
                    item_template_id: ItemTemplateId::from("mat_living_bark"),
                    quantity: 2,
                    display_name: "Living Bark".into(),
                    rarity: None,
                })
                .collect(),
            gold,
            xp: gold * 10,
            participants: vec![character],
            ..PersonalLoot::empty(character)
        }
    }

    #[test]
    fn checkpoints_sum_gold_per_character_and_split_large_batches() {
        let room = LobbyId::new_v4();
        let (a, b) = (CharacterId::new_v4(), CharacterId::new_v4());

        let small = build_checkpoints(
            room,
            vec![earned(a, 2, 5), earned(a, 1, 7), earned(b, 0, 3)],
            CheckpointReason::Periodic,
            100,
        );
        assert_eq!(small.len(), 1);
        assert_eq!(small[0].drops.len(), 3);
        assert_eq!(small[0].gold.len(), 2);
        assert_eq!(
            small[0]
                .gold
                .iter()
                .find(|g| g.character_id == a)
                .map(|g| g.amount),
            Some(12)
        );
        assert_eq!(
            small[0]
                .xp
                .iter()
                .find(|x| x.character_id == a)
                .map(|x| x.amount),
            Some(120)
        );
        assert!(small[0].validate().is_ok());

        let large = build_checkpoints(
            room,
            vec![earned(a, 150, 1)],
            CheckpointReason::BossKill,
            100,
        );
        assert_eq!(large.len(), 3);
        assert_eq!(large.iter().map(|c| c.drops.len()).sum::<usize>(), 150);
        assert_eq!(large[0].gold.len(), 1);
        assert!(large[1].gold.is_empty());
        assert!(large.iter().all(|c| c.validate().is_ok()));
        assert_ne!(large[0].checkpoint_id, large[1].checkpoint_id);

        assert!(build_checkpoints(room, Vec::new(), CheckpointReason::Periodic, 100).is_empty());

        // A potion looted past the first 64 drops and drunk in the same batch: the drink rides
        // its own checkpoint after every drop, so the bag always holds it by then.
        let mut drinker = earned(a, 70, 4);
        drinker.consumed = vec![ItemCount {
            item_template_id: ItemTemplateId::from("draught_minor_healing"),
            quantity: 1,
        }];
        let split = build_checkpoints(room, vec![drinker], CheckpointReason::ItemsConsumed, 100);
        assert_eq!(split.len(), 3);
        assert!(split[..2].iter().all(|c| c.consumed.is_empty()));
        let last = split.last().unwrap();
        assert!(last.drops.is_empty() && last.gold.is_empty() && last.xp.is_empty());
        assert_eq!(last.consumed.len(), 1);
        assert!(split.iter().all(|c| c.validate().is_ok()));

        // Points spent after a level-up ride behind the XP that earned them, summed per hero.
        let mut killer = earned(a, 1, 0);
        killer.xp = 300;
        let spent = |points: PrimaryStats| PersonalLoot::stats_allocated(a, points);
        let one_str = PrimaryStats {
            strength: 1,
            ..PrimaryStats::default()
        };
        let two_int = PrimaryStats {
            intelligence: 2,
            ..PrimaryStats::default()
        };
        let split = build_checkpoints(
            room,
            vec![killer, spent(one_str), spent(two_int)],
            CheckpointReason::StatsAllocated,
            100,
        );
        assert_eq!(split.len(), 2);
        assert_eq!(split[0].xp.len(), 1);
        assert!(split[0].allocations.is_empty());
        assert_eq!(split[1].allocations.len(), 1);
        assert_eq!(split[1].allocations[0].points, one_str + two_int);
        assert!(split.iter().all(|c| c.validate().is_ok()));
    }

    /// A control plane that is down for a while: a room that keeps looting does not burn its
    /// retries in seconds; it waits for the flush interval between attempts.
    #[tokio::test]
    async fn retries_wait_for_the_flush_interval_however_often_the_room_loots() {
        use std::sync::atomic::AtomicUsize;

        use axum::Router;
        use axum::http::StatusCode;
        use axum::routing::post;

        let attempts = Arc::new(AtomicUsize::new(0));
        let app = Router::new().route(
            "/api/game-server/checkpoints",
            post({
                let attempts = Arc::clone(&attempts);
                move || async move {
                    attempts.fetch_add(1, Ordering::SeqCst);
                    StatusCode::SERVICE_UNAVAILABLE
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let sink = spawn(&ServerConfig {
            control_plane_url: Some(format!("http://{addr}")),
            join_token_secret: b"retry-test-secret".to_vec(),
            loot_flush_interval: Duration::from_secs(600),
            ..ServerConfig::default()
        })
        .unwrap();
        let room = LobbyId::new_v4();
        for gold in 1..=10 {
            let mut loot = earned(CharacterId::new_v4(), 1, gold);
            loot.boss_kill = true;
            sink.send(LootBatch {
                room_id: room,
                loot: vec![loot],
            });
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            attempts.load(Ordering::SeqCst),
            1,
            "ten immediate flushes made one attempt, then waited for the interval"
        );
    }

    #[test]
    fn only_business_rule_rejections_are_final() {
        assert!(is_final_rejection(409) && is_final_rejection(422));
        for retryable in [400, 401, 404, 429, 500, 502, 503] {
            assert!(
                !is_final_rejection(retryable),
                "{retryable} must be retried"
            );
        }
    }

    /// A checkpoint waiting for a retry holds back the room's later ones, heartbeats relay Layer
    /// 1's "close" answer, and a room's `ended` report lands only after its last loot.
    #[tokio::test]
    async fn room_deliveries_stay_in_order_and_heartbeats_relay_close() {
        use std::sync::Mutex;
        use std::sync::atomic::AtomicUsize;

        use axum::Router;
        use axum::http::{HeaderMap, StatusCode};
        use axum::routing::post;
        use rpg_core::protocol::{verify_loot_checkpoint, verify_room_report};

        const SECRET: &[u8] = b"order-test-secret";
        let log = Arc::new(Mutex::new(Vec::<String>::new()));
        let failures_left = Arc::new(AtomicUsize::new(1));
        let signature = |headers: &HeaderMap| {
            headers
                .get(LOOT_CHECKPOINT_SIGNATURE_HEADER)
                .and_then(|v| v.to_str().ok())
                .unwrap_or_default()
                .to_owned()
        };
        let app = Router::new()
            .route(
                "/api/game-server/checkpoints",
                post({
                    let log = Arc::clone(&log);
                    move |headers: HeaderMap, body: axum::body::Bytes| async move {
                        if failures_left
                            .try_update(Ordering::SeqCst, Ordering::SeqCst, |n| n.checked_sub(1))
                            .is_ok()
                        {
                            return StatusCode::SERVICE_UNAVAILABLE;
                        }
                        let checkpoint =
                            verify_loot_checkpoint(&body, &signature(&headers), SECRET, unix_now())
                                .unwrap();
                        log.lock().unwrap().push(format!("gold:{}", checkpoint.gold[0].amount));
                        StatusCode::CREATED
                    }
                }),
            )
            .route(
                "/api/game-server/rooms",
                post({
                    let log = Arc::clone(&log);
                    move |headers: HeaderMap, body: axum::body::Bytes| async move {
                        let report =
                            verify_room_report(&body, &signature(&headers), SECRET, unix_now())
                                .unwrap();
                        if report.ended {
                            log.lock().unwrap().push("ended".into());
                        }
                        axum::Json(RoomReportReply {
                            close: true,
                            ..RoomReportReply::default()
                        })
                    }
                }),
            );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let sink = spawn(&ServerConfig {
            control_plane_url: Some(format!("http://{addr}")),
            join_token_secret: SECRET.to_vec(),
            loot_flush_interval: Duration::from_millis(200),
            ..ServerConfig::default()
        })
        .unwrap();
        let room = LobbyId::new_v4();
        let hero = CharacterId::new_v4();
        for gold in [1, 2] {
            let mut loot = earned(hero, 1, gold);
            loot.boss_kill = true;
            sink.send(LootBatch {
                room_id: room,
                loot: vec![loot],
            });
        }
        let inbox = Arc::new(RoomInbox::default());
        sink.heartbeat(room, 1, Vec::new(), Arc::clone(&inbox));
        sink.ended(room);

        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while log.lock().unwrap().len() < 3 && tokio::time::Instant::now() < deadline {
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        assert_eq!(
            *log.lock().unwrap(),
            ["gold:1", "gold:2", "ended"],
            "the first checkpoint's retry holds back everything after it"
        );
        assert!(inbox.close.load(Ordering::Acquire), "Layer 1 asked the room to close");
    }

    /// Boss-kill loot is posted at once, signed with the shared secret, to a real HTTP endpoint.
    #[tokio::test]
    async fn boss_loot_is_posted_signed_to_the_control_plane() {
        use axum::Router;
        use axum::http::HeaderMap;
        use axum::routing::post;
        use rpg_core::protocol::verify_loot_checkpoint;

        let (seen_tx, mut seen_rx) = mpsc::unbounded_channel::<(Vec<u8>, String, String)>();
        let app = Router::new().route(
            "/api/game-server/checkpoints",
            post(move |headers: HeaderMap, body: axum::body::Bytes| {
                let seen_tx = seen_tx.clone();
                async move {
                    let signature = headers
                        .get(LOOT_CHECKPOINT_SIGNATURE_HEADER)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default()
                        .to_owned();
                    let host = headers
                        .get(axum::http::header::HOST)
                        .and_then(|v| v.to_str().ok())
                        .unwrap_or_default()
                        .to_owned();
                    let _ = seen_tx.send((body.to_vec(), signature, host));
                    axum::http::StatusCode::CREATED
                }
            }),
        );
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

        let config = ServerConfig {
            control_plane_url: Some(format!("http://{addr}")),
            control_plane_host: Some("blackroad.example".into()),
            join_token_secret: b"flush-test-secret".to_vec(),
            loot_flush_interval: Duration::from_secs(600),
            ..ServerConfig::default()
        };
        let sink = spawn(&config).expect("flusher starts for an http:// control plane");
        let hero = CharacterId::new_v4();
        let mut loot = earned(hero, 2, 40);
        loot.boss_kill = true;
        sink.send(LootBatch {
            room_id: LobbyId::new_v4(),
            loot: vec![loot],
        });

        let (body, signature, host) = tokio::time::timeout(Duration::from_secs(5), seen_rx.recv())
            .await
            .expect("boss loot is flushed immediately")
            .unwrap();
        let checkpoint =
            verify_loot_checkpoint(&body, &signature, b"flush-test-secret", unix_now())
                .expect("checkpoint carries a valid signature");
        assert_eq!(
            host, "blackroad.example",
            "posts carry the public Host header"
        );
        assert_eq!(checkpoint.reason, CheckpointReason::BossKill);
        assert_eq!(checkpoint.drops.len(), 2);
        assert_eq!(checkpoint.gold[0].character_id, hero);

        let https = ServerConfig {
            control_plane_url: Some("https://blackroad.example".into()),
            ..ServerConfig::default()
        };
        assert!(
            spawn(&https).is_none(),
            "public https endpoints are refused"
        );
    }
}
