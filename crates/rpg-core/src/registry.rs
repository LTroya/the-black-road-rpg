use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::Path;

use serde::Deserialize;
use thiserror::Error;

use crate::abilities::{AbilityDef, StatusEffectDef, StatusKind, TargetType};
use crate::classes::ClassDef;
use crate::crafting::RecipeDef;
use crate::economy::EconomyConfig;
use crate::ids::{
    AbilityId, BossId, ClassId, ItemTemplateId, MonsterId, QuestId, RecipeId, SetId, StatusId, ZoneId,
};
use crate::items::{ItemKind, ItemTemplate, SetDef};
use crate::monsters::{MonsterDef, MonsterRank};
use crate::navigation::{NavMap, ObstacleDef, zone_key_points};
use crate::protocol::Vec2;
use crate::quests::{QuestDef, QuestObjective};
use crate::stats::StatModifier;
use crate::world::{BossEncounterDef, ZoneDef, ZoneGuideDef};

/// Monsters may drop a boss's summoning stone only within this many levels of the boss.
pub const MAX_STONE_SOURCE_LEVEL_GAP: u8 = 15;

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("failed to read data file {path}: {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to parse TOML file {path}: {source}")]
    Toml {
        path: String,
        #[source]
        source: toml::de::Error,
    },
    #[error("duplicate id '{id}' in {kind}")]
    DuplicateId { kind: &'static str, id: String },
    #[error("invalid data: {0}")]
    InvalidData(String),
    #[error("broken reference: {context} references unknown {target_kind} '{target_id}'")]
    BrokenReference {
        context: String,
        target_kind: &'static str,
        target_id: String,
    },
}

#[derive(Debug, Deserialize)]
struct ClassesFile {
    classes: Vec<ClassDef>,
    #[serde(default)]
    class_aliases: HashMap<ClassId, ClassId>,
}

#[derive(Debug, Deserialize)]
struct AbilitiesFile {
    #[serde(default)]
    statuses: Vec<StatusEffectDef>,
    #[serde(default)]
    abilities: Vec<AbilityDef>,
}

#[derive(Debug, Deserialize)]
struct ItemsFile {
    items: Vec<ItemTemplate>,
}

#[derive(Debug, Deserialize)]
struct SetsFile {
    sets: Vec<SetDef>,
}

#[derive(Debug, Deserialize)]
struct RecipesFile {
    recipes: Vec<RecipeDef>,
}

#[derive(Debug, Deserialize)]
struct MonstersFile {
    monsters: Vec<MonsterDef>,
}

