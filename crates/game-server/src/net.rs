use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use axum::routing::get;
use axum::{Json, Router};
use futures_util::{SinkExt, StreamExt};
use rpg_core::protocol::{
    verify_join_token, ClientMessage, JoinTokenError, ServerMessage,
};
use serde::Serialize;
use tokio::sync::mpsc;

use crate::codec::{decode_client_message, encode_server_message, WireFormat};
use crate::rate_limit::{FrameBudget, Verdict};
use crate::sim::PlayerJoin;
use crate::room::{PrivateRoom, RoomManager, RoomSummary, SANDBOX_ROOM_ID};

const MAX_WS_MESSAGE_BYTES: usize = 64 * 1024;

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: &'static str,
    tick_rate_hz: u16,
    active_rooms: usize,
    total_players: usize,
    classes_loaded: usize,
    zones_loaded: usize,
}

#[derive(Debug, Serialize)]
struct RoomsResponse {
    rooms: Vec<RoomSummary>,
}

/// Room diagnostics and WebSockets for regular play and private practice.
pub fn build_router(rooms: Arc<RoomManager>) -> Router {
    Router::new()
        .route("/health", get(health_handler))
        .route("/rooms", get(rooms_handler))
        .route("/ws", get(ws_upgrade_handler))
        .route("/ws/playground", get(playground_upgrade_handler))
        .route("/ws/maps/{slug}", get(map_upgrade_handler))
        .with_state(rooms)
}

async fn health_handler(State(rooms): State<Arc<RoomManager>>) -> Json<HealthResponse> {
    let summaries = rooms.list_rooms().await;
    let total_players: usize = summaries.iter().map(|r| r.player_count).sum();
    Json(HealthResponse {
        status: "ok",
        tick_rate_hz: rooms.config().tick_rate_hz,
        active_rooms: summaries.len(),
        total_players,
        classes_loaded: rooms.registry().classes.len(),
        zones_loaded: rooms.registry().zones.len(),
    })
}

async fn rooms_handler(State(rooms): State<Arc<RoomManager>>) -> Json<RoomsResponse> {
    Json(RoomsResponse {
        rooms: rooms.list_rooms().await,
    })
}

async fn ws_upgrade_handler(
    ws: WebSocketUpgrade,
    State(rooms): State<Arc<RoomManager>>,
) -> impl IntoResponse {
    ws.max_message_size(MAX_WS_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_ws_connection(socket, rooms, None))
}

async fn playground_upgrade_handler(
    ws: WebSocketUpgrade,
    State(rooms): State<Arc<RoomManager>>,
) -> impl IntoResponse {
    ws.max_message_size(MAX_WS_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_ws_connection(socket, rooms, Some(PrivateRoom::Playground)))
}

async fn map_upgrade_handler(
    ws: WebSocketUpgrade,
    Path(slug): Path<String>,
    State(rooms): State<Arc<RoomManager>>,
) -> Result<impl IntoResponse, StatusCode> {
    let (zone, _) = rooms.registry().guided_zone(&slug).ok_or(StatusCode::NOT_FOUND)?;
    let map = PrivateRoom::Map(zone.id.clone());
    Ok(ws.max_message_size(MAX_WS_MESSAGE_BYTES)
        .on_upgrade(move |socket| handle_ws_connection(socket, rooms, Some(map))))
}

