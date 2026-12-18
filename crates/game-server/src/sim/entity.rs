use std::collections::{BTreeMap, HashMap};

use rpg_core::casting::{class_hotbar, status_stat_modifiers, ActiveStatus};
use rpg_core::classes::{AutoAttackResourceGain, ClassDef, ResourceType};
use rpg_core::ids::{AbilityId, BossId, ClassId, EntityId, MonsterId};
use rpg_core::monsters::{MonsterDef, MonsterRank, MONSTER_BASE_STATS};
use rpg_core::navigation::PathFollower;
use rpg_core::protocol::{
    AbilityCooldownSnapshot, AbilitySlotInfo, CastTarget, CastingSnapshot,
    ConsumableCooldownSnapshot, ConsumableSlotInfo, EntityDescriptor, EntityKind, EntitySnapshot,
    Vec2,
};
use rpg_core::progression::{apply_xp, max_total_xp, total_xp_for_level, XpProgress};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::{
    available_stat_points, compute_derived_stats, DerivedStats, ModifierOp, PrimaryStats, StatKind, StatModifier,
    MAX_CHARACTER_LEVEL,
};
use rpg_core::stats::{validate_stat_allocation, StatAllocationError};

pub const DEFAULT_DUMMY_MAX_HP: f32 = 10_000.0;
pub const DEFAULT_DUMMY_ARMOR: f32 = 25.0;
pub const DUMMY_IDLE_RESET_SECS: f32 = 5.0;

#[derive(Debug, Clone)]
pub enum EntityArchetype {
    Player {
        class_id: ClassId,
        visual_rig_id: String,
        level: u8,
        /// Total experience (live level-ups; Layer 1 persists the gains via checkpoints).
        xp: u64,
        resource_type: ResourceType,
        auto_attack_resource: AutoAttackResourceGain,
        /// Persisted build, kept so a level-up can rebuild the stat profile.
        allocated: PrimaryStats,
        gear: Vec<StatModifier>,
    },
    TrainingDummy {
        idle_since_damaged_secs: f32,
    },
    Enemy(Box<EnemyState>),
}

/// AI + identity of a monster (rules: `rpg_core::monsters`, behaviour: `sim::ai`).
#[derive(Debug, Clone)]
pub struct EnemyState {
    pub monster_id: MonsterId,
    pub boss_id: Option<BossId>,
    pub rank: MonsterRank,
    pub visual_rig_id: String,
    pub level: u8,
    /// Where it spawned / returns to when it leashes.
    pub home: Vec2,
    /// Index into `RoomSim::spawn_slots` (respawn bookkeeping); `None` for boss summons.
    pub slot: Option<usize>,
    /// `(player, threat)`; tiny (<= 8 players), kept as a Vec for deterministic iteration.
    pub threat: Vec<(EntityId, f32)>,
    /// Every player who fought this monster since it last reset. Unlike `threat` it keeps heroes
    /// who died mid-fight, so they still share the kill; only a wipe (evade) clears it.
    pub contributors: Vec<EntityId>,
    /// Forced target and seconds left (taunt).
    pub taunt: Option<(EntityId, f32)>,
    pub in_combat: bool,
    /// Walking home after leashing / losing every target; resets on arrival.
    pub evading: bool,
    pub skill_cooldowns: Vec<f32>,
    pub pending_skill: Option<PendingSkill>,
    /// Index into `MonsterDef::phases` (0 when the monster has none).
    pub phase: usize,
    /// Seconds the monster stands still without attacking (skill recovery, phase roar).
    pub hold_secs: f32,
    /// Seconds until each summon wave of the current phase.
    pub summon_timers: Vec<f32>,
    /// Living monsters this boss summoned.
    pub summons: Vec<EntityId>,
    /// The boss that summoned this monster.
    pub summoner: Option<EntityId>,
    /// Stat modifiers without phase bonuses (phases layer theirs on top).
    pub base_modifiers: Vec<StatModifier>,
    /// Personal loot was already rolled for this death.
    pub looted: bool,
}

/// A telegraphed monster skill waiting to land.
#[derive(Debug, Clone)]
pub struct PendingSkill {
    pub index: usize,
    /// One circle per centre (several for `SkillAim::EachPlayer`).
    pub centers: Vec<Vec2>,
    pub remaining_secs: f32,
    /// Follow-up hits still to come after this one (combo skills).
    pub hits_left: u8,
}