#[derive(Debug, Deserialize)]
struct ZonesFile {
    zones: Vec<ZoneDef>,
    playground: Option<PlaygroundDef>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct PlaygroundDef {
    pub boss_zone: ZoneId,
    pub boss_id: BossId,
    pub ally_class: ClassId,
    pub ally_debuff: StatusId,
    #[serde(default)]
    pub obstacles: Vec<ObstacleDef>,
}

#[derive(Debug, Deserialize)]
struct QuestsFile {
    #[serde(default)]
    quests: Vec<QuestDef>,
}

/// Immutable, validated in-memory catalog of all static RPG definitions.
/// Loaded on startup by both Layer 1 (Laravel Rust) and Layer 2 (30 Hz Game Server).
#[derive(Debug, Default, Clone)]
pub struct GameRegistry {
    pub classes: HashMap<ClassId, ClassDef>,
    pub class_aliases: HashMap<ClassId, ClassId>,
    pub statuses: HashMap<StatusId, StatusEffectDef>,
    pub abilities: HashMap<AbilityId, AbilityDef>,
    pub items: HashMap<ItemTemplateId, ItemTemplate>,
    pub sets: HashMap<SetId, SetDef>,
    pub recipes: HashMap<RecipeId, RecipeDef>,
    pub zones: HashMap<ZoneId, ZoneDef>,
    pub playground: Option<PlaygroundDef>,
    pub monsters: HashMap<MonsterId, MonsterDef>,
    pub quests: HashMap<QuestId, QuestDef>,
    pub economy: EconomyConfig,
}

impl GameRegistry {
    pub fn load_from_dir(dir: &Path) -> Result<Self, RegistryError> {
        let classes_file: ClassesFile = read_toml(&dir.join("classes.toml"))?;
        let abilities_file: AbilitiesFile = read_toml(&dir.join("abilities.toml"))?;
        let items_file: ItemsFile = read_toml(&dir.join("items.toml"))?;
        let sets_file: SetsFile = read_toml(&dir.join("sets.toml"))?;
        let recipes_file: RecipesFile = read_toml(&dir.join("recipes.toml"))?;
        let zones_file: ZonesFile = read_toml(&dir.join("zones.toml"))?;
        let monsters_file: MonstersFile = read_toml(&dir.join("monsters.toml"))?;
        let quests_file: QuestsFile = read_toml(&dir.join("quests.toml"))?;
        let economy: EconomyConfig = read_toml(&dir.join("economy.toml"))?;

        let mut registry = Self {
            economy,
            playground: zones_file.playground,
            class_aliases: classes_file.class_aliases,
            ..Self::default()
        };

        for c in classes_file.classes {
            insert_unique(&mut registry.classes, c.id.clone(), c, "class")?;
        }
        for s in abilities_file.statuses {
            insert_unique(&mut registry.statuses, s.id.clone(), s, "status")?;
        }
        for a in abilities_file.abilities {
            insert_unique(&mut registry.abilities, a.id.clone(), a, "ability")?;
        }
        for i in items_file.items {
            insert_unique(&mut registry.items, i.id.clone(), i, "item")?;
        }
        for set in sets_file.sets {
            insert_unique(&mut registry.sets, set.id.clone(), set, "set")?;
        }
        for r in recipes_file.recipes {
            insert_unique(&mut registry.recipes, r.id.clone(), r, "recipe")?;
        }
        for z in zones_file.zones {
            insert_unique(&mut registry.zones, z.id.clone(), z, "zone")?;
        }
        for m in monsters_file.monsters {
            insert_unique(&mut registry.monsters, m.id.clone(), m, "monster")?;
        }
        for q in quests_file.quests {
            insert_unique(&mut registry.quests, q.id.clone(), q, "quest")?;
        }

        registry.validate()?;
        Ok(registry)
    }

    /// Accept earlier client IDs at the boundary, keeping saves and simulation state canonical.
    pub fn resolve_class(&self, id: &ClassId) -> Option<&ClassDef> {
        self.classes.get(self.class_aliases.get(id).unwrap_or(id))
    }

    /// The wiki and private map sessions expose only published map slugs.
    pub fn guided_zone(&self, slug: &str) -> Option<(&ZoneDef, &ZoneGuideDef)> {
        self.zones.values().find_map(|zone| {
            let guide = zone.guide.as_ref()?;
            (guide.slug == slug).then_some((zone, guide))
        })
    }

    pub fn playground_boss(&self) -> Option<(&BossEncounterDef, &MonsterDef)> {
        let setup = self.playground.as_ref()?;
        let zone = self.zones.get(&setup.boss_zone)?;
        let boss = zone.bosses.iter().find(|boss| boss.id == setup.boss_id)?;
        Some((boss, self.monsters.get(boss.monster_id.as_ref()?)?))
    }

    /// Stat modifiers granted by the class's milestone passives unlocked at `level`.
    ///
    /// Each passive counts once at the highest rank unlocked, and its `passive_modifiers` scale
    /// with that rank. Layer 1 (character sheet, equip checks) and Layer 2 (combat) both call
    /// this, so the web sheet shows exactly the stats the hero fights with.
    pub fn milestone_passive_modifiers(&self, class: &ClassDef, level: u8) -> Vec<StatModifier> {
        let mut ranks: BTreeMap<&AbilityId, u8> = BTreeMap::new();
        for mp in class.milestone_passives.iter().filter(|mp| level >= mp.unlock_level) {
            let rank = ranks.entry(&mp.ability_id).or_insert(0);
            *rank = (*rank).max(mp.rank);
        }
        ranks
            .into_iter()
            .filter_map(|(id, rank)| self.abilities.get(id).map(|a| (a, rank.max(1) as f32)))
            .flat_map(|(ability, scale)| {
                ability.passive_modifiers.iter().map(move |m| StatModifier {
                    stat: m.stat,
                    op: m.op,
                    value: m.value * scale,
                })
            })
            .collect()
    }

