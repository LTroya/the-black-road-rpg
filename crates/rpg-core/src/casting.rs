//! Shared ability-casting and status rules.
//!
//! Layer 2 (`game-server`) is the only authority that *executes* abilities, but every rule it
//! relies on (slot lookup, readiness checks, ranges/cones, status stacking, shields, synergies)
//! lives here so previews, AI party bots and tests never re-implement them.

use std::f32::consts::FRAC_PI_4;

use thiserror::Error;

use crate::abilities::{
    AbilityDef, DamageSchool, HotkeySlot, StatusEffectDef, StatusKind, SynergyCondition, TargetType,
};
use crate::classes::ClassDef;
use crate::ids::{EntityId, StatusId};
use crate::protocol::{AbilitySlotInfo, ActiveStatusSnapshot, Vec2};
use crate::registry::GameRegistry;
use crate::stats::StatModifier;

/// Abilities have no rank progression yet, so every formula evaluates at rank 1.
pub const DEFAULT_ABILITY_RANK: u8 = 1;
/// Slack on range checks so a caster standing exactly at max range is not rejected by float drift.
pub const RANGE_TOLERANCE: f32 = 0.35;
/// Half-angle of `TargetType::Cone` abilities (90° total arc).
pub const CONE_HALF_ANGLE_RADIANS: f32 = FRAC_PI_4;
/// Distance behind the target where `DashToTarget { behind_target: true }` lands the caster.
pub const DASH_BEHIND_DISTANCE: f32 = 1.1;
/// A ground click this close to an enemy counts as targeting it for single-target abilities.
pub const POINT_TARGET_PICK_RADIUS: f32 = 3.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CastError {
    #[error("no ability is bound to that slot")]
    UnknownSlot,
    #[error("passive abilities cannot be cast")]
    Passive,
    #[error("you are dead")]
    CasterDead,
    #[error("already casting")]
    AlreadyCasting,
    #[error("ability is on cooldown")]
    OnCooldown,
    #[error("not enough resource")]
    NotEnoughResource,
    #[error("no valid target")]
    NoValidTarget,
}

impl CastError {
    /// Stable machine-readable code sent to clients in `ServerMessage::Error`.
    pub fn code(self) -> &'static str {
        match self {
            Self::UnknownSlot => "unknown_ability_slot",
            Self::Passive => "ability_is_passive",
            Self::CasterDead => "caster_dead",
            Self::AlreadyCasting => "already_casting",
            Self::OnCooldown => "on_cooldown",
            Self::NotEnoughResource => "not_enough_resource",
            Self::NoValidTarget => "no_valid_target",
        }
    }
}

/// The class's active ability bound to `slot`, if any.
pub fn ability_for_slot<'a>(
    class: &ClassDef,
    registry: &'a GameRegistry,
    slot: HotkeySlot,
) -> Option<&'a AbilityDef> {
    class
        .active_abilities
        .iter()
        .filter_map(|id| registry.abilities.get(id))
        .find(|a| a.slot == slot)
}

/// Client-facing hotbar for a class, in Q/W/E/R/D order.
pub fn class_hotbar(class: &ClassDef, registry: &GameRegistry) -> Vec<AbilitySlotInfo> {
    [
        HotkeySlot::Q,
        HotkeySlot::W,
        HotkeySlot::E,
        HotkeySlot::R,
        HotkeySlot::D,
    ]
    .into_iter()
    .filter_map(|slot| ability_for_slot(class, registry, slot))
    .filter(|a| a.target_type != TargetType::Passive)
    .map(AbilitySlotInfo::from_def)
    .collect()
}

/// Everything that must hold before a cast may start (target and range are checked separately).
pub fn validate_cast_readiness(
    ability: &AbilityDef,
    caster_alive: bool,
    already_casting: bool,
    cooldown_remaining_secs: f32,
    resource: f32,
) -> Result<(), CastError> {
    if ability.target_type == TargetType::Passive || ability.slot == HotkeySlot::Passive {
        return Err(CastError::Passive);
    }
    if !caster_alive {
        return Err(CastError::CasterDead);
    }
    if already_casting {
        return Err(CastError::AlreadyCasting);
    }
    if cooldown_remaining_secs > 0.0 {
        return Err(CastError::OnCooldown);
    }
    if resource + 1e-4 < ability.resource_cost {
        return Err(CastError::NotEnoughResource);
    }
    Ok(())
}

/// Whether a target `distance` away is reachable. Abilities with `range == 0` are caster-centred.
pub fn is_in_cast_range(ability: &AbilityDef, distance: f32) -> bool {
    ability.range <= 0.0 || distance <= ability.range + RANGE_TOLERANCE
}

