use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use thiserror::Error;

use crate::abilities::{AbilityDef, HotkeySlot, TargetType};
use crate::ids::{
    AbilityId, AccountId, BossId, CharacterId, ClassId, CraftOrderId, EntityId, ItemInstanceId,
    ItemTemplateId, LobbyId, MonsterId, RecipeId, SetId, StatusId, ZoneId,
};
use crate::classes::ResourceType;
use crate::items::{ActiveSetBonus, EquipRequirements, EquipSlot, ItemKind, ItemRarity};
use crate::monsters::MonsterRank;
use crate::progression::{XpProgress, XP_MAX_PER_AWARD};
use crate::quests::{QuestProgress, QuestView};
use crate::stats::{
    DerivedStats, MAX_CHARACTER_LEVEL, PrimaryStats, StatModifier, total_stat_points_for_level,
};
use crate::world::{LobbyConfig, TravelOption};

type HmacSha256 = Hmac<Sha256>;

/// Short-lived signed ticket issued by Layer 1 (`control-plane`) and verified by Layer 2 (`game-server`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JoinTokenClaims {
    pub lobby_id: LobbyId,
    pub account_id: AccountId,
    pub character_id: CharacterId,
    pub game_server_addr: String,
    pub issued_at: i64,
    pub expires_at: i64,
    /// Unique per token, so two tokens issued to one hero in the same second stay distinct when
    /// the game server spends them (each token opens a room once).
    #[serde(default)]
    pub token_id: uuid::Uuid,
    /// The persisted hero Layer 2 must spawn (class, level, points, worn gear); signed with the
    /// token so the client cannot inflate its own stats.
    #[serde(default)]
    pub loadout: Option<CharacterLoadout>,
    /// Host-chosen lobby rules (player cap, classic raid mode, scaling) the room must enforce.
    #[serde(default)]
    pub lobby_config: Option<LobbyConfig>,
}

/// Durable character build snapshotted by Layer 1 at join time.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CharacterLoadout {
    pub display_name: String,
    pub class_id: ClassId,
    pub level: u8,
    /// Total experience, so live level-ups continue from where the hero stands.
    #[serde(default)]
    pub xp: u64,
    #[serde(default)]
    pub allocated: PrimaryStats,
    /// Item + active set-tier modifiers from the Paper-Doll (`items::equipment_bonuses`).
    #[serde(default)]
    pub gear_modifiers: Vec<StatModifier>,
    /// Waypoints this hero has discovered (`characters.unlocked_waypoints`).
    #[serde(default)]
    pub unlocked_waypoints: Vec<ZoneId>,
    /// Accepted quests and their counters (`character_quests` with status `active`).
    #[serde(default)]
    pub quests: Vec<QuestProgress>,
    /// Summoning stones in the hero's bags (`ItemKind::SummoningStone`), so altars can check
    /// and consume them mid-match.
    #[serde(default)]
    pub summoning_items: Vec<ItemCount>,
    /// Potions and elixirs in the hero's backpack (`ItemKind::Consumable`).
    #[serde(default)]
    pub consumables: Vec<ItemCount>,
    /// Newest `RoomSyncEntry::seq` for this hero already reflected in this loadout: the room
    /// applies only later town changes to it.
    #[serde(default)]
    pub sync_head: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemCount {
    pub item_template_id: ItemTemplateId,
    pub quantity: u32,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum JoinTokenError {
    #[error("join token format is invalid")]
    Malformed,
    #[error("join token signature is invalid")]
    InvalidSignature,
    #[error("join token payload could not be decoded")]
    InvalidPayload,
    #[error("join token has expired")]
    Expired,
}

pub fn sign_join_token(claims: &JoinTokenClaims, secret: &[u8]) -> Result<String, JoinTokenError> {
    let payload_bytes = serde_json::to_vec(claims).map_err(|_| JoinTokenError::InvalidPayload)?;
    let payload_b64 = URL_SAFE_NO_PAD.encode(payload_bytes);

    let mut mac =
        HmacSha256::new_from_slice(secret).map_err(|_| JoinTokenError::InvalidSignature)?;
    mac.update(payload_b64.as_bytes());
    let sig_b64 = URL_SAFE_NO_PAD.encode(mac.finalize().into_bytes());

    Ok(format!("{payload_b64}.{sig_b64}"))
}

pub fn verify_join_token(
    token: &str,
    secret: &[u8],
    now_unix: i64,
) -> Result<JoinTokenClaims, JoinTokenError> {
    let Some((payload_b64, sig_b64)) = token.split_once('.') else {
        return Err(JoinTokenError::Malformed);
    };
    if sig_b64.contains('.') {
        return Err(JoinTokenError::Malformed);
    }

    let sig_bytes = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| JoinTokenError::Malformed)?;

    let mut mac =
        HmacSha256::new_from_slice(secret).map_err(|_| JoinTokenError::InvalidSignature)?;
    mac.update(payload_b64.as_bytes());
    mac.verify_slice(&sig_bytes)
        .map_err(|_| JoinTokenError::InvalidSignature)?;

    let payload_bytes = URL_SAFE_NO_PAD
        .decode(payload_b64)
        .map_err(|_| JoinTokenError::InvalidPayload)?;
    let claims: JoinTokenClaims =
        serde_json::from_slice(&payload_bytes).map_err(|_| JoinTokenError::InvalidPayload)?;

    if claims.expires_at <= now_unix {
        return Err(JoinTokenError::Expired);
    }

    Ok(claims)
}

