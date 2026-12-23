//! Rebuild the offline Hero window study. No game client, account or database involved.
//! Run from the workspace root with `cargo run -q -p rpg-core --example inventory_study`.
//! All IDs, including the example loadout, live in the study's data files.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use chrono::{DateTime, Duration, Utc};
use rpg_core::consumables::consumable_belt;
use rpg_core::ids::{ClassId, ItemTemplateId, MonsterId, RecipeId, ZoneId};
use rpg_core::items::{
    BACKPACK_SLOTS, BANK_SLOTS, EquipSlot, effective_bind_state, equipment_bonuses,
};
use rpg_core::progression::{XpProgress, total_xp_for_level};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::{
    DerivedStats, PrimaryStats, available_stat_points, compute_derived_stats,
    validate_stat_allocation,
};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
struct Scene {
    class: ClassId,
    level: u8,
    xp_into_level: u64,
    allocated: PrimaryStats,
    zone: ZoneId,
    source: MonsterId,
    warning: String,
    crowd: Vec<MonsterId>,
    worn: Vec<ItemTemplateId>,
    backpack: Vec<(ItemTemplateId, u32)>,
    bank: Vec<(ItemTemplateId, u32)>,
    recipe: RecipeId,
}

// Compact, named columns keep the complete matrix of preview snapshots small.
const FIELDS: &[&str] = &[
    "strength",
    "agility",
    "intelligence",
    "max_hp",
    "max_resource",
    "attack_power",
    "armor",
    "magic_resist",
    "spell_power",
    "healing_power",
    "crit_chance",
    "block_chance",
    "move_speed",
    "attack_speed",
    "block_value",
    "crit_multiplier",
    "threat_multiplier",
];

fn columns(stats: DerivedStats) -> Vec<Value> {
    let stats = json!(stats);
    FIELDS
        .iter()
        .map(|key| {
            stats
                .get(key)
                .or_else(|| stats["primary"].get(key))
                .expect("stat column")
                .clone()
        })
        .collect()
}

