use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

pub async fn show(Params(slug): Params<String>, registry: Inject<GameRegistry>) -> laravel::Result<Page> {
    let Some((zone, _)) = registry.guided_zone(&slug) else {
        laravel::abort!(404);
    };

    Ok(inertia::render(
        "Playground",
        props! {
            map => serde_json::json!({
                "slug": slug,
                "title": zone.display_name,
                "isSafeTown": zone.is_safe_town,
                "levelMin": zone.recommended_level_min,
                "levelMax": zone.recommended_level_max,
                "startLevel": zone.bosses.first().map_or(zone.recommended_level_min, |boss| boss.level),
            }),
        },
    ))
}