/// Unit vector for a yaw (`0` = +Z, `+PI/2` = +X), matching `Vec2::facing_angle_to`.
pub fn forward_vector(facing_radians: f32) -> Vec2 {
    Vec2::new(facing_radians.sin(), facing_radians.cos())
}

/// Whether `point` lies inside a cone of `range` and `half_angle` opening from `origin` along `facing`.
pub fn is_in_cone(
    origin: Vec2,
    facing_radians: f32,
    point: Vec2,
    range: f32,
    half_angle: f32,
) -> bool {
    let delta = point - origin;
    let dist = delta.length();
    if dist > range + RANGE_TOLERANCE {
        return false;
    }
    if dist <= 1e-4 {
        return true;
    }
    let fwd = forward_vector(facing_radians);
    let cos = (delta.x * fwd.x + delta.z * fwd.z) / dist;
    cos >= half_angle.cos()
}

/// Whether `point` lies in a straight skillshot of `range` length and `half_width` from `origin`.
pub fn is_in_line(
    origin: Vec2,
    facing_radians: f32,
    point: Vec2,
    range: f32,
    half_width: f32,
) -> bool {
    let delta = point - origin;
    let fwd = forward_vector(facing_radians);
    let along = delta.x * fwd.x + delta.z * fwd.z;
    let across = (delta.x * fwd.z - delta.z * fwd.x).abs();
    (0.0..=range + RANGE_TOLERANCE).contains(&along) && across <= half_width.max(0.5)
}

/// Landing spot for a "blink behind the target" dash.
pub fn dash_behind_position(target_pos: Vec2, target_facing_radians: f32) -> Vec2 {
    target_pos - forward_vector(target_facing_radians).scale(DASH_BEHIND_DISTANCE)
}

/// Authoritative in-RAM status instance (Layer 2). `shield` is the remaining absorb pool;
/// periodic statuses remember who applied them and how hard each tick (per stack) lands.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveStatus {
    pub status_id: StatusId,
    pub stacks: u8,
    pub remaining_secs: f32,
    pub shield: f32,
    pub source: Option<EntityId>,
    pub tick_amount: f32,
    pub next_tick_secs: f32,
}

/// One damage-over-time or heal-over-time tick that came due this step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PeriodicTick {
    pub source: Option<EntityId>,
    pub amount: f32,
    pub heal: bool,
    pub school: DamageSchool,
}

impl ActiveStatus {
    pub fn to_snapshot(&self) -> ActiveStatusSnapshot {
        ActiveStatusSnapshot {
            status_id: self.status_id.clone(),
            stacks: self.stacks,
            remaining_secs: self.remaining_secs,
            shield: self.shield,
        }
    }
}

/// Adds stacks (capped at `max_stacks`) and refreshes the duration.
pub fn apply_status(statuses: &mut Vec<ActiveStatus>, def: &StatusEffectDef, stacks: u8) {
    let max = def.max_stacks.max(1);
    if let Some(existing) = statuses.iter_mut().find(|s| s.status_id == def.id) {
        existing.stacks = existing.stacks.saturating_add(stacks.max(1)).min(max);
        existing.remaining_secs = def.duration_secs;
        return;
    }
    statuses.push(ActiveStatus {
        status_id: def.id.clone(),
        stacks: stacks.max(1).min(max),
        remaining_secs: def.duration_secs,
        shield: 0.0,
        source: None,
        tick_amount: 0.0,
        next_tick_secs: def.tick_interval_secs.unwrap_or(0.0),
    });
}

/// Applies a damage/heal-over-time status from `source` whose ticks land for `tick_amount` per
/// stack. Re-applying adds stacks, refreshes the duration and keeps the tick rhythm.
pub fn apply_periodic_status(
    statuses: &mut Vec<ActiveStatus>,
    def: &StatusEffectDef,
    stacks: u8,
    source: EntityId,
    tick_amount: f32,
) {
    apply_status(statuses, def, stacks);
    if let Some(s) = statuses.iter_mut().find(|s| s.status_id == def.id) {
        s.source = Some(source);
        s.tick_amount = tick_amount.max(0.0);
    }
}