    /// Verifies referential integrity across all data files at boot time.
    pub fn validate(&self) -> Result<(), RegistryError> {
        for ability in self.abilities.values() {
            if ability.ally_heal.is_some()
                && (ability.target_type != TargetType::GroundAoe
                    || !ability.radius.is_finite()
                    || ability.radius <= 0.0)
            {
                return Err(RegistryError::InvalidData(format!(
                    "ability '{}' needs a ground area with positive radius for ally_heal",
                    ability.id
                )));
            }
        }
        if let Some(setup) = &self.playground {
            if setup.obstacles.iter().any(|obstacle| !obstacle.is_valid()) {
                return Err(RegistryError::InvalidData("invalid playground obstacle".into()));
            }
            if !self.playground_boss().is_some_and(|(_, m)| m.rank == MonsterRank::Boss) {
                return Err(RegistryError::InvalidData(format!(
                    "playground needs a playable boss '{}' in '{}'", setup.boss_id, setup.boss_zone
                )));
            }
            if !self.classes.contains_key(&setup.ally_class) {
                return Err(RegistryError::InvalidData(format!(
                    "unknown playground ally class '{}'", setup.ally_class
                )));
            }
            if !self.statuses.get(&setup.ally_debuff).is_some_and(|s| {
                s.dispellable && s.kind == StatusKind::Debuff
            }) {
                return Err(RegistryError::InvalidData(format!(
                    "playground ally needs a dispellable debuff, got '{}'", setup.ally_debuff
                )));
            }
        }
        for (alias, target) in &self.class_aliases {
            if alias.as_str().trim().is_empty() || self.classes.contains_key(alias) {
                return Err(RegistryError::InvalidData(format!("invalid class alias '{alias}'")));
            }
            if !self.classes.contains_key(target) {
                return Err(RegistryError::BrokenReference {
                    context: format!("class alias '{alias}'"),
                    target_kind: "class",
                    target_id: target.to_string(),
                });
            }
        }
        for class in self.classes.values() {
            for ability_id in &class.active_abilities {
                if !self.abilities.contains_key(ability_id) {
                    return Err(RegistryError::BrokenReference {
                        context: format!("class '{}'", class.id),
                        target_kind: "ability",
                        target_id: ability_id.to_string(),
                    });
                }
            }
            for mp in &class.milestone_passives {
                if !self.abilities.contains_key(&mp.ability_id) {
                    return Err(RegistryError::BrokenReference {
                        context: format!("class '{}' milestone passive", class.id),
                        target_kind: "ability",
                        target_id: mp.ability_id.to_string(),
                    });
                }
            }
        }

        for status in self.statuses.values() {
            let ticks = status.tick_interval_secs.is_some_and(|i| i > 0.0)
                && status.tick_formula.is_some();
            if status.is_periodic() != ticks {
                return Err(RegistryError::InvalidData(format!(
                    "status '{}': damage/heal-over-time statuses (and only they) need tick_interval_secs > 0 and a tick_formula",
                    status.id
                )));
            }
        }

        for item in self.items.values() {
            if let Some(set_id) = &item.set_id
                && !self.sets.contains_key(set_id)
            {
                return Err(RegistryError::BrokenReference {
                    context: format!("item '{}'", item.id),
                    target_kind: "set",
                    target_id: set_id.to_string(),
                });
            }
        }

        for set in self.sets.values() {
            for tier in &set.tiers {
                if let Some(passive) = &tier.granted_passive
                    && !self.abilities.contains_key(passive)
                {
                    return Err(RegistryError::BrokenReference {
                        context: format!("set '{}'", set.id),
                        target_kind: "ability",
                        target_id: passive.to_string(),
                    });
                }
            }
        }

        for recipe in self.recipes.values() {
            if !self.items.contains_key(&recipe.output_item_id) {
                return Err(RegistryError::BrokenReference {
                    context: format!("recipe '{}' output", recipe.id),
                    target_kind: "item",
                    target_id: recipe.output_item_id.to_string(),
                });
            }
            for ing in &recipe.ingredients {
                match self.items.get(&ing.item_template_id) {
                    None => {
                        return Err(RegistryError::BrokenReference {
                            context: format!("recipe '{}' ingredient", recipe.id),
                            target_kind: "item",
                            target_id: ing.item_template_id.to_string(),
                        });
                    }
                    // Commissions escrow ingredients mid-lobby; the game server still counts
                    // potions and stones on the hero until the match ends.
                    Some(item) if item.kind.tracked_mid_match() => {
                        return Err(RegistryError::InvalidData(format!(
                            "recipe '{}' cannot use '{}' (potions and stones are not ingredients)",
                            recipe.id, item.id
                        )));
                    }
                    Some(_) => {}
                }
            }
        }

        let mut guide_slugs = std::collections::HashSet::new();
        for zone in self.zones.values() {
            if let Some(guide) = &zone.guide {
                if zone.recommended_level_min == 0
                    || zone.recommended_level_min > zone.recommended_level_max
                    || zone.recommended_level_max > crate::stats::MAX_CHARACTER_LEVEL
                {
                    return Err(RegistryError::InvalidData(format!(
                        "invalid level range for published map '{}'", zone.id
                    )));
                }
                let valid_slug = guide.slug.split('-').all(|word| {
                    !word.is_empty() && word.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
                });
                if !valid_slug || !guide_slugs.insert(&guide.slug) {
                    return Err(RegistryError::InvalidData(format!(
                        "zone '{}' has an invalid or duplicate map slug '{}'", zone.id, guide.slug
                    )));
                }
                for quest in &guide.quests {
                    if !self.quests.contains_key(quest) {
                        return Err(RegistryError::BrokenReference {
                            context: format!("zone '{}' guide", zone.id),
                            target_kind: "quest",
                            target_id: quest.to_string(),
                        });
                    }
                }
            }
            for target_zone in &zone.connected_zones {
                if !self.zones.contains_key(target_zone) {
                    return Err(RegistryError::BrokenReference {
                        context: format!("zone '{}' connection", zone.id),
                        target_kind: "zone",
                        target_id: target_zone.to_string(),
                    });
                }
            }
            for boss in &zone.bosses {
                // A summoning stone must not be farmable far below the boss it wakes.
                if let Some(stone) = &boss.summoning_item_id
                    && let Some(low) = self.monsters.values().find(|m| {
                        m.level.saturating_add(MAX_STONE_SOURCE_LEVEL_GAP) < boss.level
                            && m.loot.drops.iter().chain(&m.loot.pick_one).any(|d| &d.item_template_id == stone)
                    })
                {
                    return Err(RegistryError::InvalidData(format!(
                        "level-{} monster '{}' drops '{}', which wakes the level-{} boss '{}'",
                        low.level, low.id, stone, boss.level, boss.id
                    )));
                }
                if let Some(stone) = &boss.summoning_item_id
                    && !self.items.contains_key(stone)
                {
                    return Err(RegistryError::BrokenReference {
                        context: format!("boss '{}' summoning stone", boss.id),
                        target_kind: "item",
                        target_id: stone.to_string(),
                    });
                }
                if let Some(monster_id) = &boss.monster_id
                    && !self.monsters.contains_key(monster_id)
                {
                    return Err(RegistryError::BrokenReference {
                        context: format!("boss '{}'", boss.id),
                        target_kind: "monster",
                        target_id: monster_id.to_string(),
                    });
                }
                if boss.spawn_pos.is_some() && boss.monster_id.is_none() {
                    return Err(RegistryError::InvalidData(format!(
                        "boss '{}' has a spawn_pos but no monster_id to spawn",
                        boss.id
                    )));
                }
                if boss.is_summoned()
                    && (boss.altar_pos.is_none() || boss.spawn_pos.is_none() || boss.monster_id.is_none())
                {
                    return Err(RegistryError::InvalidData(format!(
                        "summoned boss '{}' needs monster_id, spawn_pos and altar_pos",
                        boss.id
                    )));
                }
            }
        }

        for item in self.items.values() {
            let is_consumable = item.kind == ItemKind::Consumable;
            match &item.consumable {
                None if is_consumable => {
                    return Err(RegistryError::InvalidData(format!(
                        "consumable '{}' needs a [items.consumable] effect",
                        item.id
                    )));
                }
                Some(_) if !is_consumable => {
                    return Err(RegistryError::InvalidData(format!(
                        "item '{}' has a consumable effect but is not kind = \"consumable\"",
                        item.id
                    )));
                }
                Some(def) if !def.is_valid() => {
                    return Err(RegistryError::InvalidData(format!(
                        "consumable '{}' needs an effect (0..=1 shares or a status), a cooldown group and cooldown_secs > 0",
                        item.id
                    )));
                }
                Some(def) => {
                    if let Some(status) = &def.status_id
                        && !self.statuses.contains_key(status)
                    {
                        return Err(RegistryError::BrokenReference {
                            context: format!("consumable '{}'", item.id),
                            target_kind: "status",
                            target_id: status.to_string(),
                        });
                    }
                }
                None => {}
            }
        }

        for zone in self.zones.values() {
            if zone.is_safe_town && !zone.spawns.is_empty() {
                return Err(RegistryError::InvalidData(format!(
                    "safe town '{}' cannot spawn monsters",
                    zone.id
                )));
            }
            for spawn in &zone.spawns {
                match self.monsters.get(&spawn.monster_id) {
                    None => {
                        return Err(RegistryError::BrokenReference {
                            context: format!("zone '{}' spawn", zone.id),
                            target_kind: "monster",
                            target_id: spawn.monster_id.to_string(),
                        });
                    }
                    Some(m) if m.rank == MonsterRank::Boss => {
                        return Err(RegistryError::InvalidData(format!(
                            "zone '{}' spawns boss monster '{}' as ambient; use [[zones.bosses]]",
                            zone.id, m.id
                        )));
                    }
                    Some(_) => {}
                }
            }
            self.validate_zone_navigation(zone)?;
        }

        for m in self.monsters.values() {
            let positive = [m.max_hp, m.damage, m.attack_range, m.attack_interval_secs, m.move_speed];
            if m.visual_rig_id.trim().is_empty() || positive.iter().any(|v| !v.is_finite() || *v <= 0.0) {
                return Err(RegistryError::InvalidData(format!(
                    "monster '{}' needs a visual_rig_id and positive hp/damage/range/interval/speed",
                    m.id
                )));
            }
            for skill in &m.skills {
                if skill.windup_secs < 0.0 || skill.radius <= 0.0 || skill.cooldown_secs <= 0.0 {
                    return Err(RegistryError::InvalidData(format!(
                        "monster '{}' skill '{}' needs windup >= 0, radius > 0, cooldown > 0",
                        m.id, skill.id
                    )));
                }
                if skill.repeats > 0 && skill.repeat_windup_secs <= 0.0 {
                    return Err(RegistryError::InvalidData(format!(
                        "monster '{}' combo skill '{}' needs repeat_windup_secs > 0",
                        m.id, skill.id
                    )));
                }
            }
            self.validate_phases(m)?;
            self.validate_loot(m)?;
        }

        for quest in self.quests.values() {
            self.validate_quest(quest)?;
        }
        self.validate_merchant()?;

        Ok(())
    }

