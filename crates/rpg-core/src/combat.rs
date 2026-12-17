use crate::abilities::DamageSchool;
use crate::stats::DerivedStats;

/// Base seconds between auto-attacks at `attack_speed == 1.0`.
pub const BASE_AUTO_ATTACK_PERIOD_SECS: f32 = 1.5;

/// Input parameters for a single damage calculation.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageRequest {
    pub raw_damage: f32,
    pub school: DamageSchool,
    pub can_crit: bool,
    pub guaranteed_crit: bool,
}

/// Uniform `[0.0, 1.0)` rolls supplied by the caller's deterministic RNG.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CombatRolls {
    pub crit_roll: f32,
    pub block_roll: f32,
}

/// Deterministic output of a single damage roll shared by Layer 1 previews and Layer 2 combat.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DamageResolution {
    pub raw_damage: f32,
    pub final_damage: f32,
    pub is_crit: bool,
    pub blocked: f32,
}

/// Hyperbolic WC3/RPG defense mitigation curve: `100 / (100 + defense)`.
/// At 0 defense -> 1.0x damage; at 100 defense -> 0.5x damage; never reaches 100% immunity.
pub fn mitigation_multiplier(defense: f32) -> f32 {
    let clamped = defense.max(0.0);
    100.0 / (100.0 + clamped)
}

/// Computes raw (pre-mitigation, pre-crit) auto-attack damage from derived stats.
pub fn auto_attack_raw_damage(attacker: &DerivedStats) -> f32 {
    attacker.attack_power.max(1.0)
}

/// Computes seconds between auto-attacks based on the attacker's attack speed.
pub fn auto_attack_interval_secs(attacker: &DerivedStats) -> f32 {
    BASE_AUTO_ATTACK_PERIOD_SECS / attacker.attack_speed.max(0.25)
}

/// Deterministic damage resolution pipeline:
/// 1. Resolve critical hit (`guaranteed_crit` or `can_crit && crit_roll < attacker.crit_chance`)
/// 2. Apply school defense mitigation (armor for Physical, magic_resist for Magical, none for True)
/// 3. For Physical hits, resolve shield block (`block_roll < defender.block_chance`)
pub fn resolve_damage(
    req: DamageRequest,
    attacker: &DerivedStats,
    defender: &DerivedStats,
    rolls: CombatRolls,
) -> DamageResolution {
    let raw = req.raw_damage.max(0.0);
    if raw <= 0.0 {
        return DamageResolution {
            raw_damage: 0.0,
            final_damage: 0.0,
            is_crit: false,
            blocked: 0.0,
        };
    }

    let is_crit = req.guaranteed_crit || (req.can_crit && rolls.crit_roll < attacker.crit_chance);
    let post_crit = if is_crit {
        raw * attacker.crit_multiplier.max(1.0)
    } else {
        raw
    };

    let mitigated = match req.school {
        DamageSchool::Physical => post_crit * mitigation_multiplier(defender.armor),
        DamageSchool::Magical => post_crit * mitigation_multiplier(defender.magic_resist),
        DamageSchool::True => post_crit,
    };

    let blocked = if req.school == DamageSchool::Physical
        && defender.block_chance > 0.0
        && defender.block_value > 0.0
        && rolls.block_roll < defender.block_chance
    {
        defender.block_value.min(mitigated)
    } else {
        0.0
    };

    let final_damage = (mitigated - blocked).max(0.0);

    DamageResolution {
        raw_damage: raw,
        final_damage,
        is_crit,
        blocked,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stats::{compute_derived_stats, ModifierOp, PrimaryStats, StatKind, StatModifier};

    fn sample_stats(modifiers: &[StatModifier]) -> DerivedStats {
        compute_derived_stats(
            10,
            PrimaryStats {
                strength: 15,
                agility: 15,
                intelligence: 15,
            },
            PrimaryStats {
                strength: 2,
                agility: 2,
                intelligence: 2,
            },
            PrimaryStats::default(),
            modifiers,
        )
    }

    #[test]
    fn mitigation_curve_scales_hyperbolically() {
        assert!((mitigation_multiplier(0.0) - 1.0).abs() < 1e-6);
        assert!((mitigation_multiplier(100.0) - 0.5).abs() < 1e-6);
        assert!((mitigation_multiplier(300.0) - 0.25).abs() < 1e-6);
        assert!((mitigation_multiplier(-25.0) - 1.0).abs() < 1e-6);
    }

    #[test]
    fn resolves_physical_crit_and_block_deterministically() {
        let attacker = sample_stats(&[
            StatModifier {
                stat: StatKind::CritChance,
                op: ModifierOp::Flat,
                value: 0.25,
            },
            StatModifier {
                stat: StatKind::CritMultiplier,
                op: ModifierOp::Flat,
                value: 0.25,
            },
        ]);
        let defender = sample_stats(&[
            StatModifier {
                stat: StatKind::Armor,
                op: ModifierOp::Flat,
                value: 100.0 - sample_stats(&[]).armor,
            },
            StatModifier {
                stat: StatKind::BlockChance,
                op: ModifierOp::Flat,
                value: 0.50,
            },
            StatModifier {
                stat: StatKind::BlockValue,
                op: ModifierOp::Flat,
                value: 20.0,
            },
        ]);

        // Non-crit, non-block physical hit against 100 armor (50% mitigation)
        let normal = resolve_damage(
            DamageRequest {
                raw_damage: 100.0,
                school: DamageSchool::Physical,
                can_crit: true,
                guaranteed_crit: false,
            },
            &attacker,
            &defender,
            CombatRolls {
                crit_roll: 0.99,
                block_roll: 0.99,
            },
        );
        assert!(!normal.is_crit);
        assert_eq!(normal.blocked, 0.0);
        assert!((normal.final_damage - 50.0).abs() < 1e-3);

        // Crit (2.0x) + block against 100 armor -> 200 * 0.5 = 100, minus block_value
        let crit_block = resolve_damage(
            DamageRequest {
                raw_damage: 100.0,
                school: DamageSchool::Physical,
                can_crit: true,
                guaranteed_crit: false,
            },
            &attacker,
            &defender,
            CombatRolls {
                crit_roll: 0.01,
                block_roll: 0.10,
            },
        );
        assert!(crit_block.is_crit);
        assert!((crit_block.blocked - defender.block_value).abs() < 1e-3);
        assert!((crit_block.final_damage - (100.0 - defender.block_value)).abs() < 1e-3);

        // True damage ignores armor and block
        let true_hit = resolve_damage(
            DamageRequest {
                raw_damage: 100.0,
                school: DamageSchool::True,
                can_crit: false,
                guaranteed_crit: false,
            },
            &attacker,
            &defender,
            CombatRolls {
                crit_roll: 0.0,
                block_roll: 0.0,
            },
        );
        assert!(!true_hit.is_crit);
        assert_eq!(true_hit.blocked, 0.0);
        assert!((true_hit.final_damage - 100.0).abs() < 1e-6);
    }

    #[test]
    fn attack_interval_shortens_with_attack_speed() {
        let slow = sample_stats(&[]);
        let fast = sample_stats(&[StatModifier {
            stat: StatKind::AttackSpeed,
            op: ModifierOp::PercentAdd,
            value: 0.50,
        }]);
        assert!(auto_attack_interval_secs(&fast) < auto_attack_interval_secs(&slow));
    }
}
