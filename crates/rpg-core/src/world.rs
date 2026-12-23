use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::{
    AccountId, BossId, CharacterId, ClassId, ItemTemplateId, LobbyId, MonsterId, QuestId, ZoneId,
};
use crate::navigation::{ClearLaneDef, ObstacleDef, ObstacleScatterDef};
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
pub struct BossEncounterDef {
    pub id: BossId,
    pub display_name: String,
    pub is_titan: bool,
    pub level: u8,
    /// Baseline HP tuned for a standard 4-player party.
    pub base_hp: f32,
    pub base_damage: f32,
    /// Summoning stone that awakens the boss at its altar. With one, the boss is not in the
    /// room when it opens: a hero carrying the stone uses the altar (the stone is consumed) and
    /// the boss rises at `spawn_pos`. Its loot comes from the monster's own loot table.
    #[serde(default)]
    pub summoning_item_id: Option<ItemTemplateId>,
    /// Where heroes stand to awaken a summoned boss.
    #[serde(default)]
    pub altar_pos: Option<Vec2>,
    /// Monster archetype (rig, AI, skills) that embodies this encounter. Its HP, damage and
    /// level come from this encounter (`scaled_hp`, `base_damage`, `level`).
    #[serde(default)]
    pub monster_id: Option<MonsterId>,
    /// Where the boss stands (from the start, or once awakened).
    #[serde(default)]
    pub spawn_pos: Option<Vec2>,
}

/// Heroes awaken a summoned boss from within this distance of its altar.
pub const ALTAR_USE_RADIUS: f32 = 4.5;

impl BossEncounterDef {
    pub fn is_summoned(&self) -> bool {
        self.summoning_item_id.is_some()
    }
}

/// Why an altar refused to awaken its boss.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum AwakenError {
    #[error("there is no altar for '{0}' here")]
    UnknownAltar(BossId),
    #[error("the Titan is already awake")]
    AlreadyAwake,
    #[error("stand next to the altar to awaken the Titan")]
    TooFarFromAltar,
    #[error("you need a {0} to awaken the Titan")]
    MissingStone(String),
    #[error("the dead cannot awaken a Titan")]
    Dead,
}

impl AwakenError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownAltar(_) => "unknown_altar",
            Self::AlreadyAwake => "titan_already_awake",
            Self::TooFarFromAltar => "too_far_from_altar",
            Self::MissingStone(_) => "missing_summoning_stone",
            Self::Dead => "dead",
        }
    }
}

/// A group of identical monsters placed around `pos` when a room opens; each respawns on its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterSpawnDef {
    pub monster_id: MonsterId,
    /// Groups the normal and elite packs that share a landmark on the map.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub camp: Option<String>,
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

/// The published map chapter and its quest order, including the road to the next zone.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneGuideDef {
    pub slug: String,
    #[serde(default)]
    pub quests: Vec<QuestId>,
}

/// Town squares where players can open a service. The control plane still
/// handles every inventory, quest and merchant transaction.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TownService {
    Merchant,
    Professions,
    Quests,
    Bank,
    Orders,
    Training,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TownSite {
    pub service: TownService,
    pub display_name: String,
    pub pos: Vec2,
    pub hint: String,
}

/// Modular zone definition for the Interconnected Zones + Waypoints world graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ZoneDef {
    pub id: ZoneId,
    pub display_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guide: Option<ZoneGuideDef>,
    pub is_safe_town: bool,
    pub has_waypoint: bool,
    /// Distance in metres from the origin to each playable edge.
    #[serde(default = "crate::navigation::default_half_extent")]
    pub half_extent: f32,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub sites: Vec<TownSite>,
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
    /// Where the waypoint stone stands; travel starts within `WAYPOINT_USE_RADIUS` of it.
    #[serde(default = "default_waypoint_pos")]
    pub waypoint_pos: Vec2,
    /// Hand-placed solid scenery (walls, pillars, standing stones); see `navigation`.
    #[serde(default)]
    pub obstacles: Vec<ObstacleDef>,
    /// Seeded solid scenery scattered over the free ground (boulders, dead trees).
    #[serde(default)]
    pub obstacle_scatter: Vec<ObstacleScatterDef>,
    /// Roads and trails the scatter never blocks.
    #[serde(default)]
    pub clear_lanes: Vec<ClearLaneDef>,
}