/// Advances periodic timers and returns the ticks due this step (run before `tick_statuses`, so
/// a status that expires this step still lands its last tick).
pub fn advance_periodic(
    statuses: &mut [ActiveStatus],
    registry: &GameRegistry,
    dt_secs: f32,
) -> Vec<PeriodicTick> {
    let mut due = Vec::new();
    for s in statuses.iter_mut().filter(|s| s.tick_amount > 0.0) {
        let Some(def) = registry.statuses.get(&s.status_id) else {
            continue;
        };
        let Some(interval) = def
            .tick_interval_secs
            .filter(|i| *i > 0.0 && def.is_periodic())
        else {
            continue;
        };
        s.next_tick_secs -= dt_secs;
        while s.next_tick_secs <= 1e-4 {
            s.next_tick_secs += interval;
            due.push(PeriodicTick {
                source: s.source,
                amount: s.tick_amount * s.stacks.max(1) as f32,
                heal: def.kind == StatusKind::HealOverTime,
                school: def.tick_school.unwrap_or(DamageSchool::Magical),
            });
        }
    }
    due
}

/// Applies (or replaces with the larger of) a damage-absorb shield and refreshes its duration.
pub fn apply_shield(statuses: &mut Vec<ActiveStatus>, def: &StatusEffectDef, amount: f32) {
    let amount = amount.max(0.0);
    if let Some(existing) = statuses.iter_mut().find(|s| s.status_id == def.id) {
        existing.shield = existing.shield.max(amount);
        existing.remaining_secs = def.duration_secs;
        return;
    }
    statuses.push(ActiveStatus {
        status_id: def.id.clone(),
        stacks: 1,
        remaining_secs: def.duration_secs,
        shield: amount,
        source: None,
        tick_amount: 0.0,
        next_tick_secs: 0.0,
    });
}

/// Advances durations; drops expired statuses and depleted shields. Returns `true` if any were removed.
pub fn tick_statuses(
    statuses: &mut Vec<ActiveStatus>,
    registry: &GameRegistry,
    dt_secs: f32,
) -> bool {
    let before = statuses.len();
    for s in statuses.iter_mut() {
        s.remaining_secs -= dt_secs;
    }
    statuses.retain(|s| {
        let depleted_shield = registry
            .statuses
            .get(&s.status_id)
            .is_some_and(|d| d.kind == StatusKind::Shield)
            && s.shield <= 0.0;
        s.remaining_secs > 0.0 && !depleted_shield
    });
    statuses.len() != before
}

pub fn status_stacks(statuses: &[ActiveStatus], id: &StatusId) -> u8 {
    statuses
        .iter()
        .find(|s| &s.status_id == id)
        .map_or(0, |s| s.stacks)
}

pub fn remove_status(statuses: &mut Vec<ActiveStatus>, id: &StatusId) -> bool {
    let before = statuses.len();
    statuses.retain(|s| &s.status_id != id);
    statuses.len() != before
}

/// Removes up to `max_debuffs` dispellable harmful statuses, oldest first. Returns how many.
pub fn dispel_debuffs(
    statuses: &mut Vec<ActiveStatus>,
    registry: &GameRegistry,
    max_debuffs: u8,
) -> u8 {
    let mut removed = 0u8;
    statuses.retain(|s| {
        if removed >= max_debuffs {
            return true;
        }
        let harmful = registry.statuses.get(&s.status_id).is_some_and(|d| {
            d.dispellable && matches!(d.kind, StatusKind::Debuff | StatusKind::DamageOverTime)
        });
        if harmful {
            removed += 1;
        }
        !harmful
    });
    removed
}

/// Stat modifiers granted by active statuses (each scaled by its stack count).
pub fn status_stat_modifiers(
    statuses: &[ActiveStatus],
    registry: &GameRegistry,
) -> Vec<StatModifier> {
    statuses
        .iter()
        .filter_map(|s| registry.statuses.get(&s.status_id).map(|d| (s.stacks, d)))
        .flat_map(|(stacks, def)| {
            def.stat_modifiers.iter().map(move |m| StatModifier {
                stat: m.stat,
                op: m.op,
                value: m.value * stacks.max(1) as f32,
            })
        })
        .collect()
}

/// Drains shield pools (oldest first) before damage reaches HP. Returns `(damage_left, absorbed)`.
pub fn absorb_damage(statuses: &mut [ActiveStatus], damage: f32) -> (f32, f32) {
    let mut left = damage.max(0.0);
    let mut absorbed = 0.0;
    for s in statuses.iter_mut().filter(|s| s.shield > 0.0) {
        let take = s.shield.min(left);
        s.shield -= take;
        left -= take;
        absorbed += take;
        if left <= 0.0 {
            break;
        }
    }
    (left, absorbed)
}

