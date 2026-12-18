use app::config::rpg::Rpg;
use app::models::{Account, BindState, Character, Container, Item, Lobby, LobbyMember, LobbyStatus};
use laravel::model::{create, joined, update};
use laravel::testing::prelude::*;
use rpg_core::ids::{CharacterId, ItemTemplateId, LobbyId, ZoneId};
use rpg_core::protocol::{
    CheckpointReason, GoldAward, ItemConsumption, LOOT_CHECKPOINT_SIGNATURE_HEADER, LootCheckpoint, LootDrop,
    StatAllocation, WaypointUnlock, XpAward, sign_loot_checkpoint,
};
use rpg_core::progression::total_xp_for_level;
use rpg_core::stats::PrimaryStats;

struct Raid {
    lobby: Lobby,
    tank: Character,
    healer: Character,
}

async fn raid() -> laravel::Result<Raid> {
    let lobby = Lobby::factory().in_progress().create().await?;
    let account = Account::factory().create().await?;
    let tank = create!(Character::factory() { account: &account, active_lobby_id: Some(lobby.id) }).await?;
    let healer = create!(Character::factory() { account: &account, active_lobby_id: Some(lobby.id) }).await?;
    for member in [&tank, &healer] {
        lobby
            .members()
            .attach((member, joined!(LobbyMember { is_ready: true })))
            .await?;
    }
    Ok(Raid { lobby, tank, healer })
}

fn boss_kill(raid: &Raid) -> LootCheckpoint {
    let party = vec![CharacterId(raid.tank.id), CharacterId(raid.healer.id)];
    LootCheckpoint {
        checkpoint_id: laravel::str::uuid7(),
        lobby_id: LobbyId(raid.lobby.id),
        reason: CheckpointReason::BossKill,
        issued_at: laravel::now().timestamp().as_second(),
        drops: vec![
            LootDrop {
                recipient: CharacterId(raid.tank.id),
                item_template_id: ItemTemplateId::from("adamantium_helm"),
                quantity: 1,
                source_monster_id: None,
                participants: party.clone(),
            },
            LootDrop {
                recipient: CharacterId(raid.healer.id),
                item_template_id: ItemTemplateId::from("mat_adamantium_ingot"),
                quantity: 120,
                source_monster_id: None,
                participants: party,
            },
        ],
        gold: vec![GoldAward {
            character_id: CharacterId(raid.healer.id),
            amount: 75,
        }],
        xp: vec![XpAward {
            character_id: CharacterId(raid.tank.id),
            amount: total_xp_for_level(3) + 10,
        }],
        waypoints: Vec::new(),
        quests: Vec::new(),
        consumed: Vec::new(),
        allocations: Vec::new(),
    }
}

fn waypoint(raid: &Raid, zones: &[&str]) -> LootCheckpoint {
    LootCheckpoint {
        checkpoint_id: laravel::str::uuid7(),
        lobby_id: LobbyId(raid.lobby.id),
        reason: CheckpointReason::Waypoint,
        issued_at: laravel::now().timestamp().as_second(),
        drops: Vec::new(),
        gold: Vec::new(),
        xp: Vec::new(),
        waypoints: zones
            .iter()
            .map(|zone| WaypointUnlock {
                character_id: CharacterId(raid.tank.id),
                zone_id: ZoneId::from(*zone),
            })
            .collect(),
        quests: Vec::new(),
        consumed: Vec::new(),
        allocations: Vec::new(),
    }
}

async fn post(app: &Application, checkpoint: &LootCheckpoint) -> laravel::testing::TestResponse {
    let (body, signature) = signed(checkpoint);
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &signature)
        .body(body)
        .await
}

fn signed(checkpoint: &LootCheckpoint) -> (String, String) {
    let secret = laravel::config().section::<Rpg>().resolved_join_token_secret();
    let (body, signature) = sign_loot_checkpoint(checkpoint, &secret).expect("checkpoint signs");
    (String::from_utf8(body).expect("json is utf-8"), signature)
}

