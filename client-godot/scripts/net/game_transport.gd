class_name GameTransport
extends Node
## Abstract transport boundary between Layer 3 (Godot client) and Layer 2 (`crates/game-server`).
## All gameplay/rendering code interacts ONLY with this interface via ClientMessage -> ServerMessage.

signal connected(endpoint: String)
signal disconnected(reason: String)
signal connection_error(message: String)
signal welcome_received(welcome: Dictionary)
signal entity_spawned(descriptor: Dictionary)
signal entity_despawned(entity_id: int)
signal snapshot_received(snapshot: Dictionary)
signal pong_received(rtt_ms: int, server_tick: int)
signal server_error_received(code: String, message: String)

enum WireFormat {
	JSON,
	MSGPACK,
}


func connect_to_endpoint(
	_endpoint: String,
	_wire_format: WireFormat = WireFormat.JSON,
	_hello_options: Dictionary = {}
) -> void:
	push_error("GameTransport.connect_to_endpoint() must be overridden")


func disconnect_transport(_reason: String = "Client disconnected") -> void:
	push_error("GameTransport.disconnect_transport() must be overridden")


func send_intent(_intent: Dictionary) -> bool:
	push_error("GameTransport.send_intent() must be overridden")
	return false


func send_ping() -> bool:
	return false


func is_transport_connected() -> bool:
	return false


func get_transport_label() -> String:
	return "Unassigned"