    /// Every stocked item exists and costs more than the merchant pays for it, so buying and
    /// selling back can never mint gold.
    fn validate_merchant(&self) -> Result<(), RegistryError> {
        let merchant = &self.economy.merchant;
        for offer in &merchant.stock {
            let Some(item) = self.items.get(&offer.item_template_id) else {
                return Err(RegistryError::BrokenReference {
                    context: "merchant stock".to_owned(),
                    target_kind: "item",
                    target_id: offer.item_template_id.to_string(),
                });
            };
            if merchant
                .sell_value(item)
                .is_some_and(|value| offer.price_gold <= value)
            {
                return Err(RegistryError::InvalidData(format!(
                    "merchant sells '{}' for {} gold, at or below what it pays for one",
                    item.id, offer.price_gold
                )));
            }
        }
        Ok(())
    }

    /// Scenery must be well-formed and inside the arena, and every place the game sends a hero
    /// (waypoint, camps, bosses, altars) must stay walkable and reachable from the entrance.
    fn validate_zone_navigation(&self, zone: &ZoneDef) -> Result<(), RegistryError> {
        let bad = |why: String| {
            Err(RegistryError::InvalidData(format!(
                "zone '{}' navigation: {why}",
                zone.id
            )))
        };
        // Bound the allocation for the 0.5 m navigation grid, even with an invalid catalog.
        if !(1.0..=256.0).contains(&zone.half_extent) {
            return bad("half_extent must be between 1 and 256 metres".to_owned());
        }
        let mut services = std::collections::HashSet::new();
        for site in &zone.sites {
            if !zone.is_safe_town
                || !services.insert(site.service)
                || site.display_name.trim().is_empty()
                || site.hint.trim().is_empty()
            {
                return bad("sites need a safe town, unique service, name and hint".to_owned());
            }
        }
        for o in &zone.obstacles {
            let bounds = o.half_extents();
            let inside = o.pos.x.abs() + bounds.x <= zone.half_extent
                && o.pos.z.abs() + bounds.z <= zone.half_extent;
            if !o.is_valid() || !inside || o.kind.trim().is_empty() {
                return bad(format!(
                    "obstacle '{}' at {:?} needs a kind, a positive size and to fit the arena",
                    o.kind, o.pos
                ));
            }
        }
        for s in &zone.obstacle_scatter {
            if s.kind.trim().is_empty()
                || !(s.radius_min > 0.0 && s.radius_min <= s.radius_max && s.radius_max <= 4.0)
            {
                return bad(format!(
                    "scatter '{}' needs a kind and 0 < radius_min <= radius_max <= 4",
                    s.kind
                ));
            }
        }
        let inside = |p: Vec2| p.x.abs() <= zone.half_extent && p.z.abs() <= zone.half_extent;
        if zone.clear_lanes.iter().any(|l| {
            !(l.half_width.is_finite() && l.half_width > 0.0 && inside(l.from) && inside(l.to))
        }) {
            return bad(
                "clear lanes need a positive width and endpoints inside the zone".to_owned(),
            );
        }
        let nav = NavMap::for_zone(zone);
        for (what, p) in zone_key_points(zone) {
            if !nav.is_walkable(p) {
                return bad(format!("{what} at {p:?} is inside scenery"));
            }
            if !nav.is_reachable(Vec2::ZERO, p) {
                return bad(format!(
                    "{what} at {p:?} cannot be reached from the entrance"
                ));
            }
        }
        Ok(())
    }

