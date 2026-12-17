use serde::{Deserialize, Serialize};

use crate::ids::{AbilityId, ClassId};
use crate::stats::PrimaryStats;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClassRole {
    Tank,
    Healer,
    PhysicalDps,
    MagicDps,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ResourceType {
    Mana,
    Rage,
    Energy,
}

/// TBR signature mechanic: auto-attacks restore class resource scaled by hero level.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct AutoAttackResourceGain {
    pub base: f32,
    pub per_level: f32,
}

impl AutoAttackResourceGain {
    pub fn amount_at_level(&self, level: u8) -> f32 {
        self.base + (self.per_level * level as f32)
    }
}

/// Automatic passive upgrades unlocked at key level milestones (e.g., 15 / 45 / 75).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MilestonePassive {
    pub unlock_level: u8,
    pub ability_id: AbilityId,
    pub rank: u8,
}

/// Data-driven hero class definition loaded from `data/classes.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ClassDef {
    pub id: ClassId,
    pub display_name: String,
    pub description: String,
    pub role: ClassRole,
    pub resource_type: ResourceType,
    pub base_stats: PrimaryStats,
    pub stats_per_level: PrimaryStats,
    pub attack_range: f32,
    pub auto_attack_resource: AutoAttackResourceGain,
    /// Ordered hotbar abilities: Q, W, E, R, and optional D class utility.
    pub active_abilities: Vec<AbilityId>,
    pub milestone_passives: Vec<MilestonePassive>,
    /// Mesh/rig identifier interpreted by Layer 3 client (Godot/Unity).
    pub visual_rig_id: String,
}
