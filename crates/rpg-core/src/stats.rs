use std::ops::Add;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const MAX_CHARACTER_LEVEL: u8 = 100;
pub const STAT_POINTS_PER_LEVEL: u32 = 5;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum StatAllocationError {
    #[error("stat allocation must spend at least 1 point")]
    ZeroAllocation,
    #[error("insufficient stat points: available {available}, requested {requested}")]
    InsufficientPoints { available: u32, requested: u32 },
}

/// Primary attributes allocated manually on level-up (respeccable in town).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrimaryStats {
    #[serde(default)]
    pub strength: u32,
    #[serde(default)]
    pub agility: u32,
    #[serde(default)]
    pub intelligence: u32,
}

impl PrimaryStats {
    pub fn scale(self, factor: u32) -> Self {
        Self {
            strength: self.strength.saturating_mul(factor),
            agility: self.agility.saturating_mul(factor),
            intelligence: self.intelligence.saturating_mul(factor),
        }
    }

    pub fn total(self) -> u32 {
        self.strength
            .saturating_add(self.agility)
            .saturating_add(self.intelligence)
    }
}

impl Add for PrimaryStats {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            strength: self.strength.saturating_add(other.strength),
            agility: self.agility.saturating_add(other.agility),
            intelligence: self.intelligence.saturating_add(other.intelligence),
        }
    }
}

pub fn total_stat_points_for_level(level: u8) -> u32 {
    level.clamp(1, MAX_CHARACTER_LEVEL).saturating_sub(1) as u32 * STAT_POINTS_PER_LEVEL
}

pub fn available_stat_points(level: u8, allocated: PrimaryStats) -> u32 {
    total_stat_points_for_level(level).saturating_sub(allocated.total())
}

pub fn validate_stat_allocation(
    level: u8,
    current: PrimaryStats,
    delta: PrimaryStats,
) -> Result<PrimaryStats, StatAllocationError> {
    let requested = delta.total();
    if requested == 0 {
        return Err(StatAllocationError::ZeroAllocation);
    }

    let available = available_stat_points(level, current);
    if requested > available {
        return Err(StatAllocationError::InsufficientPoints {
            available,
            requested,
        });
    }

    Ok(current + delta)
}