/// Header carrying the base64url HMAC-SHA256 of a loot checkpoint body.
pub const LOOT_CHECKPOINT_SIGNATURE_HEADER: &str = "x-black-road-signature";
pub const LOOT_CHECKPOINT_MAX_SKEW_SECS: i64 = 300;
pub const LOOT_CHECKPOINT_MAX_DROPS: usize = 64;
pub const LOOT_DROP_MAX_QUANTITY: u32 = 999;
pub const LOOT_GOLD_MAX_PER_AWARD: u64 = 1_000_000;
const LOOT_CHECKPOINT_DOMAIN: &[u8] = b"loot-checkpoint.";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CheckpointReason {
    BossKill,
    ZoneCleared,
    Waypoint,
    QuestCompleted,
    TitanSummoned,
    /// Potions or elixirs drunk mid-match (saved at once so Layer 1 never lags the belt).
    ItemsConsumed,
    /// Stat points spent mid-match (saved at once, after the experience that earned them).
    StatsAllocated,
    LobbyClosed,
    Periodic,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootItem {
    pub item_template_id: ItemTemplateId,
    pub quantity: u32,
    /// Presentation copy from the catalog so the thin client never needs its own item table.
    #[serde(default)]
    pub display_name: String,
    #[serde(default)]
    pub rarity: Option<ItemRarity>,
}

/// One stack in a sandbox bag, with the catalog copy a client needs to show and compare it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BagItemView {
    /// Room-local handle (sandbox items have no database id).
    pub uid: u32,
    pub item_template_id: ItemTemplateId,
    pub quantity: u32,
    pub display_name: String,
    #[serde(default)]
    pub description: String,
    pub rarity: ItemRarity,
    pub kind: ItemKind,
    #[serde(default)]
    pub equip_slot: Option<EquipSlot>,
    #[serde(default)]
    pub requirements: EquipRequirements,
    #[serde(default)]
    pub stat_modifiers: Vec<StatModifier>,
    #[serde(default)]
    pub set_id: Option<SetId>,
    /// The hero meets the requirements right now (equipment only).
    #[serde(default)]
    pub can_equip: bool,
}

/// A worn sandbox item.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BagSlotView {
    pub slot: EquipSlot,
    pub item: BagItemView,
}

/// One personal drop rolled by Layer 2 for a single recipient.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootDrop {
    pub recipient: CharacterId,
    pub item_template_id: ItemTemplateId,
    pub quantity: u32,
    #[serde(default)]
    pub source_monster_id: Option<MonsterId>,
    /// Characters present for the kill; seeds the party trade window.
    #[serde(default)]
    pub participants: Vec<CharacterId>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoldAward {
    pub character_id: CharacterId,
    pub amount: u64,
}

/// A waypoint a character discovered by reaching its zone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WaypointUnlock {
    pub character_id: CharacterId,
    pub zone_id: ZoneId,
}

/// A quest's counters as the game server last saw them (Layer 1 merges them monotonically).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestUpdate {
    pub character_id: CharacterId,
    #[serde(flatten)]
    pub progress: QuestProgress,
}

/// Items a character spent mid-match (a summoning stone placed on an altar).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemConsumption {
    pub character_id: CharacterId,
    pub item_template_id: ItemTemplateId,
    pub quantity: u32,
}

/// Stat points one character spent mid-match, on top of what Layer 1 already holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatAllocation {
    pub character_id: CharacterId,
    pub points: PrimaryStats,
}

/// Experience earned by one character since the previous checkpoint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct XpAward {
    pub character_id: CharacterId,
    pub amount: u64,
}

