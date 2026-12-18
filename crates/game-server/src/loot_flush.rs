//! Personal-loot checkpointing: rooms hand earned loot to this background task, which signs it
//! (`rpg_core::protocol::sign_loot_checkpoint`) and posts it to Layer 1. Boss kills flush at once;
//! everything else is batched. Checkpoint ids stay stable across retries, so Layer 1 stores each
//! batch exactly once even if a response is lost.
//!
//! The control plane is reached over the private Docker network, so this is a plain-HTTP client
//! with no TLS stack (and no crypto-provider setup to get wrong).

use std::collections::BTreeMap;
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
    LOOT_CHECKPOINT_SIGNATURE_HEADER, LootCheckpoint, LootDrop, QuestUpdate, WaypointUnlock, XpAward,
    sign_loot_checkpoint,
};
use rpg_core::progression::XP_MAX_PER_AWARD;
use rpg_core::quests::QuestProgress;
use tokio::sync::mpsc;
use tokio::time::{MissedTickBehavior, interval};
use uuid::Uuid;

use crate::config::ServerConfig;
use crate::sim::PersonalLoot;

/// Give up on a checkpoint after this many failed deliveries (~10 min at the default interval).
const MAX_ATTEMPTS: u32 = 40;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

type HttpClient = Client<HttpConnector, Full<Bytes>>;

#[derive(Debug)]
pub struct LootBatch {
    pub room_id: LobbyId,
    pub loot: Vec<PersonalLoot>,
}

/// Cheap, cloneable handle rooms use to hand off loot without blocking their tick.
#[derive(Debug, Clone)]
pub struct LootSink {
    tx: mpsc::UnboundedSender<LootBatch>,
}