async fn handle_ws_connection(socket: WebSocket, rooms: Arc<RoomManager>, private: Option<PrivateRoom>) {
    let (mut ws_tx, mut ws_rx) = socket.split();

    // 1. Handshake: wait for `ClientMessage::Hello` within configured timeout.
    let handshake_timeout = rooms.config().handshake_timeout;
    let hello_result = tokio::time::timeout(handshake_timeout, async {
        while let Some(next_frame) = ws_rx.next().await {
            let frame = match next_frame {
                Ok(f) => f,
                Err(err) => {
                    tracing::debug!(error = %err, "WebSocket read error during handshake");
                    return None;
                }
            };
            match frame {
                Message::Ping(payload) => {
                    let _ = ws_tx.send(Message::Pong(payload)).await;
                }
                Message::Pong(_) => {}
                Message::Close(_) => return None,
                Message::Text(_) | Message::Binary(_) => {
                    return Some(decode_client_message(&frame));
                }
            }
        }
        None
    })
    .await;

    let (hello_msg, wire_format) = match hello_result {
        Ok(Some(Ok((msg, fmt)))) => (msg, fmt),
        Ok(Some(Err(err))) => {
            let _ = send_direct(
                &mut ws_tx,
                &ServerMessage::Error {
                    code: "invalid_payload".into(),
                    message: err.to_string(),
                },
                WireFormat::Json,
            )
            .await;
            return;
        }
        Ok(None) => return,
        Err(_) => {
            let _ = send_direct(
                &mut ws_tx,
                &ServerMessage::Error {
                    code: "handshake_timeout".into(),
                    message: "timed out waiting for hello message".into(),
                },
                WireFormat::Json,
            )
            .await;
            return;
        }
    };

    let (display_name, class_id, level, requested_room, verified_claims) = match hello_msg {
        ClientMessage::Hello {
            display_name,
            class_id,
            level,
            room_id,
            join_token,
        } => {
            let token = join_token
                .as_deref()
                .map(str::trim)
                .filter(|t| !t.is_empty());

            if let Some(mode) = &private && (room_id.is_some() || token.is_some()) {
                let code = match mode {
                    PrivateRoom::Playground => "playground_guest_only",
                    PrivateRoom::Map(_) => "map_guest_only",
                };
                let _ = send_direct(
                    &mut ws_tx,
                    &ServerMessage::Error {
                        code: code.into(),
                        message: "Private runs only accept a temporary hero.".into(),
                    },
                    wire_format,
                ).await;
                return;
            }

            let (resolved_room, claims) = match token {
                Some(raw_token) => {
                    let now_unix = SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_secs() as i64;
                    let claims = match verify_join_token(
                        raw_token,
                        &rooms.config().join_token_secret,
                        now_unix,
                    ) {
                        Ok(c) => c,
                        Err(err) => {
                            let code = match err {
                                JoinTokenError::Expired => "join_token_expired",
                                _ => "invalid_join_token",
                            };
                            let _ = send_direct(
                                &mut ws_tx,
                                &ServerMessage::Error {
                                    code: code.into(),
                                    message: err.to_string(),
                                },
                                wire_format,
                            )
                            .await;
                            return;
                        }
                    };

                    if let Some(requested) = room_id
                        && requested != claims.lobby_id
                    {
                        let _ = send_direct(
                            &mut ws_tx,
                            &ServerMessage::Error {
                                code: "room_mismatch".into(),
                                message: format!(
                                    "requested room_id {} does not match join token lobby {}",
                                    requested, claims.lobby_id
                                ),
                            },
                            wire_format,
                        )
                        .await;
                        return;
                    }

                    if let Err(err) = rooms.claim_token(&claims).await {
                        let _ = send_direct(
                            &mut ws_tx,
                            &ServerMessage::Error {
                                code: "stale_join_token".into(),
                                message: err.to_string(),
                            },
                            wire_format,
                        )
                        .await;
                        return;
                    }

                    (claims.lobby_id, Some(claims))
                }
                None => {
                    if rooms.config().require_join_token {
                        let _ = send_direct(
                            &mut ws_tx,
                            &ServerMessage::Error {
                                code: "missing_join_token".into(),
                                message: "a signed join_token from control-plane is required"
                                    .into(),
                            },
                            wire_format,
                        )
                        .await;
                        return;
                    }
                    // Guests can only use the shared sandbox or a fresh private room.
                    if room_id.is_some_and(|requested| requested != SANDBOX_ROOM_ID) {
                        let _ = send_direct(
                            &mut ws_tx,
                            &ServerMessage::Error {
                                code: "missing_join_token".into(),
                                message: "lobby rooms need a signed join_token from control-plane"
                                    .into(),
                            },
                            wire_format,
                        )
                        .await;
                        return;
                    }
                    (SANDBOX_ROOM_ID, None)
                }
            };

            let mut level = level.unwrap_or(1);
            if let Some(PrivateRoom::Map(id)) = &private {
                let zone = &rooms.registry().zones[id];
                level = level.clamp(zone.recommended_level_min, zone.recommended_level_max);
            }
            (display_name, class_id, level, resolved_room, claims)
        }
        _ => {
            let _ = send_direct(
                &mut ws_tx,
                &ServerMessage::Error {
                    code: "expected_hello".into(),
                    message: "first message must be 'hello'".into(),
                },
                wire_format,
            )
            .await;
            return;
        }
    };

    // 2. Join room actor
    let lobby_config = verified_claims.as_ref().and_then(|c| c.lobby_config.clone());
    let opened = if let Some(mode) = private {
        rooms.open_private(mode).await
    } else {
        rooms.get_or_create_room(requested_room, lobby_config).await
    };
    let room = match opened {
        Ok(r) => r,
        Err(err) => {
            if let Some(claims) = &verified_claims {
                rooms.release_token(claims).await;
            }
            let _ = send_direct(
                &mut ws_tx,
                &ServerMessage::Error {
                    code: err.code().into(),
                    message: err.to_string(),
                },
                wire_format,
            )
            .await;
            return;
        }
    };

    let (outbound_tx, mut outbound_rx) =
        mpsc::channel::<Arc<ServerMessage>>(rooms.config().outbound_queue_capacity);

    let join = match verified_claims.as_ref() {
        Some(claims) => match &claims.loadout {
            Some(loadout) => PlayerJoin {
                display_name: loadout.display_name.clone(),
                class_id: loadout.class_id.clone(),
                level: loadout.level,
                xp: Some(loadout.xp),
                waypoints: loadout.unlocked_waypoints.clone(),
                quests: loadout.quests.clone(),
                summoning_items: loadout.summoning_items.clone(),
                consumables: loadout.consumables.clone(),
                character_id: Some(claims.character_id),
                allocated: loadout.allocated,
                gear_modifiers: loadout.gear_modifiers.clone(),
                sync_head: loadout.sync_head,
            },
            None => PlayerJoin {
                character_id: Some(claims.character_id),
                ..PlayerJoin::sandbox(display_name, class_id, level)
            },
        },
        None => PlayerJoin::sandbox(display_name, class_id, level),
    };

    // A weak handle can still post the rate-limit notice without keeping the channel open
    // (the writer closes the socket once the room drops its sender).
    let notice_tx = outbound_tx.downgrade();
    let ack = match room.join(join, outbound_tx).await {
        Ok(ack) => ack,
        Err(err) => {
            // The hero never got in (room full, duplicate class...): the token stays usable.
            if let Some(claims) = &verified_claims {
                rooms.release_token(claims).await;
            }
            let _ = send_direct(
                &mut ws_tx,
                &ServerMessage::Error {
                    code: err.code().into(),
                    message: err.to_string(),
                },
                wire_format,
            )
            .await;
            return;
        }
    };

    let entity_id = ack.entity_id;

    // 3. Send Welcome as the guaranteed first server message.
    if send_direct(&mut ws_tx, &ack.welcome, wire_format).await.is_err() {
        room.leave(entity_id).await;
        return;
    }

    tracing::info!(
        room_id = %room.room_id,
        entity_id = entity_id.0,
        account_id = ?verified_claims.as_ref().map(|c| c.account_id),
        character_id = ?verified_claims.as_ref().map(|c| c.character_id),
        authenticated = verified_claims.is_some(),
        ?wire_format,
        "Client joined room"
    );

    // 4. Pump outbound snapshots/events and inbound ClientIntents concurrently.
    let writer_task = tokio::spawn(async move {
        while let Some(msg) = outbound_rx.recv().await {
            let frame = match encode_server_message(&msg, wire_format) {
                Ok(f) => f,
                Err(err) => {
                    tracing::error!(error = %err, "Failed to encode ServerMessage");
                    break;
                }
            };
            if ws_tx.send(frame).await.is_err() {
                return;
            }
        }
        // The room let this client go (match over, server stopping): close the socket too.
        let _ = ws_tx.send(Message::Close(None)).await;
    });

    let config = rooms.config();
    let mut budget = FrameBudget::new(config.client_frames_per_sec, config.client_frame_burst, Instant::now());
    let mut dropped_frames = 0u64;
    let mut kicked = false;

    while let Some(next_frame) = ws_rx.next().await {
        let frame = match next_frame {
            Ok(f) => f,
            Err(err) => {
                tracing::debug!(entity_id = entity_id.0, error = %err, "Client socket read error");
                break;
            }
        };

        if matches!(frame, Message::Text(_) | Message::Binary(_)) {
            match budget.check(Instant::now()) {
                Verdict::Allow => {}
                Verdict::Drop => {
                    dropped_frames += 1;
                    if dropped_frames == 1 {
                        tracing::warn!(entity_id = entity_id.0, "Client over its frame budget: dropping");
                    }
                    continue;
                }
                Verdict::Kick => {
                    tracing::warn!(entity_id = entity_id.0, dropped_frames, "Disconnecting flooding client");
                    if let Some(tx) = notice_tx.upgrade() {
                        let _ = tx.try_send(Arc::new(ServerMessage::Error {
                            code: "rate_limited".into(),
                            message: "Too many messages: disconnected".into(),
                        }));
                    }
                    kicked = true;
                    break;
                }
            }
        }

        match frame {
            Message::Close(_) => break,
            Message::Ping(_) | Message::Pong(_) => continue,
            Message::Text(_) | Message::Binary(_) => match decode_client_message(&frame) {
                Ok((ClientMessage::Intent { intent }, _)) => {
                    if room.send_intent(entity_id, intent).await.is_err() {
                        break;
                    }
                }
                Ok((ClientMessage::Ping { client_time_ms }, _)) => {
                    if room.ping(entity_id, client_time_ms).await.is_err() {
                        break;
                    }
                }
                Ok((ClientMessage::Hello { .. }, _)) => {
                    // Duplicate Hello is ignored cleanly.
                }
                Err(err) => {
                    tracing::debug!(
                        entity_id = entity_id.0,
                        error = %err,
                        "Ignoring malformed client frame"
                    );
                }
            },
        }
    }

    // 5. Clean disconnect
    room.leave(entity_id).await;
    if kicked {
        // Let the writer flush the notice and close the socket (the room dropped its sender).
        let abort = writer_task.abort_handle();
        if tokio::time::timeout(Duration::from_secs(2), writer_task).await.is_err() {
            abort.abort();
        }
    } else {
        writer_task.abort();
    }
    tracing::info!(room_id = %room.room_id, entity_id = entity_id.0, "Client disconnected");
}

async fn send_direct<S>(
    ws_tx: &mut S,
    msg: &ServerMessage,
    format: WireFormat,
) -> Result<(), ()>
where
    S: SinkExt<Message> + Unpin,
{
    let frame = encode_server_message(msg, format).map_err(|_| ())?;
    ws_tx.send(frame).await.map_err(|_| ())
}