/// Idempotent batch of personal loot that Layer 2 flushes to Layer 1 at checkpoints.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootCheckpoint {
    pub checkpoint_id: uuid::Uuid,
    pub lobby_id: LobbyId,
    pub reason: CheckpointReason,
    pub issued_at: i64,
    #[serde(default)]
    pub drops: Vec<LootDrop>,
    #[serde(default)]
    pub gold: Vec<GoldAward>,
    #[serde(default)]
    pub xp: Vec<XpAward>,
    #[serde(default)]
    pub waypoints: Vec<WaypointUnlock>,
    #[serde(default)]
    pub quests: Vec<QuestUpdate>,
    #[serde(default)]
    pub consumed: Vec<ItemConsumption>,
    #[serde(default)]
    pub allocations: Vec<StatAllocation>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LootCheckpointError {
    #[error("loot checkpoint signature is invalid")]
    InvalidSignature,
    #[error("loot checkpoint payload could not be decoded")]
    Malformed,
    #[error("loot checkpoint timestamp is outside the accepted window")]
    Stale,
    #[error("loot checkpoint carries no loot")]
    Empty,
    #[error("loot checkpoint carries more than {LOOT_CHECKPOINT_MAX_DROPS} drops")]
    TooManyDrops,
    #[error("drop quantity must be between 1 and {LOOT_DROP_MAX_QUANTITY}")]
    InvalidQuantity,
    #[error("gold award must be between 1 and {LOOT_GOLD_MAX_PER_AWARD}")]
    InvalidGold,
    #[error("xp award must be between 1 and {XP_MAX_PER_AWARD}")]
    InvalidXp,
    #[error("drop recipient was not a participant of the kill")]
    RecipientNotParticipant,
    #[error("a stat allocation must spend between 1 and every point of the level cap")]
    InvalidAllocation,
}

impl LootCheckpoint {
    pub fn validate(&self) -> Result<(), LootCheckpointError> {
        if self.drops.is_empty()
            && self.gold.is_empty()
            && self.xp.is_empty()
            && self.waypoints.is_empty()
            && self.quests.is_empty()
            && self.consumed.is_empty()
            && self.allocations.is_empty()
        {
            return Err(LootCheckpointError::Empty);
        }
        if self.drops.len() > LOOT_CHECKPOINT_MAX_DROPS
            || self.gold.len() > LOOT_CHECKPOINT_MAX_DROPS
            || self.xp.len() > LOOT_CHECKPOINT_MAX_DROPS
            || self.waypoints.len() > LOOT_CHECKPOINT_MAX_DROPS
            || self.quests.len() > LOOT_CHECKPOINT_MAX_DROPS
            || self.consumed.len() > LOOT_CHECKPOINT_MAX_DROPS
            || self.allocations.len() > LOOT_CHECKPOINT_MAX_DROPS
        {
            return Err(LootCheckpointError::TooManyDrops);
        }
        let most_points = total_stat_points_for_level(MAX_CHARACTER_LEVEL);
        if self
            .allocations
            .iter()
            .any(|a| a.points.total() == 0 || a.points.total() > most_points)
        {
            return Err(LootCheckpointError::InvalidAllocation);
        }
        if self
            .consumed
            .iter()
            .any(|c| c.quantity == 0 || c.quantity > LOOT_DROP_MAX_QUANTITY)
        {
            return Err(LootCheckpointError::InvalidQuantity);
        }
        for drop in &self.drops {
            if drop.quantity == 0 || drop.quantity > LOOT_DROP_MAX_QUANTITY {
                return Err(LootCheckpointError::InvalidQuantity);
            }
            if !drop.participants.is_empty() && !drop.participants.contains(&drop.recipient) {
                return Err(LootCheckpointError::RecipientNotParticipant);
            }
        }
        if self
            .gold
            .iter()
            .any(|award| award.amount == 0 || award.amount > LOOT_GOLD_MAX_PER_AWARD)
        {
            return Err(LootCheckpointError::InvalidGold);
        }
        if self
            .xp
            .iter()
            .any(|award| award.amount == 0 || award.amount > XP_MAX_PER_AWARD)
        {
            return Err(LootCheckpointError::InvalidXp);
        }
        Ok(())
    }

    /// Every character referenced by the checkpoint, sorted for deterministic row locking.
    pub fn characters(&self) -> Vec<CharacterId> {
        let mut ids: Vec<CharacterId> = self
            .drops
            .iter()
            .flat_map(|d| std::iter::once(d.recipient).chain(d.participants.iter().copied()))
            .chain(self.gold.iter().map(|g| g.character_id))
            .chain(self.xp.iter().map(|x| x.character_id))
            .chain(self.waypoints.iter().map(|w| w.character_id))
            .chain(self.quests.iter().map(|q| q.character_id))
            .chain(self.consumed.iter().map(|c| c.character_id))
            .chain(self.allocations.iter().map(|a| a.character_id))
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }
}

