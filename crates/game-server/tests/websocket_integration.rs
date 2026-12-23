use std::net::SocketAddr;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use futures_util::{SinkExt, StreamExt};
use game_server::config::ServerConfig;
use game_server::start_server;
use rpg_core::ids::{AccountId, CharacterId, ClassId, EntityId, ItemTemplateId, LobbyId};
use rpg_core::protocol::{
    sign_join_token, CharacterLoadout, ClientIntent, ClientMessage, CombatEvent, EntityKind, ItemCount,
    JoinTokenClaims, ServerMessage, Vec2,
};
use rpg_core::stats::{ModifierOp, PrimaryStats, StatKind, StatModifier};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tokio_tungstenite::{connect_async, MaybeTlsStream, WebSocketStream};

type WsClient = WebSocketStream<MaybeTlsStream<TcpStream>>;

async fn spawn_test_server() -> SocketAddr {
    spawn_test_server_with(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_rate_hz: 60, // Faster tick in tests for snappy integration assertions
        ..ServerConfig::default()
    })
    .await
}

async fn spawn_test_server_with(config: ServerConfig) -> SocketAddr {
    let (listener, router, _rooms) = start_server(config).await.expect("server should start");
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, router).await;
    });
    addr
}

async fn recv_json(ws: &mut WsClient) -> ServerMessage {
    let frame = tokio::time::timeout(Duration::from_secs(3), ws.next())
        .await
        .expect("timed out waiting for server frame")
        .expect("stream ended unexpectedly")
        .expect("ws read error");
    match frame {
        WsMessage::Text(txt) => serde_json::from_str(&txt).expect("valid JSON ServerMessage"),
        other => panic!("expected Text JSON frame, got {other:?}"),
    }
}

async fn recv_msgpack(ws: &mut WsClient) -> ServerMessage {
    let frame = tokio::time::timeout(Duration::from_secs(3), ws.next())
        .await
        .expect("timed out waiting for binary frame")
        .expect("stream ended unexpectedly")
        .expect("ws read error");
    match frame {
        WsMessage::Binary(bytes) => {
            rmp_serde::from_slice(&bytes).expect("valid MessagePack ServerMessage")
        }
        other => panic!("expected Binary MessagePack frame, got {other:?}"),
    }
}

async fn send_json(ws: &mut WsClient, msg: &ClientMessage) {
    let text = serde_json::to_string(msg).unwrap();
    ws.send(WsMessage::Text(text.into())).await.unwrap();
}

async fn send_msgpack(ws: &mut WsClient, msg: &ClientMessage) {
    let bytes = rmp_serde::to_vec_named(msg).unwrap();
    ws.send(WsMessage::Binary(bytes.into())).await.unwrap();
}

#[tokio::test]
async fn json_client_can_walk_attack_dummy_and_ping() {
    let addr = spawn_test_server().await;
    let url = format!("ws://{addr}/ws");
    let (mut ws, _) = connect_async(&url).await.expect("ws connect");

    send_json(
        &mut ws,
        &ClientMessage::Hello {
            display_name: "Leonidas".into(),
            class_id: ClassId::from("spartan_warlord"),
            level: Some(15),
            room_id: None,
            join_token: None,
        },
    )
    .await;

    let (hero_id, dummy_id) = match recv_json(&mut ws).await {
        ServerMessage::Welcome {
            your_entity_id,
            tick_rate_hz,
            zone_id,
            entities,
            ..
        } => {
            assert_eq!(tick_rate_hz, 60);
            assert_eq!(zone_id.as_str(), "ashen_road");
            let monster_rigs: Vec<&str> = entities
                .iter()
                .filter_map(|e| match &e.kind {
                    EntityKind::Enemy { visual_rig_id, .. } => Some(visual_rig_id.as_str()),
                    _ => None,
                })
                .collect();
            for rig in ["rig_cap_stalker", "rig_gillblade", "rig_cathedral_morel"] {
                assert!(monster_rigs.contains(&rig), "{rig} arrives in Welcome");
            }
            let dummy = entities
                .iter()
                .find(|e| matches!(e.kind, EntityKind::TrainingDummy))
                .expect("sandbox room should include a TrainingDummy");
            (your_entity_id, dummy.id)
        }
        other => panic!("expected Welcome as first message, got {other:?}"),
    };

    // Click-to-move first
    send_json(
        &mut ws,
        &ClientMessage::Intent {
            intent: ClientIntent::MoveTo {
                pos: Vec2::new(2.0, 0.0),
            },
        },
    )
    .await;

    let mut moved = false;
    for _ in 0..40 {
        if let ServerMessage::Snapshot(snap) = recv_json(&mut ws).await
            && let Some(me) = snap.entities.iter().find(|e| e.id == hero_id)
            && me.pos.x > 0.5
        {
            moved = true;
            break;
        }
    }
    assert!(moved, "hero should move toward MoveTo destination");

    // Attack the training dummy
    send_json(
        &mut ws,
        &ClientMessage::Intent {
            intent: ClientIntent::AttackEntity { target: dummy_id },
        },
    )
    .await;

    let mut saw_damage = false;
    let mut dummy_hp_dropped = false;
    let mut hero_gained_rage = false;
    for _ in 0..120 {
        if let ServerMessage::Snapshot(snap) = recv_json(&mut ws).await {
            for ev in &snap.events {
                if let CombatEvent::DamageDealt {
                    source,
                    target,
                    amount,
                    ..
                } = ev
                    && *source == hero_id
                    && *target == dummy_id
                    && *amount > 0.0
                {
                    saw_damage = true;
                }
            }
            if let Some(dummy) = snap.entities.iter().find(|e| e.id == dummy_id)
                && dummy.hp < dummy.max_hp
            {
                dummy_hp_dropped = true;
            }
            if let Some(me) = snap.entities.iter().find(|e| e.id == hero_id)
                && me.resource > 0.0
            {
                hero_gained_rage = true;
            }
            if saw_damage && dummy_hp_dropped && hero_gained_rage {
                break;
            }
        }
    }
    assert!(saw_damage, "expected DamageDealt event against dummy");
    assert!(dummy_hp_dropped, "expected dummy HP to drop");
    assert!(hero_gained_rage, "expected Spartan Warlord to build Rage on hit");

    // Ping/Pong round-trip
    send_json(
        &mut ws,
        &ClientMessage::Ping {
            client_time_ms: 123456,
        },
    )
    .await;

    let mut saw_pong = false;
    for _ in 0..30 {
        if let ServerMessage::Pong {
            client_time_ms,
            server_tick,
        } = recv_json(&mut ws).await
        {
            assert_eq!(client_time_ms, 123456);
            assert!(server_tick > 0);
            saw_pong = true;
            break;
        }
    }
    assert!(saw_pong, "expected Pong response");
}

