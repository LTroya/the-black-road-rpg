use app::models::{Account, BindState, Character, Container, Item, Lobby, Slot};
use laravel::model::create;
use laravel::testing::prelude::*;

async fn warlord(account: &Account, level: i16) -> laravel::Result<Character> {
    create!(Character::factory() {
        account,
        class_id: "spartan_warlord",
        level,
    })
    .await
}

async fn item(owner: &Character, template: &str, slot_index: i16) -> laravel::Result<Item> {
    Item::factory()
        .for_(Item::owner, owner)
        .template(template)
        .slot_index(slot_index)
        .create()
        .await
}

#[laravel::test]
async fn paper_doll_equips_swaps_and_activates_set_bonuses(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let hero = warlord(&account, 50).await?;
    let sword = item(&hero, "adamantium_greatsword", 0).await?;
    let cuirass = item(&hero, "adamantium_cuirass", 1).await?;
    let spare_sword = item(&hero, "adamantium_greatsword", 2).await?;

    let inventory = app
        .get(format!("/api/characters/{}/inventory", hero.id))
        .acting_as(&account)
        .await;
    inventory
        .assert_ok()
        .assert_json_path("capacity.backpack", 30)
        .assert_json_path("capacity.backpack_used", 3)
        .assert_json_path("equipment.0.slot", "weapon")
        .assert_json_path("equipment.0.item", json!(null))
        .assert_json_path("backpack.0.template.equip_slot", "weapon");
    assert_eq!(inventory.json()["equipment"].as_array().map(Vec::len), Some(8));

    app.post(format!("/api/characters/{}/equipment", hero.id))
        .acting_as(&account)
        .json(json!({ "item_id": sword.id }))
        .await
        .assert_ok()
        .assert_json_path("equipment.0.item.id", sword.id.to_string())
        .assert_json_path("equipment.0.item.bind_state", "soulbound");

    let with_set = app
        .post(format!("/api/characters/{}/equipment", hero.id))
        .acting_as(&account)
        .json(json!({ "item_id": cuirass.id }))
        .await;
    with_set
        .assert_ok()
        .assert_json_path("bonuses.sets.0.set_id", "adamantium_set")
        .assert_json_path("bonuses.sets.0.pieces_equipped", 2)
        .assert_json_path("bonuses.sets.0.active_tiers.0", 2);
    let body = with_set.json();
    let geared = body["derived_stats"]["primary"]["strength"].as_u64().unwrap_or(0);
    let base = body["base_stats"]["primary"]["strength"].as_u64().unwrap_or(0);
    assert!(
        geared > base,
        "gear and the 2pc bonus raise strength ({base} -> {geared})"
    );

    app.post(format!("/api/characters/{}/equipment", hero.id))
        .acting_as(&account)
        .json(json!({ "item_id": spare_sword.id }))
        .await
        .assert_ok()
        .assert_json_path("equipment.0.item.id", spare_sword.id.to_string());

    let swapped_out = Item::find_or_fail(sword.id).await?;
    assert_eq!(swapped_out.container, Container::Backpack);
    assert_eq!(swapped_out.slot_index, 2);
    assert_eq!(swapped_out.equip_slot, None);
    assert_eq!(swapped_out.bind_state, BindState::Soulbound);

    app.delete(format!("/api/characters/{}/equipment/chest", hero.id))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_path("equipment.3.item", json!(null))
        .assert_json_path("bonuses.sets.0.active_tiers", json!([]));

    let unequipped = Item::find_or_fail(cuirass.id).await?;
    assert_eq!(unequipped.container, Container::Backpack);
    assert_eq!(unequipped.equip_slot, None);

    Ok(())
}

