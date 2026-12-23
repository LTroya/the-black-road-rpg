use serde::{Deserialize, Serialize};

use crate::ids::{AbilityId, StatusId};
use crate::stats::{DerivedStats, StatModifier};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HotkeySlot {
    Q,
    W,
    E,
    R,
    D,
    Passive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetType {
    SelfOnly,
    SingleEnemy,
    SingleAlly,
    GroundAoe,
    SkillshotLine,
    Cone,
    Passive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DamageSchool {
    Physical,
    Magical,
    True,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatusKind {
    Buff,
    Debuff,
    Mark,
    Shield,
    DamageOverTime,
    HealOverTime,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StatusEffectDef {
    pub id: StatusId,
    pub display_name: String,
    pub kind: StatusKind,
    pub duration_secs: f32,
    #[serde(default = "default_max_stacks")]
    pub max_stacks: u8,
    #[serde(default)]
    pub dispellable: bool,
    #[serde(default)]
    pub tick_interval_secs: Option<f32>,
    /// Damage (`damage_over_time`) or healing (`heal_over_time`) per tick and stack, evaluated
    /// from the caster's stats when the status is applied.
    #[serde(default)]
    pub tick_formula: Option<ScalingFormula>,
    /// School of `damage_over_time` ticks (default magical).
    #[serde(default)]
    pub tick_school: Option<DamageSchool>,
    #[serde(default)]
    pub stat_modifiers: Vec<StatModifier>,
}

impl StatusEffectDef {
    /// Whether the status deals damage or heals on a timer.
    pub fn is_periodic(&self) -> bool {
        matches!(
            self.kind,
            StatusKind::DamageOverTime | StatusKind::HealOverTime
        )
    }
}

fn default_max_stacks() -> u8 {
    1
}

/// Stat-driven scaling formula for damage, healing, and shields.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct ScalingFormula {
    #[serde(default)]
    pub base: f32,
    #[serde(default)]
    pub per_rank: f32,
    #[serde(default)]
    pub strength_scale: f32,
    #[serde(default)]
    pub agility_scale: f32,
    #[serde(default)]
    pub intelligence_scale: f32,
    #[serde(default)]
    pub attack_power_scale: f32,
    #[serde(default)]
    pub spell_power_scale: f32,
    #[serde(default)]
    pub healing_power_scale: f32,
}

impl ScalingFormula {
    pub fn evaluate(&self, rank: u8, caster: &DerivedStats) -> f32 {
        let rank_bonus = self.per_rank * rank.saturating_sub(1) as f32;
        self.base
            + rank_bonus
            + (self.strength_scale * caster.primary.strength as f32)
            + (self.agility_scale * caster.primary.agility as f32)
            + (self.intelligence_scale * caster.primary.intelligence as f32)
            + (self.attack_power_scale * caster.attack_power)
            + (self.spell_power_scale * caster.spell_power)
            + (self.healing_power_scale * caster.healing_power)
    }
}

/// Core atomic effects executed by Layer 2 when an ability resolves.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SkillEffect {
    Damage {
        school: DamageSchool,
        formula: ScalingFormula,
        #[serde(default = "default_true")]
        can_crit: bool,
        #[serde(default)]
        guaranteed_crit: bool,
    },
    Heal {
        formula: ScalingFormula,
        #[serde(default)]
        chain_targets: u8,
        #[serde(default)]
        chain_radius: f32,
    },
    ApplyShield {
        status_id: StatusId,
        formula: ScalingFormula,
    },
    ApplyStatus {
        status_id: StatusId,
        #[serde(default = "default_one_stack")]
        stacks: u8,
    },
    Dispel {
        max_debuffs: u8,
    },
    Resurrect {
        hp_percent: f32,
    },
    Taunt {
        duration_secs: f32,
        bonus_threat: f32,
    },
    DashToTarget {
        behind_target: bool,
    },
    RestoreResource {
        flat: f32,
    },
}

fn default_true() -> bool {
    true
}

fn default_one_stack() -> u8 {
    1
}

/// Condition that triggers a TBR-style internal class combo/synergy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SynergyCondition {
    TargetHasStatus {
        status_id: StatusId,
        #[serde(default = "default_one_stack")]
        min_stacks: u8,
        #[serde(default)]
        consume: bool,
    },
    CasterHasStatus {
        status_id: StatusId,
        #[serde(default = "default_one_stack")]
        min_stacks: u8,
        #[serde(default)]
        consume: bool,
    },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SynergyTrigger {
    pub condition: SynergyCondition,
    pub bonus_effects: Vec<SkillEffect>,
}

/// Data-driven ability definition loaded from `data/abilities.toml`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AbilityDef {
    pub id: AbilityId,
    pub display_name: String,
    pub description: String,
    pub slot: HotkeySlot,
    pub target_type: TargetType,
    #[serde(default)]
    pub range: f32,
    #[serde(default)]
    pub radius: f32,
    #[serde(default)]
    pub cast_time_secs: f32,
    #[serde(default)]
    pub cooldown_secs: f32,
    #[serde(default)]
    pub resource_cost: f32,
    #[serde(default = "default_threat")]
    pub threat_multiplier: f32,
    #[serde(default)]
    pub effects: Vec<SkillEffect>,
    /// A ground spell can also heal living heroes inside the same footprint.
    /// Its ordinary effects and synergies still apply exclusively to enemies.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ally_heal: Option<ScalingFormula>,
    #[serde(default)]
    pub synergies: Vec<SynergyTrigger>,
    #[serde(default)]
    pub passive_modifiers: Vec<StatModifier>,
    /// Client-only VFX hook (Godot/Unity resolves this to particles/audio).
    #[serde(default)]
    pub vfx_id: String,
}

fn default_threat() -> f32 {
    1.0
}