fn loot_checkpoint_mac(body: &[u8], secret: &[u8]) -> Result<HmacSha256, LootCheckpointError> {
    domain_mac(LOOT_CHECKPOINT_DOMAIN, body, secret)
}

fn domain_mac(domain: &[u8], body: &[u8], secret: &[u8]) -> Result<HmacSha256, LootCheckpointError> {
    let mut mac =
        HmacSha256::new_from_slice(secret).map_err(|_| LootCheckpointError::InvalidSignature)?;
    mac.update(domain);
    mac.update(body);
    Ok(mac)
}

const ROOM_REPORT_DOMAIN: &[u8] = b"room-report.";

/// A lobby room telling Layer 1 it is alive (every few seconds, with its player count) or that
/// it has ended (sent after all of its checkpoints). Signed like loot checkpoints, under its own
/// domain so neither message can be replayed as the other.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoomReport {
    pub lobby_id: LobbyId,
    pub players: u32,
    pub ended: bool,
    pub issued_at: i64,
    /// For each persisted hero the room has seen: the newest town change it has applied.
    #[serde(default)]
    pub synced: Vec<SyncCursor>,
}

/// One hero's position in the town-change journal. A hero's own changes are written one at a
/// time (under its row lock), so its ids only grow and nothing behind the cursor can appear late.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncCursor {
    pub character_id: CharacterId,
    pub through: i64,
}

/// Most town changes one heartbeat reply carries (the rest follow on the next one).
pub const ROOM_SYNC_MAX_CHANGES: usize = 64;

/// Layer 1's answer: `close` orders the room to send everyone home and end (the host closed
/// the lobby); `changes` are town actions its heroes took mid-match, oldest first.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct RoomReportReply {
    pub close: bool,
    #[serde(default)]
    pub changes: Vec<RoomSyncEntry>,
}

/// One town action a hero took through Layer 1 while its match runs.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomSyncEntry {
    /// Ever-growing journal id (`room_sync_changes.id`).
    pub seq: i64,
    pub character_id: CharacterId,
    pub change: RoomChange,
}

/// What the room must apply to a hero after a town action. Layer 1 stays the authority for
/// everything here; the room only mirrors it on the live hero.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum RoomChange {
    /// Potions (backpack) or summoning stones (backpack + bank) gained (+) or lost (-) through
    /// crafting, the merchant, quest rewards, the bank or destroying them.
    Items {
        item_template_id: ItemTemplateId,
        delta: i64,
    },
    /// The Paper-Doll changed: every worn-gear and set modifier now in effect.
    Gear { modifiers: Vec<StatModifier> },
    /// Accepted (or completed, not turned in) quests after accepting, abandoning or turning in.
    Quests { active: Vec<QuestProgress> },
    /// Experience granted outside the room (quest turn-ins).
    Xp { amount: u64 },
}

pub fn sign_room_report(
    report: &RoomReport,
    secret: &[u8],
) -> Result<(Vec<u8>, String), LootCheckpointError> {
    let body = serde_json::to_vec(report).map_err(|_| LootCheckpointError::Malformed)?;
    let signature = URL_SAFE_NO_PAD.encode(
        domain_mac(ROOM_REPORT_DOMAIN, &body, secret)?
            .finalize()
            .into_bytes(),
    );
    Ok((body, signature))
}

pub fn verify_room_report(
    body: &[u8],
    signature: &str,
    secret: &[u8],
    now_unix: i64,
) -> Result<RoomReport, LootCheckpointError> {
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(signature.trim())
        .map_err(|_| LootCheckpointError::InvalidSignature)?;
    domain_mac(ROOM_REPORT_DOMAIN, body, secret)?
        .verify_slice(&sig_bytes)
        .map_err(|_| LootCheckpointError::InvalidSignature)?;
    let report: RoomReport =
        serde_json::from_slice(body).map_err(|_| LootCheckpointError::Malformed)?;
    if (now_unix - report.issued_at).abs() > LOOT_CHECKPOINT_MAX_SKEW_SECS {
        return Err(LootCheckpointError::Stale);
    }
    Ok(report)
}

/// Serializes and signs a checkpoint; send `body` verbatim with the signature header.
pub fn sign_loot_checkpoint(
    checkpoint: &LootCheckpoint,
    secret: &[u8],
) -> Result<(Vec<u8>, String), LootCheckpointError> {
    let body = serde_json::to_vec(checkpoint).map_err(|_| LootCheckpointError::Malformed)?;
    let signature =
        URL_SAFE_NO_PAD.encode(loot_checkpoint_mac(&body, secret)?.finalize().into_bytes());
    Ok((body, signature))
}