#[tokio::test]
async fn mixed_json_and_messagepack_clients_sync_spawn_and_despawn() {
    let addr = spawn_test_server().await;
    let url = format!("ws://{addr}/ws");
    // Without a join token a hero may only enter the shared sandbox, never someone's lobby room.
    let (mut ws_intruder, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws_intruder,
        &ClientMessage::Hello {
            display_name: "Intruder".into(),
            class_id: ClassId::from("cleric"),
            level: Some(1),
            room_id: Some(LobbyId::new_v4()),
            join_token: None,
        },
    )
    .await;
    match recv_json(&mut ws_intruder).await {
        ServerMessage::Error { code, .. } => assert_eq!(code, "missing_join_token"),
        other => panic!("a tokenless hero must not enter a lobby room, got {other:?}"),
    }

    // Client A joins over JSON
    let (mut ws_a, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws_a,
        &ClientMessage::Hello {
            display_name: "ClericA".into(),
            class_id: ClassId::from("cleric"),
            level: Some(1),
            room_id: None,
            join_token: None,
        },
    )
    .await;
    assert!(matches!(recv_json(&mut ws_a).await, ServerMessage::Welcome { .. }));

    // Client B joins the same room over MessagePack Binary!
    let (mut ws_b, _) = connect_async(&url).await.unwrap();
    send_msgpack(
        &mut ws_b,
        &ClientMessage::Hello {
            display_name: "MageB".into(),
            class_id: ClassId::from("magician"),
            level: Some(1),
            room_id: None,
            join_token: None,
        },
    )
    .await;

    let b_entity_id: EntityId = match recv_msgpack(&mut ws_b).await {
        ServerMessage::Welcome {
            your_entity_id,
            entities,
            ..
        } => {
            // Dummy + Client A + Client B (+ the zone's monsters)
            let non_monsters = entities
                .iter()
                .filter(|e| !matches!(e.kind, EntityKind::Enemy { .. }))
                .count();
            assert_eq!(non_monsters, 3);
            your_entity_id
        }
        other => panic!("expected MessagePack Welcome, got {other:?}"),
    };

    // Client B also receives binary Snapshots
    assert!(matches!(
        recv_msgpack(&mut ws_b).await,
        ServerMessage::Snapshot(_)
    ));

    // Client A observes EntitySpawned for Client B
    let mut saw_spawn = false;
    for _ in 0..30 {
        if let ServerMessage::EntitySpawned { entity } = recv_json(&mut ws_a).await
            && entity.id == b_entity_id
            && entity.display_name == "MageB"
        {
            saw_spawn = true;
            break;
        }
    }
    assert!(saw_spawn, "Client A should receive EntitySpawned for Client B");

    // Client B disconnects -> Client A observes EntityDespawned
    let _ = ws_b.close(None).await;
    drop(ws_b);

    let mut saw_despawn = false;
    for _ in 0..40 {
        if let ServerMessage::EntityDespawned { entity_id } = recv_json(&mut ws_a).await
            && entity_id == b_entity_id
        {
            saw_despawn = true;
            break;
        }
    }
    assert!(
        saw_despawn,
        "Client A should receive EntityDespawned when Client B leaves"
    );
}

