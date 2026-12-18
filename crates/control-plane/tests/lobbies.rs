use app::config::rpg::Rpg;
use app::models::{Account, Character, Item, Lobby, LobbyMember, Slot};
use laravel::model::{create, joined};
use laravel::testing::prelude::*;
use rpg_core::ids::{AccountId, CharacterId, ClassId, LobbyId};
use rpg_core::protocol::{
    LOOT_CHECKPOINT_SIGNATURE_HEADER, RoomReport, SyncCursor, sign_room_report, verify_join_token,
};
use rpg_core::stats::StatKind;

#[laravel::test]
async fn guests_cannot_access_lobby_endpoints(app: Application) -> laravel::Result<()> {
    let lobby = Lobby::factory().create().await?;

    app.get("/api/lobbies").await.assert_unauthorized();
    app.post("/api/lobbies")
        .json(json!({ "name": "Guest Lobby" }))
        .await
        .assert_unauthorized();
    app.get(format!("/api/lobbies/{}", lobby.id))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn players_can_run_full_locked_lobby_lifecycle_and_verify_join_tokens(
    app: Application,
) -> laravel::Result<()> {
    let host = Account::factory().create().await?;
    let ally = Account::factory().create().await?;
    let outsider = Account::factory().create().await?;

    let host_hero = Character::factory()
        .for_(Character::account, &host)
        .class("spartan_warlord")
        .create()
        .await?;
    let ally_hero = Character::factory()
        .for_(Character::account, &ally)
        .class("cleric")
        .create()
        .await?;
    let outsider_hero = Character::factory()
        .for_(Character::account, &outsider)
        .class("assassin")
        .create()
        .await?;
    Item::factory()
        .for_(Item::owner, &host_hero)
        .template("grovewarden_cudgel")
        .equipped(Slot::Weapon)
        .create()
        .await?;
    for slot in [0, 1] {
        Item::factory()
            .for_(Item::owner, &host_hero)
            .template("stone_kronos_echo")
            .slot_index(slot)
            .create()
            .await?;
    }
    Item::factory()
        .for_(Item::owner, &host_hero)
        .template("draught_minor_healing")
        .quantity(3)
        .slot_index(2)
        .create()
        .await?;
    Item::factory()
        .for_(Item::owner, &host_hero)
        .template("draught_minor_healing")
        .quantity(5)
        .in_bank()
        .slot_index(0)
        .create()
        .await?;

    // Host creates an open lobby and auto-joins ready with their character...
    let created = app
        .post("/api/lobbies")
        .acting_as(&host)
        .json(json!({
            "name": "Titan Sanctum Clear",
            "max_players": 4,
            "character_id": host_hero.id,
        }))
        .await;

    created
        .assert_created()
        .assert_json_path("name", "Titan Sanctum Clear")
        .assert_json_path("status", "open")
        .assert_json_path("max_players", 4)
        .assert_json_path("member_count", 1)
        .assert_json_path("members.0.character_id", host_hero.id.to_string())
        .assert_json_path("members.0.is_ready", true);

    let lobby_id: laravel::str::Uuid = created.json()["id"]
        .as_str()
        .expect("lobby id")
        .parse()?;

    // Lobby browser lists the open lobby with accurate member count...
    app.get("/api/lobbies")
        .acting_as(&ally)
        .await
        .assert_ok()
        .assert_json_count(1)
        .assert_json_path("0.id", lobby_id.to_string())
        .assert_json_path("0.member_count", 1);

    // Ally joins (initially not ready)...
    app.post(format!("/api/lobbies/{lobby_id}/members"))
        .acting_as(&ally)
        .json(json!({ "character_id": ally_hero.id }))
        .await
        .assert_created()
        .assert_json_path("member_count", 2)
        .assert_json_path("members.1.is_ready", false);

    // Starting before every member is ready fails with 409...
    app.post(format!("/api/lobbies/{lobby_id}/start"))
        .acting_as(&host)
        .await
        .assert_status(409);

    // Ally readies up...
    app.patch(format!("/api/lobbies/{lobby_id}/members/{}", ally_hero.id))
        .acting_as(&ally)
        .json(json!({ "is_ready": true }))
        .await
        .assert_ok()
        .assert_json_path("members.1.is_ready", true);

    // Host starts and locks the lobby...
    let started = app
        .post(format!("/api/lobbies/{lobby_id}/start"))
        .acting_as(&host)
        .await;

    started
        .assert_ok()
        .assert_json_path("lobby.status", "in_progress")
        .assert_json_path("join_token.lobby_id", lobby_id.to_string())
        .assert_json_path("join_token.character_id", host_hero.id.to_string());
    assert_eq!(started.json()["party"].as_array().unwrap().len(), 2);

    // Both participating characters are locked to this active lobby...
    let reloaded_host_hero = Character::find_or_fail(host_hero.id).await?;
    let reloaded_ally_hero = Character::find_or_fail(ally_hero.id).await?;
    assert_eq!(reloaded_host_hero.active_lobby_id, Some(lobby_id));
    assert_eq!(reloaded_ally_hero.active_lobby_id, Some(lobby_id));

    // Verify host's signed join token using rpg-core directly (as Layer 2 game-server will)...
    let secret = laravel::config()
        .section::<Rpg>()
        .resolved_join_token_secret();
    let now_unix = laravel::now().timestamp().as_second();

    let host_token = started.json()["join_token"]["token"]
        .as_str()
        .expect("host join token")
        .to_owned();
    let host_claims = verify_join_token(&host_token, &secret, now_unix)
        .expect("host join token should verify");
    assert_eq!(host_claims.lobby_id, LobbyId(lobby_id));
    assert_eq!(host_claims.account_id, AccountId(host.id));
    assert_eq!(host_claims.character_id, CharacterId(host_hero.id));
    let loadout = host_claims.loadout.expect("join token carries the signed loadout");
    assert_eq!(loadout.class_id, ClassId::from("spartan_warlord"));
    assert_eq!(loadout.display_name, host_hero.name);
    assert!(
        loadout.gear_modifiers.iter().any(|m| m.stat == StatKind::AttackPower),
        "worn cudgel feeds the loadout"
    );
    assert_eq!(loadout.summoning_items.len(), 1);
    assert_eq!(loadout.summoning_items[0].item_template_id.as_str(), "stone_kronos_echo");
    assert_eq!(loadout.summoning_items[0].quantity, 2, "stones in the bags reach Titan altars");
    assert_eq!(loadout.consumables.len(), 1);
    assert_eq!(loadout.consumables[0].item_template_id.as_str(), "draught_minor_healing");
    assert_eq!(loadout.consumables[0].quantity, 3, "only backpack potions reach the potion belt");

    // Ally fetches a signed join token (also used for reconnects)...
    let ally_token_resp = app
        .post(format!("/api/lobbies/{lobby_id}/join-tokens"))
        .acting_as(&ally)
        .await;
    ally_token_resp
        .assert_ok()
        .assert_json_path("character_id", ally_hero.id.to_string());

    let ally_token = ally_token_resp.json()["token"]
        .as_str()
        .expect("ally join token")
        .to_owned();
    let ally_claims = verify_join_token(&ally_token, &secret, now_unix)
        .expect("ally join token should verify");
    assert_eq!(ally_claims.account_id, AccountId(ally.id));
    assert_eq!(ally_claims.character_id, CharacterId(ally_hero.id));

    // Locked session rejects late joiners (409) and outsiders requesting join tokens (403)...
    app.post(format!("/api/lobbies/{lobby_id}/members"))
        .acting_as(&outsider)
        .json(json!({ "character_id": outsider_hero.id }))
        .await
        .assert_status(409);

    app.post(format!("/api/lobbies/{lobby_id}/join-tokens"))
        .acting_as(&outsider)
        .await
        .assert_forbidden();

    // Closing the lobby releases both characters' active_lobby_id locks...
    app.delete(format!("/api/lobbies/{lobby_id}"))
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_json_path("status", "closed");

    assert_eq!(Character::find_or_fail(host_hero.id).await?.active_lobby_id, None);
    assert_eq!(Character::find_or_fail(ally_hero.id).await?.active_lobby_id, None);

    Ok(())
}

#[laravel::test]
async fn lobby_enforces_capacity_duplicate_class_rules_and_one_character_per_account(
    app: Application,
) -> laravel::Result<()> {
    let host = Account::factory().create().await?;
    let player_two = Account::factory().create().await?;
    let player_three = Account::factory().create().await?;

    let host_spartan = Character::factory()
        .for_(Character::account, &host)
        .class("spartan_warlord")
        .create()
        .await?;
    let host_alt = Character::factory()
        .for_(Character::account, &host)
        .class("magician")
        .create()
        .await?;
    let p2_spartan = Character::factory()
        .for_(Character::account, &player_two)
        .class("spartan_warlord")
        .create()
        .await?;
    let p2_cleric = Character::factory()
        .for_(Character::account, &player_two)
        .class("cleric")
        .create()
        .await?;
    let p3_assassin = Character::factory()
        .for_(Character::account, &player_three)
        .class("assassin")
        .create()
        .await?;

    let created = app
        .post("/api/lobbies")
        .acting_as(&host)
        .json(json!({
            "name": "No Dupes 2p",
            "max_players": 2,
            "allow_duplicate_classes": false,
            "character_id": host_spartan.id,
        }))
        .await;
    created.assert_created();
    let lobby_id = created.json()["id"].as_str().unwrap().to_owned();

    // Same account cannot add a second character...
    app.post(format!("/api/lobbies/{lobby_id}/members"))
        .acting_as(&host)
        .json(json!({ "character_id": host_alt.id }))
        .await
        .assert_status(409);

    // Duplicate class rejected when allow_duplicate_classes = false...
    app.post(format!("/api/lobbies/{lobby_id}/members"))
        .acting_as(&player_two)
        .json(json!({ "character_id": p2_spartan.id }))
        .await
        .assert_status(409);

    // Different class succeeds, filling the 2-player lobby...
    app.post(format!("/api/lobbies/{lobby_id}/members"))
        .acting_as(&player_two)
        .json(json!({ "character_id": p2_cleric.id }))
        .await
        .assert_created()
        .assert_json_path("member_count", 2);

    // Third player blocked by max_players = 2...
    app.post(format!("/api/lobbies/{lobby_id}/members"))
        .acting_as(&player_three)
        .json(json!({ "character_id": p3_assassin.id }))
        .await
        .assert_status(409);

    Ok(())
}

#[laravel::test]
async fn lobby_authorization_protects_host_actions_and_supports_leave_and_kick(
    app: Application,
) -> laravel::Result<()> {
    let host = Account::factory().create().await?;
    let ally = Account::factory().create().await?;
    let other = Account::factory().create().await?;

    let host_char = Character::factory()
        .for_(Character::account, &host)
        .create()
        .await?;
    let ally_char = Character::factory()
        .for_(Character::account, &ally)
        .create()
        .await?;

    let created = app
        .post("/api/lobbies")
        .acting_as(&host)
        .json(json!({
            "name": "Host Controlled",
            "character_id": host_char.id,
        }))
        .await;
    created.assert_created();
    let lobby_id = created.json()["id"].as_str().unwrap().to_owned();

    app.post(format!("/api/lobbies/{lobby_id}/members"))
        .acting_as(&ally)
        .json(json!({ "character_id": ally_char.id }))
        .await
        .assert_created();

    // Non-host cannot start or close the lobby...
    app.post(format!("/api/lobbies/{lobby_id}/start"))
        .acting_as(&ally)
        .await
        .assert_forbidden();

    app.delete(format!("/api/lobbies/{lobby_id}"))
        .acting_as(&ally)
        .await
        .assert_forbidden();

    // Unrelated player cannot remove ally...
    app.delete(format!("/api/lobbies/{lobby_id}/members/{}", ally_char.id))
        .acting_as(&other)
        .await
        .assert_forbidden();

    // Host can kick ally from an open lobby...
    app.delete(format!("/api/lobbies/{lobby_id}/members/{}", ally_char.id))
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_json_path("member_count", 1);

    // Ally can rejoin and leave on their own...
    app.post(format!("/api/lobbies/{lobby_id}/members"))
        .acting_as(&ally)
        .json(json!({ "character_id": ally_char.id }))
        .await
        .assert_created();

    app.delete(format!("/api/lobbies/{lobby_id}/members/{}", ally_char.id))
        .acting_as(&ally)
        .await
        .assert_ok()
        .assert_json_path("member_count", 1);

    Ok(())
}

async fn locked_lobby() -> laravel::Result<(Account, Lobby, Character)> {
    let host = Account::factory().create().await?;
    let lobby = Lobby::factory().in_progress().for_(Lobby::host, &host).create().await?;
    let hero = create!(Character::factory() { account: &host, active_lobby_id: Some(lobby.id) }).await?;
    lobby
        .members()
        .attach((&hero, joined!(LobbyMember { is_ready: true })))
        .await?;
    Ok((host, lobby, hero))
}

async fn room_report(app: &Application, lobby: &Lobby, ended: bool) -> laravel::testing::TestResponse {
    room_heartbeat(app, lobby, ended, Vec::new()).await
}

async fn room_heartbeat(
    app: &Application,
    lobby: &Lobby,
    ended: bool,
    synced: Vec<SyncCursor>,
) -> laravel::testing::TestResponse {
    let secret = laravel::config().section::<Rpg>().resolved_join_token_secret();
    let report = RoomReport {
        lobby_id: LobbyId(lobby.id),
        players: 1,
        ended,
        issued_at: laravel::now().timestamp().as_second(),
        synced,
    };
    let (body, signature) = sign_room_report(&report, &secret).expect("report signs");
    app.post("/api/game-server/rooms")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &signature)
        .body(String::from_utf8(body).expect("json is utf-8"))
        .await
}

