use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use rpg_core::classes::ClassRole;
use rpg_core::registry::GameRegistry;
use serde::Serialize;

use super::heroes::role_label;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CatalogCounts {
    classes: usize,
    abilities: usize,
    statuses: usize,
    items: usize,
    sets: usize,
    recipes: usize,
    zones: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WelcomeClass {
    id: String,
    visual_rig_id: String,
    display_name: String,
    description: String,
    role: String,
    resource_type: String,
    ability_count: usize,
    strength: u32,
    agility: u32,
    intelligence: u32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WelcomeZone {
    id: String,
    display_name: String,
    is_safe_town: bool,
    has_waypoint: bool,
    level_min: u8,
    level_max: u8,
    guide: Option<String>,
    bosses: Vec<WelcomeBoss>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WelcomeBoss {
    name: String,
    is_titan: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct WelcomeRecipe {
    id: String,
    display_name: String,
    profession: String,
    required_level: u16,
    ingredient_count: usize,
    output_item_name: String,
}

fn role_order(role: ClassRole) -> u8 {
    match role {
        ClassRole::Tank => 0,
        ClassRole::Healer => 1,
        ClassRole::PhysicalDps => 2,
        ClassRole::MagicDps => 3,
    }
}

pub async fn show(registry: Inject<GameRegistry>) -> Page {
    let counts = CatalogCounts {
        classes: registry.classes.len(),
        abilities: registry.abilities.len(),
        statuses: registry.statuses.len(),
        items: registry.items.len(),
        sets: registry.sets.len(),
        recipes: registry.recipes.len(),
        zones: registry.zones.len(),
    };

    let mut raw_classes: Vec<_> = registry.classes.values().collect();
    raw_classes.sort_by_key(|c| (role_order(c.role), c.display_name.as_str()));
    let classes: Vec<WelcomeClass> = raw_classes
        .into_iter()
        .map(|c| WelcomeClass {
            id: c.id.to_string(),
            visual_rig_id: c.visual_rig_id.clone(),
            display_name: c.display_name.clone(),
            description: c.description.clone(),
            role: role_label(c.role).to_owned(),
            resource_type: format!("{:?}", c.resource_type),
            ability_count: c.active_abilities.len() + c.milestone_passives.len(),
            strength: c.base_stats.strength,
            agility: c.base_stats.agility,
            intelligence: c.base_stats.intelligence,
        })
        .collect();

    let mut raw_zones: Vec<_> = registry.zones.values().collect();
    raw_zones.sort_by_key(|z| (if z.is_safe_town { 0 } else { 1 }, z.recommended_level_min));
    let zones: Vec<WelcomeZone> = raw_zones
        .into_iter()
        .map(|z| WelcomeZone {
            id: z.id.to_string(),
            display_name: z.display_name.clone(),
            is_safe_town: z.is_safe_town,
            has_waypoint: z.has_waypoint,
            level_min: z.recommended_level_min,
            level_max: z.recommended_level_max,
            guide: z.guide.as_ref().map(|guide| guide.slug.clone()),
            bosses: z
                .bosses
                .iter()
                .map(|b| WelcomeBoss {
                    name: b.display_name.clone(),
                    is_titan: b.is_titan,
                })
                .collect(),
        })
        .collect();

    let mut raw_recipes: Vec<_> = registry.recipes.values().collect();
    raw_recipes.sort_by(|a, b| a.display_name.cmp(&b.display_name));
    let recipes: Vec<WelcomeRecipe> = raw_recipes
        .into_iter()
        .map(|r| {
            let output_item_name = registry
                .items
                .get(&r.output_item_id)
                .map(|i| i.display_name.clone())
                .unwrap_or_else(|| r.output_item_id.to_string());
            WelcomeRecipe {
                id: r.id.to_string(),
                display_name: r.display_name.clone(),
                profession: format!("{:?}", r.profession),
                required_level: r.required_profession_level,
                ingredient_count: r.ingredients.len(),
                output_item_name,
            }
        })
        .collect();

    inertia::render(
        "Welcome",
        props! {
            laravelVersion => laravel::VERSION,
            counts => counts,
            classes => classes,
            zones => zones,
            recipes => recipes,
        },
    )
}
