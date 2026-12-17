use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::{
    AccountId, BossId, CharacterId, ClassId, ItemTemplateId, LobbyId, MonsterId, ZoneId,
};
use crate::protocol::Vec2;

pub const DEFAULT_MAX_LOBBY_PLAYERS: u8 = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LobbyStatus {
    Open,
    InProgress,
    Closed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyMemberSnapshot {
    pub account_id: AccountId,
    pub character_id: CharacterId,
    pub class_id: ClassId,
    pub is_ready: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum LobbyValidationError {
    #[error("lobby is not open for changes")]
    LobbyNotOpen,
    #[error("lobby is full (max {max_players} players)")]
    LobbyFull { max_players: u8 },
    #[error("duplicate class `{class_id}` is not allowed in this lobby")]
    DuplicateClassNotAllowed { class_id: ClassId },
    #[error("character is already in this lobby")]
    CharacterAlreadyInLobby,
    #[error("account already has a character in this lobby")]
    AccountAlreadyInLobby,
    #[error("character is locked in another active lobby")]
    CharacterInActiveLobby,
    #[error("cannot start an empty lobby")]
    EmptyLobby,
    #[error("all lobby members must be ready before starting")]
    MembersNotReady,
}

/// Host-configurable rules for a locked 1–8 player session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyConfig {
    pub max_players: u8,
    /// When true, locks boss difficulty to full-party classic TBR tuning.
    pub classic_raid_mode: bool,
    /// When true, players may bring duplicate hero classes (default true in v1).
    pub allow_duplicate_classes: bool,
    /// When true (and not in classic_raid_mode), boss HP/damage scales by active player count.
    pub dynamic_scaling: bool,
}

impl Default for LobbyConfig {
    fn default() -> Self {
        Self {
            max_players: DEFAULT_MAX_LOBBY_PLAYERS,
            classic_raid_mode: false,
            allow_duplicate_classes: true,
            dynamic_scaling: true,
        }
    }
}

pub fn validate_lobby_join(
    status: LobbyStatus,
    config: &LobbyConfig,
    members: &[LobbyMemberSnapshot],
    account_id: AccountId,
    character_id: CharacterId,
    class_id: &ClassId,
    character_active_lobby_id: Option<LobbyId>,
) -> Result<(), LobbyValidationError> {
    if status != LobbyStatus::Open {
        return Err(LobbyValidationError::LobbyNotOpen);
    }
    if character_active_lobby_id.is_some() {
        return Err(LobbyValidationError::CharacterInActiveLobby);
    }
    if members.iter().any(|m| m.character_id == character_id) {
        return Err(LobbyValidationError::CharacterAlreadyInLobby);
    }
    if members.iter().any(|m| m.account_id == account_id) {
        return Err(LobbyValidationError::AccountAlreadyInLobby);
    }
    let max_players = config.max_players.clamp(1, DEFAULT_MAX_LOBBY_PLAYERS);
    if members.len() >= max_players as usize {
        return Err(LobbyValidationError::LobbyFull { max_players });
    }
    if !config.allow_duplicate_classes && members.iter().any(|m| &m.class_id == class_id) {
        return Err(LobbyValidationError::DuplicateClassNotAllowed {
            class_id: class_id.clone(),
        });
    }

    Ok(())
}

pub fn validate_lobby_start(
    status: LobbyStatus,
    members: &[LobbyMemberSnapshot],
) -> Result<(), LobbyValidationError> {
    if status != LobbyStatus::Open {
        return Err(LobbyValidationError::LobbyNotOpen);
    }
    if members.is_empty() {
        return Err(LobbyValidationError::EmptyLobby);
    }
    if members.iter().any(|m| !m.is_ready) {
        return Err(LobbyValidationError::MembersNotReady);
    }

    Ok(())
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootDropEntry {
    pub item_template_id: ItemTemplateId,
    /// Drop chance per player under Personal Loot (`0.0..=1.0`).
    pub drop_chance: f32,
    #[serde(default = "default_min_qty")]
    pub min_quantity: u32,
    #[serde(default = "default_min_qty")]
    pub max_quantity: u32,
}

fn default_min_qty() -> u32 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BossEncounterDef {
    pub id: BossId,
    pub display_name: String,
    pub is_titan: bool,
    pub level: u8,
    /// Baseline HP tuned for a standard 4-player party.
    pub base_hp: f32,
    pub base_damage: f32,
    /// Optional summoning stone required to awaken the boss/Titan.
    #[serde(default)]
    pub summoning_item_id: Option<ItemTemplateId>,
    #[serde(default)]
    pub personal_loot_table: Vec<LootDropEntry>,
    /// Monster archetype (rig, AI, skills) that embodies this encounter. Its HP, damage and
    /// level come from this encounter (`scaled_hp`, `base_damage`, `level`).
    #[serde(default)]
    pub monster_id: Option<MonsterId>,
    /// Where the boss stands when the room opens. `None` = must be summoned (Titans).
    #[serde(default)]
    pub spawn_pos: Option<Vec2>,
}

/// A group of identical monsters placed around `pos` when a room opens; each respawns on its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterSpawnDef {
    pub monster_id: MonsterId,
    pub pos: Vec2,
    #[serde(default = "default_spawn_count")]
    pub count: u8,
    /// Radius of the ring the rest of the group stands on (first one at `pos`).
    #[serde(default)]
    pub spread: f32,
}

fn default_spawn_count() -> u8 {
    1
}

impl BossEncounterDef {
    /// Computes effective boss HP for a 1–8 player lobby.
    /// In Classic Raid Mode, HP stays fixed at 8-player raid tuning.
    pub fn scaled_hp(&self, player_count: u8, config: &LobbyConfig) -> f32 {
        let clamped = player_count.clamp(1, DEFAULT_MAX_LOBBY_PLAYERS);
        if config.classic_raid_mode || !config.dynamic_scaling {
            // Classic TBR raid tuning (equivalent to 6-player full party baseline).
            return self.base_hp * 1.5;
        }
        // Smooth solo-to-8-player scaling curve anchored around 4 players = 1.0x:
        // 1p: 0.45x | 2p: 0.65x | 3p: 0.85x | 4p: 1.0x | 6p: 1.4x | 8p: 1.85x
        let multiplier = match clamped {
            1 => 0.45,
            2 => 0.65,
            3 => 0.85,
            4 => 1.00,
            5 => 1.20,
            6 => 1.40,
            7 => 1.62,
            _ => 1.85,
        };
        self.base_hp * multiplier
    }
}

/// Modular zone definition for the Interconnected Zones + Waypoints world graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneDef {
    pub id: ZoneId,
    pub display_name: String,
    pub is_safe_town: bool,
    pub has_waypoint: bool,
    pub recommended_level_min: u8,
    pub recommended_level_max: u8,
    /// Exported navmesh binary/JSON path loaded by Layer 2 (Pure Rust Game Server).
    pub navmesh_asset: String,
    /// Scene identifier loaded by Layer 3 client (Godot/Unity).
    pub client_scene_id: String,
    #[serde(default)]
    pub connected_zones: Vec<ZoneId>,
    #[serde(default)]
    pub bosses: Vec<BossEncounterDef>,
    /// Ambient monster groups (never in safe towns; see `GameRegistry::validate`).
    #[serde(default)]
    pub spawns: Vec<MonsterSpawnDef>,
}