#[laravel::test]
async fn closing_a_lobby_mid_match_waits_for_its_room_to_end(app: Application) -> laravel::Result<()> {
    let (host, lobby, hero) = locked_lobby().await?;
    room_report(&app, &lobby, false).await.assert_ok().assert_json_path("close", false);

    // The room is live: the heroes stay locked while it winds down and banks their last loot.
    app.delete(format!("/api/lobbies/{}", lobby.id))
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_json_path("status", "in_progress")
        .assert_json_path("closing", true);
    assert_eq!(Character::find_or_fail(hero.id).await?.active_lobby_id, Some(lobby.id));
    app.post(format!("/api/lobbies/{}/join-tokens", lobby.id))
        .acting_as(&host)
        .await
        .assert_status(409);

    room_report(&app, &lobby, false).await.assert_ok().assert_json_path("close", true);
    room_report(&app, &lobby, true).await.assert_ok();

    app.get(format!("/api/lobbies/{}", lobby.id))
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_json_path("status", "closed")
        .assert_json_path("closing", false);
    assert_eq!(Character::find_or_fail(hero.id).await?.active_lobby_id, None);

    Ok(())
}

#[laravel::test]
async fn a_close_stuck_on_a_room_that_went_silent_finishes_on_its_own(app: Application) -> laravel::Result<()> {
    let (host, lobby, hero) = locked_lobby().await?;
    room_report(&app, &lobby, false).await.assert_ok();
    app.delete(format!("/api/lobbies/{}", lobby.id))
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_json_path("closing", true);

    // A slow control plane is not a dead room: the close keeps waiting.
    app.travel(40.seconds());
    app.get("/api/characters").acting_as(&host).await.assert_ok();
    assert_eq!(Character::find_or_fail(hero.id).await?.active_lobby_id, Some(lobby.id));

    // The game server died before sending `ended`: the next request from anyone releases the heroes.
    app.travel(30.seconds());
    let stranger = Account::factory().create().await?;
    app.get("/api/characters").acting_as(&stranger).await.assert_ok();
    assert_eq!(Character::find_or_fail(hero.id).await?.active_lobby_id, None);
    app.get(format!("/api/lobbies/{}", lobby.id))
        .acting_as(&host)
        .await
        .assert_json_path("status", "closed")
        .assert_json_path("closing", false);

    Ok(())
}

