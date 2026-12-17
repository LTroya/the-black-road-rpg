//! Data-driven monsters (`data/monsters.toml`) and the shared rules the 30 Hz simulation
//! applies to them: stat derivation, threat, target switching, social aggro and leashing.
//! Layer 2 only executes these rules; it never hardcodes monster ids or numbers.

use serde::{Deserialize, Serialize};

use crate::abilities::DamageSchool;
use crate::ids::MonsterId;
use crate::protocol::Vec2;
use crate::stats::{
    DerivedStats, ModifierOp, PrimaryStats, StatKind, StatModifier, compute_derived_stats,
};

/// A challenger must exceed the current target's threat by this factor to pull aggro
/// (prevents ping-ponging between two players with near-equal threat).
pub const THREAT_SWITCH_FACTOR: f32 = 1.10;
/// Healing a player generates this much threat per point healed on every enemy fighting that player.
pub const HEAL_THREAT_FACTOR: f32 = 0.5;
/// Idle monsters within this distance of a monster that enters combat join the fight.
pub const SOCIAL_AGGRO_RADIUS: f32 = 6.0;
/// Seconds without taking damage before a player regenerates health.
pub const OUT_OF_COMBAT_REGEN_DELAY_SECS: f32 = 6.0;
/// Out-of-combat player regeneration, fraction of max HP per second.
pub const OUT_OF_COMBAT_REGEN_PER_SEC: f32 = 0.04;
/// Seconds a dead player waits before respawning at the zone entrance (unless resurrected).
pub const PLAYER_RESPAWN_SECS: f32 = 8.0;
/// Primary stats every monster starts from; its real numbers come from flat modifiers so
/// status effects (Sundered armor, Chilled slow...) still modify them like they do players.
pub const MONSTER_BASE_STATS: PrimaryStats = PrimaryStats {
    strength: 1,
    agility: 1,
    intelligence: 1,
};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MonsterRank {
    #[default]
    Normal,
    Elite,
    Boss,
}

/// A telegraphed area attack: the monster stops, a warning circle appears for `windup_secs`,
/// then every player inside `radius` takes `damage_multiplier` x the monster's damage.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterSkillDef {
    /// Also sent to clients, which match it to an animation clip (`*_ground_slam` -> `Ground_Slam`).
    pub id: String,
    pub display_name: String,
    pub cooldown_secs: f32,
    pub windup_secs: f32,
    pub radius: f32,
    /// How far in front of the monster the circle is centred (0 = on the monster).
    #[serde(default)]
    pub forward_offset: f32,
    /// Used only while the current target is within this distance.
    pub trigger_range: f32,
    pub damage_multiplier: f32,
    #[serde(default = "default_school")]
    pub school: DamageSchool,
    #[serde(default)]
    pub vfx_id: String,
}

fn default_school() -> DamageSchool {
    DamageSchool::Physical
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterDef {
    pub id: MonsterId,
    pub display_name: String,
    /// `client-godot/assets/models/characters/<visual_rig_id>.glb`.
    pub visual_rig_id: String,
    #[serde(default)]
    pub rank: MonsterRank,
    pub level: u8,
    pub max_hp: f32,
    /// Raw damage of one auto-attack (before armor).
    pub damage: f32,
    #[serde(default)]
    pub armor: f32,
    #[serde(default)]
    pub magic_resist: f32,
    pub attack_range: f32,
    pub attack_interval_secs: f32,
    pub move_speed: f32,
    pub aggro_radius: f32,
    /// Chasing further than this from home makes the monster give up, walk back and reset.
    pub leash_radius: f32,
    pub respawn_secs: f32,
    /// How long the body stays (death animation) before it is removed.
    #[serde(default = "default_corpse_secs")]
    pub corpse_secs: f32,
    #[serde(default)]
    pub skills: Vec<MonsterSkillDef>,
}

fn default_corpse_secs() -> f32 {
    4.0
}

impl MonsterDef {
    /// Flat modifiers that turn `MONSTER_BASE_STATS` at `level` into this monster's numbers.
    /// `max_hp` / `damage` are parameters so boss encounters can apply their own scaling.
    pub fn stat_modifiers(&self, level: u8, max_hp: f32, damage: f32) -> Vec<StatModifier> {
        let baseline = monster_baseline(level);
        let flat = |stat, target: f32, base: f32| StatModifier {
            stat,
            op: ModifierOp::Flat,
            value: target - base,
        };
        let attacks_per_period =
            crate::combat::BASE_AUTO_ATTACK_PERIOD_SECS / self.attack_interval_secs.max(0.1);
        vec![
            flat(StatKind::MaxHp, max_hp.max(1.0), baseline.max_hp),
            flat(
                StatKind::AttackPower,
                damage.max(1.0),
                baseline.attack_power,
            ),
            flat(StatKind::Armor, self.armor, baseline.armor),
            flat(
                StatKind::MagicResist,
                self.magic_resist,
                baseline.magic_resist,
            ),
            flat(
                StatKind::AttackSpeed,
                attacks_per_period,
                baseline.attack_speed,
            ),
            flat(StatKind::MoveSpeed, self.move_speed, baseline.move_speed),
            flat(StatKind::CritChance, 0.05, baseline.crit_chance),
            flat(StatKind::CritMultiplier, 1.5, baseline.crit_multiplier),
        ]
    }
}

pub fn monster_baseline(level: u8) -> DerivedStats {
    compute_derived_stats(
        level,
        MONSTER_BASE_STATS,
        PrimaryStats::default(),
        PrimaryStats::default(),
        &[],
    )
}

/// Threat generated by dealing `amount` damage.
pub fn threat_from_damage(
    amount: f32,
    attacker_threat_multiplier: f32,
    ability_threat_multiplier: f32,
) -> f32 {
    amount.max(0.0) * attacker_threat_multiplier.max(0.0) * ability_threat_multiplier.max(0.0)
}

/// Taunt: the taunter jumps above everyone else on the table, plus the ability's bonus.
pub fn taunt_threat(highest_threat: f32, bonus_threat: f32) -> f32 {
    highest_threat.max(0.0) * THREAT_SWITCH_FACTOR + bonus_threat.max(0.0)
}

/// Picks who a monster attacks. `table` is `(entity, threat)`; `current` keeps the target
/// unless someone exceeds its threat by `THREAT_SWITCH_FACTOR`. A forced target (taunt) wins.
pub fn pick_threat_target<Id: Copy + PartialEq + Ord>(
    table: &[(Id, f32)],
    current: Option<Id>,
    forced: Option<Id>,
) -> Option<Id> {
    if let Some(forced) = forced
        && table.iter().any(|(id, _)| *id == forced)
    {
        return Some(forced);
    }
    let top = table
        .iter()
        .copied()
        .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)))?;
    let Some(current) = current else {
        return Some(top.0);
    };
    let Some(current_threat) = table.iter().find(|(id, _)| *id == current).map(|(_, t)| *t) else {
        return Some(top.0);
    };
    if top.0 != current && top.1 > current_threat * THREAT_SWITCH_FACTOR {
        Some(top.0)
    } else {
        Some(current)
    }
}