#[tokio::test]
async fn rejects_unknown_class_and_exposes_health_and_rooms_http() {
    let addr = spawn_test_server().await;
    let url = format!("ws://{addr}/ws");

    let (mut ws, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws,
        &ClientMessage::Hello {
            display_name: "Hacker".into(),
            class_id: ClassId::from("nonexistent_class"),
            level: Some(1),
            room_id: None,
            join_token: None,
        },
    )
    .await;

    match recv_json(&mut ws).await {
        ServerMessage::Error { code, .. } => assert_eq!(code, "unknown_class"),
        other => panic!("expected unknown_class error, got {other:?}"),
    }

    // Check HTTP /health over raw TCP (zero extra test dependencies)
    let mut stream = TcpStream::connect(addr).await.unwrap();
    stream
        .write_all(b"GET /health HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
        .await
        .unwrap();
    let mut response = String::new();
    stream.read_to_string(&mut response).await.unwrap();
    assert!(response.starts_with("HTTP/1.1 200 OK"));
    let body = response.split("\r\n\r\n").nth(1).unwrap();
    let json: serde_json::Value = serde_json::from_str(body).unwrap();
    assert_eq!(json["status"], "ok");
    assert_eq!(json["classes_loaded"], 6);
    assert_eq!(json["active_rooms"], 1);
}

#[tokio::test]
async fn verifies_signed_join_tokens_and_enforces_lobby_room_routing() {
    let secret = b"integration-test-shared-secret".to_vec();
    let addr = spawn_test_server_with(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_rate_hz: 60,
        join_token_secret: secret.clone(),
        require_join_token: true,
        ..ServerConfig::default()
    })
    .await;
    let url = format!("ws://{addr}/ws");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let lobby_id = LobbyId::new_v4();

    // 1. Missing token is rejected when require_join_token is enabled.
    let (mut ws_missing, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws_missing,
        &ClientMessage::Hello {
            display_name: "Guest".into(),
            class_id: ClassId::from("spartan_warlord"),
            level: Some(1),
            room_id: None,
            join_token: None,
        },
    )
    .await;
    match recv_json(&mut ws_missing).await {
        ServerMessage::Error { code, .. } => assert_eq!(code, "missing_join_token"),
        other => panic!("expected missing_join_token error, got {other:?}"),
    }

    // 2. Forged signature is rejected.
    let forged = sign_join_token(
        &JoinTokenClaims {
            lobby_id,
            account_id: AccountId::new_v4(),
            character_id: CharacterId::new_v4(),
            game_server_addr: url.clone(),
            issued_at: now,
            expires_at: now + 300,
            token_id: uuid::Uuid::new_v4(),
            loadout: None,
            lobby_config: None,
        },
        b"wrong-secret",
    )
    .unwrap();
    let (mut ws_forged, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws_forged,
        &ClientMessage::Hello {
            display_name: "Forger".into(),
            class_id: ClassId::from("assassin"),
            level: Some(1),
            room_id: None,
            join_token: Some(forged),
        },
    )
    .await;
    match recv_json(&mut ws_forged).await {
        ServerMessage::Error { code, .. } => assert_eq!(code, "invalid_join_token"),
        other => panic!("expected invalid_join_token error, got {other:?}"),
    }

    // 3. Expired token is rejected with join_token_expired.
    let expired = sign_join_token(
        &JoinTokenClaims {
            lobby_id,
            account_id: AccountId::new_v4(),
            character_id: CharacterId::new_v4(),
            game_server_addr: url.clone(),
            issued_at: now - 600,
            expires_at: now - 10,
            token_id: uuid::Uuid::new_v4(),
            loadout: None,
            lobby_config: None,
        },
        &secret,
    )
    .unwrap();
    let (mut ws_expired, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws_expired,
        &ClientMessage::Hello {
            display_name: "LatePlayer".into(),
            class_id: ClassId::from("cleric"),
            level: Some(1),
            room_id: None,
            join_token: Some(expired),
        },
    )
    .await;
    match recv_json(&mut ws_expired).await {
        ServerMessage::Error { code, .. } => assert_eq!(code, "join_token_expired"),
        other => panic!("expected join_token_expired error, got {other:?}"),
    }

    // 4. Valid token with mismatched explicit room_id is rejected.
    let valid_token = sign_join_token(
        &JoinTokenClaims {
            lobby_id,
            account_id: AccountId::new_v4(),
            character_id: CharacterId::new_v4(),
            game_server_addr: url.clone(),
            issued_at: now,
            expires_at: now + 300,
            token_id: uuid::Uuid::new_v4(),
            loadout: Some(CharacterLoadout {
                display_name: "Persisted Hero".into(),
                class_id: ClassId::from("cleric"),
                level: 1,
                xp: 0,
                sync_head: 0,
                allocated: PrimaryStats::default(),
                unlocked_waypoints: Vec::new(),
                quests: Vec::new(),
                summoning_items: Vec::new(),
                consumables: vec![ItemCount {
                    item_template_id: ItemTemplateId::from("draught_minor_healing"),
                    quantity: 2,
                }],
                gear_modifiers: vec![StatModifier {
                    stat: StatKind::MaxHp,
                    op: ModifierOp::Flat,
                    value: 500.0,
                }],
            }),
            lobby_config: None,
        },
        &secret,
    )
    .unwrap();
    let (mut ws_mismatch, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws_mismatch,
        &ClientMessage::Hello {
            display_name: "WrongRoom".into(),
            class_id: ClassId::from("magician"),
            level: Some(1),
            room_id: Some(LobbyId::new_v4()),
            join_token: Some(valid_token.clone()),
        },
    )
    .await;
    match recv_json(&mut ws_mismatch).await {
        ServerMessage::Error { code, .. } => assert_eq!(code, "room_mismatch"),
        other => panic!("expected room_mismatch error, got {other:?}"),
    }

    // 5. Valid token routes player directly into the signed lobby room.
    let (mut ws_ok, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws_ok,
        &ClientMessage::Hello {
            display_name: "AuthorizedHero".into(),
            class_id: ClassId::from("spartan_warlord"),
            level: Some(10),
            room_id: None,
            join_token: Some(valid_token.clone()),
        },
    )
    .await;
    let plain_token = sign_join_token(
        &JoinTokenClaims {
            lobby_id,
            account_id: AccountId::new_v4(),
            character_id: CharacterId::new_v4(),
            game_server_addr: url.clone(),
            issued_at: now,
            expires_at: now + 300,
            token_id: uuid::Uuid::new_v4(),
            loadout: Some(CharacterLoadout {
                display_name: "Plain".into(),
                class_id: ClassId::from("cleric"),
                level: 1,
                xp: 0,
                sync_head: 0,
                allocated: PrimaryStats::default(),
                unlocked_waypoints: Vec::new(),
                quests: Vec::new(),
                summoning_items: Vec::new(),
                consumables: Vec::new(),
                gear_modifiers: Vec::new(),
            }),
            lobby_config: None,
        },
        &secret,
    )
    .unwrap();
    let (mut ws_plain, _) = connect_async(&url).await.unwrap();
    let plain_cleric_hp = {
        send_json(
            &mut ws_plain,
            &ClientMessage::Hello {
                display_name: "Ignored".into(),
                class_id: ClassId::from("assassin"),
                level: Some(1),
                room_id: None,
                join_token: Some(plain_token),
            },
        )
        .await;
        match recv_json(&mut ws_plain).await {
            ServerMessage::Welcome { your_entity_id, entities, .. } => {
                entities.iter().find(|e| e.id == your_entity_id).unwrap().max_hp
            }
            other => panic!("expected Welcome for plain cleric, got {other:?}"),
        }
    };
    match recv_json(&mut ws_ok).await {
        ServerMessage::Welcome {
            room_id,
            your_entity_id,
            entities,
            ..
        } => {
            assert_eq!(room_id, lobby_id);
            assert!(your_entity_id.0 > 0);
            // The signed loadout wins over the client's Hello (spartan level 10).
            let me = entities.iter().find(|e| e.id == your_entity_id).unwrap();
            assert_eq!(me.display_name, "Persisted Hero");
            assert!((me.max_hp - plain_cleric_hp - 500.0).abs() < 1.0, "gear max_hp applied");
            let belt: Vec<_> = me
                .consumables
                .iter()
                .map(|c| (c.item_template_id.as_str(), c.quantity))
                .collect();
            assert_eq!(belt, [("draught_minor_healing", Some(2))], "potion belt from the loadout");
        }
        other => panic!("expected Welcome in signed lobby room, got {other:?}"),
    }

    // 6. A join token opens the room once: replaying it would reload the loadout's potions.
    let (mut ws_replay, _) = connect_async(&url).await.unwrap();
    send_json(
        &mut ws_replay,
        &ClientMessage::Hello {
            display_name: "Replay".into(),
            class_id: ClassId::from("cleric"),
            level: Some(1),
            room_id: None,
            join_token: Some(valid_token),
        },
    )
    .await;
    match recv_json(&mut ws_replay).await {
        ServerMessage::Error { code, .. } => assert_eq!(code, "stale_join_token"),
        other => panic!("a replayed join token must be refused, got {other:?}"),
    }
}

