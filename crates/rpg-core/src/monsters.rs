//! Data-driven monsters (`data/monsters.toml`) and the shared rules the 30 Hz simulation
//! applies to them: stat derivation, threat, target switching, social aggro and leashing.
//! Layer 2 only executes these rules; it never hardcodes monster ids or numbers.

use serde::{Deserialize, Serialize};

use crate::abilities::DamageSchool;
use crate::ids::{ItemTemplateId, MonsterId};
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

/// Where a telegraphed skill's circle is centred.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillAim {
    /// `forward_offset` metres in front of the monster, towards its target.
    #[default]
    Front,
    /// Under the target's feet at the moment the telegraph starts.
    Target,
    /// Centred on the monster itself (punishes melee stacking).
    Caster,
    /// One circle under every living player at once (forces the whole party to move).
    EachPlayer,
}

/// A telegraphed area attack: the monster stops, a warning circle appears for `windup_secs`,
/// then every player inside `radius` takes `damage_multiplier` x the monster's damage.
/// `repeats` chains extra hits (a combo), each re-aimed and telegraphed for `repeat_windup_secs`.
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
    #[serde(default)]
    pub aim: SkillAim,
    /// Extra hits after the first one (0 = single hit).
    #[serde(default)]
    pub repeats: u8,
    /// Telegraph of each follow-up hit. Not shortened by phases: combos stay dodgeable.
    #[serde(default = "default_repeat_windup")]
    pub repeat_windup_secs: f32,
    /// Inverted circle: it marks the only safe ground, and every player OUTSIDE it is hit.
    #[serde(default)]
    pub safe_inside: bool,
}

impl MonsterSkillDef {
    /// Whether a player standing `distance` from the circle's centre is hit.
    pub fn hits_at(&self, distance: f32) -> bool {
        if self.safe_inside {
            distance > self.radius
        } else {
            distance <= self.radius
        }
    }
}

fn default_repeat_windup() -> f32 {
    0.8
}

/// Extra monsters a boss calls in while a phase is active.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SummonDef {
    pub monster_id: MonsterId,
    /// Monsters per wave.
    pub count: u8,
    /// Seconds between waves (0 = only the wave on entering the phase).
    #[serde(default)]
    pub every_secs: f32,
    /// Spawn one wave the moment the phase starts.
    #[serde(default)]
    pub on_enter: bool,
    /// Waves stop while this many of this monster summoned by the boss are alive.
    pub max_alive: u8,
}

/// One stage of a multi-phase fight. Each phase should feel like a new boss: its own moveset,
/// tells, summons and punish windows. Phases only advance (healing a boss never rewinds one).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonsterPhaseDef {
    /// Shown to players when the phase starts ("Rootbound").
    pub name: String,
    /// The phase starts once HP / max HP drops to or below this (the first phase uses 1.0).
    pub hp_below: f32,
    /// Ids from the monster's `skills` usable in this phase.
    pub skills: Vec<String>,
    /// Multiplies each skill's `windup_secs`: lower = shorter tells.
    #[serde(default = "one")]
    pub windup_scale: f32,
    /// Multiplies each skill's `cooldown_secs`.
    #[serde(default = "one")]
    pub cooldown_scale: f32,
    /// Additive attack-speed / move-speed bonus while the phase is active (0.3 = +30%).
    #[serde(default)]
    pub attack_speed_bonus: f32,
    #[serde(default)]
    pub move_speed_bonus: f32,
    /// After every skill the boss stands still for this long with `recovery_status` applied:
    /// the punish window. 0 = no opening.
    #[serde(default)]
    pub recovery_secs: f32,
    #[serde(default)]
    pub recovery_status: Option<crate::ids::StatusId>,
    /// Pause (roar) when the phase starts, before the boss acts again.
    #[serde(default)]
    pub transition_secs: f32,
    #[serde(default)]
    pub summons: Vec<SummonDef>,
    /// Rebirth: on entering this phase the boss's HP rises back to this fraction of max
    /// (a phoenix rising from its ashes). 0 = no heal; otherwise above `hp_below`.
    #[serde(default)]
    pub rebirth_hp: f32,
}