impl EnemyState {
    pub fn threat_of(&self, id: EntityId) -> f32 {
        self.threat.iter().find(|(e, _)| *e == id).map_or(0.0, |(_, t)| *t)
    }

    pub fn add_threat(&mut self, id: EntityId, amount: f32) {
        self.note_contributor(id);
        match self.threat.iter_mut().find(|(e, _)| *e == id) {
            Some((_, t)) => *t += amount.max(0.0),
            None => self.threat.push((id, amount.max(0.0))),
        }
    }

    pub fn set_threat(&mut self, id: EntityId, amount: f32) {
        self.note_contributor(id);
        self.threat.retain(|(e, _)| *e != id);
        self.threat.push((id, amount.max(0.0)));
    }

    fn note_contributor(&mut self, id: EntityId) {
        if !self.contributors.contains(&id) {
            self.contributors.push(id);
        }
    }

    pub fn highest_threat(&self) -> f32 {
        self.threat.iter().map(|(_, t)| *t).fold(0.0, f32::max)
    }
}

/// Inputs to `compute_derived_stats`, kept so status effects can re-derive stats mid-fight.
#[derive(Debug, Clone)]
pub struct StatProfile {
    pub level: u8,
    pub base: PrimaryStats,
    pub per_level: PrimaryStats,
    pub modifiers: Vec<StatModifier>,
}

/// A cast target after server-side resolution (what the ability will actually hit).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ResolvedTarget {
    Caster,
    Entity(EntityId),
    Point(Vec2),
}

impl ResolvedTarget {
    pub fn to_cast_target(self) -> CastTarget {
        match self {
            Self::Caster => CastTarget::SelfTarget,
            Self::Entity(entity_id) => CastTarget::Entity { entity_id },
            Self::Point(pos) => CastTarget::Point { pos },
        }
    }
}

#[derive(Debug, Clone)]
pub struct ActiveCast {
    pub ability_id: AbilityId,
    pub target: ResolvedTarget,
    pub remaining_secs: f32,
    pub total_secs: f32,
}

/// A cast waiting for the caster to walk into range.
#[derive(Debug, Clone)]
pub struct QueuedCast {
    pub ability_id: AbilityId,
    pub target: ResolvedTarget,
}

/// Authoritative in-RAM state of an entity inside a 30 Hz `RoomSim`.
#[derive(Debug, Clone)]
pub struct SimEntity {
    pub id: EntityId,
    pub display_name: String,
    pub archetype: EntityArchetype,
    pub pos: Vec2,
    pub facing_radians: f32,
    pub stats: DerivedStats,
    pub hp: f32,
    pub resource: f32,
    pub attack_range: f32,
    pub move_target: Option<Vec2>,
    /// Remembered route around scenery (chase, click-to-move, leash, cast approach).
    pub path: PathFollower,
    pub attack_target: Option<EntityId>,
    /// Attack-move order (`ClientIntent::AttackMove`): walk to this point, fighting the nearest
    /// hostile in sight on the way; cleared on arrival or by any other order.
    pub attack_move: Option<Vec2>,
    pub attack_cooldown_secs: f32,
    pub stat_profile: StatProfile,
    pub statuses: Vec<ActiveStatus>,
    pub hotbar: Vec<AbilitySlotInfo>,
    pub ability_cooldowns: HashMap<AbilityId, f32>,
    /// Potion belt (players only; quantities fall as the hero drinks).
    pub belt: Vec<ConsumableSlotInfo>,
    /// Seconds left per consumable cooldown group.
    pub consumable_cooldowns: BTreeMap<String, f32>,
    pub casting: Option<ActiveCast>,
    pub queued_cast: Option<QueuedCast>,
    /// Seconds spent dead (corpse timer for monsters, respawn timer for players).
    pub dead_secs: f32,
    /// Seconds since this entity last took damage (out-of-combat regeneration).
    pub since_damaged_secs: f32,
}