#[tokio::test]
async fn magician_casts_frost_nova_over_json_and_sees_cast_resolve_and_chill() {
    let addr = spawn_test_server().await;
    let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.expect("ws connect");
    send_json(
        &mut ws,
        &ClientMessage::Hello {
            display_name: "Merlin".into(),
            class_id: ClassId::from("magician"),
            level: Some(1),
            room_id: None,
            join_token: None,
        },
    )
    .await;

    let (hero_id, dummy_id) = match recv_json(&mut ws).await {
        ServerMessage::Welcome { your_entity_id, entities, .. } => {
            let me = entities.iter().find(|e| e.id == your_entity_id).unwrap();
            assert_eq!(me.abilities[0].ability_id.as_str(), "magician_frost_nova");
            assert_eq!(me.abilities[0].vfx_id, "vfx_frost_nova");
            let dummy = entities
                .iter()
                .find(|e| matches!(e.kind, EntityKind::TrainingDummy))
                .unwrap();
            (your_entity_id, dummy.id)
        }
        other => panic!("expected Welcome, got {other:?}"),
    };

    send_json(
        &mut ws,
        &ClientMessage::Intent {
            intent: ClientIntent::CastAbility {
                slot: rpg_core::abilities::HotkeySlot::Q,
                target: rpg_core::protocol::CastTarget::Entity { entity_id: dummy_id },
            },
        },
    )
    .await;

    let (mut started, mut resolved, mut chilled, mut on_cooldown) = (false, false, false, false);
    for _ in 0..60 {
        if let ServerMessage::Snapshot(snap) = recv_json(&mut ws).await {
            for ev in &snap.events {
                match ev {
                    CombatEvent::AbilityCastStarted { caster, .. } if *caster == hero_id => started = true,
                    CombatEvent::AbilityResolved { caster, targets, .. } if *caster == hero_id => {
                        resolved = targets.contains(&dummy_id);
                    }
                    _ => {}
                }
            }
            if let Some(d) = snap.entities.iter().find(|e| e.id == dummy_id) {
                chilled |= d.active_statuses.iter().any(|s| s.status_id.as_str() == "chilled");
            }
            if let Some(me) = snap.entities.iter().find(|e| e.id == hero_id) {
                on_cooldown |= !me.cooldowns.is_empty();
            }
            if started && resolved && chilled && on_cooldown {
                break;
            }
        }
    }
    assert!(started && resolved, "cast should start and resolve on the dummy");
    assert!(chilled, "dummy snapshot should carry the Chilled status");
    assert!(on_cooldown, "hero snapshot should report the Q cooldown");
}