fn main() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let study = root.join("assets/concepts/inventory");
    let read =
        |file| -> Value { serde_json::from_slice(&fs::read(study.join(file)).unwrap()).unwrap() };
    let raw = read("scenario.json");
    let s: Scene = serde_json::from_value(raw.clone()).unwrap();
    let atlas = read("atlas.json");
    let regions = read("regions.json");
    let reg = GameRegistry::load_from_dir(&root.join("data")).unwrap();
    let slots = EquipSlot::ALL;
    assert_eq!(s.worn.len(), slots.len());
    assert!(reg.classes.contains_key(&s.class) && reg.recipes.contains_key(&s.recipe));
    assert!(s.backpack.len() <= BACKPACK_SLOTS.into() && s.bank.len() <= BANK_SLOTS.into());

    // The review has one copy of each template. Actual gameplay uses instance IDs.
    let mut ids: BTreeSet<_> = s.worn.iter().collect();
    for (id, qty) in s.backpack.iter().chain(&s.bank) {
        assert!(ids.insert(id) && (1..=reg.items[id].max_stack).contains(qty));
    }
    let cells: Vec<Vec<String>> = serde_json::from_value(atlas.clone()).unwrap();
    for (index, names) in cells.iter().enumerate() {
        for style in ["icons", "ink"] {
            let sheet = format!("{style}{}", index + 1);
            assert!(study.join(format!("art/{sheet}.webp")).is_file());
            assert_eq!(
                regions[&sheet]["rects"].as_array().unwrap().len(),
                names.len()
            );
        }
    }
    let keys: Vec<_> = cells
        .iter()
        .flatten()
        .filter(|k| !k.starts_with('@'))
        .collect();
    assert_eq!(keys.len(), reg.items.len());
    assert_eq!(
        keys.into_iter().collect::<BTreeSet<_>>().len(),
        reg.items.len()
    );
    for id in reg.items.keys() {
        assert!(
            ids.contains(id) && cells.iter().flatten().any(|k| k == id.as_str()),
            "add {id} to the fixture and the icon sheets"
        );
    }

    // Enumerate the independently swappable slots in this particular study. Check gear-free
    // requirements for every class. The fixed sample has no attribute gates below its level.
    let mut variants = vec![s.worn.clone()];
    for id in &ids {
        let item = &reg.items[*id];
        let Some(slot) = item.equip_slot else {
            continue;
        };
        if s.worn.contains(id)
            || item
                .requirements
                .check(s.level, PrimaryStats::default())
                .is_err()
        {
            continue;
        }
        let target = slot.default_target(|_| true);
        let pos = slots.iter().position(|&slot| slot == target).unwrap();
        for mut worn in variants.clone() {
            if worn[pos] == s.worn[pos] {
                worn[pos] = (*id).clone();
                variants.push(worn);
            }
        }
    }
    let bonuses: Vec<_> = variants
        .iter()
        .map(|worn| {
            equipment_bonuses(
                worn.iter().map(|id| &reg.items[id]),
                &reg.sets,
                &reg.abilities,
            )
        })
        .collect();
    // The comparison dialog also shows each swap with all set tiers turned off. Primary
    // attributes still flow through the game's own derived-stat calculations.
    let without_sets: Vec<_> = variants
        .iter()
        .map(|worn| {
            equipment_bonuses(
                worn.iter().map(|id| &reg.items[id]),
                &Default::default(),
                &reg.abilities,
            )
        })
        .collect();
    let builds: Vec<_> = variants
        .iter()
        .enumerate()
        .map(|(i, worn)| {
            let mut swap = BTreeMap::new();
            for (j, other) in variants.iter().enumerate() {
                let changed: Vec<_> = worn.iter().zip(other).filter(|(a, b)| a != b).collect();
                if let [(_, incoming)] = changed[..] {
                    swap.insert(incoming, j);
                }
            }
            json!({"worn":worn, "sets":bonuses[i].sets, "swap":swap})
        })
        .collect();

    let mut heroes = BTreeMap::new();
    let points = available_stat_points(s.level, s.allocated);
    assert!(points <= 5, "the review only needs a single level's points");
    for (id, hero) in &reg.classes {
        let passive = reg.milestone_passive_modifiers(hero, s.level);
        let mut sheets = BTreeMap::new();
        for strength in 0..=points {
            for agility in 0..=points - strength {
                for intelligence in 0..=points - strength - agility {
                    let change = PrimaryStats {
                        strength,
                        agility,
                        intelligence,
                    };
                    let allocated = if change.total() == 0 {
                        s.allocated
                    } else {
                        validate_stat_allocation(s.level, s.allocated, change).unwrap()
                    };
                    let stats = |mods: &[_]| {
                        compute_derived_stats(
                            s.level,
                            hero.base_stats,
                            hero.stats_per_level,
                            allocated,
                            mods,
                        )
                    };
                    let base = stats(&passive);
                    for worn in &variants {
                        for (slot, name) in slots.iter().zip(worn) {
                            let tpl = &reg.items[name];
                            assert!(slot.accepts(tpl.equip_slot.unwrap()));
                            tpl.requirements.check(s.level, base.primary).unwrap();
                        }
                    }
                    let with_gear = |gear: &rpg_core::items::EquipmentBonuses| {
                        let mut mods = passive.clone();
                        mods.extend(&gear.modifiers);
                        columns(stats(&mods))
                    };
                    let values: Vec<_> = bonuses.iter().map(with_gear).collect();
                    let pieces: Vec<_> = without_sets.iter().map(with_gear).collect();
                    sheets.insert(
                        format!("{strength},{agility},{intelligence}"),
                        json!({
                            "points":available_stat_points(s.level, allocated),
                            "base":columns(base), "values":values, "pieces":pieces
                        }),
                    );
                }
            }
        }
        heroes.insert(
            id,
            json!({"name":hero.display_name, "rig":hero.visual_rig_id,
            "resource":hero.resource_type, "abilities":hero.active_abilities.iter().map(|id| {
                let ability = &reg.abilities[id];
                json!({"id":id,"display_name":ability.display_name,"slot":ability.slot,"resource_cost":ability.resource_cost,"cooldown_secs":ability.cooldown_secs})
            }).collect::<Vec<_>>(), "sheets":sheets}),
        );
    }
    // A fixed stream makes the same table rolls reproducible across studies.
    let roll = |id: &MonsterId, seed| {
        let monster = &reg.monsters[id];
        let loot = monster.loot.roll(|| seed);
        json!({"name":monster.display_name,"items":loot.items,"gold":loot.gold})
    };
    let zone = &reg.zones[&s.zone];
    let boss = &reg.monsters[&s.source];
    let position = zone
        .bosses
        .iter()
        .find(|encounter| encounter.monster_id.as_ref() == Some(&s.source))
        .and_then(|encounter| encounter.spawn_pos)
        .expect("the selected boss has a spawn in the study's zone");
    let warning = boss
        .skills
        .iter()
        .find(|skill| skill.id == s.warning)
        .unwrap();
    let drop = roll(&s.source, 0.37);
    // This is a frozen moment. Earlier drops have expired and worn pieces have already bound.
    let at = DateTime::<Utc>::UNIX_EPOCH;
    let rewards: Vec<(ItemTemplateId, u32)> =
        serde_json::from_value(drop["items"].clone()).unwrap();
    let mut bindings = BTreeMap::new();
    for (id, template) in &reg.items {
        let recent = rewards.iter().find(|(name, _)| name == id);
        let policy = template.bind_policy;
        let initial = policy.initial_binding(
            if recent.is_some() {
                at
            } else {
                at - Duration::days(1)
            },
            &[],
        );
        let mut held = effective_bind_state(initial.bind_state, initial.tradeable_until, at);
        let after = policy.bind_state_after_equip(held);
        if s.worn.contains(id) {
            held = after;
        }
        if let Some((_, amount)) = recent {
            let stack = s
                .backpack
                .iter()
                .find(|(name, _)| name == id)
                .expect("recent reward in bag")
                .1;
            assert!(
                stack == *amount || (stack > *amount && template.stacks_with(held, held)),
                "this reward needs its own stack: {id}"
            );
        }
        bindings.insert(id, json!({"held":held,"after":after}));
    }
    assert_eq!(s.crowd.len(), 3);
    let crowd: Vec<_> = s
        .crowd
        .iter()
        .zip([0.11, 0.52, 0.18])
        .map(|(id, seed)| roll(id, seed))
        .collect();
    let xp = XpProgress::new(s.level, total_xp_for_level(s.level) + s.xp_into_level);
    let belt: Vec<_> = consumable_belt(reg.items.values(), None)
        .into_iter()
        .map(|slot| slot.item_template_id)
        .collect();

    let mut sources: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for enemy in reg.monsters.values() {
        for entry in enemy.loot.drops.iter().chain(&enemy.loot.pick_one) {
            sources
                .entry(&entry.item_template_id)
                .or_default()
                .insert(&enemy.display_name);
        }
    }
    let data = json!({
        "scene":raw, "atlas":atlas, "regions":regions, "heroes":heroes, "builds":builds, "fields":FIELDS,
        "slots":slots, "capacity":{"backpack":BACKPACK_SLOTS, "bank":BANK_SLOTS},
        "items":reg.items, "sets":reg.sets, "recipes":reg.recipes, "sources":sources,
        "zone":{"name":zone.display_name,"scene":zone.client_scene_id,"extent":zone.half_extent,
                "boss":position,"rig":boss.visual_rig_id,"warning":warning},
        "drop":drop, "bindings":bindings, "crowd":crowd, "xp":xp, "belt":belt,
    });
    println!("// Generated by the rpg-core inventory_study example.\nconst STUDY = {data};");
}
