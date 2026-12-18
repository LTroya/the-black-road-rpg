use app::config::rpg::Rpg;
use app::models::{Account, Character, Item, Lobby, LobbyMember};
use laravel::model::{create, joined, update};
use laravel::testing::prelude::*;
use rpg_core::ids::{CharacterId, LobbyId, QuestId};
use rpg_core::protocol::{
    CheckpointReason, LOOT_CHECKPOINT_SIGNATURE_HEADER, LootCheckpoint, QuestUpdate, sign_loot_checkpoint,
};
use rpg_core::quests::QuestProgress;

fn quest_checkpoint(lobby: &Lobby, hero: &Character, quest: &str, progress: Vec<u32>) -> (String, String) {
    let checkpoint = LootCheckpoint {
        checkpoint_id: laravel::str::uuid7(),
        lobby_id: LobbyId(lobby.id),
        reason: CheckpointReason::QuestCompleted,
        issued_at: laravel::now().timestamp().as_second(),
        drops: Vec::new(),
        gold: Vec::new(),
        xp: Vec::new(),
        waypoints: Vec::new(),
        quests: vec![QuestUpdate {
            character_id: CharacterId(hero.id),
            progress: QuestProgress {
                quest_id: QuestId::from(quest),
                progress,
            },
        }],
        consumed: Vec::new(),
        allocations: Vec::new(),
    };
    let secret = laravel::config().section::<Rpg>().resolved_join_token_secret();
    let (body, signature) = sign_loot_checkpoint(&checkpoint, &secret).expect("checkpoint signs");
    (String::from_utf8(body).expect("json is utf-8"), signature)
}

#[laravel::test]
async fn heroes_accept_progress_and_turn_in_quests(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let hero = create!(Character::factory() { account: &account }).await?;
    let url = format!("/api/characters/{}/quests", hero.id);

    let log = app.get(&url).acting_as(&account).await.assert_ok().json();
    let offered: Vec<&str> = log["available"]
        .as_array()
        .unwrap()
        .iter()
        .map(|q| q["quest_id"].as_str().unwrap())
        .collect();
    assert!(offered.contains(&"q_thin_the_grove") && !offered.contains(&"q_ashblight"));

    app.post(&url)
        .acting_as(&account)
        .json(json!({ "quest_id": "q_thin_the_grove" }))
        .await
        .assert_created()
        .assert_json_path("active.0.quest_id", "q_thin_the_grove")
        .assert_json_path("active.0.objectives.0.label", "Slay Grovekin")
        .assert_json_path("active.0.objectives.0.target", 6);
    app.post(&url)
        .acting_as(&account)
        .json(json!({ "quest_id": "q_thin_the_grove" }))
        .await
        .assert_status(409);
    app.post(&url)
        .acting_as(&account)
        .json(json!({ "quest_id": "q_ashblight" }))
        .await
        .assert_status(409);
    app.post(&url)
        .acting_as(&account)
        .json(json!({ "quest_id": "q_nope" }))
        .await
        .assert_not_found();
    app.post(format!("{url}/q_thin_the_grove/turn-in"))
        .acting_as(&account)
        .await
        .assert_status(409);

    let lobby = Lobby::factory().in_progress().create().await?;
    lobby
        .members()
        .attach((&hero, joined!(LobbyMember { is_ready: true })))
        .await?;
    let mut hero = Character::find_or_fail(hero.id).await?;
    update!(hero {
        active_lobby_id: Some(lobby.id)
    })
    .await?;
    // Quests can be taken mid-match: the room starts counting them from the journal.
    app.post(&url)
        .acting_as(&account)
        .json(json!({ "quest_id": "q_the_black_road" }))
        .await
        .assert_created();
    let changes = room_changes(hero.id).await?;
    assert_eq!(changes.len(), 1);
    assert_eq!(changes[0]["type"], "quests");
    assert_eq!(changes[0]["active"].as_array().map(Vec::len), Some(2));

    let (body, signature) = quest_checkpoint(&lobby, &hero, "q_thin_the_grove", vec![99]);
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &signature)
        .body(body)
        .await
        .assert_ok()
        .assert_json_path("quests_completed", 1);
    let log = app.get(&url).acting_as(&account).await.json();
    let grove = log["active"]
        .as_array()
        .and_then(|active| active.iter().find(|q| q["quest_id"] == "q_thin_the_grove"))
        .cloned()
        .unwrap_or_default();
    assert_eq!((&grove["status"], &grove["objectives"][0]["current"]), (&json!("completed"), &json!(6)));

    app.post(format!("{url}/q_thin_the_grove/turn-in"))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_path("xp_granted", 150)
        .assert_json_path("gold_granted", 30)
        .assert_json_path("levels_gained", 1)
        .assert_json_path("log.finished.0.quest_id", "q_thin_the_grove");
    app.post(format!("{url}/q_thin_the_grove/turn-in"))
        .acting_as(&account)
        .await
        .assert_status(409);

    let hero = Character::find_or_fail(hero.id).await?;
    assert_eq!((hero.level, hero.xp, hero.gold), (2, 150, 30));
    // The turn-in drops the quest from the room's log and levels the live hero.
    let kinds: Vec<String> = room_changes(hero.id).await?.iter().map(|c| c["type"].to_string()).collect();
    assert_eq!(kinds, ["\"quests\"", "\"quests\"", "\"xp\""]);
    let bark: i32 = Item::query()
        .filter(Item::owner_character_id.eq(hero.id) & Item::template_id.eq("mat_living_bark"))
        .get()
        .await?
        .iter()
        .map(|item| item.quantity)
        .sum();
    assert_eq!(bark, 3);

    let (body, signature) = quest_checkpoint(&lobby, &hero, "q_thin_the_grove", vec![1]);
    app.post("/api/game-server/checkpoints")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &signature)
        .body(body)
        .await
        .assert_ok()
        .assert_json_path("quests_completed", 0);

    Ok(())
}

#[laravel::test]
async fn heroes_abandon_quests_between_matches(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let hero = create!(Character::factory() { account: &account }).await?;
    let url = format!("/api/characters/{}/quests", hero.id);

    app.post(&url)
        .acting_as(&account)
        .json(json!({ "quest_id": "q_the_black_road" }))
        .await
        .assert_created();
    app.delete(format!("{url}/q_the_black_road"))
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_path("active", json!([]));
    app.delete(format!("{url}/q_the_black_road"))
        .acting_as(&account)
        .await
        .assert_not_found();

    let stranger = Account::factory().create().await?;
    app.get(&url).acting_as(&stranger).await.assert_not_found();
    app.post(&url)
        .acting_as(&stranger)
        .json(json!({ "quest_id": "q_the_black_road" }))
        .await
        .assert_not_found();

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