#[tokio::test]
async fn lobby_rooms_enforce_the_signed_lobby_config() {
    let secret = b"lobby-config-secret".to_vec();
    let addr = spawn_test_server_with(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        tick_rate_hz: 60,
        join_token_secret: secret.clone(),
        require_join_token: true,
        ..ServerConfig::default()
    })
    .await;
    let url = format!("ws://{addr}/ws");
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let lobby_id = LobbyId::new_v4();
    let solo = rpg_core::world::LobbyConfig {
        max_players: 1,
        ..Default::default()
    };
    let token = |name: &str| {
        sign_join_token(
            &JoinTokenClaims {
                lobby_id,
                account_id: AccountId::new_v4(),
                character_id: CharacterId::new_v4(),
                game_server_addr: url.clone(),
                issued_at: now,
                expires_at: now + 300,
                token_id: uuid::Uuid::new_v4(),
                loadout: Some(CharacterLoadout {
                    display_name: name.into(),
                    class_id: ClassId::from("cleric"),
                    level: 1,
                    xp: 0,
                    sync_head: 0,
                    allocated: PrimaryStats::default(),
                    unlocked_waypoints: Vec::new(),
                    quests: Vec::new(),
                    summoning_items: Vec::new(),
                    consumables: Vec::new(),
                    gear_modifiers: Vec::new(),
                }),
                lobby_config: Some(solo.clone()),
            },
            &secret,
        )
        .unwrap()
    };

    let crasher_token = token("Crasher");
    let mut joined = Vec::new();
    let mut sockets = Vec::new();
    for (name, join_token) in [("Solo", token("Solo")), ("Crasher", crasher_token.clone())] {
        let (mut ws, _) = connect_async(&url).await.unwrap();
        send_json(
            &mut ws,
            &ClientMessage::Hello {
                display_name: name.into(),
                class_id: ClassId::from("cleric"),
                level: Some(1),
                room_id: None,
                join_token: Some(join_token),
            },
        )
        .await;
        joined.push(recv_json(&mut ws).await);
        sockets.push(ws);
    }
    assert!(matches!(joined[0], ServerMessage::Welcome { .. }), "{:?}", joined[0]);
    match &joined[1] {
        ServerMessage::Error { code, .. } => assert_eq!(code, "room_full"),
        other => panic!("a 1-player lobby must refuse a second hero, got {other:?}"),
    }

    // A refused entry does not spend the token: once the seat frees up it still works.
    let mut solo = sockets.remove(0);
    solo.close(None).await.unwrap();
    let mut welcomed = false;
    for _ in 0..20 {
        tokio::time::sleep(Duration::from_millis(100)).await;
        let (mut ws, _) = connect_async(&url).await.unwrap();
        send_json(
            &mut ws,
            &ClientMessage::Hello {
                display_name: "Crasher".into(),
                class_id: ClassId::from("cleric"),
                level: Some(1),
                room_id: None,
                join_token: Some(crasher_token.clone()),
            },
        )
        .await;
        match recv_json(&mut ws).await {
            ServerMessage::Welcome { .. } => {
                welcomed = true;
                break;
            }
            ServerMessage::Error { code, .. } if code == "room_full" => continue,
            other => panic!("the refused token should still open the room, got {other:?}"),
        }
    }
    assert!(welcomed, "the seat never freed up");
}