/// Which stat a modifier targets (used by items, set bonuses, passives, and buffs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StatKind {
    Strength,
    Agility,
    Intelligence,
    MaxHp,
    MaxResource,
    Armor,
    MagicResist,
    AttackPower,
    SpellPower,
    CritChance,
    CritMultiplier,
    AttackSpeed,
    MoveSpeed,
    BlockChance,
    BlockValue,
    ThreatMultiplier,
    HealingPower,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModifierOp {
    Flat,
    /// Additive percentage bonus (e.g. `0.15` = +15%).
    PercentAdd,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StatModifier {
    pub stat: StatKind,
    pub op: ModifierOp,
    pub value: f32,
}

/// Fully computed combat stats shared by Layer 1 (character sheet) and Layer 2 (30 Hz combat).
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct DerivedStats {
    pub primary: PrimaryStats,
    pub max_hp: f32,
    pub max_resource: f32,
    pub armor: f32,
    pub magic_resist: f32,
    pub attack_power: f32,
    pub spell_power: f32,
    pub healing_power: f32,
    pub crit_chance: f32,
    pub crit_multiplier: f32,
    pub attack_speed: f32,
    pub move_speed: f32,
    pub block_chance: f32,
    pub block_value: f32,
    pub threat_multiplier: f32,
}

/// Deterministic stat calculation pipeline:
/// 1. Base class stats + per-level growth + manually allocated points
/// 2. Apply primary stat modifiers from gear/sets/buffs
/// 3. Derive secondary combat stats from final STR/AGI/INT
/// 4. Apply flat & additive percentage modifiers to derived stats
pub fn compute_derived_stats(
    level: u8,
    base: PrimaryStats,
    per_level: PrimaryStats,
    allocated: PrimaryStats,
    modifiers: &[StatModifier],
) -> DerivedStats {
    let gained_levels = level.saturating_sub(1) as u32;
    let raw_primary = base + per_level.scale(gained_levels) + allocated;

    let final_str = apply_stat(raw_primary.strength as f32, StatKind::Strength, modifiers).max(1.0);
    let final_agi = apply_stat(raw_primary.agility as f32, StatKind::Agility, modifiers).max(1.0);
    let final_int =
        apply_stat(raw_primary.intelligence as f32, StatKind::Intelligence, modifiers).max(1.0);

    let primary = PrimaryStats {
        strength: final_str.round() as u32,
        agility: final_agi.round() as u32,
        intelligence: final_int.round() as u32,
    };

    // TBR-inspired attribute scaling:
    // STR -> HP, Attack Power, Block Value
    // AGI -> Crit Chance, Attack Speed, Armor, Attack Power
    // INT -> Max Resource, Spell Power, Healing Power, Magic Resist
    let base_hp = 150.0 + (level as f32 * 25.0) + (final_str * 18.0);
    let base_resource = 100.0 + (level as f32 * 8.0) + (final_int * 12.0);
    let base_armor = 10.0 + (final_agi * 0.45) + (final_str * 0.15);
    let base_mr = 5.0 + (final_int * 0.35);
    let base_ap = 12.0 + (final_str * 1.4) + (final_agi * 1.1);
    let base_sp = 10.0 + (final_int * 2.2);
    let base_hpwr = 10.0 + (final_int * 2.0);
    let base_crit = (0.05 + final_agi * 0.0012).min(0.75);
    let base_crit_mult = 1.75;
    let base_as = 1.0 + (final_agi * 0.004);
    let base_ms = 5.5;
    let base_block_chance = 0.0;
    let base_block_value = final_str * 0.8;

    DerivedStats {
        primary,
        max_hp: apply_stat(base_hp, StatKind::MaxHp, modifiers).max(1.0),
        max_resource: apply_stat(base_resource, StatKind::MaxResource, modifiers).max(0.0),
        armor: apply_stat(base_armor, StatKind::Armor, modifiers).max(0.0),
        magic_resist: apply_stat(base_mr, StatKind::MagicResist, modifiers).max(0.0),
        attack_power: apply_stat(base_ap, StatKind::AttackPower, modifiers).max(0.0),
        spell_power: apply_stat(base_sp, StatKind::SpellPower, modifiers).max(0.0),
        healing_power: apply_stat(base_hpwr, StatKind::HealingPower, modifiers).max(0.0),
        crit_chance: apply_stat(base_crit, StatKind::CritChance, modifiers).clamp(0.0, 0.95),
        crit_multiplier: apply_stat(base_crit_mult, StatKind::CritMultiplier, modifiers).max(1.0),
        attack_speed: apply_stat(base_as, StatKind::AttackSpeed, modifiers).clamp(0.25, 4.0),
        move_speed: apply_stat(base_ms, StatKind::MoveSpeed, modifiers).clamp(1.0, 14.0),
        block_chance: apply_stat(base_block_chance, StatKind::BlockChance, modifiers)
            .clamp(0.0, 0.75),
        block_value: apply_stat(base_block_value, StatKind::BlockValue, modifiers).max(0.0),
        threat_multiplier: apply_stat(1.0, StatKind::ThreatMultiplier, modifiers).max(0.1),
    }
}

fn apply_stat(base: f32, target: StatKind, modifiers: &[StatModifier]) -> f32 {
    let mut flat = 0.0;
    let mut pct_add = 0.0;

    for m in modifiers {
        if m.stat == target {
            match m.op {
                ModifierOp::Flat => flat += m.value,
                ModifierOp::PercentAdd => pct_add += m.value,
            }
        }
    }

    (base + flat) * (1.0 + pct_add)
}
