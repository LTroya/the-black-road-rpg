use app::models::{Account, BindState, Character, Container, Item, Lobby, TradeOffer, TradeStatus};
use laravel::model::{create, row};
use laravel::testing::prelude::*;

async fn hero(account: &Account, gold: i64) -> laravel::Result<Character> {
    create!(Character::factory() { account, gold }).await
}

#[laravel::test]
async fn accepted_trades_swap_items_and_gold_in_one_ledgered_transaction(app: Application) -> laravel::Result<()> {
    let (alice, bob) = (Account::factory().create().await?, Account::factory().create().await?);
    let seller = hero(&alice, 500).await?;
    let buyer = hero(&bob, 40).await?;
    let ingots = Item::factory()
        .for_(Item::owner, &seller)
        .template("mat_adamantium_ingot")
        .quantity(10)
        .create()
        .await?;
    let cuirass = Item::factory()
        .for_(Item::owner, &buyer)
        .template("adamantium_cuirass")
        .in_bank()
        .create()
        .await?;

    let proposed = app
        .post("/api/trades")
        .acting_as(&alice)
        .json(json!({
            "initiator_id": seller.id,
            "recipient_id": buyer.id,
            "offered_item_ids": [ingots.id],
            "requested_item_ids": [cuirass.id],
            "offered_gold": 100,
        }))
        .await;
    proposed
        .assert_created()
        .assert_json_path("status", "pending")
        .assert_json_path("offered_items.0.template_id", "mat_adamantium_ingot");
    let trade_id = proposed.json()["id"].as_str().unwrap_or_default().to_owned();

    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&alice)
        .await
        .assert_forbidden();

    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&bob)
        .await
        .assert_ok()
        .assert_json_path("status", "completed");

    let ingots = Item::find_or_fail(ingots.id).await?;
    let cuirass = Item::find_or_fail(cuirass.id).await?;
    assert_eq!(ingots.owner_character_id, buyer.id);
    assert_eq!(ingots.container, Container::Backpack);
    assert_eq!(cuirass.owner_character_id, seller.id);
    assert_eq!(Character::find_or_fail(seller.id).await?.gold, 400);
    assert_eq!(Character::find_or_fail(buyer.id).await?.gold, 140);

    let trade = TradeOffer::find_or_fail(trade_id.parse::<laravel::str::Uuid>()?).await?;
    assert_eq!(trade.status, TradeStatus::Completed);
    app.assert_database_has(
        "trade_ledger",
        json!({
            "id": trade.ledger_id,
            "character_a_id": seller.id,
            "character_b_id": buyer.id,
            "a_to_b_gold": 100,
            "b_to_a_gold": 0,
        }),
    )
    .await;

    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&bob)
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn trade_acceptance_rolls_back_everything_when_a_side_cannot_pay(app: Application) -> laravel::Result<()> {
    let (alice, bob) = (Account::factory().create().await?, Account::factory().create().await?);
    let seller = hero(&alice, 0).await?;
    let buyer = hero(&bob, 300).await?;
    let ash = Item::factory()
        .for_(Item::owner, &seller)
        .template("mat_phoenix_ash")
        .quantity(5)
        .create()
        .await?;

    let proposed = app
        .post("/api/trades")
        .acting_as(&alice)
        .json(json!({
            "initiator_id": seller.id,
            "recipient_id": buyer.id,
            "offered_item_ids": [ash.id],
            "requested_gold": 250,
        }))
        .await;
    proposed.assert_created();
    let trade_id = proposed.json()["id"].as_str().unwrap_or_default().to_owned();

    // The buyer spends most of their gold before accepting...
    laravel::db::table("characters")
        .filter(laravel::db::col("id").eq(buyer.id))
        .update(laravel::db::values! { gold: 10_i64 })
        .await?;

    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&bob)
        .await
        .assert_status(409);

    assert_eq!(Item::find_or_fail(ash.id).await?.owner_character_id, seller.id);
    assert_eq!(Character::find_or_fail(seller.id).await?.gold, 0);
    assert_eq!(Character::find_or_fail(buyer.id).await?.gold, 10);
    app.assert_database_empty("trade_ledger").await;
    app.assert_database_has("trade_offers", json!({ "id": trade_id, "status": "pending" }))
        .await;

    app.delete(format!("/api/trades/{trade_id}"))
        .acting_as(&bob)
        .await
        .assert_ok()
        .assert_json_path("status", "cancelled");
    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&bob)
        .await
        .assert_status(409);

    let stranger = Account::factory().create().await?;
    app.get(format!("/api/trades/{trade_id}"))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}