#[laravel::test]
async fn equipping_enforces_requirements_slots_ownership_and_syncs_live_matches(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let rookie = warlord(&account, 10).await?;
    let veteran = warlord(&account, 50).await?;
    let rookie_sword = item(&rookie, "adamantium_greatsword", 0).await?;
    let veteran_sword = item(&veteran, "adamantium_greatsword", 0).await?;
    let ingot = item(&veteran, "mat_adamantium_ingot", 1).await?;

    app.post(format!("/api/characters/{}/equipment", rookie.id))
        .acting_as(&account)
        .json(json!({ "item_id": rookie_sword.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["item_id"]);

    app.post(format!("/api/characters/{}/equipment", veteran.id))
        .acting_as(&account)
        .json(json!({ "item_id": veteran_sword.id, "slot": "helm" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["slot"]);

    app.post(format!("/api/characters/{}/equipment", veteran.id))
        .acting_as(&account)
        .json(json!({ "item_id": ingot.id }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["item_id"]);

    app.post(format!("/api/characters/{}/equipment", veteran.id))
        .acting_as(&account)
        .json(json!({ "item_id": rookie_sword.id }))
        .await
        .assert_not_found();

    let stranger = Account::factory().create().await?;
    app.post(format!("/api/characters/{}/equipment", veteran.id))
        .acting_as(&stranger)
        .json(json!({ "item_id": veteran_sword.id }))
        .await
        .assert_not_found();

    let lobby = Lobby::factory().in_progress().create().await?;
    let raider = create!(Character::factory() {
        account: &account,
        level: 50_i16,
        active_lobby_id: Some(lobby.id),
    })
    .await?;
    let raider_sword = item(&raider, "adamantium_greatsword", 0).await?;
    // Mid-match gear changes are allowed; the room picks up the new bonuses from the journal.
    app.post(format!("/api/characters/{}/equipment", raider.id))
        .acting_as(&account)
        .json(json!({ "item_id": raider_sword.id }))
        .await
        .assert_ok()
        .assert_json_path("in_match", true);

    assert_eq!(
        Item::find_or_fail(raider_sword.id).await?.container,
        Container::Equipped
    );
    let changes = room_changes(raider.id).await?;
    assert_eq!(changes.len(), 1, "{changes:?}");
    assert_eq!(changes[0]["type"], "gear");
    assert!(changes[0]["modifiers"].as_array().is_some_and(|m| m.iter().any(|m| m["value"] == 145.0)));
    app.delete(format!("/api/characters/{}/equipment/weapon", raider.id))
        .acting_as(&account)
        .await
        .assert_ok();
    let changes = room_changes(raider.id).await?;
    assert_eq!((changes.len(), &changes[1]["modifiers"]), (2, &json!([])));

    Ok(())
}

#[laravel::test]
async fn items_move_between_backpack_and_bank_and_can_be_destroyed(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let hero = warlord(&account, 20).await?;
    let ingot = item(&hero, "mat_adamantium_ingot", 0).await?;
    let ash = item(&hero, "mat_phoenix_ash", 1).await?;

    app.patch(format!("/api/characters/{}/items/{}", hero.id, ingot.id))
        .acting_as(&account)
        .json(json!({ "container": "bank" }))
        .await
        .assert_ok()
        .assert_json_path("bank.0.id", ingot.id.to_string())
        .assert_json_path("capacity.bank_used", 1);

    app.patch(format!("/api/characters/{}/items/{}", hero.id, ash.id))
        .acting_as(&account)
        .json(json!({ "container": "bank", "slot_index": 0 }))
        .await
        .assert_ok();
    let moved = Item::find_or_fail(ash.id).await?;
    let displaced = Item::find_or_fail(ingot.id).await?;
    assert_eq!((moved.container, moved.slot_index), (Container::Bank, 0));
    assert_eq!((displaced.container, displaced.slot_index), (Container::Backpack, 1));

    app.patch(format!("/api/characters/{}/items/{}", hero.id, ash.id))
        .acting_as(&account)
        .json(json!({ "container": "backpack", "slot_index": 30 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["slot_index"]);

    app.patch(format!("/api/characters/{}/items/{}", hero.id, ash.id))
        .acting_as(&account)
        .json(json!({ "container": "equipped" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["container"]);

    app.delete(format!("/api/characters/{}/items/{}", hero.id, ingot.id))
        .acting_as(&account)
        .await
        .assert_no_content();
    app.assert_model_missing(&ingot).await;

    let lobby = Lobby::factory().in_progress().create().await?;
    let raider = create!(Character::factory() {
        account: &account,
        active_lobby_id: Some(lobby.id),
    })
    .await?;
    let loot = item(&raider, "mat_phoenix_ash", 0).await?;
    let potion = item(&raider, "draught_minor_healing", 1).await?;
    // The bank stays open mid-match; only the potion belt (backpack potions) concerns the room.
    app.patch(format!("/api/characters/{}/items/{}", raider.id, loot.id))
        .acting_as(&account)
        .json(json!({ "container": "bank" }))
        .await
        .assert_ok();
    assert!(room_changes(raider.id).await?.is_empty());
    app.patch(format!("/api/characters/{}/items/{}", raider.id, potion.id))
        .acting_as(&account)
        .json(json!({ "container": "bank" }))
        .await
        .assert_ok();
    assert_eq!(
        room_changes(raider.id).await?,
        vec![json!({ "type": "items", "item_template_id": "draught_minor_healing", "delta": -1 })]
    );

    let equipped = Item::factory()
        .for_(Item::owner, &hero)
        .template("adamantium_helm")
        .equipped(Slot::Helm)
        .create()
        .await?;
    app.delete(format!("/api/characters/{}/items/{}", hero.id, equipped.id))
        .acting_as(&account)
        .await
        .assert_status(409);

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