impl LootSink {
    pub fn send(&self, batch: LootBatch) {
        if self.tx.send(batch).is_err() {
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
    let endpoint: hyper::Uri = match format!("{base_url}/api/game-server/checkpoints").parse() {
        Ok(uri) => uri,
        Err(err) => {
            tracing::error!(%base_url, error = %err, "Invalid RPG_CONTROL_PLANE_URL; personal loot will not be saved");
            return None;
        }
    };
    if endpoint.scheme_str() != Some("http") {
        tracing::error!(%base_url, "RPG_CONTROL_PLANE_URL must be an internal http:// address; personal loot will not be saved");
        return None;
    }
    let (tx, rx) = mpsc::unbounded_channel();
    let flusher = Flusher {
        endpoint,
        host: config.control_plane_host.clone(),
        secret: config.join_token_secret.clone(),
        client: Client::builder(TokioExecutor::new()).build_http(),
        pending: BTreeMap::new(),
        outbox: Vec::new(),
    };
    tracing::info!(endpoint = %flusher.endpoint, "Personal loot checkpoints enabled");
    tokio::spawn(flusher.run(rx, config.loot_flush_interval));
    Some(LootSink { tx })
}

/// Groups loot into checkpoints: one drop per item stack, gold and XP summed per character, at most
/// `LOOT_CHECKPOINT_MAX_DROPS` drops each.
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
    for earned in loot {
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
    let mut totals = Some((gold, xp, waypoints, quests, consumed));
    loop {
        let chunk = chunks.next().map(<[LootDrop]>::to_vec).unwrap_or_default();
        let (gold_awards, xp_awards, unlocks, quest_updates, spent) =
            totals.take().unwrap_or_default();
        if chunk.is_empty()
            && gold_awards.is_empty()
            && xp_awards.is_empty()
            && unlocks.is_empty()
            && quest_updates.is_empty()
            && spent.is_empty()
        {
            break;
        }
        checkpoints.push(LootCheckpoint {
            checkpoint_id: Uuid::new_v4(),
            lobby_id: room_id,
            reason,
            issued_at,
            drops: chunk,
            gold: gold_awards,
            xp: xp_awards,
            waypoints: unlocks,
            quests: quest_updates,
            consumed: spent,
        });
        if chunks.peek().is_none() {
            break;
        }
    }
    checkpoints
}

enum Delivery {
    Stored,
    Retry(String),
    Rejected(String),
}

struct Flusher {
    endpoint: hyper::Uri,
    host: Option<String>,
    secret: Vec<u8>,
    client: HttpClient,
    pending: BTreeMap<LobbyId, Vec<PersonalLoot>>,
    outbox: Vec<(LootCheckpoint, u32)>,
}

impl Flusher {
    async fn run(mut self, mut rx: mpsc::UnboundedReceiver<LootBatch>, every: Duration) {
        let mut ticker = interval(every);
        ticker.set_missed_tick_behavior(MissedTickBehavior::Delay);
        loop {
            tokio::select! {
                batch = rx.recv() => {
                    let Some(batch) = batch else {
                        self.flush_all(CheckpointReason::LobbyClosed).await;
                        break;
                    };
                    let boss_kill = batch.loot.iter().any(|l| l.boss_kill);
                    let waypoint = batch.loot.iter().any(|l| l.waypoint.is_some());
                    let quest_done = batch.loot.iter().any(|l| l.quest_completed);
                    let stone_spent = batch.loot.iter().any(|l| l.titan_summoned);
                    let drunk = batch.loot.iter().any(|l| !l.consumed.is_empty());
                    self.pending.entry(batch.room_id).or_default().extend(batch.loot);
                    if stone_spent {
                        self.flush_room(batch.room_id, CheckpointReason::TitanSummoned).await;
                    } else if boss_kill {
                        self.flush_room(batch.room_id, CheckpointReason::BossKill).await;
                    } else if quest_done {
                        self.flush_room(batch.room_id, CheckpointReason::QuestCompleted).await;
                    } else if waypoint {
                        self.flush_room(batch.room_id, CheckpointReason::Waypoint).await;
                    } else if drunk {
                        self.flush_room(batch.room_id, CheckpointReason::ItemsConsumed).await;
                    }
                }
                _ = ticker.tick() => {
                    self.flush_all(CheckpointReason::Periodic).await;
                }
            }
        }
    }

    async fn flush_all(&mut self, reason: CheckpointReason) {
        let rooms: Vec<LobbyId> = self.pending.keys().copied().collect();
        for room_id in rooms {
            self.flush_room(room_id, reason).await;
        }
        let retries = std::mem::take(&mut self.outbox);
        for (checkpoint, attempts) in retries {
            self.deliver(checkpoint, attempts).await;
        }
    }

    async fn flush_room(&mut self, room_id: LobbyId, reason: CheckpointReason) {
        let Some(loot) = self.pending.remove(&room_id) else {
            return;
        };
        for checkpoint in build_checkpoints(room_id, loot, reason, unix_now()) {
            self.deliver(checkpoint, 0).await;
        }
    }

    async fn deliver(&mut self, mut checkpoint: LootCheckpoint, attempts: u32) {
        checkpoint.issued_at = unix_now();
        match self.post(&checkpoint).await {
            Delivery::Stored => tracing::info!(
                checkpoint_id = %checkpoint.checkpoint_id,
                lobby_id = %checkpoint.lobby_id,
                drops = checkpoint.drops.len(),
                gold_awards = checkpoint.gold.len(),
                xp_awards = checkpoint.xp.len(),
                "Personal loot checkpoint saved"
            ),
            Delivery::Rejected(reason) => tracing::error!(
                checkpoint_id = %checkpoint.checkpoint_id,
                %reason,
                "Control plane rejected loot checkpoint"
            ),
            Delivery::Retry(reason) if attempts + 1 >= MAX_ATTEMPTS => tracing::error!(
                checkpoint_id = %checkpoint.checkpoint_id,
                %reason,
                "Giving up on loot checkpoint"
            ),
            Delivery::Retry(reason) => {
                tracing::warn!(checkpoint_id = %checkpoint.checkpoint_id, %reason, attempts, "Loot checkpoint will be retried");
                self.outbox.push((checkpoint, attempts + 1));
            }
        }
    }

    async fn post(&self, checkpoint: &LootCheckpoint) -> Delivery {
        let (body, signature) = match sign_loot_checkpoint(checkpoint, &self.secret) {
            Ok(signed) => signed,
            Err(err) => return Delivery::Rejected(err.to_string()),
        };
        let mut request = hyper::Request::post(self.endpoint.clone());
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
        let response =
            match tokio::time::timeout(REQUEST_TIMEOUT, self.client.request(request)).await {
                Err(_) => return Delivery::Retry("request timed out".into()),
                Ok(Err(err)) => return Delivery::Retry(err.to_string()),
                Ok(Ok(response)) => response,
            };
        let status = response.status();
        if status.is_success() {
            return Delivery::Stored;
        }
        let text = match tokio::time::timeout(REQUEST_TIMEOUT, response.into_body().collect()).await
        {
            Ok(Ok(body)) => String::from_utf8_lossy(&body.to_bytes()).into_owned(),
            _ => String::new(),
        };
        if is_final_rejection(status.as_u16()) {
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