impl SimEntity {
    /// Spawns a player entity using authoritative `ClassDef` & milestone passives from `GameRegistry`.
    pub fn new_player(
        id: EntityId,
        display_name: String,
        class_def: &ClassDef,
        level: u8,
        pos: Vec2,
        registry: &GameRegistry,
    ) -> Self {
        let clamped_level = level.clamp(1, MAX_CHARACTER_LEVEL);
        let stat_profile = StatProfile {
            level: clamped_level,
            base: class_def.base_stats,
            per_level: class_def.stats_per_level,
            modifiers: registry.milestone_passive_modifiers(class_def, clamped_level),
        };
        let stats = stat_profile.derive(&[]);

        let initial_resource = match class_def.resource_type {
            ResourceType::Rage => 0.0,
            ResourceType::Mana | ResourceType::Energy => stats.max_resource,
        };

        Self {
            id,
            display_name,
            archetype: EntityArchetype::Player {
                class_id: class_def.id.clone(),
                visual_rig_id: class_def.visual_rig_id.clone(),
                level: clamped_level,
                xp: total_xp_for_level(clamped_level),
                resource_type: class_def.resource_type,
                auto_attack_resource: class_def.auto_attack_resource,
                allocated: PrimaryStats::default(),
                gear: Vec::new(),
            },
            pos,
            facing_radians: 0.0,
            hp: stats.max_hp,
            resource: initial_resource,
            stats,
            attack_range: class_def.attack_range.max(1.0),
            move_target: None,
            path: PathFollower::default(),
            attack_target: None,
            attack_move: None,
            attack_cooldown_secs: 0.0,
            stat_profile,
            statuses: Vec::new(),
            hotbar: class_hotbar(class_def, registry),
            ability_cooldowns: HashMap::new(),
            belt: Vec::new(),
            consumable_cooldowns: BTreeMap::new(),
            casting: None,
            queued_cast: None,
            dead_secs: 0.0,
            since_damaged_secs: 0.0,
        }
    }

    /// Spawns an immortal training dummy with moderate armor so combat mitigation & crits can be tested.
    pub fn new_training_dummy(id: EntityId, display_name: String, pos: Vec2) -> Self {
        let base = PrimaryStats {
            strength: 10,
            agility: 10,
            intelligence: 10,
        };
        let baseline = compute_derived_stats(1, base, PrimaryStats::default(), PrimaryStats::default(), &[]);
        let stat_profile = StatProfile {
            level: 1,
            base,
            per_level: PrimaryStats::default(),
            modifiers: vec![
                StatModifier {
                    stat: StatKind::MaxHp,
                    op: ModifierOp::Flat,
                    value: DEFAULT_DUMMY_MAX_HP - baseline.max_hp,
                },
                StatModifier {
                    stat: StatKind::Armor,
                    op: ModifierOp::Flat,
                    value: DEFAULT_DUMMY_ARMOR - baseline.armor,
                },
                StatModifier {
                    stat: StatKind::MoveSpeed,
                    op: ModifierOp::Flat,
                    value: -baseline.move_speed,
                },
            ],
        };
        let stats = stat_profile.derive(&[]);

        Self {
            id,
            display_name,
            archetype: EntityArchetype::TrainingDummy {
                idle_since_damaged_secs: 0.0,
            },
            pos,
            facing_radians: 0.0,
            hp: stats.max_hp,
            resource: 0.0,
            stats,
            attack_range: 0.0,
            move_target: None,
            path: PathFollower::default(),
            attack_target: None,
            attack_move: None,
            attack_cooldown_secs: 0.0,
            stat_profile,
            statuses: Vec::new(),
            hotbar: Vec::new(),
            ability_cooldowns: HashMap::new(),
            belt: Vec::new(),
            consumable_cooldowns: BTreeMap::new(),
            casting: None,
            queued_cast: None,
            dead_secs: 0.0,
            since_damaged_secs: 0.0,
        }
    }