#[laravel::test]
async fn signed_checkpoints_persist_personal_loot_exactly_once(app: Application) -> laravel::Result<()> {
    let raid = raid().await?;
    let checkpoint = boss_kill(&raid);
    let (body, signature) = signed(&checkpoint);

    for duplicate in [false, true] {
        app.post("/api/game-server/checkpoints")
            .header("content-type", "application/json")
            .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &signature)
            .body(body.clone())
            .await
            .assert_ok()
            .assert_json_path("duplicate", duplicate);
    }

    let helm = Item::query()
        .filter(Item::owner_character_id.eq(raid.tank.id))
        .first()
        .await?
        .expect("tank received the helm");
    assert_eq!(helm.template_id, "adamantium_helm");
    assert_eq!(helm.bind_state, BindState::PartyWindow);
    assert!(helm.tradeable_until.is_some());
    assert_eq!(helm.eligible_party_ids.len(), 2);

    let ingot_stacks: Vec<i32> = Item::query()
        .filter(Item::owner_character_id.eq(raid.healer.id))
        .order_by(Item::slot_index.asc())
        .get()
        .await?
        .iter()
        .map(|item| item.quantity)
        .collect();
    assert_eq!(ingot_stacks, vec![99, 21]);
    assert_eq!(Character::find_or_fail(raid.healer.id).await?.gold, 75);
    let tank = Character::find_or_fail(raid.tank.id).await?;
    assert_eq!((tank.level, tank.xp), (3, total_xp_for_level(3) as i64 + 10));
    assert_eq!(tank.available_stat_points(), 10);
    app.assert_database_count("loot_checkpoints", 1).await;

    Ok(())
}

#[laravel::test]
async fn checkpoints_reject_forged_stale_and_foreign_payloads(app: Application) -> laravel::Result<()> {
    let raid = raid().await?;
    let checkpoint = boss_kill(&raid);
    let (body, signature) = signed(&checkpoint);

    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .body(body.clone())
        .await
        .assert_unauthorized();

    let forged = body.replace("\"amount\":75", "\"amount\":75000");
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &signature)
        .body(forged)
        .await
        .assert_unauthorized();

    let mut stale = boss_kill(&raid);
    stale.issued_at -= 3_600;
    let (stale_body, stale_signature) = signed(&stale);
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &stale_signature)
        .body(stale_body)
        .await
        .assert_unauthorized();

    let outsider = Character::factory().create().await?;
    let mut foreign = boss_kill(&raid);
    foreign.gold[0].character_id = CharacterId(outsider.id);
    let (foreign_body, foreign_signature) = signed(&foreign);
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &foreign_signature)
        .body(foreign_body)
        .await
        .assert_unprocessable();

    let mut unknown = boss_kill(&raid);
    unknown.drops[0].item_template_id = ItemTemplateId::from("excalibur");
    let (unknown_body, unknown_signature) = signed(&unknown);
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &unknown_signature)
        .body(unknown_body)
        .await
        .assert_unprocessable();

    let closed = Lobby::factory().closed().create().await?;
    let mut late = boss_kill(&raid);
    late.lobby_id = LobbyId(closed.id);
    let (late_body, late_signature) = signed(&late);
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &late_signature)
        .body(late_body)
        .await
        .assert_status(409);

    app.assert_database_empty("item_instances").await;
    app.assert_database_empty("loot_checkpoints").await;
    assert_eq!(Character::find_or_fail(raid.healer.id).await?.gold, 0);

    Ok(())
}