#[laravel::test]
async fn a_full_inventory_mid_transfer_rolls_back_items_already_moved(app: Application) -> laravel::Result<()> {
    let (alice, bob) = (Account::factory().create().await?, Account::factory().create().await?);
    let seller = hero(&alice, 0).await?;
    let buyer = hero(&bob, 0).await?;

    let filler: Vec<_> = (0..90_i16)
        .map(|index| {
            let container = if index < 30 {
                Container::Backpack
            } else {
                Container::Bank
            };
            row!(Item {
                template_id: "mat_obsidian_hilt",
                owner_character_id: seller.id,
                container,
                slot_index: if index < 30 { index } else { index - 30 },
                bind_state: BindState::Unbound,
            })
        })
        .collect();
    Item::insert(filler).await?;
    let offered = Item::query()
        .filter(Item::owner_character_id.eq(seller.id))
        .first()
        .await?
        .expect("seller has items");
    let wanted_a = Item::factory()
        .for_(Item::owner, &buyer)
        .template("mat_phoenix_ash")
        .create()
        .await?;
    let wanted_b = Item::factory()
        .for_(Item::owner, &buyer)
        .template("mat_quicksilver_vial")
        .slot_index(1)
        .create()
        .await?;

    let proposed = app
        .post("/api/trades")
        .acting_as(&alice)
        .json(json!({
            "initiator_id": seller.id,
            "recipient_id": buyer.id,
            "offered_item_ids": [offered.id],
            "requested_item_ids": [wanted_a.id, wanted_b.id],
        }))
        .await;
    proposed.assert_created();
    let trade_id = proposed.json()["id"].as_str().unwrap_or_default().to_owned();

    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&bob)
        .await
        .assert_status(409)
        .assert_see("Inventory is full");

    assert_eq!(Item::find_or_fail(offered.id).await?.owner_character_id, seller.id);
    assert_eq!(Item::find_or_fail(wanted_a.id).await?.owner_character_id, buyer.id);
    assert_eq!(Item::find_or_fail(wanted_b.id).await?.owner_character_id, buyer.id);
    app.assert_database_empty("trade_ledger").await;

    Ok(())
}