    /// Spawns a monster from `data/monsters.toml`. `level` / `max_hp` / `damage` are passed in
    /// so boss encounters can override them (party-size scaling).
    #[allow(clippy::too_many_arguments)]
    pub fn new_monster(
        id: EntityId,
        def: &MonsterDef,
        level: u8,
        max_hp: f32,
        damage: f32,
        pos: Vec2,
        boss_id: Option<BossId>,
        slot: Option<usize>,
    ) -> Self {
        let base_modifiers = def.stat_modifiers(level, max_hp, damage);
        let stat_profile = StatProfile {
            level,
            base: MONSTER_BASE_STATS,
            per_level: PrimaryStats::default(),
            modifiers: base_modifiers.clone(),
        };
        let stats = stat_profile.derive(&[]);
        Self {
            id,
            display_name: def.display_name.clone(),
            archetype: EntityArchetype::Enemy(Box::new(EnemyState {
                monster_id: def.id.clone(),
                boss_id,
                rank: def.rank,
                visual_rig_id: def.visual_rig_id.clone(),
                level,
                home: pos,
                slot,
                threat: Vec::new(),
                contributors: Vec::new(),
                taunt: None,
                in_combat: false,
                evading: false,
                skill_cooldowns: vec![0.0; def.skills.len()],
                pending_skill: None,
                phase: 0,
                hold_secs: 0.0,
                summon_timers: Vec::new(),
                summons: Vec::new(),
                summoner: None,
                base_modifiers,
                looted: false,
            })),
            pos,
            // Face the zone entrance (players arrive at the origin).
            facing_radians: if pos.length() > 1e-3 { pos.facing_angle_to(Vec2::ZERO) } else { 0.0 },
            hp: stats.max_hp,
            resource: 0.0,
            stats,
            attack_range: def.attack_range,
            move_target: None,
            path: PathFollower::default(),
            attack_target: None,
            attack_move: None,
            attack_cooldown_secs: 0.0,
            stat_profile,
            statuses: Vec::new(),
            hotbar: Vec::new(),
            ability_cooldowns: HashMap::new(),
            belt: Vec::new(),
            consumable_cooldowns: BTreeMap::new(),
            casting: None,
            queued_cast: None,
            dead_secs: 0.0,
            since_damaged_secs: 0.0,
        }
    }

    /// Layers a persisted build on a freshly spawned player: allocated points and worn gear.
    pub fn apply_loadout(
        &mut self,
        allocated: PrimaryStats,
        gear: &[StatModifier],
        registry: &GameRegistry,
    ) {
        let base = &mut self.stat_profile.base;
        base.strength += allocated.strength;
        base.agility += allocated.agility;
        base.intelligence += allocated.intelligence;
        self.stat_profile.modifiers.extend_from_slice(gear);
        if let EntityArchetype::Player {
            allocated: kept,
            gear: kept_gear,
            ..
        } = &mut self.archetype
        {
            *kept = allocated;
            *kept_gear = gear.to_vec();
        }
        let full_resource = self.resource >= self.stats.max_resource;
        self.refresh_stats(registry);
        self.hp = self.stats.max_hp;
        if full_resource {
            self.resource = self.stats.max_resource;
        }
    }

    /// Replaces what a player wears (sandbox bags): milestone passives for its level plus `gear`.
    /// HP and resource keep their share of the new maximums.
    pub fn set_gear(&mut self, gear: Vec<StatModifier>, registry: &GameRegistry) {
        let EntityArchetype::Player {
            class_id,
            level,
            gear: worn,
            ..
        } = &mut self.archetype
        else {
            return;
        };
        let mut modifiers = registry
            .classes
            .get(class_id)
            .map(|class_def| registry.milestone_passive_modifiers(class_def, *level))
            .unwrap_or_default();
        modifiers.extend_from_slice(&gear);
        *worn = gear;
        let hp_share = self.hp / self.stats.max_hp.max(1.0);
        let resource_share = self.resource / self.stats.max_resource.max(1.0);
        self.stat_profile.modifiers = modifiers;
        self.refresh_stats(registry);
        if self.is_alive() {
            self.hp = (self.stats.max_hp * hp_share).max(1.0);
        }
        self.resource = self.stats.max_resource * resource_share;
    }

