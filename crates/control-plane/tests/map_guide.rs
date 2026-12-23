use std::collections::BTreeSet;
use std::path::Path;

use laravel::testing::prelude::*;
use rpg_core::registry::GameRegistry;

#[laravel::test]
async fn the_home_page_links_published_maps_and_identifies_titans(app: Application) {
    app.get("/")
        .await
        .assert_inertia()
        .component("Welcome")
        .equals("zones.0.guide", "sanctuary-outpost")
        .equals("zones.1.guide", "ashen-road")
        .equals("zones.1.bosses.0.name", "Mossback Golem")
        .equals("zones.1.bosses.0.isTitan", false)
        .equals("zones.4.bosses.0.isTitan", true);
}

#[laravel::test]
async fn the_road_guide_includes_the_live_encounter_and_quest_chain(app: Application) {
    app.get("/maps/ashen-road")
        .await
        .assert_inertia()
        .component("MapGuide")
        .equals("slug", "ashen-road")
        .equals("title", "The Ashen Road")
        .equals("levelMin", 1)
        .equals("levelMax", 12)
        .has_count("destinations", 2)
        .equals("sideMetres", 160.0)
        .equals("neighbours.0.slug", "sanctuary-outpost")
        .has_count("camps", 14)
        .equals("camps.east-ruins.occupants.Ashblight Grovekin", 1)
        .equals("camps.east-ruins.elite", true)
        .equals("camps.fallen-bell.elite", false)
        .equals("camps.fallen-bell.occupants.Grovekin", 3)
        .has_count("enemies", 3)
        .equals("enemies.0.count", 43)
        .equals("enemies.1.count", 6)
        .equals("enemies.2.rig", "rig_cathedral_morel")
        .equals("enemies.2.rank", "boss")
        .has_count("partyHp", 8)
        .equals("partyHp.0", 1800.0)
        .equals("partyHp.3", 4000.0)
        .equals("partyHp.7", 7400.0)
        .has_count("phases", 3)
        .equals("phases.1.hpBelow", 0.5)
        .equals("phases.2.hpBelow", 0.25)
        .equals("phases.2.summons.0.name", "Ashblight Grovekin")
        .equals("phases.2.summons.0.onEnter", true)
        .equals("phases.2.summons.1.count", 2)
        .equals("phases.2.summons.1.everySecs", 12.0)
        .has_count("quests", 5)
        .equals("quests.2.requires.0", "Thin the Grove")
        .equals("quests.3.xp", 800)
        .equals("quests.4.name", "Into the Cinderwood");
}

#[laravel::test]
async fn sanctuary_lists_real_services_and_opens_a_private_session(app: Application) {
    app.get("/maps/sanctuary-outpost")
        .await
        .assert_inertia()
        .component("MapGuide")
        .equals("title", "Sanctuary Outpost")
        .equals("isSafeTown", true)
        .equals("sideMetres", 48.0)
        .has_count("sites", 6)
        .equals("sites.0.service", "quests")
        .equals("sites.5.service", "training")
        .equals("sites.5.pos.x", 6.0)
        .equals("neighbours.0.slug", "ashen-road")
        .missing("partyHp")
        .missing("enemies");

    app.get("/maps/sanctuary-outpost/play")
        .await
        .assert_inertia()
        .component("Playground")
        .equals("map.slug", "sanctuary-outpost")
        .equals("map.isSafeTown", true)
        .equals("map.startLevel", 1);
}

#[laravel::test]
async fn unpublished_and_unknown_maps_do_not_render_an_empty_guide(app: Application) {
    for path in ["/maps/cinderwood", "/maps/unknown", "/maps/ashen_road"] {
        app.get(path).await.assert_not_found();
        app.get(format!("{path}/play")).await.assert_not_found();
    }
}

#[laravel::test]
async fn a_published_map_can_open_the_game_without_an_account_or_a_saved_hero(app: Application) {
    app.get("/maps/ashen-road/play?class=cleric&level=5")
        .await
        .assert_inertia()
        .component("Playground")
        .equals("map.slug", "ashen-road")
        .equals("map.title", "The Ashen Road")
        .equals("map.levelMin", 1)
        .equals("map.levelMax", 12)
        .equals("map.startLevel", 6)
        .missing("enemies")
        .missing("quests");

    app.get("/playground")
        .await
        .assert_inertia()
        .component("Playground")
        .missing("map");
}

#[test]
fn each_published_map_has_matching_landmarks_rigs_and_phase_notes() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let registry = GameRegistry::load_from_dir(&root.join("../../data")).unwrap();
    let atlas: serde_json::Value = serde_json::from_str(include_str!("../resources/images/maps/atlas.json")).unwrap();
    let mut published = 0;
    for zone in registry.zones.values() {
        let Some(guide) = &zone.guide else { continue };
        published += 1;
        let page = &atlas[&guide.slug];
        let pins: BTreeSet<_> = page["landmarks"]
            .as_array()
            .unwrap()
            .iter()
            .map(|pin| pin["id"].as_str().unwrap())
            .collect();
        assert!(zone.has_waypoint);
        let mut expected = BTreeSet::from(["crossroads", "gate"]);
        if zone.is_safe_town {
            let services: Vec<_> = zone
                .sites
                .iter()
                .map(|site| serde_json::to_value(site.service).unwrap())
                .collect();
            expected.extend(services.iter().map(|key| key.as_str().unwrap()));
            assert_eq!(pins, expected, "{}", guide.slug);
            continue;
        }
        expected.insert("choir");
        for spawn in &zone.spawns {
            expected.insert(spawn.camp.as_deref().expect("Each pack needs a map location"));
            let rig = &registry.monsters[&spawn.monster_id].visual_rig_id;
            assert!(page["creatures"][rig]["name"].is_string(), "{rig}");
        }
        assert_eq!(pins, expected, "{}", guide.slug);
        let boss = &zone.bosses[0];
        assert!(boss.spawn_pos.is_some());
        let monster = &registry.monsters[boss.monster_id.as_ref().unwrap()];
        assert!(page["creatures"][&monster.visual_rig_id]["name"].is_string());
        for phase in &monster.phases {
            assert!(page["tactics"][&phase.name].is_string(), "{}", phase.name);
        }
    }
    assert_eq!(published, atlas.as_object().unwrap().len());
}
