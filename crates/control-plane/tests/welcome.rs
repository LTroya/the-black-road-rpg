use laravel::testing::prelude::*;
use rpg_core::registry::GameRegistry;
use std::path::Path;

#[laravel::test]
async fn the_welcome_page_renders(app: Application) {
    app.get("/")
        .await
        .assert_inertia()
        .component("Welcome")
        .has("classes.0.visualRigId");
}

#[laravel::test]
async fn anyone_can_open_the_playground_with_a_hero_selected(app: Application) {
    for path in ["/playground", "/playground?class=warlock"] {
        app.get(path)
            .await
            .assert_inertia()
            .component("Playground")
            .missing("classes");
    }
}

#[laravel::test]
async fn the_gallery_has_the_live_class_hotbars(app: Application) {
    app.get("/heroes")
        .await
        .assert_inertia()
        .component("Heroes")
        .equals("classes.rig_spartan_warlord.role", "Tank")
        .equals("classes.rig_spartan_warlord.resource", "Rage")
        .equals("classes.rig_spartan_warlord.abilities.0.slot", "q")
        .equals("classes.rig_spartan_warlord.abilities.0.name", "Shield Bash")
        .equals("classes.rig_spartan_warlord.abilities.0.cooldown", 5.0)
        .equals("classes.rig_spartan_warlord.abilities.0.cost", 15.0);

    app.get("/heroes?class=cleric&form=evolution&animation=Holy_Mend")
        .await
        .assert_inertia()
        .component("Heroes")
        .equals("classes.rig_cleric.role", "Healer")
        .equals("classes.rig_cleric.resource", "Mana")
        .has_count("classes.rig_cleric.abilities", 4)
        .equals("classes.rig_cleric.abilities.0.name", "Dawn Sanctuary")
        .equals("classes.rig_cleric.abilities.2.name", "Purifying Light")
        .equals("classes.rig_cleric.abilities.2.vfx_id", "vfx_purify")
        .equals("classes.rig_cleric.abilities.3.id", "cleric_rebirth")
        .has("classes.rig_cleric.abilities.3.description");

    app.get("/heroes?class=warlock")
        .await
        .assert_inertia()
        .component("Heroes")
        .missing("classes.rig_hexweaver")
        .equals("classes.rig_warlock.role", "Magic DPS")
        .equals("classes.rig_warlock.resource", "Mana")
        .has_count("classes.rig_warlock.abilities", 4)
        .equals("classes.rig_warlock.abilities.0.id", "warlock_withering_hex")
        .equals("classes.rig_warlock.abilities.3.id", "warlock_reap");
}

#[laravel::test]
async fn the_archive_and_earlier_review_bookmarks_show_the_deprecated_gallery(app: Application) {
    for path in [
        "/heroes/deprecated",
        "/heroes/deprecated?tab=battlefield",
        "/heroes?tab=motion",
        "/heroes?hero=rig_cleric",
    ] {
        app.get(path)
            .await
            .assert_inertia()
            .component("DeprecatedHeroes")
            .missing("classes");
    }
}

#[test]
fn every_gallery_design_matches_a_live_rig_with_illustrated_abilities() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let registry = GameRegistry::load_from_dir(&root.join("../../data")).unwrap();
    let gallery: Vec<serde_json::Value> =
        serde_json::from_str(include_str!("../resources/images/codex/catalog.json")).unwrap();
    for entry in gallery {
        let rig = entry["rig"].as_str().unwrap();
        let class = registry
            .classes
            .values()
            .find(|class| class.visual_rig_id == rig)
            .unwrap_or_else(|| panic!("Missing registry class for {rig}"));
        for ability in &class.active_abilities {
            let icon = root.join(format!("resources/images/codex/abilities/{ability}.webp"));
            assert!(icon.is_file(), "Missing gallery icon for {ability}");
        }
    }
}

#[laravel::test]
async fn the_old_gallery_filenames_lead_to_the_gallery(app: Application) {
    for path in ["/Heroes.html", "/heroes.html"] {
        app.get(path).await.assert_redirect_to("/heroes");
    }
}