pub fn verify_loot_checkpoint(
    body: &[u8],
    signature: &str,
    secret: &[u8],
    now_unix: i64,
) -> Result<LootCheckpoint, LootCheckpointError> {
    let sig_bytes = URL_SAFE_NO_PAD
        .decode(signature.trim())
        .map_err(|_| LootCheckpointError::InvalidSignature)?;
    loot_checkpoint_mac(body, secret)?
        .verify_slice(&sig_bytes)
        .map_err(|_| LootCheckpointError::InvalidSignature)?;
    let checkpoint: LootCheckpoint =
        serde_json::from_slice(body).map_err(|_| LootCheckpointError::Malformed)?;
    if (now_unix - checkpoint.issued_at).abs() > LOOT_CHECKPOINT_MAX_SKEW_SECS {
        return Err(LootCheckpointError::Stale);
    }
    checkpoint.validate()?;
    Ok(checkpoint)
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub z: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, z: 0.0 };

    pub const fn new(x: f32, z: f32) -> Self {
        Self { x, z }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.z.is_finite()
    }

    pub fn scale(self, factor: f32) -> Self {
        Self {
            x: self.x * factor,
            z: self.z * factor,
        }
    }

    pub fn length_sq(self) -> f32 {
        self.x * self.x + self.z * self.z
    }

    pub fn length(self) -> f32 {
        self.length_sq().sqrt()
    }

    pub fn distance_sq(self, other: Self) -> f32 {
        (other - self).length_sq()
    }

    pub fn distance_to(self, other: Self) -> f32 {
        self.distance_sq(other).sqrt()
    }

    pub fn normalized(self) -> Self {
        let len = self.length();
        if len > 1e-6 {
            Self {
                x: self.x / len,
                z: self.z / len,
            }
        } else {
            Self::ZERO
        }
    }

    /// Yaw angle in radians on the XZ plane (`0.0` = +Z, `+PI/2` = +X), matching Godot Y-rotation.
    pub fn facing_angle_to(self, target: Self) -> f32 {
        let delta = target - self;
        delta.x.atan2(delta.z)
    }
}

impl std::ops::Add for Vec2 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            x: self.x + other.x,
            z: self.z + other.z,
        }
    }
}