#[tokio::test]
async fn travelling_by_waypoint_resends_welcome_for_the_new_zone() {
    let addr = spawn_test_server().await;
    let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.expect("ws connect");
    send_json(
        &mut ws,
        &ClientMessage::Hello {
            display_name: "Wanderer".into(),
            class_id: ClassId::from("assassin"),
            level: Some(5),
            room_id: None,
            join_token: None,
        },
    )
    .await;
    let hero_id = match recv_json(&mut ws).await {
        ServerMessage::Welcome { your_entity_id, zone_id, waypoint, .. } => {
            assert_eq!(zone_id.as_str(), "ashen_road");
            let stone = waypoint.expect("the Ashen Road has a waypoint stone");
            let destinations: Vec<&str> = stone.destinations.iter().map(|d| d.zone_id.as_str()).collect();
            assert_eq!(destinations, ["sanctuary_town", "cinderwood"]);
            your_entity_id
        }
        other => panic!("expected Welcome, got {other:?}"),
    };

    let travel = |zone: &str| ClientMessage::Intent {
        intent: ClientIntent::TravelWaypoint { destination_zone: zone.into() },
    };
    send_json(&mut ws, &travel("titan_sanctum")).await;
    let mut refused = false;
    for _ in 0..40 {
        if let ServerMessage::Error { code, .. } = recv_json(&mut ws).await {
            assert_eq!(code, "waypoint_not_reachable");
            refused = true;
            break;
        }
    }
    assert!(refused, "undiscovered waypoints are refused");

    send_json(&mut ws, &travel("sanctuary_town")).await;
    let mut welcomed = false;
    let mut announced = false;
    for _ in 0..60 {
        match recv_json(&mut ws).await {
            ServerMessage::Welcome { your_entity_id, zone_id, entities, waypoint, .. } => {
                assert_eq!(your_entity_id, hero_id);
                assert_eq!(zone_id.as_str(), "sanctuary_town");
                assert!(!entities.iter().any(|e| matches!(e.kind, EntityKind::Enemy { .. })));
                assert!(waypoint.is_some());
                welcomed = true;
            }
            ServerMessage::Snapshot(snap)
                if welcomed
                    && snap.events.iter().any(|e| matches!(e, CombatEvent::ZoneTravelled { .. })) =>
            {
                announced = true;
                break;
            }
            _ => {}
        }
    }
    assert!(welcomed && announced, "the party reloads the town and hears about the trip");
}

#[tokio::test]
async fn a_flooding_client_is_told_and_disconnected() {
    let addr = spawn_test_server().await;
    let (mut ws, _) = connect_async(format!("ws://{addr}/ws")).await.expect("ws connect");
    send_json(
        &mut ws,
        &ClientMessage::Hello {
            display_name: "Spammer".into(),
            class_id: ClassId::from("assassin"),
            level: Some(5),
            room_id: None,
            join_token: None,
        },
    )
    .await;
    assert!(matches!(recv_json(&mut ws).await, ServerMessage::Welcome { .. }));

    // Thousands of intents with no pause: far past the 20/s budget.
    let stop = ClientMessage::Intent { intent: ClientIntent::Stop };
    for _ in 0..2000 {
        if ws.send(WsMessage::Text(serde_json::to_string(&stop).unwrap().into())).await.is_err() {
            break;
        }
    }

    let (mut told, mut closed) = (false, false);
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while let Ok(frame) = tokio::time::timeout_at(deadline, ws.next()).await {
        match frame {
            Some(Ok(WsMessage::Text(txt))) => {
                if let Ok(ServerMessage::Error { code, .. }) = serde_json::from_str(&txt) {
                    told |= code == "rate_limited";
                }
            }
            Some(Ok(WsMessage::Close(_)) | Err(_)) | None => {
                closed = true;
                break;
            }
            Some(Ok(_)) => {}
        }
    }
    assert!(told, "the client learns why it was dropped");
    assert!(closed, "the socket is closed after the notice");
}