#[laravel::test]
async fn trades_respect_soulbinding_and_the_party_loot_window(app: Application) -> laravel::Result<()> {
    let (alice, bob) = (Account::factory().create().await?, Account::factory().create().await?);
    let looter = hero(&alice, 0).await?;
    let partner = hero(&bob, 0).await?;
    let outsider = hero(&bob, 0).await?;

    let window_ends = laravel::now().plus(15.minutes()).timestamp();
    let helm = Item::factory()
        .for_(Item::owner, &looter)
        .template("adamantium_helm")
        .party_window(window_ends, vec![looter.id, partner.id])
        .create()
        .await?;
    let bound = Item::factory()
        .for_(Item::owner, &looter)
        .template("mat_runed_whetstone")
        .soulbound()
        .slot_index(1)
        .create()
        .await?;

    for (recipient, item, expected) in [
        (outsider.id, helm.id, "offered_item_ids"),
        (partner.id, bound.id, "offered_item_ids"),
    ] {
        app.post("/api/trades")
            .acting_as(&alice)
            .json(json!({
                "initiator_id": looter.id,
                "recipient_id": recipient,
                "offered_item_ids": [item],
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&[expected]);
    }

    let proposed = app
        .post("/api/trades")
        .acting_as(&alice)
        .json(json!({
            "initiator_id": looter.id,
            "recipient_id": partner.id,
            "offered_item_ids": [helm.id],
        }))
        .await;
    proposed.assert_created();
    let trade_id = proposed.json()["id"].as_str().unwrap_or_default().to_owned();

    app.travel(16.minutes());

    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&bob)
        .await
        .assert_status(409);
    assert_eq!(Item::find_or_fail(helm.id).await?.owner_character_id, looter.id);

    app.post("/api/trades")
        .acting_as(&alice)
        .json(json!({ "initiator_id": looter.id, "recipient_id": looter.id, "offered_gold": 0 }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["recipient_id"]);

    Ok(())
}

#[laravel::test]
async fn potions_stay_on_a_hero_in_a_lobby_and_shrunken_stacks_void_the_trade(app: Application) -> laravel::Result<()> {
    let (alice, bob) = (Account::factory().create().await?, Account::factory().create().await?);
    let lobby = Lobby::factory().for_(Lobby::host, &alice).in_progress().create().await?;
    let fighter = Character::factory()
        .for_(Character::account, &alice)
        .in_lobby(lobby.id)
        .create()
        .await?;
    let friend = hero(&bob, 0).await?;
    let potions = Item::factory()
        .for_(Item::owner, &fighter)
        .template("draught_minor_healing")
        .quantity(5)
        .create()
        .await?;
    let mut bark = Item::factory()
        .for_(Item::owner, &fighter)
        .template("mat_living_bark")
        .quantity(6)
        .slot_index(1)
        .create()
        .await?;

    let offer = |item: &Item| {
        json!({
            "initiator_id": fighter.id,
            "recipient_id": friend.id,
            "offered_item_ids": [item.id],
        })
    };
    app.post("/api/trades")
        .acting_as(&alice)
        .json(offer(&potions))
        .await
        .assert_status(409);

    let proposed = app.post("/api/trades").acting_as(&alice).json(offer(&bark)).await;
    proposed.assert_created();
    let trade_id = proposed.json()["id"].as_str().unwrap_or_default().to_owned();
    laravel::model::update!(bark { quantity: 1 }).await?;
    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&bob)
        .await
        .assert_status(409);
    assert_eq!(Item::find_or_fail(bark.id).await?.owner_character_id, fighter.id);
    assert_eq!(Item::find_or_fail(potions.id).await?.quantity, 5);

    // Throwing them away is a town action the room mirrors (the belt loses them).
    app.delete(format!("/api/characters/{}/items/{}", fighter.id, potions.id))
        .acting_as(&alice)
        .await
        .assert_no_content();
    assert_eq!(
        room_changes(fighter.id).await?,
        vec![json!({ "type": "items", "item_template_id": "draught_minor_healing", "delta": -5 })]
    );
    Ok(())
}

#[laravel::test]
async fn offers_saved_before_stack_sizes_were_recorded_must_be_proposed_again(app: Application) -> laravel::Result<()> {
    let (alice, bob) = (Account::factory().create().await?, Account::factory().create().await?);
    let (seller, buyer) = (hero(&alice, 0).await?, hero(&bob, 0).await?);
    let bark = Item::factory()
        .for_(Item::owner, &seller)
        .template("mat_living_bark")
        .quantity(6)
        .create()
        .await?;
    let proposed = app
        .post("/api/trades")
        .acting_as(&alice)
        .json(json!({
            "initiator_id": seller.id,
            "recipient_id": buyer.id,
            "offered_item_ids": [bark.id],
        }))
        .await;
    proposed.assert_created();
    let trade_id: laravel::str::Uuid = proposed.json()["id"].as_str().unwrap_or_default().parse()?;
    let mut legacy = TradeOffer::find_or_fail(trade_id).await?;
    laravel::model::update!(legacy {
        item_quantities: laravel::db::Json(std::collections::BTreeMap::new()),
    })
    .await?;

    app.post(format!("/api/trades/{trade_id}/acceptance"))
        .acting_as(&bob)
        .await
        .assert_status(409);
    assert_eq!(Item::find_or_fail(bark.id).await?.owner_character_id, seller.id);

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
