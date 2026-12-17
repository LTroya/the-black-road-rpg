class_name Protocol
extends RefCounted
## Exact wire protocol builders and parsers matching `crates/rpg-core/src/protocol.rs`
## (`ClientMessage`, `ClientIntent`, `ServerMessage`, `ServerSnapshot`, `EntityDescriptor`).
##
## Layer 3 emits ONLY `ClientMessage` (`hello`, `intent`, `ping`) and consumes `ServerMessage`
## (`welcome`, `entity_spawned`, `entity_despawned`, `snapshot`, `pong`, `error`).

const HOTKEY_SLOTS := ["q", "w", "e", "r", "d"]


# ---------------------------------------------------------------------------
# ClientMessage envelopes (#[serde(tag = "msg", rename_all = "snake_case")])
# ---------------------------------------------------------------------------

static func msg_hello(
	display_name: String,
	class_id: String,
	level: int = 1,
	room_id: String = "",
	join_token: String = ""
) -> Dictionary:
	var payload := {
		"msg": "hello",
		"display_name": display_name,
		"class_id": class_id,
		"level": level,
	}
	if not room_id.is_empty():
		payload["room_id"] = room_id
	if not join_token.is_empty():
		payload["join_token"] = join_token
	return payload


static func msg_intent(intent: Dictionary) -> Dictionary:
	return {
		"msg": "intent",
		"intent": intent,
	}


static func msg_ping(client_time_ms: int) -> Dictionary:
	return {
		"msg": "ping",
		"client_time_ms": client_time_ms,
	}


# ---------------------------------------------------------------------------
# ClientIntent builders (#[serde(tag = "type", rename_all = "snake_case")])
# ---------------------------------------------------------------------------

static func vec2_dict(world_pos: Vector3) -> Dictionary:
	return {
		"x": world_pos.x,
		"z": world_pos.z,
	}


static func intent_move_to(world_pos: Vector3) -> Dictionary:
	return {
		"type": "move_to",
		"pos": vec2_dict(world_pos),
	}


static func intent_attack_entity(entity_id: int) -> Dictionary:
	return {
		"type": "attack_entity",
		"target": entity_id,
	}


static func intent_stop() -> Dictionary:
	return {
		"type": "stop",
	}


static func cast_target_self() -> Dictionary:
	return {"kind": "self_target"}


static func cast_target_entity(entity_id: int) -> Dictionary:
	return {
		"kind": "entity",
		"entity_id": entity_id,
	}


static func cast_target_point(world_pos: Vector3) -> Dictionary:
	return {
		"kind": "point",
		"pos": vec2_dict(world_pos),
	}


static func intent_cast_ability(slot: String, target: Dictionary) -> Dictionary:
	return {
		"type": "cast_ability",
		"slot": slot.to_lower(),
		"target": target,
	}


static func intent_use_consumable(item_instance_id: String) -> Dictionary:
	return {
		"type": "use_consumable",
		"item_instance_id": item_instance_id,
	}


static func intent_travel_waypoint(destination_zone: String) -> Dictionary:
	return {
		"type": "travel_waypoint",
		"destination_zone": destination_zone,
	}


# ---------------------------------------------------------------------------
# ServerMessage decoding (#[serde(tag = "msg", rename_all = "snake_case")])
# ---------------------------------------------------------------------------

class ParsedServerMessage:
	enum Kind { UNKNOWN, WELCOME, ENTITY_SPAWNED, ENTITY_DESPAWNED, SNAPSHOT, PONG, ERROR }
	var kind: Kind = Kind.UNKNOWN
	var data: Dictionary = {}
	var error: String = ""


static func parse_server_payload(payload: Variant) -> ParsedServerMessage:
	var msg := ParsedServerMessage.new()
	if typeof(payload) != TYPE_DICTIONARY:
		msg.error = "Expected JSON/MsgPack map from server, got type %d" % typeof(payload)
		return msg

	var dict: Dictionary = payload
	var tag := str(dict.get("msg", dict.get("type", "")))

	match tag:
		"welcome":
			msg.kind = ParsedServerMessage.Kind.WELCOME
			msg.data = normalize_welcome(dict)
			return msg
		"entity_spawned":
			var raw_ent: Variant = dict.get("entity", null)
			if typeof(raw_ent) != TYPE_DICTIONARY:
				msg.error = "Malformed entity_spawned: missing entity descriptor"
				return msg
			msg.kind = ParsedServerMessage.Kind.ENTITY_SPAWNED
			msg.data = normalize_entity_descriptor(raw_ent)
			return msg
		"entity_despawned":
			msg.kind = ParsedServerMessage.Kind.ENTITY_DESPAWNED
			msg.data = {"entity_id": int(dict.get("entity_id", 0))}
			return msg
		"snapshot", "server_snapshot":
			var inner: Dictionary = dict.get("snapshot", dict) if typeof(dict.get("snapshot")) == TYPE_DICTIONARY else dict
			return _parse_snapshot_dict(inner)
		"pong":
			msg.kind = ParsedServerMessage.Kind.PONG
			msg.data = {
				"client_time_ms": int(dict.get("client_time_ms", 0)),
				"server_tick": int(dict.get("server_tick", 0)),
			}
			return msg
		"error":
			msg.kind = ParsedServerMessage.Kind.ERROR
			msg.data = {
				"code": str(dict.get("code", "server_error")),
				"message": str(dict.get("message", "Unknown server error")),
			}
			return msg

	# Fallback for bare `ServerSnapshot` without outer `msg` envelope.
	if dict.has("tick") and dict.has("entities"):
		return _parse_snapshot_dict(dict)

	msg.error = "Unrecognized ServerMessage keys: %s" % str(dict.keys())
	return msg