#[laravel::test]
async fn a_silent_room_does_not_keep_a_lobby_from_closing(app: Application) -> laravel::Result<()> {
    let (host, lobby, hero) = locked_lobby().await?;
    room_report(&app, &lobby, false).await.assert_ok();
    app.travel(70.seconds());

    app.delete(format!("/api/lobbies/{}", lobby.id))
        .acting_as(&host)
        .await
        .assert_ok()
        .assert_json_path("status", "closed");
    assert_eq!(Character::find_or_fail(hero.id).await?.active_lobby_id, None);

    // A room still running for a closed lobby is told to stop.
    room_report(&app, &lobby, false).await.assert_ok().assert_json_path("close", true);

    let forged = sign_room_report(
        &RoomReport {
            lobby_id: LobbyId(lobby.id),
            players: 1,
            ended: true,
            issued_at: laravel::now().timestamp().as_second(),
            synced: Vec::new(),
        },
        b"wrong-secret",
    )
    .expect("report signs");
    app.post("/api/game-server/rooms")
        .header("content-type", "application/json")
        .header(LOOT_CHECKPOINT_SIGNATURE_HEADER, &forged.1)
        .body(String::from_utf8(forged.0).expect("json is utf-8"))
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn town_actions_mid_match_reach_the_room_through_its_heartbeat(app: Application) -> laravel::Result<()> {
    let (host, lobby, hero) = locked_lobby().await?;
    let cursor = |through: i64| {
        vec![SyncCursor {
            character_id: CharacterId(hero.id),
            through,
        }]
    };

    // Nothing yet: the room is up to date.
    room_heartbeat(&app, &lobby, false, cursor(0))
        .await
        .assert_ok()
        .assert_json_path("changes", json!([]));

    app.post(format!("/api/characters/{}/quests", hero.id))
        .acting_as(&host)
        .json(json!({ "quest_id": "q_the_black_road" }))
        .await
        .assert_created();

    let reply = room_heartbeat(&app, &lobby, false, cursor(0)).await;
    reply.assert_ok();
    let changes = reply.json()["changes"].clone();
    assert_eq!(changes.as_array().map(Vec::len), Some(1), "{changes}");
    assert_eq!(changes[0]["character_id"], json!(hero.id.to_string()));
    assert_eq!(changes[0]["change"]["type"], "quests");
    let seq = changes[0]["seq"].as_i64().expect("seq");

    // Past the cursor, or for a hero the room never reported, nothing is sent again.
    room_heartbeat(&app, &lobby, false, cursor(seq))
        .await
        .assert_json_path("changes", json!([]));
    room_heartbeat(&app, &lobby, false, Vec::new())
        .await
        .assert_json_path("changes", json!([]));

    // A fresh join ticket already holds the quest, so the room starts after that change.
    let token = app
        .post(format!("/api/lobbies/{}/join-tokens", lobby.id))
        .acting_as(&host)
        .await;
    token.assert_ok();
    let secret = laravel::config().section::<Rpg>().resolved_join_token_secret();
    let claims = verify_join_token(
        token.json()["token"].as_str().unwrap_or_default(),
        &secret,
        laravel::now().timestamp().as_second(),
    )
    .expect("join token verifies");
    let loadout = claims.loadout.expect("loadout");
    assert_eq!(loadout.sync_head, seq);
    assert_eq!(loadout.quests.len(), 1);

    Ok(())
}