/// Whether a synergy fires, judged on the state *before* the ability's own effects land.
pub fn synergy_condition_met(
    condition: &SynergyCondition,
    target_statuses: &[ActiveStatus],
    caster_statuses: &[ActiveStatus],
) -> bool {
    match condition {
        SynergyCondition::TargetHasStatus {
            status_id,
            min_stacks,
            ..
        } => status_stacks(target_statuses, status_id) >= (*min_stacks).max(1),
        SynergyCondition::CasterHasStatus {
            status_id,
            min_stacks,
            ..
        } => status_stacks(caster_statuses, status_id) >= (*min_stacks).max(1),
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;
    use crate::ids::ClassId;

    fn registry() -> GameRegistry {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        GameRegistry::load_from_dir(&dir).expect("data/*.toml should load")
    }

    #[test]
    fn every_class_hotbar_binds_unique_slots_to_its_active_abilities() {
        let reg = registry();
        for class in reg.classes.values() {
            let bar = class_hotbar(class, &reg);
            assert!(!bar.is_empty(), "{} has no castable abilities", class.id);
            let mut slots: Vec<_> = bar.iter().map(|a| a.slot).collect();
            slots.dedup();
            assert_eq!(slots.len(), bar.len(), "{} binds a slot twice", class.id);
        }
        let mage = &reg.classes[&ClassId::from("magician")];
        assert_eq!(
            ability_for_slot(mage, &reg, HotkeySlot::Q)
                .unwrap()
                .id
                .as_str(),
            "magician_frost_nova"
        );
        // Every class fills Q, W, E and R.
        for class in reg.classes.values() {
            for slot in [HotkeySlot::Q, HotkeySlot::W, HotkeySlot::E, HotkeySlot::R] {
                assert!(ability_for_slot(class, &reg, slot).is_some(), "{} has no {slot:?}", class.id);
            }
        }
        assert!(ability_for_slot(mage, &reg, HotkeySlot::D).is_none());
    }

    #[test]
    fn readiness_checks_cooldown_resource_and_state_in_order() {
        let reg = registry();
        let bash = &reg.abilities[&"spartan_shield_bash".into()];
        assert_eq!(
            validate_cast_readiness(bash, true, false, 0.0, 15.0),
            Ok(())
        );
        assert_eq!(
            validate_cast_readiness(bash, true, false, 0.0, 14.0),
            Err(CastError::NotEnoughResource)
        );
        assert_eq!(
            validate_cast_readiness(bash, true, false, 1.0, 99.0),
            Err(CastError::OnCooldown)
        );
        assert_eq!(
            validate_cast_readiness(bash, true, true, 0.0, 99.0),
            Err(CastError::AlreadyCasting)
        );
        assert_eq!(
            validate_cast_readiness(bash, false, false, 0.0, 99.0),
            Err(CastError::CasterDead)
        );
        let passive = &reg.abilities[&"magician_arcane_surge".into()];
        assert_eq!(
            validate_cast_readiness(passive, true, false, 0.0, 99.0),
            Err(CastError::Passive)
        );
    }

    #[test]
    fn cone_and_dash_geometry_follow_facing_convention() {
        let origin = Vec2::ZERO;
        // Facing +Z (0 rad): a point straight ahead is inside, one to the side/behind is not.
        assert!(is_in_cone(
            origin,
            0.0,
            Vec2::new(0.0, 3.0),
            3.2,
            CONE_HALF_ANGLE_RADIANS
        ));
        assert!(is_in_cone(
            origin,
            0.0,
            Vec2::new(1.5, 2.0),
            3.2,
            CONE_HALF_ANGLE_RADIANS
        ));
        assert!(!is_in_cone(
            origin,
            0.0,
            Vec2::new(3.0, 0.5),
            3.2,
            CONE_HALF_ANGLE_RADIANS
        ));
        assert!(!is_in_cone(
            origin,
            0.0,
            Vec2::new(0.0, -2.0),
            3.2,
            CONE_HALF_ANGLE_RADIANS
        ));
        assert!(!is_in_cone(
            origin,
            0.0,
            Vec2::new(0.0, 5.0),
            3.2,
            CONE_HALF_ANGLE_RADIANS
        ));
        assert!(is_in_line(origin, 0.0, Vec2::new(0.4, 8.0), 10.0, 1.0));
        assert!(!is_in_line(origin, 0.0, Vec2::new(2.0, 8.0), 10.0, 1.0));
        assert!(!is_in_line(origin, 0.0, Vec2::new(0.0, -1.0), 10.0, 1.0));

        // A target at (6,0) facing +Z: "behind" is towards -Z.
        let behind = dash_behind_position(Vec2::new(6.0, 0.0), 0.0);
        assert!((behind.x - 6.0).abs() < 1e-5 && (behind.z + DASH_BEHIND_DISTANCE).abs() < 1e-5);
    }

    #[test]
    fn periodic_statuses_tick_per_stack_and_land_their_last_tick_on_expiry() {
        let reg = registry();
        let hex = &reg.statuses[&"withering_hex".into()];
        let mut statuses = Vec::new();
        apply_periodic_status(&mut statuses, hex, 1, EntityId(7), 20.0);
        apply_periodic_status(&mut statuses, hex, 1, EntityId(7), 20.0);
        assert_eq!(status_stacks(&statuses, &hex.id), 2);

        let mut ticks = Vec::new();
        let dt = 1.0 / 30.0;
        for _ in 0..(30 * 9) {
            ticks.extend(advance_periodic(&mut statuses, &reg, dt));
            tick_statuses(&mut statuses, &reg, dt);
        }
        assert!(statuses.is_empty(), "the hex expires");
        assert_eq!(ticks.len(), 8, "one tick per second for its 8 s");
        assert!(
            ticks
                .iter()
                .all(|t| t.amount == 40.0 && !t.heal && t.source == Some(EntityId(7)))
        );
        assert_eq!(ticks[0].school, DamageSchool::Magical);

        // Plain statuses never tick, even with an amount forced onto them.
        let mut plain = Vec::new();
        apply_status(&mut plain, &reg.statuses[&"sundered".into()], 1);
        plain[0].tick_amount = 10.0;
        assert!(advance_periodic(&mut plain, &reg, 5.0).is_empty());

        let mending = &reg.statuses[&"dark_mending".into()];
        let mut hot = Vec::new();
        apply_periodic_status(&mut hot, mending, 1, EntityId(3), 15.0);
        let due = advance_periodic(&mut hot, &reg, 1.0);
        assert_eq!(due.len(), 1);
        assert!(due[0].heal);
    }

    #[test]
    fn statuses_stack_refresh_expire_and_feed_stat_modifiers() {
        let reg = registry();
        let sundered = &reg.statuses[&"sundered".into()];
        let mut statuses = Vec::new();
        for _ in 0..5 {
            apply_status(&mut statuses, sundered, 1);
        }
        assert_eq!(status_stacks(&statuses, &sundered.id), sundered.max_stacks);

        let mods = status_stat_modifiers(&statuses, &reg);
        assert_eq!(mods.len(), 1);
        assert!((mods[0].value - (-0.15 * 3.0)).abs() < 1e-5);

        assert!(!tick_statuses(
            &mut statuses,
            &reg,
            sundered.duration_secs - 0.1
        ));
        assert!(tick_statuses(&mut statuses, &reg, 0.2));
        assert!(statuses.is_empty());
    }

    #[test]
    fn shields_absorb_before_hp_and_drop_when_depleted() {
        let reg = registry();
        let aegis = &reg.statuses[&"aegis_barrier".into()];
        let mut statuses = Vec::new();
        apply_shield(&mut statuses, aegis, 100.0);
        assert_eq!(absorb_damage(&mut statuses, 60.0), (0.0, 60.0));
        assert_eq!(absorb_damage(&mut statuses, 60.0), (20.0, 40.0));
        assert!(tick_statuses(&mut statuses, &reg, 0.01));
        assert!(statuses.is_empty());
    }

    #[test]
    fn dispel_only_removes_dispellable_debuffs() {
        let reg = registry();
        let mut statuses = Vec::new();
        apply_status(&mut statuses, &reg.statuses[&"chilled".into()], 1);
        apply_status(&mut statuses, &reg.statuses[&"sanctuary_mark".into()], 1);
        apply_status(&mut statuses, &reg.statuses[&"sundered".into()], 2);
        assert_eq!(dispel_debuffs(&mut statuses, &reg, 2), 2);
        assert_eq!(statuses.len(), 1);
        assert_eq!(statuses[0].status_id.as_str(), "sanctuary_mark");
    }

    #[test]
    fn synergies_check_target_or_caster_stacks() {
        let reg = registry();
        let mut target = Vec::new();
        let cond = SynergyCondition::TargetHasStatus {
            status_id: "chilled".into(),
            min_stacks: 1,
            consume: true,
        };
        assert!(!synergy_condition_met(&cond, &target, &[]));
        apply_status(&mut target, &reg.statuses[&"chilled".into()], 1);
        assert!(synergy_condition_met(&cond, &target, &[]));
        let caster_cond = SynergyCondition::CasterHasStatus {
            status_id: "chilled".into(),
            min_stacks: 1,
            consume: false,
        };
        assert!(!synergy_condition_met(&caster_cond, &target, &[]));
    }
}