#[laravel::test]
async fn final_checkpoints_are_accepted_shortly_after_the_lobby_closes(app: Application) -> laravel::Result<()> {
    let mut raid = raid().await?;
    update!(raid.lobby { status: LobbyStatus::Closed }).await?;

    let (body, signature) = signed(&boss_kill(&raid));
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &signature)
        .body(body)
        .await
        .assert_ok()
        .assert_json_path("duplicate", false);
    assert_eq!(Character::find_or_fail(raid.healer.id).await?.gold, 75);

    app.travel(16.minutes());
    let (late_body, late_signature) = signed(&boss_kill(&raid));
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &late_signature)
        .body(late_body)
        .await
        .assert_status(409);
    app.assert_database_count("loot_checkpoints", 1).await;

    Ok(())
}

#[laravel::test]
async fn waypoint_checkpoints_unlock_zones_once(app: Application) -> laravel::Result<()> {
    let raid = raid().await?;

    post(&app, &waypoint(&raid, &["sunken_temple", "sanctuary_town"]))
        .await
        .assert_ok()
        .assert_json_path("waypoints_unlocked", 1);
    post(&app, &waypoint(&raid, &["sunken_temple"]))
        .await
        .assert_ok()
        .assert_json_path("waypoints_unlocked", 0);

    let tank = Character::find_or_fail(raid.tank.id).await?;
    assert_eq!(tank.unlocked_waypoints.0, vec!["sanctuary_town", "sunken_temple"]);

    post(&app, &waypoint(&raid, &["nowhere"])).await.assert_unprocessable();
    assert_eq!(Character::find_or_fail(raid.tank.id).await?.unlocked_waypoints.0.len(), 2);

    Ok(())
}

#[laravel::test]
async fn drunk_potions_come_out_of_the_backpack_before_the_bank(app: Application) -> laravel::Result<()> {
    let raid = raid().await?;
    Item::factory()
        .for_(Item::owner, &raid.tank)
        .template("draught_minor_healing")
        .quantity(1)
        .in_bank()
        .slot_index(0)
        .create()
        .await?;
    Item::factory()
        .for_(Item::owner, &raid.tank)
        .template("draught_minor_healing")
        .quantity(4)
        .slot_index(0)
        .create()
        .await?;
    let mut drunk = waypoint(&raid, &[]);
    drunk.reason = CheckpointReason::Periodic;
    drunk.consumed = vec![ItemConsumption {
        character_id: CharacterId(raid.tank.id),
        item_template_id: ItemTemplateId::from("draught_minor_healing"),
        quantity: 3,
    }];

    post(&app, &drunk)
        .await
        .assert_ok()
        .assert_json_path("items_consumed", 3);
    let mut left: Vec<(Container, i32)> = Item::query()
        .filter(Item::owner_character_id.eq(raid.tank.id) & Item::template_id.eq("draught_minor_healing"))
        .get()
        .await?
        .iter()
        .map(|item| (item.container, item.quantity))
        .collect();
    left.sort_by_key(|(container, quantity)| (*quantity, *container != Container::Backpack));
    assert_eq!(
        left,
        vec![(Container::Backpack, 1), (Container::Bank, 1)],
        "the belt drinks from the backpack; the bank stack is untouched"
    );

    Ok(())
}