impl std::ops::Sub for Vec2 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self {
            x: self.x - other.x,
            z: self.z - other.z,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CastTarget {
    SelfTarget,
    Entity { entity_id: EntityId },
    Point { pos: Vec2 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PracticeEncounter {
    Targets,
    Allies,
    Boss,
}

/// Only the private playground accepts these commands. A restart replaces every actor
/// except the connection's entity id, so old targets, projectiles and casts cannot carry over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum PlaygroundAction {
    Restart {
        class_id: ClassId,
        level: u8,
        encounter: PracticeEncounter,
        /// One-based starting phase for the boss.
        phase: u8,
    },
    Rules {
        free_cast: bool,
        death_protection: bool,
    },
    Refill,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaygroundView {
    pub encounter: PracticeEncounter,
    pub boss_name: String,
    pub phases: Vec<String>,
    pub start_phase: u8,
    pub free_cast: bool,
    pub death_protection: bool,
}

/// Client-engine-agnostic intents sent from Layer 3 (Godot/Unity) to Layer 2 (30 Hz Rust Server).
/// Notice: AI Party Bots added later can emit this exact same enum server-side!
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientIntent {
    Playground {
        command: PlaygroundAction,
    },
    MoveTo {
        pos: Vec2,
    },
    AttackEntity {
        target: EntityId,
    },
    /// Walk toward `pos` and fight the nearest hostile in sight on the way (the "A + click"
    /// order). The server picks every target.
    AttackMove {
        pos: Vec2,
    },
    /// Sandbox heroes only: wear an item from the room-only sandbox bag (`slot`: a ring finger,
    /// or `None` for the first free compatible slot). Persisted heroes change gear in Layer 1.
    EquipSandboxItem {
        uid: u32,
        #[serde(default)]
        slot: Option<EquipSlot>,
    },
    /// Sandbox heroes only: take a worn item back into the sandbox bag.
    UnequipSandboxItem {
        slot: EquipSlot,
    },
    Stop,
    CastAbility {
        slot: HotkeySlot,
        target: CastTarget,
    },
    /// Spend unspent stat points on primary stats, mid-match too (persisted heroes are saved
    /// through a checkpoint; sandbox heroes keep them for the session).
    AllocateStats {
        points: PrimaryStats,
    },
    /// Drink a potion or elixir the hero carries (by template: stacks are interchangeable).
    UseConsumable {
        item_template_id: ItemTemplateId,
    },
    TravelWaypoint {
        destination_zone: ZoneId,
    },
    /// Place a summoning stone on the zone's altar to awaken its Titan.
    AwakenTitan {
        boss_id: BossId,
    },
    RequestDirectTrade {
        target_character_id: CharacterId,
    },
    RequestCraftCommission {
        crafter_character_id: CharacterId,
        recipe_id: RecipeId,
        material_instance_ids: Vec<ItemInstanceId>,
        tip_gold: u64,
    },
    RespondCraftCommission {
        order_id: CraftOrderId,
        accept: bool,
    },
}

/// Static entity archetype metadata sent when an entity enters a client's view.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EntityKind {
    Player {
        class_id: ClassId,
        visual_rig_id: String,
        level: u8,
        /// Experience bar (presentation copy; the curve lives in `rpg_core::progression`).
        #[serde(default)]
        xp: XpProgress,
        /// Rage / energy / mana, so clients color and name the resource bar.
        #[serde(default)]
        resource_type: Option<ResourceType>,
    },
    TrainingDummy,
    Enemy {
        monster_id: MonsterId,
        visual_rig_id: String,
        rank: MonsterRank,
        boss_id: Option<BossId>,
        level: u8,
    },
}

/// One castable hotbar entry, so thin clients can label Q/W/E/R/D and show cooldowns
/// without bundling `data/abilities.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilitySlotInfo {
    pub slot: HotkeySlot,
    pub ability_id: AbilityId,
    pub display_name: String,
    pub target_type: TargetType,
    pub range: f32,
    pub radius: f32,
    pub cast_time_secs: f32,
    pub cooldown_secs: f32,
    pub resource_cost: f32,
    pub vfx_id: String,
}

impl AbilitySlotInfo {
    pub fn from_def(def: &AbilityDef) -> Self {
        Self {
            slot: def.slot,
            ability_id: def.id.clone(),
            display_name: def.display_name.clone(),
            target_type: def.target_type,
            range: def.range,
            radius: def.radius,
            cast_time_secs: def.cast_time_secs,
            cooldown_secs: def.cooldown_secs,
            resource_cost: def.resource_cost,
            vfx_id: def.vfx_id.clone(),
        }
    }
}

/// Full entity spawn descriptor sent on `Welcome` and `EntitySpawned`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntityDescriptor {
    pub id: EntityId,
    pub display_name: String,
    pub kind: EntityKind,
    pub pos: Vec2,
    pub facing_radians: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub resource: f32,
    pub max_resource: f32,
    pub attack_range: f32,
    pub move_speed: f32,
    /// Castable hotbar (players only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub abilities: Vec<AbilitySlotInfo>,
    /// Potion belt: the consumables this hero can drink (players only).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumables: Vec<ConsumableSlotInfo>,
}

/// One consumable on a hero's potion belt, with presentation copy for thin clients.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsumableSlotInfo {
    pub item_template_id: ItemTemplateId,
    pub display_name: String,
    pub description: String,
    pub rarity: ItemRarity,
    /// How many the hero carries; `None` for sandbox heroes (unlimited).
    pub quantity: Option<u32>,
    pub cooldown_group: String,
    pub cooldown_secs: f32,
    pub required_level: u8,
}