fn one() -> f32 {
    1.0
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
    /// Multi-phase fights (bosses). Empty = one phase with every skill.
    #[serde(default)]
    pub phases: Vec<MonsterPhaseDef>,
    /// Personal loot: rolled once per participating player when the monster dies.
    #[serde(default)]
    pub loot: LootTableDef,
    /// XP per kill before the level-difference adjustment; omitted = curve on level and rank
    /// (`MonsterDef::base_xp`).
    #[serde(default)]
    pub xp_reward: Option<u64>,
}

/// One possible drop of a loot table.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LootEntryDef {
    pub item_template_id: ItemTemplateId,
    /// Probability in `(0, 1]` that this entry drops.
    pub chance: f32,
    #[serde(default = "default_one_u32")]
    pub min_quantity: u32,
    #[serde(default = "default_one_u32")]
    pub max_quantity: u32,
}

/// Data-driven personal loot table (`[monsters.loot]` in `data/monsters.toml`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct LootTableDef {
    #[serde(default)]
    pub gold_min: u64,
    #[serde(default)]
    pub gold_max: u64,
    #[serde(default)]
    pub drops: Vec<LootEntryDef>,
    /// Entries in `pick_one` award exactly one of them by weight (`chance` as weight) per roll.
    #[serde(default)]
    pub pick_one: Vec<LootEntryDef>,
}

fn default_one_u32() -> u32 {
    1
}

/// What one player receives from one kill.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LootRoll {
    pub items: Vec<(ItemTemplateId, u32)>,
    pub gold: u64,
}

impl LootTableDef {
    pub fn is_empty(&self) -> bool {
        self.gold_max == 0 && self.drops.is_empty() && self.pick_one.is_empty()
    }

    /// Rolls this table with `unit()` returning uniform floats in `[0, 1)`.
    pub fn roll(&self, mut unit: impl FnMut() -> f32) -> LootRoll {
        let mut roll = LootRoll::default();
        let quantity = |entry: &LootEntryDef, unit: &mut dyn FnMut() -> f32| {
            let span = entry.max_quantity.saturating_sub(entry.min_quantity);
            entry.min_quantity + ((unit() * (span + 1) as f32) as u32).min(span)
        };
        if self.gold_max > 0 {
            let span = self.gold_max.saturating_sub(self.gold_min);
            roll.gold = self.gold_min + ((unit() as f64 * (span + 1) as f64) as u64).min(span);
        }
        for entry in &self.drops {
            if unit() < entry.chance {
                let amount = quantity(entry, &mut unit);
                roll.items.push((entry.item_template_id.clone(), amount));
            }
        }
        let total: f32 = self.pick_one.iter().map(|e| e.chance).sum();
        if total > 0.0 {
            let mut needle = unit() * total;
            let picked = self
                .pick_one
                .iter()
                .find(|entry| {
                    let hit = needle < entry.chance;
                    needle -= entry.chance;
                    hit
                })
                .or(self.pick_one.last());
            if let Some(entry) = picked {
                let amount = quantity(entry, &mut unit);
                roll.items.push((entry.item_template_id.clone(), amount));
            }
        }
        roll
    }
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

impl MonsterPhaseDef {
    /// Attack/move speed bonuses layered on top of the monster's base modifiers.
    pub fn stat_modifiers(&self) -> Vec<StatModifier> {
        let mut out = Vec::new();
        for (stat, value) in [
            (StatKind::AttackSpeed, self.attack_speed_bonus),
            (StatKind::MoveSpeed, self.move_speed_bonus),
        ] {
            if value != 0.0 {
                out.push(StatModifier {
                    stat,
                    op: ModifierOp::PercentAdd,
                    value,
                });
            }
        }
        out
    }

