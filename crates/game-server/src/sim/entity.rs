use rpg_core::classes::{AutoAttackResourceGain, ClassDef, ResourceType};
use rpg_core::ids::{BossId, ClassId, EntityId};
use rpg_core::protocol::{
    ActiveStatusSnapshot, EntityDescriptor, EntityKind, EntitySnapshot, Vec2,
};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::{
    compute_derived_stats, DerivedStats, ModifierOp, PrimaryStats, StatKind, StatModifier,
    MAX_CHARACTER_LEVEL,
};

pub const DEFAULT_DUMMY_MAX_HP: f32 = 10_000.0;
pub const DEFAULT_DUMMY_ARMOR: f32 = 25.0;
pub const DUMMY_IDLE_RESET_SECS: f32 = 5.0;

#[derive(Debug, Clone)]
pub enum EntityArchetype {
    Player {
        class_id: ClassId,
        visual_rig_id: String,
        level: u8,
        resource_type: ResourceType,
        auto_attack_resource: AutoAttackResourceGain,
    },
    TrainingDummy {
        idle_since_damaged_secs: f32,
    },
    Enemy {
        boss_id: Option<BossId>,
        level: u8,
    },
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
    pub attack_target: Option<EntityId>,
    pub attack_cooldown_secs: f32,
    pub active_statuses: Vec<ActiveStatusSnapshot>,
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
        let passive_mods = collect_milestone_passive_modifiers(class_def, clamped_level, registry);
        let stats = compute_derived_stats(
            clamped_level,
            class_def.base_stats,
            class_def.stats_per_level,
            PrimaryStats::default(),
            &passive_mods,
        );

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
                resource_type: class_def.resource_type,
                auto_attack_resource: class_def.auto_attack_resource,
            },
            pos,
            facing_radians: 0.0,
            hp: stats.max_hp,
            resource: initial_resource,
            stats,
            attack_range: class_def.attack_range.max(1.0),
            move_target: None,
            attack_target: None,
            attack_cooldown_secs: 0.0,
            active_statuses: Vec::new(),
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
        let stats = compute_derived_stats(
            1,
            base,
            PrimaryStats::default(),
            PrimaryStats::default(),
            &[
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
        );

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
            attack_target: None,
            attack_cooldown_secs: 0.0,
            active_statuses: Vec::new(),
        }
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
            EntityArchetype::TrainingDummy { .. } | EntityArchetype::Enemy { .. }
        )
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
                ..
            } => EntityKind::Player {
                class_id: class_id.clone(),
                visual_rig_id: visual_rig_id.clone(),
                level: *level,
            },
            EntityArchetype::TrainingDummy { .. } => EntityKind::TrainingDummy,
            EntityArchetype::Enemy { boss_id, level } => EntityKind::Enemy {
                boss_id: boss_id.clone(),
                level: *level,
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
            active_statuses: self.active_statuses.clone(),
        }
    }
}

/// Collects passive `StatModifier`s from unlocked milestone passives (taking highest unlocked rank per ability).
fn collect_milestone_passive_modifiers(
    class_def: &ClassDef,
    level: u8,
    registry: &GameRegistry,
) -> Vec<StatModifier> {
    let mut best_rank_by_ability: std::collections::HashMap<&rpg_core::ids::AbilityId, u8> =
        std::collections::HashMap::new();

    for mp in &class_def.milestone_passives {
        if level >= mp.unlock_level {
            let entry = best_rank_by_ability.entry(&mp.ability_id).or_insert(0);
            if mp.rank > *entry {
                *entry = mp.rank;
            }
        }
    }

    let mut modifiers = Vec::new();
    for (ability_id, rank) in best_rank_by_ability {
        if let Some(ability) = registry.abilities.get(ability_id) {
            let scale = rank.max(1) as f32;
            for m in &ability.passive_modifiers {
                modifiers.push(StatModifier {
                    stat: m.stat,
                    op: m.op,
                    value: m.value * scale,
                });
            }
        }
    }
    modifiers
}
