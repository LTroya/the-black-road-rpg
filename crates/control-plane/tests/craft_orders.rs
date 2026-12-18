use app::models::{Account, BindState, Character, Container, CraftOrder, CraftOrderStatus, Item, Lobby, LobbyMember};
use laravel::db::{self, col, values};
use laravel::model::{create, joined};
use laravel::testing::prelude::*;

struct Table {
    alice: Account,
    bob: Account,
    requester: Character,
    crafter: Character,
    lobby: Lobby,
}

const RECIPE: &str = "forge_adamantium_greatsword";

async fn table(crafter_level: i16) -> laravel::Result<Table> {
    let (alice, bob) = (Account::factory().create().await?, Account::factory().create().await?);
    let requester = create!(Character::factory() { account: &alice, gold: 1_000_i64 }).await?;
    let crafter = create!(Character::factory() { account: &bob }).await?;

    let lobby = Lobby::factory().create().await?;
    for member in [&requester, &crafter] {
        lobby
            .members()
            .attach((member, joined!(LobbyMember { is_ready: false })))
            .await?;
    }

    db::table("character_professions")
        .insert(values! {
            character_id: crafter.id,
            profession: "blacksmith",
            level: crafter_level,
            xp: 0_i64,
        })
        .await?;

    let materials = [
        ("mat_adamantium_ingot", 10),
        ("mat_obsidian_hilt", 1),
        ("mat_phoenix_ash", 3),
        ("mat_runed_whetstone", 2),
        ("mat_quicksilver_vial", 2),
    ];
    for (index, (template, quantity)) in materials.into_iter().enumerate() {
        Item::factory()
            .for_(Item::owner, &requester)
            .template(template)
            .quantity(quantity)
            .slot_index(index as i16)
            .create()
            .await?;
    }
    Item::factory()
        .for_(Item::owner, &requester)
        .template("mat_titan_core_shard")
        .quantity(2)
        .slot_index(5)
        .party_window(laravel::now().plus(15.minutes()).timestamp(), vec![requester.id])
        .create()
        .await?;

    Ok(Table {
        alice,
        bob,
        requester,
        crafter,
        lobby,
    })
}

fn commission(table: &Table, tip: u64) -> serde_json::Value {
    json!({
        "requester_id": table.requester.id,
        "crafter_id": table.crafter.id,
        "recipe_id": RECIPE,
        "tip_gold": tip,
    })
}

async fn ingots_in_backpack(owner: &Character) -> laravel::Result<i32> {
    Ok(Item::query()
        .filter(
            Item::owner_character_id.eq(owner.id)
                & Item::template_id.eq("mat_adamantium_ingot")
                & Item::container.eq(Container::Backpack),
        )
        .get()
        .await?
        .iter()
        .map(|item| item.quantity)
        .sum())
}