    /// Spends unspent stat points (`rpg_core::stats::validate_stat_allocation`); HP and resource
    /// keep their share of the new maximums.
    pub fn allocate_points(
        &mut self,
        points: PrimaryStats,
        registry: &GameRegistry,
    ) -> Result<PrimaryStats, StatAllocationError> {
        let EntityArchetype::Player {
            level, allocated, ..
        } = &mut self.archetype
        else {
            return Err(StatAllocationError::InsufficientPoints {
                available: 0,
                requested: points.total(),
            });
        };
        *allocated = validate_stat_allocation(*level, *allocated, points)?;
        let allocated = *allocated;
        let base = &mut self.stat_profile.base;
        base.strength += points.strength;
        base.agility += points.agility;
        base.intelligence += points.intelligence;
        let hp_share = self.hp / self.stats.max_hp.max(1.0);
        let resource_share = self.resource / self.stats.max_resource.max(1.0);
        self.refresh_stats(registry);
        if self.is_alive() {
            self.hp = (self.stats.max_hp * hp_share).max(1.0);
        }
        self.resource = self.stats.max_resource * resource_share;
        Ok(allocated)
    }

    /// Points already spent on top of the class base (persisted build plus mid-match spending).
    pub fn allocated_points(&self) -> PrimaryStats {
        match &self.archetype {
            EntityArchetype::Player { allocated, .. } => *allocated,
            _ => PrimaryStats::default(),
        }
    }

    /// Sets a player's total experience (at least the start of its level).
    pub fn set_total_xp(&mut self, total: u64) {
        if let EntityArchetype::Player { level, xp, .. } = &mut self.archetype {
            *xp = total.max(total_xp_for_level(*level)).min(max_total_xp());
        }
    }

    pub fn xp_progress(&self) -> Option<XpProgress> {
        match &self.archetype {
            EntityArchetype::Player { level, xp, .. } => Some(XpProgress::new(*level, *xp)),
            _ => None,
        }
    }

    /// Unspent stat points (allocated between runs from the Hero window).
    pub fn unspent_stat_points(&self) -> u32 {
        match &self.archetype {
            EntityArchetype::Player {
                level, allocated, ..
            } => available_stat_points(*level, *allocated),
            _ => 0,
        }
    }

    /// Credits experience; on a level-up the stat profile is rebuilt for the new level (milestone
    /// passives included) and HP / resource are refilled. Returns the levels gained.
    pub fn gain_xp(&mut self, amount: u64, registry: &GameRegistry) -> u8 {
        let EntityArchetype::Player {
            class_id,
            level,
            xp,
            resource_type,
            gear,
            ..
        } = &mut self.archetype
        else {
            return 0;
        };
        let gain = apply_xp(*level, *xp, amount);
        *xp = gain.total_xp;
        if gain.levels_gained == 0 {
            return 0;
        }
        *level = gain.level;
        let resource_type = *resource_type;
        let mut modifiers = registry
            .classes
            .get(class_id)
            .map(|class_def| registry.milestone_passive_modifiers(class_def, gain.level))
            .unwrap_or_default();
        modifiers.extend_from_slice(gear);
        self.stat_profile.level = gain.level;
        self.stat_profile.modifiers = modifiers;
        self.refresh_stats(registry);
        if self.is_alive() {
            self.hp = self.stats.max_hp;
            if resource_type != ResourceType::Rage {
                self.resource = self.stats.max_resource;
            }
        }
        gain.levels_gained
    }

    /// Re-derives combat stats after statuses change (e.g. Sundered armor, Chilled slow).
    pub fn refresh_stats(&mut self, registry: &GameRegistry) {
        self.stats = self
            .stat_profile
            .derive(&status_stat_modifiers(&self.statuses, registry));
        self.hp = self.hp.min(self.stats.max_hp);
        self.resource = self.resource.min(self.stats.max_resource);
    }

    pub fn ability_cooldown(&self, ability_id: &AbilityId) -> f32 {
        self.ability_cooldowns.get(ability_id).copied().unwrap_or(0.0)
    }

    pub fn is_alive(&self) -> bool {
        self.hp > 0.0
    }

    pub fn is_player(&self) -> bool {
        matches!(self.archetype, EntityArchetype::Player { .. })
    }

    pub fn is_attackable_by_player(&self) -> bool {
        matches!(
            self.archetype,
            EntityArchetype::TrainingDummy { .. } | EntityArchetype::Enemy(_)
        )
    }

    pub fn is_enemy(&self) -> bool {
        matches!(self.archetype, EntityArchetype::Enemy(_))
    }

