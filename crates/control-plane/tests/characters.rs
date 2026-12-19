use app::models::{Account, Character, Container, Item, Lobby, Slot};
use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn guests_cannot_access_character_endpoints(app: Application) -> laravel::Result<()> {
    let character = Character::factory().create().await?;

    app.get("/api/characters").await.assert_unauthorized();
    app.post("/api/characters")
        .json(json!({ "name": "GuestHero", "class_id": "spartan_warlord" }))
        .await
        .assert_unauthorized();
    app.get(format!("/api/characters/{}", character.id))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn accounts_can_create_list_view_and_delete_characters_with_derived_stats(
    app: Application,
) -> laravel::Result<()> {
    let account = Account::factory().create().await?;

    let created = app
        .post("/api/characters")
        .acting_as(&account)
        .json(json!({
            "name": "Achilles",
            "class_id": "spartan_warlord",
        }))
        .await;

    created
        .assert_created()
        .assert_json_path("name", "Achilles")
        .assert_json_path("class_id", "spartan_warlord")
        .assert_json_path("level", 1)
        .assert_json_path("available_stat_points", 0)
        .assert_json_path("xp_progress.to_next", rpg_core::progression::xp_to_next_level(1))
        .assert_json_path("derived_stats.primary.strength", 22)
        .assert_json_path("unlocked_waypoints.0", "sanctuary_town");

    let character_id = created.json()["id"]
        .as_str()
        .expect("character id returned")
        .to_owned();

    app.get("/api/characters")
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.id", &character_id);

    app.get(format!("/api/characters/{character_id}"))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_path("name", "Achilles");

    app.delete(format!("/api/characters/{character_id}"))
        .acting_as(&account)
        .await
        .assert_no_content();

    app.assert_database_missing("characters", json!({ "id": character_id }))
        .await;

    Ok(())
}

#[laravel::test]
async fn old_and_new_class_ids_both_save_a_warlock(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;

    for (name, class_id) in [("Keeper", "warlock"), ("Briar", "hexweaver")] {
        app.post("/api/characters")
            .acting_as(&account)
            .json(json!({ "name": name, "class_id": class_id }))
            .await
            .assert_created()
            .assert_json_path("class_id", "warlock")
            .assert_json_path("derived_stats.primary.intelligence", 25);

        app.assert_database_has("characters", json!({ "name": name, "class_id": "warlock" }))
            .await;
    }

    Ok(())
}

#[laravel::test]
async fn character_creation_rejects_unknown_class_id_and_duplicate_names(
    app: Application,
) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    create!(Character::factory() {
        account: &account,
        name: "TakenHero",
    })
    .await?;

    app.post("/api/characters")
        .acting_as(&account)
        .json(json!({
            "name": "ValidName",
            "class_id": "nonexistent_class",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["class_id"]);

    app.post("/api/characters")
        .acting_as(&account)
        .json(json!({
            "name": "TakenHero",
            "class_id": "cleric",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["name"]);

    Ok(())
}

#[laravel::test]
async fn accounts_cannot_access_another_accounts_character(
    app: Application,
) -> laravel::Result<()> {
    let owner = Account::factory().create().await?;
    let stranger = Account::factory().create().await?;
    let character = Character::factory()
        .for_(Character::account, &owner)
        .level(5)
        .create()
        .await?;

    app.get(format!("/api/characters/{}", character.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.post(format!("/api/characters/{}/stats", character.id))
        .acting_as(&stranger)
        .json(json!({ "strength": 1 }))
        .await
        .assert_not_found();

    app.delete(format!("/api/characters/{}/stats", character.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    app.delete(format!("/api/characters/{}", character.id))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn characters_can_allocate_and_respec_stat_points_within_level_budget(
    app: Application,
) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let character = Character::factory()
        .for_(Character::account, &account)
        .class("magician")
        .level(3)
        .create()
        .await?;

    // Level 3 provides (3 - 1) * 5 = 10 stat points...
    app.post(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .json(json!({ "intelligence": 11 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["strength"]);

    app.post(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .json(json!({ "strength": 0, "agility": 0, "intelligence": 0 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["strength"]);

    app.post(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .json(json!({ "intelligence": 7, "strength": 3 }))
        .await
        .assert_ok()
        .assert_json_path("alloc_intelligence", 7)
        .assert_json_path("alloc_strength", 3)
        .assert_json_path("available_stat_points", 0);

    app.delete(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_path("alloc_intelligence", 0)
        .assert_json_path("alloc_strength", 0)
        .assert_json_path("available_stat_points", 10);

    Ok(())
}

#[laravel::test]
async fn characters_in_an_active_lobby_cannot_be_mutated_or_deleted(
    app: Application,
) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let lobby = Lobby::factory()
        .for_(Lobby::host, &account)
        .in_progress()
        .create()
        .await?;
    let character = Character::factory()
        .for_(Character::account, &account)
        .level(5)
        .in_lobby(lobby.id)
        .create()
        .await?;

    app.post(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .json(json!({ "strength": 2 }))
        .await
        .assert_status(409);

    app.delete(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .await
        .assert_status(409);

    app.delete(format!("/api/characters/{}", character.id))
        .acting_as(&account)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn deleting_a_trader_keeps_its_ledger_history_but_open_commissions_block_it(
    app: Application,
) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let trader = create!(Character::factory() { account: &account, gold: 100_i64 }).await?;
    let partner = create!(Character::factory() { account: &account }).await?;
    let crafter = create!(Character::factory() { account: &account }).await?;

    let response = app
        .post("/api/trades")
        .acting_as(&account)
        .json(json!({ "initiator_id": trader.id, "recipient_id": partner.id, "offered_gold": 10 }))
        .await;
    let trade_id = response.assert_created().json()["id"].as_str().unwrap().to_owned();
    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&account)
        .await
        .assert_ok();

    app.delete(format!("/api/characters/{}", trader.id))
        .acting_as(&account)
        .await
        .assert_no_content();
    app.assert_model_missing(&trader).await;
    app.assert_database_has(
        "trade_ledger",
        json!({
            "character_a_id": trader.id.to_string(),
            "character_a_name": trader.name,
            "character_b_id": partner.id.to_string(),
            "character_b_name": partner.name,
            "a_to_b_gold": 10,
        }),
    )
    .await;

    db::table("craft_orders")
        .insert(values! {
            id: laravel::str::uuid7(),
            requester_id: crafter.id,
            recipe_id: "forge_grovewarden_cudgel",
            status: "open",
        })
        .await?;
    app.delete(format!("/api/characters/{}", crafter.id))
        .acting_as(&account)
        .await
        .assert_status(409)
        .assert_see("open commissions");

    db::table("craft_orders")
        .filter(col("requester_id").eq(crafter.id))
        .update(values! { status: "cancelled" })
        .await?;
    app.delete(format!("/api/characters/{}", crafter.id))
        .acting_as(&account)
        .await
        .assert_no_content();

    Ok(())
}

#[laravel::test]
async fn respecs_past_the_free_levels_cost_rising_gold(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let character = Character::factory()
        .for_(Character::account, &account)
        .level(10)
        .create()
        .await?;
    db::table("characters")
        .filter(col("id").eq(character.id))
        .update(values! { gold: 400_i64, alloc_strength: 6_i32 })
        .await?;

    app.get(format!("/api/characters/{}", character.id))
        .acting_as(&account)
        .await
        .assert_json_path("respec_cost_gold", 170);

    app.delete(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_path("gold", 230)
        .assert_json_path("alloc_strength", 0)
        .assert_json_path("paid_respecs", 1)
        .assert_json_path("respec_cost_gold", 212);

    app.delete(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .await
        .assert_status(409)
        .assert_see("no allocated stat points");

    app.post(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .json(json!({ "agility": 4 }))
        .await
        .assert_ok();
    db::table("characters")
        .filter(col("id").eq(character.id))
        .update(values! { gold: 100_i64 })
        .await?;
    app.delete(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .await
        .assert_status(409)
        .assert_see("costs 212 gold");
    let unchanged = Character::find_or_fail(character.id).await?;
    assert_eq!((unchanged.gold, unchanged.alloc_agility, unchanged.paid_respecs), (100, 4, 1));

    Ok(())
}

#[laravel::test]
async fn a_respec_takes_off_gear_the_hero_can_no_longer_wear(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let character = create!(Character::factory().class("cleric").level(45) { account: &account, gold: 100_000 }).await?;
    // A level 45 cleric has 54 strength of its own; the helm needs 75.
    app.post(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .json(json!({ "strength": 30 }))
        .await
        .assert_ok();
    let helm = Item::factory()
        .for_(Item::owner, &character)
        .template("adamantium_helm")
        .equipped(Slot::Helm)
        .create()
        .await?;
    let cudgel = Item::factory()
        .for_(Item::owner, &character)
        .template("grovewarden_cudgel")
        .equipped(Slot::Weapon)
        .create()
        .await?;

    app.delete(format!("/api/characters/{}/stats", character.id))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_path("alloc_strength", 0);

    let helm = Item::find_or_fail(helm.id).await?;
    assert_eq!((helm.container, helm.equip_slot), (Container::Backpack, None));
    let cudgel = Item::find_or_fail(cudgel.id).await?;
    assert_eq!((cudgel.container, cudgel.equip_slot), (Container::Equipped, Some(Slot::Weapon)));

    Ok(())
}

#[laravel::test]
async fn the_sheet_counts_milestone_passives_like_the_game_server(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let mut block = Vec::new();
    for level in [14, 15] {
        let hero = Character::factory()
            .for_(Character::account, &account)
            .class("spartan_warlord")
            .level(level)
            .create()
            .await?;
        let sheet = app.get(format!("/api/characters/{}", hero.id)).acting_as(&account).await;
        block.push(sheet.assert_ok().json()["derived_stats"]["block_chance"].as_f64().unwrap());
    }

    // Phalanx Mastery unlocks at level 15: +15% block chance on the web sheet too.
    assert!((block[1] - block[0] - 0.15).abs() < 1e-4, "{block:?}");

    Ok(())
}
