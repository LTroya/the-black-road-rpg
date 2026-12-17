use laravel::config::Section;
use laravel::container::singleton;
use rpg_core::registry::GameRegistry;

use crate::config::rpg::Rpg;

#[singleton]
async fn game_registry(config: Section<Rpg>) -> laravel::Result<GameRegistry> {
    let data_dir = config.resolved_data_dir();
    let registry = GameRegistry::load_from_dir(&data_dir)?;

    tracing::info!(
        data_dir = %data_dir.display(),
        classes = registry.classes.len(),
        abilities = registry.abilities.len(),
        items = registry.items.len(),
        sets = registry.sets.len(),
        recipes = registry.recipes.len(),
        zones = registry.zones.len(),
        "Loaded RPG data registry"
    );

    Ok(registry)
}