fn default_waypoint_pos() -> Vec2 {
    Vec2::new(-3.0, -2.0)
}

/// How close (m) a hero must stand to the waypoint stone to travel.
pub const WAYPOINT_USE_RADIUS: f32 = 4.5;
/// Every hero knows the way home: the first safe town is always unlocked.
pub const STARTING_WAYPOINT: &str = "sanctuary_town";

/// How a destination is reached from the current zone's waypoint stone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TravelRoute {
    /// The road onward / back to a connected zone (always open).
    Road,
    /// A waypoint the traveller has already discovered.
    Waypoint,
}

/// One destination offered by a waypoint stone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TravelOption {
    pub zone_id: ZoneId,
    pub display_name: String,
    pub route: TravelRoute,
    pub recommended_level_min: u8,
    pub recommended_level_max: u8,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TravelError {
    #[error("unknown zone '{0}'")]
    UnknownZone(ZoneId),
    #[error("already in '{0}'")]
    AlreadyThere(ZoneId),
    #[error("'{0}' is neither a connected road nor a discovered waypoint")]
    NotReachable(ZoneId),
    #[error("stand next to the waypoint stone to travel")]
    TooFarFromWaypoint,
    #[error("cannot travel while monsters are fighting the party")]
    InCombat,
}

impl TravelError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::UnknownZone(_) => "unknown_zone",
            Self::AlreadyThere(_) => "already_there",
            Self::NotReachable(_) => "waypoint_not_reachable",
            Self::TooFarFromWaypoint => "too_far_from_waypoint",
            Self::InCombat => "in_combat",
        }
    }
}

/// Destinations from `current`: connected roads first, then other discovered waypoints.
pub fn travel_options(
    zones: &std::collections::HashMap<ZoneId, ZoneDef>,
    current: &ZoneId,
    unlocked: &[ZoneId],
) -> Vec<TravelOption> {
    let Some(here) = zones.get(current) else {
        return Vec::new();
    };
    let option = |zone: &ZoneDef, route| TravelOption {
        zone_id: zone.id.clone(),
        display_name: zone.display_name.clone(),
        route,
        recommended_level_min: zone.recommended_level_min,
        recommended_level_max: zone.recommended_level_max,
    };
    let mut out: Vec<TravelOption> = here
        .connected_zones
        .iter()
        .filter_map(|id| zones.get(id))
        .map(|zone| option(zone, TravelRoute::Road))
        .collect();
    let mut waypoints: Vec<&ZoneDef> = unlocked
        .iter()
        .filter(|id| *id != current && !here.connected_zones.contains(id))
        .filter_map(|id| zones.get(id))
        .filter(|zone| zone.has_waypoint)
        .collect();
    waypoints.sort_by_key(|zone| (zone.recommended_level_min, zone.id.as_str().to_owned()));
    waypoints.dedup_by(|a, b| a.id == b.id);
    out.extend(waypoints.into_iter().map(|zone| option(zone, TravelRoute::Waypoint)));
    out
}

/// Server-side travel check: a reachable destination, at the stone, with no fight going on.
pub fn validate_travel(
    zones: &std::collections::HashMap<ZoneId, ZoneDef>,
    current: &ZoneId,
    destination: &ZoneId,
    unlocked: &[ZoneId],
    distance_to_waypoint: f32,
    in_combat: bool,
) -> Result<TravelRoute, TravelError> {
    if !zones.contains_key(destination) {
        return Err(TravelError::UnknownZone(destination.clone()));
    }
    if destination == current {
        return Err(TravelError::AlreadyThere(destination.clone()));
    }
    let route = travel_options(zones, current, unlocked)
        .into_iter()
        .find(|o| &o.zone_id == destination)
        .map(|o| o.route)
        .ok_or_else(|| TravelError::NotReachable(destination.clone()))?;
    if distance_to_waypoint > WAYPOINT_USE_RADIUS {
        return Err(TravelError::TooFarFromWaypoint);
    }
    if in_combat {
        return Err(TravelError::InCombat);
    }
    Ok(route)
}
