use serde::{Deserialize, Serialize};

use crate::abilities::HotkeySlot;
use crate::ids::{
    AbilityId, CharacterId, CraftOrderId, EntityId, ItemInstanceId, RecipeId, StatusId, ZoneId,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec2 {
    pub x: f32,
    pub z: f32,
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