    fn validate_quest(&self, quest: &QuestDef) -> Result<(), RegistryError> {
        let broken = |target_kind: &'static str, target_id: &str| RegistryError::BrokenReference {
            context: format!("quest '{}'", quest.id),
            target_kind,
            target_id: target_id.to_owned(),
        };
        if quest.objectives.is_empty() {
            return Err(RegistryError::InvalidData(format!("quest '{}' has no objectives", quest.id)));
        }
        for objective in &quest.objectives {
            match objective {
                QuestObjective::Kill { monster_id, count } => {
                    if !self.monsters.contains_key(monster_id) {
                        return Err(broken("monster", monster_id.as_str()));
                    }
                    if *count == 0 {
                        return Err(RegistryError::InvalidData(format!(
                            "quest '{}' kill objective needs count >= 1",
                            quest.id
                        )));
                    }
                }
                QuestObjective::ReachZone { zone_id } => {
                    if !self.zones.contains_key(zone_id) {
                        return Err(broken("zone", zone_id.as_str()));
                    }
                }
            }
        }
        for prerequisite in &quest.prerequisites {
            if prerequisite == &quest.id || !self.quests.contains_key(prerequisite) {
                return Err(broken("quest", prerequisite.as_str()));
            }
        }
        for item in &quest.rewards.items {
            if !self.items.contains_key(&item.item_template_id) || item.quantity == 0 {
                return Err(broken("item", item.item_template_id.as_str()));
            }
        }
        Ok(())
    }

