use axum::extract::ws::Message;
use rpg_core::protocol::{ClientMessage, ServerMessage};
use thiserror::Error;

/// Wire serialization negotiated automatically from the client's `Hello` frame:
/// - WebSocket Text frame   -> `WireFormat::Json` (easy Godot GDScript & CLI debugging)
/// - WebSocket Binary frame -> `WireFormat::MessagePack` (compact 30 Hz production framing)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireFormat {
    Json,
    MessagePack,
}

#[derive(Debug, Error)]
pub enum CodecError {
    #[error("invalid JSON payload: {0}")]
    Json(#[from] serde_json::Error),
    #[error("invalid MessagePack payload: {0}")]
    MessagePackDecode(#[from] rmp_serde::decode::Error),
    #[error("failed to encode MessagePack payload: {0}")]
    MessagePackEncode(#[from] rmp_serde::encode::Error),
    #[error("unsupported WebSocket frame for protocol message")]
    UnsupportedFrame,
}

/// Decodes a `ClientMessage` from a WebSocket Text (JSON) or Binary (MessagePack) frame,
/// returning both the parsed message and the detected `WireFormat`.
pub fn decode_client_message(msg: &Message) -> Result<(ClientMessage, WireFormat), CodecError> {
    match msg {
        Message::Text(text) => {
            let parsed: ClientMessage = serde_json::from_str(text.as_str())?;
            Ok((parsed, WireFormat::Json))
        }
        Message::Binary(bytes) => {
            let parsed: ClientMessage = rmp_serde::from_slice(bytes)?;
            Ok((parsed, WireFormat::MessagePack))
        }
        _ => Err(CodecError::UnsupportedFrame),
    }
}

/// Encodes a `ServerMessage` into a WebSocket frame matching the connection's `WireFormat`.
pub fn encode_server_message(
    msg: &ServerMessage,
    format: WireFormat,
) -> Result<Message, CodecError> {
    match format {
        WireFormat::Json => {
            let json = serde_json::to_string(msg)?;
            Ok(Message::Text(json.into()))
        }
        WireFormat::MessagePack => {
            // Named MessagePack maps preserve serde internally-tagged enum compatibility (`#[serde(tag = ...)]`).
            let bytes = rmp_serde::to_vec_named(msg)?;
            Ok(Message::Binary(bytes.into()))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rpg_core::ids::{ClassId, EntityId, LobbyId, ZoneId};
    use rpg_core::protocol::{ClientIntent, Vec2};

    #[test]
    fn round_trips_json_and_messagepack_frames() {
        let hello = ClientMessage::Hello {
            display_name: "Leonidas".into(),
            class_id: ClassId::from("spartan_warlord"),
            level: Some(15),
            room_id: None,
            join_token: None,
        };

        let json_frame = Message::Text(serde_json::to_string(&hello).unwrap().into());
        let (decoded_json, fmt_json) = decode_client_message(&json_frame).unwrap();
        assert_eq!(fmt_json, WireFormat::Json);
        assert_eq!(decoded_json, hello);

        let mp_frame = Message::Binary(rmp_serde::to_vec_named(&hello).unwrap().into());
        let (decoded_mp, fmt_mp) = decode_client_message(&mp_frame).unwrap();
        assert_eq!(fmt_mp, WireFormat::MessagePack);
        assert_eq!(decoded_mp, hello);

        let welcome = ServerMessage::Welcome {
            your_entity_id: EntityId(2),
            playground: None,
            tick_rate_hz: 30,
            zone_id: ZoneId::from("sanctuary_town"),
            room_id: LobbyId::new_v4(),
            entities: vec![],
            waypoint: None,
            quests: vec![],
            altars: vec![],
            zone_name: "Sanctuary Outpost".into(),
            half_extent: 24.0,
            sites: vec![],
            obstacles: vec![
                rpg_core::navigation::ObstacleDef::circle("boulder", Vec2::new(4.0, -2.5), 1.25),
                rpg_core::navigation::ObstacleDef::rect(
                    "wall",
                    Vec2::new(-12.0, 0.0),
                    0.45,
                    11.0,
                    30.0,
                ),
            ],
        };
        let encoded_json = encode_server_message(&welcome, WireFormat::Json).unwrap();
        let Message::Text(s) = encoded_json else {
            panic!("expected text frame");
        };
        let decoded_welcome: ServerMessage = serde_json::from_str(&s).unwrap();
        assert_eq!(decoded_welcome, welcome);

        let encoded_mp = encode_server_message(&welcome, WireFormat::MessagePack).unwrap();
        let Message::Binary(b) = encoded_mp else {
            panic!("expected binary frame");
        };
        let decoded_welcome_mp: ServerMessage = rmp_serde::from_slice(&b).unwrap();
        assert_eq!(decoded_welcome_mp, welcome);

        let intent = ClientMessage::Intent {
            intent: ClientIntent::MoveTo {
                pos: Vec2::new(3.5, -2.25),
            },
        };
        let intent_mp = Message::Binary(rmp_serde::to_vec_named(&intent).unwrap().into());
        let (decoded_intent, _) = decode_client_message(&intent_mp).unwrap();
        assert_eq!(decoded_intent, intent);

        // The exact JSON the Godot client sends for "A + click".
        let attack_move = Message::Text(
            r#"{"msg":"intent","intent":{"type":"attack_move","pos":{"x":3.0,"z":-4.0}}}"#.into(),
        );
        let (decoded_attack_move, _) = decode_client_message(&attack_move).unwrap();
        assert_eq!(
            decoded_attack_move,
            ClientMessage::Intent {
                intent: ClientIntent::AttackMove {
                    pos: Vec2::new(3.0, -4.0)
                }
            }
        );
    }
}