#[laravel::test]
async fn live_commissions_escrow_materials_then_deliver_the_crafted_item(app: Application) -> laravel::Result<()> {
    let table = table(45).await?;

    let created = app
        .post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(commission(&table, 250))
        .await;
    created
        .assert_created()
        .assert_json_path("status", "open")
        .assert_json_path("lobby_id", table.lobby.id.to_string())
        .assert_json_path("recipe.id", RECIPE);
    assert_eq!(created.json()["escrow_items"].as_array().map(Vec::len), Some(6));
    let order_id = created.json()["id"].as_str().unwrap_or_default().to_owned();

    assert_eq!(Character::find_or_fail(table.requester.id).await?.gold, 750);
    assert_eq!(ingots_in_backpack(&table.requester).await?, 4);
    app.assert_database_count("craft_order_escrow_items", 6).await;

    app.post(format!("/api/craft-orders/{order_id}/fulfillment"))
        .acting_as(&table.alice)
        .await
        .assert_forbidden();

    let fulfilled = app
        .post(format!("/api/craft-orders/{order_id}/fulfillment"))
        .acting_as(&table.bob)
        .await;
    fulfilled
        .assert_ok()
        .assert_json_path("status", "fulfilled")
        .assert_json_path("output_item.template_id", "adamantium_greatsword")
        .assert_json_path("output_item.owner_character_id", table.requester.id.to_string())
        .assert_json_path("output_item.crafted_by_character_id", table.crafter.id.to_string());

    let sword = Item::query()
        .filter(Item::template_id.eq("adamantium_greatsword"))
        .first()
        .await?
        .expect("crafted sword exists");
    assert_eq!(sword.bind_state, BindState::Soulbound);
    assert_eq!(sword.container, Container::Backpack);

    app.assert_database_empty("craft_order_escrow_items").await;
    app.assert_database_missing("item_instances", json!({ "container": "escrow" }))
        .await;
    assert_eq!(ingots_in_backpack(&table.requester).await?, 4);
    assert_eq!(Character::find_or_fail(table.crafter.id).await?.gold, 250);
    app.assert_database_has(
        "character_professions",
        json!({ "character_id": table.crafter.id, "profession": "blacksmith", "xp": 1200, "level": 45 }),
    )
    .await;

    app.post(format!("/api/craft-orders/{order_id}/fulfillment"))
        .acting_as(&table.bob)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn commissions_validate_crafter_lobby_and_materials(app: Application) -> laravel::Result<()> {
    let table = table(10).await?;

    app.post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(commission(&table, 0))
        .await
        .assert_status(409)
        .assert_see("below required level");

    let stranger_account = Account::factory().create().await?;
    let stranger = create!(Character::factory() { account: &stranger_account }).await?;
    db::table("character_professions")
        .insert(values! { character_id: stranger.id, profession: "blacksmith", level: 60_i16, xp: 0_i64 })
        .await?;
    app.post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(json!({
            "requester_id": table.requester.id,
            "crafter_id": stranger.id,
            "recipe_id": RECIPE,
        }))
        .await
        .assert_status(409)
        .assert_see("share an active lobby");

    db::table("character_professions")
        .filter(col("character_id").eq(table.crafter.id))
        .update(values! { level: 45_i16 })
        .await?;
    app.post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(
            json!({ "requester_id": table.requester.id, "crafter_id": table.crafter.id, "recipe_id": "forge_nothing" }),
        )
        .await
        .assert_unprocessable()
        .assert_invalid(&["recipe_id"]);

    app.post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(commission(&table, 5_000))
        .await
        .assert_unprocessable()
        .assert_invalid(&["tip_gold"]);

    app.post("/api/craft-orders")
        .acting_as(&table.bob)
        .json(commission(&table, 0))
        .await
        .assert_not_found();

    Item::query()
        .filter(Item::template_id.eq("mat_phoenix_ash"))
        .delete()
        .await?;
    app.post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(commission(&table, 0))
        .await
        .assert_unprocessable()
        .assert_invalid(&["recipe_id"]);
    app.assert_database_empty("craft_orders").await;
    assert_eq!(ingots_in_backpack(&table.requester).await?, 10);
    assert_eq!(Character::find_or_fail(table.requester.id).await?.gold, 1_000);

    Ok(())
}

#[laravel::test]
async fn cancelling_a_commission_returns_materials_and_refunds_the_tip(app: Application) -> laravel::Result<()> {
    let table = table(45).await?;

    let created = app
        .post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(commission(&table, 100))
        .await;
    created.assert_created();
    let order_id = created.json()["id"].as_str().unwrap_or_default().to_owned();

    let outsider = Account::factory().create().await?;
    app.delete(format!("/api/craft-orders/{order_id}"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    app.delete(format!("/api/craft-orders/{order_id}"))
        .acting_as(&table.bob)
        .await
        .assert_ok()
        .assert_json_path("status", "cancelled")
        .assert_json_path("escrow_items", json!([]));

    let order = CraftOrder::find_or_fail(order_id.parse::<laravel::str::Uuid>()?).await?;
    assert_eq!(order.status, CraftOrderStatus::Cancelled);
    assert_eq!(Character::find_or_fail(table.requester.id).await?.gold, 1_000);
    assert_eq!(ingots_in_backpack(&table.requester).await?, 10);
    app.assert_database_missing("item_instances", json!({ "container": "escrow" }))
        .await;
    app.assert_database_empty("craft_order_escrow_items").await;

    app.post(format!("/api/craft-orders/{order_id}/fulfillment"))
        .acting_as(&table.bob)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn board_work_orders_are_claimed_by_the_first_qualified_crafter(app: Application) -> laravel::Result<()> {
    let table = table(45).await?;
    db::table("lobby_members").delete().await?;
    let novice = create!(Character::factory() { account: &table.bob }).await?;

    let posted = app
        .post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(json!({ "requester_id": table.requester.id, "recipe_id": RECIPE, "tip_gold": 300 }))
        .await;
    posted
        .assert_created()
        .assert_json_path("crafter_id", json!(null))
        .assert_json_path("lobby_id", json!(null));
    let order_id = posted.json()["id"].as_str().unwrap_or_default().to_owned();
    assert_eq!(Character::find_or_fail(table.requester.id).await?.gold, 700);

    app.get("/api/work-orders")
        .acting_as(&table.alice)
        .await
        .assert_ok()
        .assert_json_path("", json!([]));

    let board = app
        .get(format!("/api/work-orders?crafter_id={}", table.crafter.id))
        .acting_as(&table.bob)
        .await;
    board
        .assert_ok()
        .assert_json_path("0.id", order_id.clone())
        .assert_json_path("0.requester_name", table.requester.name.clone())
        .assert_json_path("0.blocked", json!(null));
    app.get(format!("/api/work-orders?crafter_id={}", novice.id))
        .acting_as(&table.bob)
        .await
        .assert_ok()
        .assert_see("does not know required profession");
    app.get(format!("/api/work-orders?crafter_id={}", table.requester.id))
        .acting_as(&table.bob)
        .await
        .assert_not_found();

    app.post(format!("/api/craft-orders/{order_id}/fulfillment"))
        .acting_as(&table.bob)
        .await
        .assert_unprocessable()
        .assert_invalid(&["crafter_id"]);
    app.post(format!("/api/craft-orders/{order_id}/fulfillment"))
        .acting_as(&table.bob)
        .json(json!({ "crafter_id": novice.id }))
        .await
        .assert_status(409);

    app.post(format!("/api/craft-orders/{order_id}/fulfillment"))
        .acting_as(&table.bob)
        .json(json!({ "crafter_id": table.crafter.id }))
        .await
        .assert_ok()
        .assert_json_path("status", "fulfilled")
        .assert_json_path("crafter_id", table.crafter.id.to_string())
        .assert_json_path("output_item.owner_character_id", table.requester.id.to_string());
    assert_eq!(Character::find_or_fail(table.crafter.id).await?.gold, 300);
    app.assert_database_empty("craft_order_escrow_items").await;

    app.post(format!("/api/craft-orders/{order_id}/fulfillment"))
        .acting_as(&table.bob)
        .json(json!({ "crafter_id": table.crafter.id }))
        .await
        .assert_status(409);
    app.get("/api/work-orders")
        .acting_as(&table.bob)
        .await
        .assert_json_path("", json!([]));

    Ok(())
}

#[laravel::test]
async fn the_board_caps_open_work_orders_per_character(app: Application) -> laravel::Result<()> {
    let table = table(45).await?;
    for _ in 0..rpg_core::crafting::MAX_OPEN_WORK_ORDERS {
        create!(CraftOrder {
            requester_id: table.requester.id,
            crafter_id: None,
            lobby_id: None,
            recipe_id: RECIPE,
            tip_gold: 0_i64,
        })
        .await?;
    }

    app.post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(json!({ "requester_id": table.requester.id, "recipe_id": RECIPE }))
        .await
        .assert_status(409)
        .assert_see("at most");
    app.post("/api/craft-orders")
        .acting_as(&table.alice)
        .json(commission(&table, 0))
        .await
        .assert_created();

    Ok(())
}

#[laravel::test]
async fn crafters_brew_from_their_own_materials_and_level_their_profession(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let alchemist = create!(Character::factory() { account: &account }).await?;
    db::table("character_professions")
        .insert(values! {
            character_id: alchemist.id,
            profession: "alchemist",
            level: 1_i16,
            xp: 0_i64,
        })
        .await?;
    let materials = [("mat_living_bark", 3, false), ("mat_living_bark", 2, true), ("mat_amber_resin", 1, false)];
    for (index, (template, quantity, banked)) in materials.into_iter().enumerate() {
        let factory = Item::factory()
            .for_(Item::owner, &alchemist)
            .template(template)
            .quantity(quantity)
            .slot_index(index as i16);
        if banked { factory.in_bank() } else { factory }.create().await?;
    }

    let brewed = app
        .post(format!("/api/characters/{}/crafts", alchemist.id))
        .acting_as(&account)
        .json(json!({ "recipe_id": "brew_minor_healing_draught" }))
        .await;
    brewed
        .assert_created()
        .assert_json_path("crafted.0.template_id", "draught_minor_healing")
        .assert_json_path("crafted.0.quantity", 3)
        .assert_json_path("crafted.0.crafted_by_character_id", alchemist.id.to_string())
        .assert_json_path("professions.professions.0.xp", 120);

    let bark: Vec<(Container, i32)> = Item::query()
        .filter(Item::owner_character_id.eq(alchemist.id) & Item::template_id.eq("mat_living_bark"))
        .get()
        .await?
        .into_iter()
        .map(|item| (item.container, item.quantity))
        .collect();
    assert_eq!(bark.iter().map(|(_, q)| q).sum::<i32>(), 3);
    assert!(bark.contains(&(Container::Backpack, 1)), "backpack bark is used first: {bark:?}");

    // The resin is gone now, so a second brew is refused and changes nothing.
    app.post(format!("/api/characters/{}/crafts", alchemist.id))
        .acting_as(&account)
        .json(json!({ "recipe_id": "brew_minor_healing_draught" }))
        .await
        .assert_unprocessable();
    // Blacksmithing is not one of this hero's professions.
    app.post(format!("/api/characters/{}/crafts", alchemist.id))
        .acting_as(&account)
        .json(json!({ "recipe_id": RECIPE }))
        .await
        .assert_status(409);
    // Level 10 alchemy is still out of reach.
    app.post(format!("/api/characters/{}/crafts", alchemist.id))
        .acting_as(&account)
        .json(json!({ "recipe_id": "brew_elixir_of_the_grove" }))
        .await
        .assert_status(409);
    app.post(format!("/api/characters/{}/crafts", alchemist.id))
        .acting_as(&Account::factory().create().await?)
        .json(json!({ "recipe_id": "brew_minor_healing_draught" }))
        .await
        .assert_not_found();
    Ok(())
}

#[laravel::test]
async fn crafting_waits_until_the_hero_leaves_the_lobby(app: Application) -> laravel::Result<()> {
    let table = table(45).await?;
    app.post(format!("/api/characters/{}/crafts", table.crafter.id))
        .acting_as(&table.bob)
        .json(json!({ "recipe_id": RECIPE }))
        .await
        .assert_unprocessable();

    let lobby = Lobby::factory().for_(Lobby::host, &table.bob).in_progress().create().await?;
    let busy = Character::factory()
        .for_(Character::account, &table.bob)
        .in_lobby(lobby.id)
        .create()
        .await?;
    app.post(format!("/api/characters/{}/crafts", busy.id))
        .acting_as(&table.bob)
        .json(json!({ "recipe_id": RECIPE }))
        .await
        .assert_status(409);
    Ok(())
}
