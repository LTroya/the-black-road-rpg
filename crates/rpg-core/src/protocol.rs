use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use hmac::{Hmac, KeyInit, Mac};
use serde::{Deserialize, Serialize};
use sha2::Sha256;
use thiserror::Error;

use crate::abilities::HotkeySlot;
use crate::ids::{
    AbilityId, AccountId, BossId, CharacterId, ClassId, CraftOrderId, EntityId, ItemInstanceId,
    LobbyId, RecipeId, StatusId, ZoneId,
};

type HmacSha256 = Hmac<Sha256>;

/// Short-lived signed ticket issued by Layer 1 (`control-plane`) and verified by Layer 2 (`game-server`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JoinTokenClaims {
    pub lobby_id: LobbyId,
    pub account_id: AccountId,
    pub character_id: CharacterId,
    pub game_server_addr: String,
    pub issued_at: i64,
    pub expires_at: i64,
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

/// Client-engine-agnostic intents sent from Layer 3 (Godot/Unity) to Layer 2 (30 Hz Rust Server).
/// Notice: AI Party Bots added later can emit this exact same enum server-side!
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientIntent {
    MoveTo {
        pos: Vec2,
    },
    AttackEntity {
        target: EntityId,
    },
    Stop,
    CastAbility {
        slot: HotkeySlot,
        target: CastTarget,
    },
    UseConsumable {
        item_instance_id: ItemInstanceId,
    },
    TravelWaypoint {
        destination_zone: ZoneId,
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
    },
    TrainingDummy,
    Enemy {
        boss_id: Option<BossId>,
        level: u8,
    },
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
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveStatusSnapshot {
    pub status_id: StatusId,
    pub stacks: u8,
    pub remaining_secs: f32,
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
    },
    HealingDone {
        source: EntityId,
        target: EntityId,
        amount: f32,
    },
    AbilityCastStarted {
        caster: EntityId,
        ability_id: AbilityId,
        target: CastTarget,
    },
    BossTelegraph {
        boss: EntityId,
        pos: Vec2,
        radius: f32,
        detonate_in_secs: f32,
    },
    PersonalLootDropped {
        recipient: CharacterId,
        item_instance_id: ItemInstanceId,
    },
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
        tick_rate_hz: u16,
        zone_id: ZoneId,
        room_id: LobbyId,
        entities: Vec<EntityDescriptor>,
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