static func normalize_welcome(dict: Dictionary) -> Dictionary:
	var local_id := int(dict.get("your_entity_id", dict.get("player_entity_id", dict.get("local_entity_id", 0))))
	var descriptors: Array = []
	if typeof(dict.get("entities")) == TYPE_ARRAY:
		for raw_desc in dict["entities"]:
			if typeof(raw_desc) == TYPE_DICTIONARY:
				descriptors.append(normalize_entity_descriptor(raw_desc))

	return {
		"your_entity_id": local_id,
		"tick_rate_hz": int(dict.get("tick_rate_hz", 30)),
		"zone_id": str(dict.get("zone_id", "sanctuary_town")),
		"room_id": str(dict.get("room_id", "")),
		"entities": descriptors,
	}


static func normalize_entity_descriptor(raw: Dictionary) -> Dictionary:
	var kind_dict: Dictionary = raw.get("kind", {}) if typeof(raw.get("kind")) == TYPE_DICTIONARY else {}
	var kind_tag := str(kind_dict.get("kind", ""))
	if kind_tag.is_empty() and typeof(raw.get("kind")) == TYPE_STRING:
		kind_tag = str(raw["kind"])

	return {
		"id": int(raw.get("id", 0)),
		"display_name": str(raw.get("display_name", "")),
		"kind": kind_tag,
		"class_id": str(kind_dict.get("class_id", "")),
		"visual_rig_id": str(kind_dict.get("visual_rig_id", "")),
		"level": int(kind_dict.get("level", 1)),
		"boss_id": str(kind_dict.get("boss_id", "") if kind_dict.get("boss_id") != null else ""),
		"pos": vec2_from_dict(raw.get("pos", {})),
		"facing_radians": float(raw.get("facing_radians", 0.0)),
		"hp": float(raw.get("hp", 100.0)),
		"max_hp": maxf(1.0, float(raw.get("max_hp", 100.0))),
		"resource": float(raw.get("resource", 0.0)),
		"max_resource": maxf(1.0, float(raw.get("max_resource", 100.0))),
		"attack_range": float(raw.get("attack_range", 2.4)),
		"move_speed": float(raw.get("move_speed", 6.5)),
		"active_statuses": [],
	}


static func _parse_snapshot_dict(dict: Dictionary) -> ParsedServerMessage:
	var msg := ParsedServerMessage.new()
	if not dict.has("tick") or typeof(dict.get("entities")) != TYPE_ARRAY:
		msg.error = "Malformed ServerSnapshot: missing tick or entities array"
		return msg

	var normalized_entities: Array = []
	for raw_ent in dict["entities"]:
		if typeof(raw_ent) != TYPE_DICTIONARY:
			continue
		normalized_entities.append(normalize_entity_snapshot(raw_ent))

	var normalized_events: Array = []
	if typeof(dict.get("events")) == TYPE_ARRAY:
		for raw_ev in dict["events"]:
			if typeof(raw_ev) == TYPE_DICTIONARY:
				normalized_events.append(raw_ev)

	msg.kind = ParsedServerMessage.Kind.SNAPSHOT
	msg.data = {
		"tick": int(dict.get("tick", 0)),
		"zone_id": str(dict.get("zone_id", "sanctuary_town")),
		"entities": normalized_entities,
		"events": normalized_events,
	}
	return msg


static func normalize_entity_snapshot(raw: Dictionary) -> Dictionary:
	var statuses: Array = raw.get("active_statuses", []) if typeof(raw.get("active_statuses")) == TYPE_ARRAY else []
	return {
		"id": int(raw.get("id", 0)),
		"pos": vec2_from_dict(raw.get("pos", {})),
		"facing_radians": float(raw.get("facing_radians", 0.0)),
		"hp": float(raw.get("hp", 0.0)),
		"max_hp": maxf(1.0, float(raw.get("max_hp", 1.0))),
		"resource": float(raw.get("resource", 0.0)),
		"max_resource": maxf(1.0, float(raw.get("max_resource", 100.0))),
		"active_statuses": statuses,
	}


static func vec2_from_dict(d: Variant) -> Vector3:
	if typeof(d) != TYPE_DICTIONARY:
		return Vector3.ZERO
	var dict: Dictionary = d
	return Vector3(float(dict.get("x", 0.0)), 0.0, float(dict.get("z", 0.0)))