/// A potion belt cooldown group still cooling down.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsumableCooldownSnapshot {
    pub cooldown_group: String,
    pub remaining_secs: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveStatusSnapshot {
    pub status_id: StatusId,
    pub stacks: u8,
    pub remaining_secs: f32,
    /// Remaining damage-absorb pool for shield statuses (0 otherwise).
    #[serde(default)]
    pub shield: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilityCooldownSnapshot {
    pub slot: HotkeySlot,
    pub remaining_secs: f32,
}

/// An in-progress cast-time ability (drives the client cast bar).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CastingSnapshot {
    pub ability_id: AbilityId,
    pub remaining_secs: f32,
    pub total_secs: f32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntitySnapshot {
    pub id: EntityId,
    pub pos: Vec2,
    /// Yaw angle in radians on the XZ plane (`0.0` = +Z, `+PI/2` = +X).
    pub facing_radians: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub resource: f32,
    pub max_resource: f32,
    pub active_statuses: Vec<ActiveStatusSnapshot>,
    /// Hotbar slots still cooling down (players only; empty = all ready).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cooldowns: Vec<AbilityCooldownSnapshot>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub casting: Option<CastingSnapshot>,
    /// Potion belt groups still cooling down (players only; empty = all ready).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub consumable_cooldowns: Vec<ConsumableCooldownSnapshot>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum CombatEvent {
    DamageDealt {
        source: EntityId,
        target: EntityId,
        amount: f32,
        is_crit: bool,
        blocked: f32,
        /// Damage soaked by shields before reaching HP.
        #[serde(default)]
        absorbed: f32,
        /// A damage-over-time tick (no swing or projectile from the source).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        periodic: bool,
    },
    HealingDone {
        source: EntityId,
        target: EntityId,
        amount: f32,
    },
    /// A cast began. `target` is the server-resolved target; `cast_time_secs == 0` means it
    /// resolves in the same tick (an `AbilityResolved` follows).
    AbilityCastStarted {
        caster: EntityId,
        ability_id: AbilityId,
        target: CastTarget,
        #[serde(default)]
        cast_time_secs: f32,
    },
    /// An ability landed: where (for VFX placement) and on whom.
    AbilityResolved {
        caster: EntityId,
        ability_id: AbilityId,
        vfx_id: String,
        origin: Vec2,
        pos: Vec2,
        radius: f32,
        targets: Vec<EntityId>,
    },
    /// A cast-time ability was cancelled (movement) before resolving; cost and cooldown refunded.
    CastInterrupted {
        caster: EntityId,
        ability_id: AbilityId,
    },
    /// A monster winds up an area attack: warning circle now, damage in `detonate_in_secs`
    /// (an `AbilityResolved` with `ability_id == skill_id` follows when it lands).
    BossTelegraph {
        boss: EntityId,
        pos: Vec2,
        radius: f32,
        detonate_in_secs: f32,
        #[serde(default)]
        skill_id: String,
        /// Inverted circle: only inside it is safe (`MonsterSkillDef::safe_inside`).
        #[serde(default)]
        safe_inside: bool,
    },
    /// A multi-phase boss crossed an HP threshold. `phase` is 1-based for display.
    BossPhaseChanged {
        boss: EntityId,
        phase: u8,
        name: String,
    },
    /// A sandbox hero's bag changed (loot, equip, unequip). Nothing in it is saved: it lives in
    /// the room and is gone when the hero leaves. `stats` are the hero's stats with that gear.
    SandboxBagUpdated {
        recipient: EntityId,
        backpack: Vec<BagItemView>,
        equipped: Vec<BagSlotView>,
        sets: Vec<ActiveSetBonus>,
        stats: DerivedStats,
    },
    /// Personal loot rolled for one player from one kill. `saved` is false in sandbox rooms
    /// (no Layer 1 character), so the client can say the drop is not persisted.
    LootDropped {
        recipient: EntityId,
        source: EntityId,
        items: Vec<LootItem>,
        gold: u64,
        saved: bool,
    },
    /// Experience earned by one player from one kill; `progress` is the bar after the gain.
    XpGained {
        recipient: EntityId,
        source: EntityId,
        amount: u64,
        progress: XpProgress,
        saved: bool,
    },
    /// The party travelled: every client also receives a fresh `Welcome` for the new zone.
    ZoneTravelled {
        traveller: EntityId,
        zone_id: ZoneId,
        display_name: String,
    },
    /// A hero discovered this zone's waypoint (`saved` when it is persisted to Layer 1).
    WaypointDiscovered {
        entity: EntityId,
        zone_id: ZoneId,
        display_name: String,
        saved: bool,
    },
    /// An accepted quest's counters moved (full view, so the client just re-renders it).
    QuestProgressed {
        entity: EntityId,
        quest: QuestView,
        saved: bool,
    },
    /// A hero placed a summoning stone on the altar and the Titan rose (`boss` is its entity).
    TitanAwakened {
        boss: EntityId,
        boss_id: BossId,
        display_name: String,
        awakened_by: EntityId,
        /// The stone came out of a persisted hero's bags.
        stone_consumed: bool,
    },
    /// A hero drank a potion or elixir. `remaining` is what it still carries (`None` = sandbox).
    ConsumableUsed {
        entity: EntityId,
        item_template_id: ItemTemplateId,
        display_name: String,
        hp_restored: f32,
        resource_restored: f32,
        #[serde(default)]
        status_id: Option<StatusId>,
        remaining: Option<u32>,
        cooldown_group: String,
        cooldown_secs: f32,
    },
    /// A hero's potion belt changed outside a drink (potions looted mid-match); the full belt.
    BeltUpdated {
        entity: EntityId,
        consumables: Vec<ConsumableSlotInfo>,
    },
    /// The altar can awaken its Titan again (it was slain, or it sank back after a wipe).
    AltarReady {
        boss_id: BossId,
    },
    /// A player reached a new level mid-fight: stats re-derived, HP and resource refilled.
    LevelUp {
        entity: EntityId,
        level: u8,
        max_hp: f32,
        max_resource: f32,
        /// Unspent stat points after this level-up (spent from the Hero window, `AllocateStats`).
        stat_points: u32,
    },
    /// The hero's quest log changed outside the fight (accepted, abandoned or turned in in town).
    QuestsUpdated {
        entity: EntityId,
        quests: Vec<QuestView>,
    },
    /// A hero's point budget: sent when it enters the room and after each `AllocateStats`.
    StatPointsUpdated {
        entity: EntityId,
        stat_points: u32,
        allocated: PrimaryStats,
        stats: DerivedStats,
    },
}

impl CombatEvent {
    /// Events that change what the player owns or knows (loot, XP, quests, belt, travel...).
    /// A lagging client may skip combat feedback, but these must still reach it late rather
    /// than never; cosmetic ones (damage numbers, casts, telegraphs) are fine to lose.
    pub fn must_arrive(&self) -> bool {
        !matches!(
            self,
            CombatEvent::DamageDealt { .. }
                | CombatEvent::HealingDone { .. }
                | CombatEvent::AbilityCastStarted { .. }
                | CombatEvent::AbilityResolved { .. }
                | CombatEvent::CastInterrupted { .. }
                | CombatEvent::BossTelegraph { .. }
        )
    }
}

/// A zone's waypoint stone as one hero sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WaypointView {
    pub pos: Vec2,
    /// `rpg_core::world::WAYPOINT_USE_RADIUS`, so clients know when the hero can travel.
    pub use_radius: f32,
    pub destinations: Vec<TravelOption>,
}