    fn validate_loot(&self, m: &MonsterDef) -> Result<(), RegistryError> {
        if m.loot.gold_min > m.loot.gold_max {
            return Err(RegistryError::InvalidData(format!(
                "monster '{}' loot gold_min must not exceed gold_max",
                m.id
            )));
        }
        for entry in m.loot.drops.iter().chain(&m.loot.pick_one) {
            if !self.items.contains_key(&entry.item_template_id) {
                return Err(RegistryError::BrokenReference {
                    context: format!("monster '{}' loot", m.id),
                    target_kind: "item",
                    target_id: entry.item_template_id.to_string(),
                });
            }
            if !(entry.chance > 0.0 && entry.chance <= 1.0)
                || entry.min_quantity == 0
                || entry.min_quantity > entry.max_quantity
            {
                return Err(RegistryError::InvalidData(format!(
                    "monster '{}' loot entry '{}' needs chance in (0, 1] and 1 <= min <= max quantity",
                    m.id, entry.item_template_id
                )));
            }
        }
        Ok(())
    }

    fn validate_phases(&self, m: &MonsterDef) -> Result<(), RegistryError> {
        let bad = |why: String| Err(RegistryError::InvalidData(format!("monster '{}' phases: {why}", m.id)));
        let mut previous = f32::INFINITY;
        for phase in &m.phases {
            if !(phase.hp_below > 0.0 && phase.hp_below <= 1.0) || phase.hp_below >= previous {
                return bad(format!(
                    "'{}' hp_below must be in (0, 1] and strictly descending",
                    phase.name
                ));
            }
            previous = phase.hp_below;
            if phase.windup_scale <= 0.0 || phase.cooldown_scale <= 0.0 || phase.recovery_secs < 0.0
            {
                return bad(format!("'{}' needs positive scales and recovery >= 0", phase.name));
            }
            if phase.rebirth_hp != 0.0 && !(phase.rebirth_hp > phase.hp_below && phase.rebirth_hp <= 1.0) {
                return bad(format!("'{}' rebirth_hp must be 0 or in (hp_below, 1]", phase.name));
            }
            if let Some(unknown) = phase
                .skills
                .iter()
                .find(|id| !m.skills.iter().any(|s| &s.id == *id))
            {
                return bad(format!("'{}' uses unknown skill '{unknown}'", phase.name));
            }
            if let Some(status) = &phase.recovery_status
                && !self.statuses.contains_key(status)
            {
                return bad(format!("'{}' unknown recovery_status '{status}'", phase.name));
            }
            for summon in &phase.summons {
                match self.monsters.get(&summon.monster_id) {
                    None => {
                        return bad(format!(
                            "'{}' summons unknown monster '{}'",
                            phase.name, summon.monster_id
                        ));
                    }
                    Some(def) if def.rank == MonsterRank::Boss => {
                        return bad(format!("'{}' cannot summon a boss", phase.name));
                    }
                    Some(_) => {}
                }
                if summon.count == 0 || summon.max_alive == 0 || summon.every_secs < 0.0 {
                    return bad(format!("'{}' summons need count/max_alive > 0", phase.name));
                }
            }
        }
        if m.phases.first().is_some_and(|p| p.hp_below < 1.0) {
            return bad("the first phase must start at hp_below = 1.0".into());
        }
        Ok(())
    }
}

fn read_toml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, RegistryError> {
    let raw = fs::read_to_string(path).map_err(|source| RegistryError::Io {
        path: path.display().to_string(),
        source,
    })?;
    toml::from_str(&raw).map_err(|source| RegistryError::Toml {
        path: path.display().to_string(),
        source,
    })
}

fn insert_unique<K, V>(
    map: &mut HashMap<K, V>,
    key: K,
    value: V,
    kind: &'static str,
) -> Result<(), RegistryError>
where
    K: Eq + std::hash::Hash + std::fmt::Display,
{
    if map.contains_key(&key) {
        return Err(RegistryError::DuplicateId {
            kind,
            id: key.to_string(),
        });
    }
    map.insert(key, value);
    Ok(())
}