/// True once a chase has pulled the monster too far from home.
pub fn should_leash(home: Vec2, pos: Vec2, leash_radius: f32) -> bool {
    home.distance_to(pos) > leash_radius.max(1.0)
}

/// Deterministic positions for `count` monsters of one spawn group: the first at the centre,
/// the rest on a ring of radius `spread`.
pub fn spawn_group_positions(center: Vec2, count: u8, spread: f32) -> Vec<Vec2> {
    let n = count.max(1) as usize;
    if n == 1 || spread <= 0.0 {
        return vec![center; n];
    }
    let ring = n - 1;
    let mut out = vec![center];
    for i in 0..ring {
        let angle = std::f32::consts::TAU * (i as f32) / (ring as f32);
        out.push(Vec2::new(
            center.x + angle.sin() * spread,
            center.z + angle.cos() * spread,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn def() -> MonsterDef {
        MonsterDef {
            id: MonsterId::from("test_mob"),
            display_name: "Test".into(),
            visual_rig_id: "rig_test".into(),
            rank: MonsterRank::Normal,
            level: 3,
            max_hp: 240.0,
            damage: 18.0,
            armor: 15.0,
            magic_resist: 10.0,
            attack_range: 1.6,
            attack_interval_secs: 1.8,
            move_speed: 4.2,
            aggro_radius: 8.0,
            leash_radius: 20.0,
            respawn_secs: 25.0,
            corpse_secs: 4.0,
            skills: Vec::new(),
        }
    }

    #[test]
    fn stat_modifiers_reproduce_the_data_numbers() {
        let d = def();
        let stats = compute_derived_stats(
            d.level,
            MONSTER_BASE_STATS,
            PrimaryStats::default(),
            PrimaryStats::default(),
            &d.stat_modifiers(d.level, d.max_hp, d.damage),
        );
        assert!((stats.max_hp - 240.0).abs() < 1e-3);
        assert!((stats.attack_power - 18.0).abs() < 1e-3);
        assert!((stats.armor - 15.0).abs() < 1e-3);
        assert!((stats.move_speed - 4.2).abs() < 1e-3);
        let interval = crate::combat::auto_attack_interval_secs(&stats);
        assert!((interval - 1.8).abs() < 1e-3, "interval {interval}");
    }

    #[test]
    fn threat_target_needs_ten_percent_to_switch_and_taunt_forces() {
        let table = [(1u32, 100.0), (2u32, 105.0)];
        assert_eq!(pick_threat_target(&table, None, None), Some(2));
        assert_eq!(
            pick_threat_target(&table, Some(1), None),
            Some(1),
            "105 < 110: no switch"
        );
        let table = [(1u32, 100.0), (2u32, 111.0)];
        assert_eq!(pick_threat_target(&table, Some(1), None), Some(2));
        assert_eq!(
            pick_threat_target(&table, Some(2), Some(1)),
            Some(1),
            "taunt wins"
        );
        assert_eq!(pick_threat_target::<u32>(&[], Some(1), None), None);
        assert!(taunt_threat(200.0, 50.0) > 200.0 * THREAT_SWITCH_FACTOR);
    }

    #[test]
    fn spawn_group_positions_are_deterministic_rings() {
        let c = Vec2::new(10.0, -4.0);
        let pts = spawn_group_positions(c, 4, 2.0);
        assert_eq!(pts.len(), 4);
        assert_eq!(pts[0], c);
        for p in &pts[1..] {
            assert!((p.distance_to(c) - 2.0).abs() < 1e-4);
        }
        assert_eq!(pts, spawn_group_positions(c, 4, 2.0));
        assert!(should_leash(c, Vec2::new(40.0, -4.0), 20.0));
        assert!(!should_leash(c, Vec2::new(12.0, -4.0), 20.0));
    }
}
