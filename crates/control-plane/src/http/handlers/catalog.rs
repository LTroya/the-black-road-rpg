use laravel::prelude::*;
use rpg_core::registry::GameRegistry;
use serde::Serialize;

#[derive(Serialize)]
pub struct CatalogSummary {
    pub classes: usize,
    pub abilities: usize,
    pub statuses: usize,
    pub items: usize,
    pub sets: usize,
    pub recipes: usize,
    pub zones: usize,
}

pub async fn show(registry: Inject<GameRegistry>) -> Json<CatalogSummary> {
    Json(CatalogSummary {
        classes: registry.classes.len(),
        abilities: registry.abilities.len(),
        statuses: registry.statuses.len(),
        items: registry.items.len(),
        sets: registry.sets.len(),
        recipes: registry.recipes.len(),
        zones: registry.zones.len(),
    })
}
