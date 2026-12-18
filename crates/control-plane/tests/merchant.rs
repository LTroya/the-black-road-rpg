use app::models::{Account, Character, Container, Item, Lobby, Slot};
use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn stack_of(owner: &Character, template: &str) -> laravel::Result<(i32, i32)> {
    let items = Item::query()
        .filter(Item::owner_character_id.eq(owner.id) & Item::template_id.eq(template))
        .get()
        .await?;
    let count = |container: Container| {
        items
            .iter()
            .filter(|item| item.container == container)
            .map(|item| item.quantity)
            .sum()
    };
    Ok((count(Container::Backpack), count(Container::Bank)))
}

#[laravel::test]
async fn the_merchant_buys_backpack_items_and_sells_its_stock(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let hero = create!(Character::factory() { account: &account, gold: 50_i64 }).await?;
    let bark = Item::factory()
        .for_(Item::owner, &hero)
        .template("mat_living_bark")
        .quantity(5)
        .create()
        .await?;

    let inventory = app
        .get(format!("/api/characters/{}/inventory", hero.id))
        .acting_as(&account)
        .await;
    inventory.assert_ok();
    assert_eq!(inventory.json()["backpack"][0]["sell_value_gold"], json!(2));

    app.post(format!("/api/characters/{}/merchant-sales", hero.id))
        .acting_as(&account)
        .json(json!({ "item_id": bark.id, "quantity": 3 }))
        .await
        .assert_ok()
        .assert_json_path("gold", 56);
    assert_eq!(stack_of(&hero, "mat_living_bark").await?, (2, 0));

    app.post(format!("/api/characters/{}/merchant-sales", hero.id))
        .acting_as(&account)
        .json(json!({ "item_id": bark.id, "quantity": 3 }))
        .await
        .assert_status(409);
    app.post(format!("/api/characters/{}/merchant-sales", hero.id))
        .acting_as(&account)
        .json(json!({ "item_id": bark.id, "quantity": 2 }))
        .await
        .assert_ok()
        .assert_json_path("gold", 60);
    assert_eq!(Item::find(bark.id).await?.map(|item| item.id), None);

    let stock = app.get("/api/catalog/merchant").await;
    stock.assert_ok();
    assert!(stock.json().as_array().is_some_and(|offers| {
        offers
            .iter()
            .any(|o| o["item_template_id"] == "draught_minor_healing" && o["price_gold"] == 12)
    }));

    app.post(format!("/api/characters/{}/merchant-purchases", hero.id))
        .acting_as(&account)
        .json(json!({ "item_template_id": "draught_minor_healing", "quantity": 4 }))
        .await
        .assert_ok()
        .assert_json_path("gold", 12);
    assert_eq!(stack_of(&hero, "draught_minor_healing").await?, (4, 0));

    app.post(format!("/api/characters/{}/merchant-purchases", hero.id))
        .acting_as(&account)
        .json(json!({ "item_template_id": "draught_minor_healing", "quantity": 2 }))
        .await
        .assert_status(409);
    app.post(format!("/api/characters/{}/merchant-purchases", hero.id))
        .acting_as(&account)
        .json(json!({ "item_template_id": "adamantium_greatsword", "quantity": 1 }))
        .await
        .assert_status(409);
    assert_eq!(Character::find_or_fail(hero.id).await?.gold, 12);
    assert_eq!(stack_of(&hero, "draught_minor_healing").await?, (4, 0));

    Ok(())
}

#[laravel::test]
async fn the_merchant_refuses_banked_and_equipped_items_and_serves_live_matches(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let hero = create!(Character::factory() { account: &account, gold: 100_i64 }).await?;
    let banked = Item::factory()
        .for_(Item::owner, &hero)
        .template("mat_living_bark")
        .quantity(5)
        .in_bank()
        .create()
        .await?;
    let worn = Item::factory()
        .for_(Item::owner, &hero)
        .template("adamantium_greatsword")
        .equipped(Slot::Weapon)
        .create()
        .await?;

    for item in [&banked, &worn] {
        app.post(format!("/api/characters/{}/merchant-sales", hero.id))
            .acting_as(&account)
            .json(json!({ "item_id": item.id, "quantity": 1 }))
            .await
            .assert_status(409);
    }

    let stranger = Account::factory().create().await?;
    app.post(format!("/api/characters/{}/merchant-purchases", hero.id))
        .acting_as(&stranger)
        .json(json!({ "item_template_id": "draught_minor_healing", "quantity": 1 }))
        .await
        .assert_not_found();

    let lobby = Lobby::factory()
        .for_(Lobby::host, &account)
        .in_progress()
        .create()
        .await?;
    db::table("characters")
        .filter(laravel::db::col("id").eq(hero.id))
        .update(values! { active_lobby_id: lobby.id })
        .await?;
    // The merchant stays open mid-match: a bought potion joins the live hero's belt.
    app.post(format!("/api/characters/{}/merchant-purchases", hero.id))
        .acting_as(&account)
        .json(json!({ "item_template_id": "draught_minor_healing", "quantity": 2 }))
        .await
        .assert_ok();

    assert!(Character::find_or_fail(hero.id).await?.gold < 100);
    assert_eq!(stack_of(&hero, "mat_living_bark").await?, (0, 5));
    assert_eq!(
        room_changes(hero.id).await?,
        vec![json!({ "type": "items", "item_template_id": "draught_minor_healing", "delta": 2 })]
    );
    Ok(())
}

/// What the game server's room will mirror for this hero (`room_sync_changes`), oldest first.
async fn room_changes(character_id: laravel::str::Uuid) -> laravel::Result<Vec<serde_json::Value>> {
    Ok(laravel::db::table("room_sync_changes")
        .filter(laravel::db::col("character_id").eq(character_id))
        .order_by(laravel::db::col("id").asc())
        .pluck::<laravel::db::Json<serde_json::Value>>("change")
        .await?
        .into_iter()
        .map(|change| change.0)
        .collect())
}
