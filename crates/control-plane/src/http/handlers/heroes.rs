use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use rpg_core::abilities::HotkeySlot;
use rpg_core::casting::class_hotbar;
use rpg_core::classes::ClassRole;
use rpg_core::registry::GameRegistry;
use serde::Serialize;

#[laravel::query]
pub struct GalleryBookmark {
    hero: Option<String>,
    tab: Option<String>,
}

#[derive(Serialize)]
struct Hero {
    role: &'static str,
    resource: String,
    abilities: Vec<Ability>,
}

#[derive(Serialize)]
struct Ability {
    id: String,
    vfx_id: String,
    slot: HotkeySlot,
    name: String,
    description: String,
    cooldown: f32,
    cost: f32,
}

pub async fn index(Query(bookmark): Query<GalleryBookmark>, registry: Inject<GameRegistry>) -> Page {
    // Keep earlier comparison links usable at their original URLs.
    if bookmark.hero.is_some() || bookmark.tab.is_some() {
        return inertia::render("DeprecatedHeroes", ());
    }

    let mut classes = BTreeMap::new();
    for class in registry.classes.values() {
        let abilities = class_hotbar(class, &registry)
            .into_iter()
            .map(|slot| Ability {
                id: slot.ability_id.to_string(),
                vfx_id: slot.vfx_id,
                slot: slot.slot,
                name: slot.display_name,
                description: registry.abilities[&slot.ability_id].description.clone(),
                cooldown: slot.cooldown_secs,
                cost: slot.resource_cost,
            })
            .collect();
        classes.insert(
            &class.visual_rig_id,
            Hero {
                role: role_label(class.role),
                resource: format!("{:?}", class.resource_type),
                abilities,
            },
        );
    }

    inertia::render("Heroes", props! { classes })
}

pub(super) fn role_label(role: ClassRole) -> &'static str {
    match role {
        ClassRole::Tank => "Tank",
        ClassRole::Healer => "Healer",
        ClassRole::PhysicalDps => "Physical DPS",
        ClassRole::MagicDps => "Magic DPS",
    }
}