/// A Titan altar as one hero sees it.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AltarView {
    pub boss_id: BossId,
    pub display_name: String,
    pub pos: Vec2,
    pub use_radius: f32,
    pub summoning_item_id: ItemTemplateId,
    pub summoning_item_name: String,
    /// The Titan is dormant and can be awakened.
    pub ready: bool,
    /// Stones this hero carries (`None` for sandbox heroes, who awaken for free).
    pub stones_carried: Option<u32>,
}

/// Compact 20–30 Hz state snapshot broadcast by Layer 2 to all clients in a zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerSnapshot {
    pub tick: u64,
    pub zone_id: ZoneId,
    pub entities: Vec<EntitySnapshot>,
    pub events: Vec<CombatEvent>,
}

/// Top-level message envelope sent from Layer 3 client to Layer 2 game server.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "msg", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        display_name: String,
        class_id: ClassId,
        #[serde(default)]
        level: Option<u8>,
        #[serde(default)]
        room_id: Option<LobbyId>,
        #[serde(default)]
        join_token: Option<String>,
    },
    Intent {
        intent: ClientIntent,
    },
    Ping {
        client_time_ms: u64,
    },
}

/// Top-level message envelope sent from Layer 2 game server to Layer 3 client.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "msg", rename_all = "snake_case")]
pub enum ServerMessage {
    Welcome {
        your_entity_id: EntityId,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        playground: Option<PlaygroundView>,
        tick_rate_hz: u16,
        zone_id: ZoneId,
        room_id: LobbyId,
        entities: Vec<EntityDescriptor>,
        /// The zone's waypoint stone and where this hero can travel from it (`None` = no stone).
        #[serde(default)]
        waypoint: Option<WaypointView>,
        /// This hero's accepted quests (quest tracker).
        #[serde(default)]
        quests: Vec<QuestView>,
        /// Titan altars in the zone.
        #[serde(default)]
        altars: Vec<AltarView>,
        /// World-to-chart projection and the service points available in this zone.
        #[serde(default, skip_serializing_if = "String::is_empty")]
        zone_name: String,
        #[serde(default = "crate::navigation::default_half_extent")]
        half_extent: f32,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        sites: Vec<crate::world::TownSite>,
        /// The zone's solid scenery, exactly as the server collides against it; clients draw
        /// one prop per obstacle (by `kind`).
        #[serde(default)]
        obstacles: Vec<crate::navigation::ObstacleDef>,
    },
    EntitySpawned {
        entity: EntityDescriptor,
    },
    EntityDespawned {
        entity_id: EntityId,
    },
    Snapshot(ServerSnapshot),
    Pong {
        client_time_ms: u64,
        server_tick: u64,
    },
    Error {
        code: String,
        message: String,
    },
}