#[laravel::test]
async fn titan_summons_consume_the_stone_from_the_bearers_bags(app: Application) -> laravel::Result<()> {
    let raid = raid().await?;
    for (slot, quantity) in [(0, 1), (1, 2)] {
        Item::factory()
            .for_(Item::owner, &raid.tank)
            .template("stone_kronos_echo")
            .quantity(quantity)
            .slot_index(slot)
            .create()
            .await?;
    }
    let mut summon = waypoint(&raid, &[]);
    summon.reason = CheckpointReason::TitanSummoned;
    summon.consumed = vec![ItemConsumption {
        character_id: CharacterId(raid.tank.id),
        item_template_id: ItemTemplateId::from("stone_kronos_echo"),
        quantity: 2,
    }];

    post(&app, &summon)
        .await
        .assert_ok()
        .assert_json_path("items_consumed", 2);
    let left: Vec<i32> = Item::query()
        .filter(Item::owner_character_id.eq(raid.tank.id) & Item::template_id.eq("stone_kronos_echo"))
        .get()
        .await?
        .iter()
        .map(|item| item.quantity)
        .collect();
    assert_eq!(left, vec![1], "the single stone went first, then one from the pair");

    post(&app, &summon).await.assert_ok().assert_json_path("duplicate", true);

    let mut unknown = waypoint(&raid, &[]);
    unknown.consumed = vec![ItemConsumption {
        character_id: CharacterId(raid.tank.id),
        item_template_id: ItemTemplateId::from("stone_of_nothing"),
        quantity: 1,
    }];
    post(&app, &unknown).await.assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn a_shortfall_takes_what_the_bags_hold_and_keeps_the_rest(app: Application) -> laravel::Result<()> {
    let raid = raid().await?;
    Item::factory()
        .for_(Item::owner, &raid.tank)
        .template("draught_minor_healing")
        .quantity(1)
        .slot_index(0)
        .create()
        .await?;
    let mut drunk = waypoint(&raid, &[]);
    drunk.reason = CheckpointReason::ItemsConsumed;
    drunk.gold = vec![GoldAward {
        character_id: CharacterId(raid.tank.id),
        amount: 50,
    }];
    drunk.consumed = vec![ItemConsumption {
        character_id: CharacterId(raid.tank.id),
        item_template_id: ItemTemplateId::from("draught_minor_healing"),
        quantity: 2,
    }];

    post(&app, &drunk)
        .await
        .assert_ok()
        .assert_json_path("items_consumed", 1)
        .assert_json_path("items_short", 1);

    app.assert_database_empty("item_instances").await;
    assert_eq!(
        Character::find_or_fail(raid.tank.id).await?.gold,
        50,
        "the party's other rewards in the checkpoint still land"
    );
    app.assert_database_count("loot_checkpoints", 1).await;

    Ok(())
}

#[laravel::test]
async fn points_spent_mid_match_follow_the_level_they_came_with(app: Application) -> laravel::Result<()> {
    let raid = raid().await?;
    let tank = CharacterId(raid.tank.id);
    let str_and_int = PrimaryStats {
        strength: 6,
        intelligence: 1,
        ..PrimaryStats::default()
    };
    // Level 1 → 3 in the same checkpoint: the 10 points it earned can be spent right away.
    let mut leveled = waypoint(&raid, &[]);
    leveled.reason = CheckpointReason::StatsAllocated;
    leveled.xp = vec![XpAward {
        character_id: tank,
        amount: total_xp_for_level(3),
    }];
    leveled.allocations = vec![StatAllocation {
        character_id: tank,
        points: str_and_int,
    }];
    post(&app, &leveled)
        .await
        .assert_ok()
        .assert_json_path("stat_points_allocated", 7);
    let saved = Character::find_or_fail(raid.tank.id).await?;
    assert_eq!((saved.level, saved.allocated_stats()), (3, str_and_int));
    assert_eq!(saved.available_stat_points(), 3);

    // More than is left is skipped and logged; the rest of the checkpoint still lands.
    let mut greedy = waypoint(&raid, &[]);
    greedy.reason = CheckpointReason::StatsAllocated;
    greedy.gold = vec![GoldAward {
        character_id: tank,
        amount: 5,
    }];
    greedy.allocations = vec![StatAllocation {
        character_id: tank,
        points: PrimaryStats {
            agility: 4,
            ..PrimaryStats::default()
        },
    }];
    post(&app, &greedy)
        .await
        .assert_ok()
        .assert_json_path("stat_points_refused", 4);
    let saved = Character::find_or_fail(raid.tank.id).await?;
    assert_eq!(saved.allocated_stats(), str_and_int);
    assert_eq!(saved.gold, raid.tank.gold + 5);

    let mut empty = waypoint(&raid, &[]);
    empty.allocations = vec![StatAllocation {
        character_id: tank,
        points: PrimaryStats::default(),
    }];
    post(&app, &empty).await.assert_unprocessable();

    Ok(())
}