#[tokio::test]
async fn private_playgrounds_are_isolated_from_each_other_and_sandbox_then_end_on_close() {
    use rpg_core::protocol::{PlaygroundAction, PracticeEncounter};

    let config = ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        ..ServerConfig::default()
    };
    let (listener, router, rooms) = start_server(config).await.unwrap();
    let url = format!("ws://{}/ws", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    let hello = ClientMessage::Hello {
        display_name: "Guest".into(),
        class_id: "warlock".into(),
        level: Some(10),
        room_id: None,
        join_token: None,
    };
    let (mut a, _) = connect_async(format!("{url}/playground")).await.unwrap();
    let (mut b, _) = connect_async(format!("{url}/playground")).await.unwrap();
    send_json(&mut a, &hello).await;
    send_msgpack(&mut b, &hello).await;
    let ServerMessage::Welcome {
        room_id: first,
        your_entity_id,
        playground: Some(view),
        ..
    } = recv_json(&mut a).await
    else {
        panic!("expected a playground")
    };
    assert_eq!(view.encounter, PracticeEncounter::Targets);
    let ServerMessage::Welcome {
        room_id: second,
        playground: Some(_),
        ..
    } = recv_msgpack(&mut b).await
    else {
        panic!("expected a second playground")
    };
    assert_ne!(first, second);
    assert!(rooms.get_or_create_room(first, None).await.is_err());

    let start = ClientMessage::Intent {
        intent: ClientIntent::Playground {
            command: PlaygroundAction::Restart {
                class_id: "magician".into(),
                level: 6,
                encounter: PracticeEncounter::Boss,
                phase: 2,
            },
        },
    };
    send_json(&mut a, &start).await;
    let mut restarted = false;
    for _ in 0..30 {
        if let ServerMessage::Welcome {
            your_entity_id: id,
            playground: Some(view),
            entities,
            ..
        } = recv_json(&mut a).await
        {
            assert_eq!(id, your_entity_id);
            assert_eq!(view.encounter, PracticeEncounter::Boss);
            assert!(!view.free_cast);
            assert_eq!(view.start_phase, 2);
            assert_eq!(entities.len(), 2);
            restarted = true;
            break;
        }
    }
    assert!(restarted);
    let ServerMessage::Snapshot(snapshot) = recv_msgpack(&mut b).await else {
        panic!()
    };
    assert_eq!(snapshot.entities.len(), 4);
    let (mut sandbox, _) = connect_async(&url).await.unwrap();
    send_json(&mut sandbox, &hello).await;
    assert!(matches!(
        recv_json(&mut sandbox).await,
        ServerMessage::Welcome {
            playground: None,
            ..
        }
    ));
    send_json(&mut sandbox, &start).await;
    let mut refused = false;
    for _ in 0..30 {
        if let ServerMessage::Error { code, .. } = recv_json(&mut sandbox).await {
            assert_eq!(code, "not_playground");
            refused = true;
            break;
        }
    }
    assert!(refused);
    a.close(None).await.unwrap();
    b.close(None).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while rooms.list_rooms().await.len() != 1 {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await
    .expect("closing the two sockets should leave only the shared sandbox");
}

#[tokio::test]
async fn private_runs_reject_join_tickets_room_ids_and_token_only_servers() {
    for (room_id, join_token, restricted, expected) in [
        (
            Some(LobbyId::new_v4()),
            None,
            false,
            "playground_guest_only",
        ),
        (
            None,
            Some("ticket".to_owned()),
            false,
            "playground_guest_only",
        ),
        (None, None, true, "missing_join_token"),
    ] {
        let addr = spawn_test_server_with(ServerConfig {
            bind_addr: "127.0.0.1:0".parse().unwrap(),
            require_join_token: restricted,
            ..ServerConfig::default()
        })
        .await;
        for (endpoint, mode) in [("playground", "playground"), ("maps/ashen-road", "map")] {
            let (mut socket, _) = connect_async(format!("ws://{addr}/ws/{endpoint}"))
                .await
                .unwrap();
            send_json(
                &mut socket,
                &ClientMessage::Hello {
                    display_name: "Visitor".into(),
                    class_id: "cleric".into(),
                    level: None,
                    room_id,
                    join_token: join_token.clone(),
                },
            )
            .await;
            let ServerMessage::Error { code, .. } = recv_json(&mut socket).await else {
                panic!()
            };
            assert_eq!(code, expected.replace("playground", mode));
        }
    }
}

#[tokio::test]
async fn published_maps_open_independent_worlds_with_normal_combat_and_travel() {
    use rpg_core::protocol::PlaygroundAction;

    let (listener, router, rooms) = start_server(ServerConfig {
        bind_addr: "127.0.0.1:0".parse().unwrap(),
        default_zone: "sanctuary_town".into(),
        ..ServerConfig::default()
    }).await.unwrap();
    let url = format!("ws://{}/ws/maps", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, router).await.unwrap() });
    for name in ["cinderwood", "ashen_road", "unknown"] {
        match connect_async(format!("{url}/{name}")).await {
            Err(tokio_tungstenite::tungstenite::Error::Http(response)) => assert_eq!(response.status(), 404),
            _ => panic!("unpublished map {name} must refuse the upgrade"),
        }
    }

    let hello = |level| ClientMessage::Hello {
        display_name: "Traveller".into(),
        class_id: "ranger".into(),
        level: Some(level),
        room_id: None,
        join_token: None,
    };
    let (mut town, _) = connect_async(format!("{url}/sanctuary-outpost"))
        .await
        .unwrap();
    send_msgpack(&mut town, &hello(1)).await;
    let ServerMessage::Welcome {
        zone_id,
        half_extent,
        sites,
        entities,
        waypoint: Some(_),
        playground: None,
        ..
    } = recv_msgpack(&mut town).await
    else {
        panic!("expected the outpost")
    };
    assert_eq!(zone_id.as_str(), "sanctuary_town");
    assert_eq!(half_extent, 24.0);
    assert_eq!(sites.len(), 6);
    let yard = sites
        .iter()
        .find(|s| s.service == rpg_core::world::TownService::Training)
        .unwrap();
    assert!(
        entities
            .iter()
            .any(|e| matches!(e.kind, EntityKind::TrainingDummy) && e.pos == yard.pos)
    );
    assert!(
        !entities
            .iter()
            .any(|e| matches!(e.kind, EntityKind::Enemy { .. }))
    );

    let (mut first, _) = connect_async(format!("{url}/ashen-road")).await.unwrap();
    let (mut second, _) = connect_async(format!("{url}/ashen-road")).await.unwrap();
    send_json(&mut first, &hello(6)).await;
    send_msgpack(&mut second, &hello(100)).await;
    let ServerMessage::Welcome {
        room_id, zone_id, entities, obstacles, half_extent, sites, waypoint: Some(stone), playground: None, quests, ..
    } = recv_json(&mut first).await else { panic!("expected the full map") };
    assert_eq!(zone_id.as_str(), "ashen_road");
    assert_eq!(stone.destinations.len(), 2);
    assert!(quests.is_empty());
    assert_eq!(half_extent, 80.0);
    assert!(sites.is_empty());
    assert_eq!(obstacles.len(), 370);
    assert!(!entities.iter().any(|e| matches!(e.kind, EntityKind::TrainingDummy)));
    assert_eq!(entities.iter().filter(|e| matches!(e.kind, EntityKind::Enemy { .. })).count(), 50);
    assert!(entities.iter().any(|e| matches!(e.kind, EntityKind::Player { level: 6, .. })));
    assert!(entities.iter().any(|e| e.display_name == "Mossback Golem" && e.max_hp == 1800.0));
    assert!(rooms.get_or_create_room(room_id, None).await.is_err());
    let ServerMessage::Welcome { room_id: other, entities, .. } = recv_msgpack(&mut second).await
    else { panic!("expected a second map") };
    assert_ne!(room_id, other);
    assert!(entities.iter().any(|e| matches!(e.kind, EntityKind::Player { level: 12, .. })));

    send_json(&mut first, &ClientMessage::Intent {
        intent: ClientIntent::Playground { command: PlaygroundAction::Refill },
    }).await;
    send_json(&mut first, &ClientMessage::Intent {
        intent: ClientIntent::TravelWaypoint { destination_zone: "cinderwood".into() },
    }).await;
    let mut refused = false;
    let mut travelled = false;
    for _ in 0..30 {
        match recv_json(&mut first).await {
            ServerMessage::Error { code, .. } => {
                assert_eq!(code, "not_playground");
                refused = true;
            }
            ServerMessage::Welcome { zone_id, playground: None, .. } => {
                assert_eq!(zone_id.as_str(), "cinderwood");
                travelled = true;
                break;
            }
            _ => {}
        }
    }
    assert!(refused && travelled);
    let summaries = rooms.list_rooms().await;
    let still_home = summaries.iter().find(|r| r.room_id == other).unwrap();
    assert_eq!(still_home.zone_id.as_str(), "ashen_road");
    assert_eq!(still_home.max_players, 1);
    assert_eq!(still_home.player_count, 1);
    town.close(None).await.unwrap();
    first.close(None).await.unwrap();
    second.close(None).await.unwrap();
    tokio::time::timeout(Duration::from_secs(2), async {
        while rooms.list_rooms().await.len() != 1 {
            tokio::time::sleep(Duration::from_millis(15)).await;
        }
    })
    .await
    .expect("all three private runs must release their slots");
    rooms.shutdown().await;
}