    /// A monster winding up a telegraph, recovering from one, or roaring into a new phase:
    /// it neither moves nor auto-attacks this tick.
    pub fn is_holding(&self) -> bool {
        self.enemy()
            .is_some_and(|s| s.pending_skill.is_some() || s.hold_secs > 0.0)
    }

    pub fn enemy(&self) -> Option<&EnemyState> {
        match &self.archetype {
            EntityArchetype::Enemy(state) => Some(state),
            _ => None,
        }
    }

    pub fn enemy_mut(&mut self) -> Option<&mut EnemyState> {
        match &mut self.archetype {
            EntityArchetype::Enemy(state) => Some(state),
            _ => None,
        }
    }

    /// Who may auto-attack whom: players hit monsters/dummies, monsters hit players.
    pub fn can_attack(&self, target: &SimEntity) -> bool {
        match self.archetype {
            EntityArchetype::Player { .. } => target.is_attackable_by_player(),
            EntityArchetype::Enemy(_) => target.is_player(),
            EntityArchetype::TrainingDummy { .. } => false,
        }
    }

    pub fn player_class_id(&self) -> Option<&ClassId> {
        match &self.archetype {
            EntityArchetype::Player { class_id, .. } => Some(class_id),
            _ => None,
        }
    }

    pub fn to_descriptor(&self) -> EntityDescriptor {
        let kind = match &self.archetype {
            EntityArchetype::Player {
                class_id,
                visual_rig_id,
                level,
                xp,
                resource_type,
                ..
            } => EntityKind::Player {
                class_id: class_id.clone(),
                visual_rig_id: visual_rig_id.clone(),
                level: *level,
                xp: XpProgress::new(*level, *xp),
                resource_type: Some(*resource_type),
            },
            EntityArchetype::TrainingDummy { .. } => EntityKind::TrainingDummy,
            EntityArchetype::Enemy(state) => EntityKind::Enemy {
                monster_id: state.monster_id.clone(),
                visual_rig_id: state.visual_rig_id.clone(),
                rank: state.rank,
                boss_id: state.boss_id.clone(),
                level: state.level,
            },
        };

        EntityDescriptor {
            id: self.id,
            display_name: self.display_name.clone(),
            kind,
            pos: self.pos,
            facing_radians: self.facing_radians,
            hp: self.hp,
            max_hp: self.stats.max_hp,
            resource: self.resource,
            max_resource: self.stats.max_resource,
            attack_range: self.attack_range,
            move_speed: self.stats.move_speed,
            abilities: self.hotbar.clone(),
            consumables: self.belt.clone(),
        }
    }

    pub fn to_snapshot(&self) -> EntitySnapshot {
        EntitySnapshot {
            id: self.id,
            pos: self.pos,
            facing_radians: self.facing_radians,
            hp: self.hp,
            max_hp: self.stats.max_hp,
            resource: self.resource,
            max_resource: self.stats.max_resource,
            active_statuses: self.statuses.iter().map(ActiveStatus::to_snapshot).collect(),
            cooldowns: self
                .hotbar
                .iter()
                .filter_map(|slot| {
                    let remaining = self.ability_cooldown(&slot.ability_id);
                    (remaining > 0.0).then_some(AbilityCooldownSnapshot {
                        slot: slot.slot,
                        remaining_secs: remaining,
                    })
                })
                .collect(),
            casting: self.casting.as_ref().map(|c| CastingSnapshot {
                ability_id: c.ability_id.clone(),
                remaining_secs: c.remaining_secs.max(0.0),
                total_secs: c.total_secs,
            }),
            consumable_cooldowns: self
                .consumable_cooldowns
                .iter()
                .map(|(group, remaining)| ConsumableCooldownSnapshot {
                    cooldown_group: group.clone(),
                    remaining_secs: *remaining,
                })
                .collect(),
        }
    }
}

impl StatProfile {
    pub fn derive(&self, extra: &[StatModifier]) -> DerivedStats {
        let mut modifiers = self.modifiers.clone();
        modifiers.extend_from_slice(extra);
        compute_derived_stats(
            self.level,
            self.base,
            self.per_level,
            PrimaryStats::default(),
            &modifiers,
        )
    }
}