    pub fn allows_skill(&self, skill_id: &str) -> bool {
        self.skills.iter().any(|s| s == skill_id)
    }
}

/// Index of the phase a boss at `hp_fraction` should be in, never going back before
/// `current` (phases only advance) and one phase at a time, so every phase's announcement,
/// adds and rebirth happen. Phases are ordered by descending `hp_below`.
pub fn phase_for_hp(phases: &[MonsterPhaseDef], hp_fraction: f32, current: usize) -> usize {
    let reached = phases
        .iter()
        .rposition(|p| hp_fraction <= p.hp_below)
        .unwrap_or(0);
    reached
        .clamp(current, current + 1)
        .min(phases.len().saturating_sub(1))
}

/// Lowest HP fraction damage can take a boss to while it is in phase `current`: the threshold of
/// the next phase, which it must enter first (no burst skips a phase or kills through a rebirth).
/// `0.0` in the last phase or for monsters without phases.
pub fn phase_hp_floor(phases: &[MonsterPhaseDef], current: usize) -> f32 {
    phases
        .get(current + 1)
        .map_or(0.0, |next| next.hp_below.clamp(0.0, 1.0))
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
            phases: Vec::new(),
            loot: LootTableDef::default(),
            xp_reward: None,
        }
    }

    fn phase(name: &str, hp_below: f32) -> MonsterPhaseDef {
        MonsterPhaseDef {
            name: name.into(),
            hp_below,
            skills: vec!["slam".into()],
            windup_scale: 1.0,
            cooldown_scale: 1.0,
            attack_speed_bonus: 0.0,
            move_speed_bonus: 0.0,
            recovery_secs: 0.0,
            recovery_status: None,
            transition_secs: 0.0,
            summons: Vec::new(),
            rebirth_hp: 0.0,
        }
    }

    #[test]
    fn loot_tables_roll_independent_drops_and_exactly_one_pick() {
        let entry = |id: &str, chance: f32, min: u32, max: u32| LootEntryDef {
            item_template_id: ItemTemplateId::from(id),
            chance,
            min_quantity: min,
            max_quantity: max,
        };
        let table = LootTableDef {
            gold_min: 10,
            gold_max: 20,
            drops: vec![entry("bark", 0.5, 1, 3), entry("resin", 0.1, 1, 1)],
            pick_one: vec![entry("hood", 1.0, 1, 1), entry("amulet", 1.0, 1, 1)],
        };

        // gold, bark hit + qty, resin miss, pick needle, pick qty
        let mut rolls = [0.999, 0.2, 0.99, 0.5, 0.75, 0.0].into_iter();
        let roll = table.roll(|| rolls.next().unwrap_or(0.0));
        assert_eq!(roll.gold, 20);
        assert_eq!(
            roll.items,
            vec![
                (ItemTemplateId::from("bark"), 3),
                (ItemTemplateId::from("amulet"), 1),
            ]
        );

        let mut zeros = std::iter::repeat(0.0);
        let low = table.roll(|| zeros.next().unwrap_or(0.0));
        assert_eq!(low.gold, 10);
        assert_eq!(low.items.len(), 3, "every chance hits at 0.0; pick_one still yields one");
        assert!(LootTableDef::default().is_empty());
        assert!(LootTableDef::default().roll(|| 0.0).items.is_empty());
    }

    #[test]
    fn phases_follow_hp_thresholds_and_never_rewind() {
        let phases = [phase("one", 1.0), phase("two", 0.5), phase("three", 0.25)];
        assert_eq!(phase_for_hp(&phases, 1.0, 0), 0);
        assert_eq!(phase_for_hp(&phases, 0.51, 0), 0);
        assert_eq!(phase_for_hp(&phases, 0.5, 0), 1);
        assert_eq!(phase_for_hp(&phases, 0.3, 0), 1);
        assert_eq!(
            phase_for_hp(&phases, 0.1, 0),
            1,
            "phases advance one at a time"
        );
        assert_eq!(phase_for_hp(&phases, 0.1, 1), 2);
        assert_eq!(phase_hp_floor(&phases, 0), 0.5);
        assert_eq!(phase_hp_floor(&phases, 1), 0.25);
        assert_eq!(phase_hp_floor(&phases, 2), 0.0, "the last phase can die");
        assert_eq!(phase_hp_floor(&[], 0), 0.0);
        assert_eq!(phase_for_hp(&phases, 0.9, 2), 2, "healing does not rewind");
        assert_eq!(phase_for_hp(&[], 0.1, 0), 0);
        let mut fast = phase("fast", 0.2);
        fast.attack_speed_bonus = 0.4;
        assert_eq!(fast.stat_modifiers().len(), 1);
        assert!(fast.allows_skill("slam") && !fast.allows_skill("toss"));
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
