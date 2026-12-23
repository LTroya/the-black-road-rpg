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


## "A + click": walk toward `world_pos` fighting the nearest hostile on the way (the server
## picks every target).
static func intent_attack_move(world_pos: Vector3) -> Dictionary:
	return {
		"type": "attack_move",
		"pos": vec2_dict(world_pos),
	}


## Sandbox heroes: wear an item from the room-only sandbox bag (`uid` from `sandbox_bag_updated`).
static func intent_equip_sandbox_item(uid: int) -> Dictionary:
	return {
		"type": "equip_sandbox_item",
		"uid": uid,
	}


static func intent_unequip_sandbox_item(slot: String) -> Dictionary:
	return {
		"type": "unequip_sandbox_item",
		"slot": slot,
	}


static func intent_stop() -> Dictionary:
	return {
		"type": "stop",
	}


static func intent_playground(command: Dictionary) -> Dictionary:
	return {"type": "playground", "command": command}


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


## Drink a potion / elixir from the belt (by template; the server checks stock and cooldown).
## Spend stat points on the live hero, e.g. `{"strength": 1}` (the room checks the budget).
static func intent_allocate_stats(points: Dictionary) -> Dictionary:
	return {
		"type": "allocate_stats",
		"points": {
			"strength": int(points.get("strength", 0)),
			"agility": int(points.get("agility", 0)),
			"intelligence": int(points.get("intelligence", 0)),
		},
	}


static func intent_use_consumable(item_template_id: String) -> Dictionary:
	return {
		"type": "use_consumable",
		"item_template_id": item_template_id,
	}


static func intent_travel_waypoint(destination_zone: String) -> Dictionary:
	return {
		"type": "travel_waypoint",
		"destination_zone": destination_zone,
	}


## Uses a Titan altar; the server checks distance and takes the summoning stone.
static func intent_awaken_titan(boss_id: String) -> Dictionary:
	return {
		"type": "awaken_titan",
		"boss_id": boss_id,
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
		"playground": dict.get("playground", {}) if dict.get("playground") is Dictionary else {},
		"tick_rate_hz": int(dict.get("tick_rate_hz", 30)),
		"zone_id": str(dict.get("zone_id", "sanctuary_town")),
		"room_id": str(dict.get("room_id", "")),
		"entities": descriptors,
		"waypoint": normalize_waypoint(dict.get("waypoint", null)),
		"quests": dict.get("quests", []) if typeof(dict.get("quests")) == TYPE_ARRAY else [],
		"altars": normalize_altars(dict.get("altars", [])),
		"obstacles": normalize_obstacles(dict.get("obstacles", [])),
		"zone_name": str(dict.get("zone_name", "")),
		"half_extent": float(dict.get("half_extent", 40.0)),
		"sites": normalize_sites(dict.get("sites", [])),
	}


static func normalize_sites(raw: Variant) -> Array:
	var sites: Array = []
	if raw is Array:
		for site in raw:
			if site is Dictionary and site.has("service") and site.has("pos"):
				sites.append({
					"service": str(site.service),
					"display_name": str(site.get("display_name", "")),
					"pos": vec2_from_dict(site.pos),
					"hint": str(site.get("hint", "")),
				})
	return sites


## The zone's solid scenery (`ObstacleDef`s) exactly as the server collides against it:
## `shape` "circle" uses `radius`; "rect" uses `half_x` / `half_z` turned by `rotation`
## (radians, the same as a Node3D's `rotation.y`).
static func normalize_obstacles(raw: Variant) -> Array:
	var out: Array = []
	if typeof(raw) != TYPE_ARRAY:
		return out
	for entry in raw:
		if typeof(entry) != TYPE_DICTIONARY:
			continue
		var d: Dictionary = entry
		var shape := str(d.get("shape", "circle"))
		if shape != "circle" and shape != "rect":
			continue
		out.append({
			"kind": str(d.get("kind", "")),
			"shape": shape,
			"pos": vec2_from_dict(d.get("pos", {})),
			"radius": float(d.get("radius", 0.0)),
			"half_x": float(d.get("half_x", 0.0)),
			"half_z": float(d.get("half_z", 0.0)),
			"rotation": deg_to_rad(float(d.get("rotation_deg", 0.0))),
		})
	return out


## `AltarView`s of the zone's Titans. `stones_carried` is -1 for sandbox heroes (free awakening).
static func normalize_altars(raw: Variant) -> Array:
	var out: Array = []
	if typeof(raw) != TYPE_ARRAY:
		return out
	for entry in raw:
		if typeof(entry) != TYPE_DICTIONARY:
			continue
		var d: Dictionary = entry
		var stones: Variant = d.get("stones_carried", null)
		out.append({
			"boss_id": str(d.get("boss_id", "")),
			"display_name": str(d.get("display_name", "")),
			"pos": vec2_from_dict(d.get("pos", {})),
			"use_radius": float(d.get("use_radius", 4.5)),
			"summoning_item_id": str(d.get("summoning_item_id", "")),
			"summoning_item_name": str(d.get("summoning_item_name", "")),
			"ready": bool(d.get("ready", false)),
			"stones_carried": -1 if stones == null else int(stones),
		})
	return out


## `WaypointView` (`{}` when the zone has no stone): position, use radius and destinations.
static func normalize_waypoint(raw: Variant) -> Dictionary:
	if typeof(raw) != TYPE_DICTIONARY:
		return {}
	var d: Dictionary = raw
	var destinations: Array = []
	for opt in d.get("destinations", []):
		if typeof(opt) != TYPE_DICTIONARY:
			continue
		destinations.append({
			"zone_id": str(opt.get("zone_id", "")),
			"display_name": str(opt.get("display_name", opt.get("zone_id", ""))),
			"route": str(opt.get("route", "road")),
			"recommended_level_min": int(opt.get("recommended_level_min", 1)),
			"recommended_level_max": int(opt.get("recommended_level_max", 1)),
		})
	return {
		"pos": vec2_from_dict(d.get("pos", {})),
		"use_radius": float(d.get("use_radius", 4.5)),
		"destinations": destinations,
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
		"xp": normalize_xp(kind_dict.get("xp", {})),
		"resource_type": str(kind_dict.get("resource_type", "") if kind_dict.get("resource_type") != null else ""),
		"boss_id": str(kind_dict.get("boss_id", "") if kind_dict.get("boss_id") != null else ""),
		"monster_id": str(kind_dict.get("monster_id", "")),
		"rank": str(kind_dict.get("rank", "")),
		"pos": vec2_from_dict(raw.get("pos", {})),
		"facing_radians": float(raw.get("facing_radians", 0.0)),
		"hp": float(raw.get("hp", 100.0)),
		"max_hp": maxf(1.0, float(raw.get("max_hp", 100.0))),
		"resource": float(raw.get("resource", 0.0)),
		"max_resource": maxf(1.0, float(raw.get("max_resource", 100.0))),
		"attack_range": float(raw.get("attack_range", 2.4)),
		"move_speed": float(raw.get("move_speed", 6.5)),
		"active_statuses": [],
		"abilities": normalize_hotbar(raw.get("abilities", [])),
		"consumables": normalize_belt(raw.get("consumables", [])),
	}


## `ConsumableSlotInfo`s of a hero's potion belt; `quantity` -1 = unlimited (sandbox heroes).
static func normalize_belt(raw: Variant) -> Array:
	var out: Array = []
	if typeof(raw) != TYPE_ARRAY:
		return out
	for entry in raw:
		if typeof(entry) != TYPE_DICTIONARY:
			continue
		var d: Dictionary = entry
		var quantity: Variant = d.get("quantity", null)
		out.append({
			"item_template_id": str(d.get("item_template_id", "")),
			"display_name": str(d.get("display_name", d.get("item_template_id", ""))),
			"description": str(d.get("description", "")),
			"rarity": str(d.get("rarity", "common")),
			"quantity": -1 if quantity == null else int(quantity),
			"cooldown_group": str(d.get("cooldown_group", "")),
			"cooldown_secs": float(d.get("cooldown_secs", 0.0)),
			"required_level": int(d.get("required_level", 1)),
		})
	return out


## `XpProgress` (presentation copy of the server's level curve: the client never computes XP).
static func normalize_xp(raw: Variant) -> Dictionary:
	var d: Dictionary = raw if typeof(raw) == TYPE_DICTIONARY else {}
	return {
		"level": maxi(1, int(d.get("level", 1))),
		"total_xp": int(d.get("total_xp", 0)),
		"into_level": int(d.get("into_level", 0)),
		"to_next": int(d.get("to_next", 0)),
	}


## Server-provided hotbar (`AbilitySlotInfo`), so the HUD never needs local ability data.
static func normalize_hotbar(raw: Variant) -> Array:
	var out: Array = []
	if typeof(raw) != TYPE_ARRAY:
		return out
	for entry in raw:
		if typeof(entry) != TYPE_DICTIONARY:
			continue
		var d: Dictionary = entry
		out.append({
			"slot": str(d.get("slot", "")).to_lower(),
			"ability_id": str(d.get("ability_id", "")),
			"display_name": str(d.get("display_name", "")),
			"target_type": str(d.get("target_type", "")),
			"range": float(d.get("range", 0.0)),
			"radius": float(d.get("radius", 0.0)),
			"cast_time_secs": float(d.get("cast_time_secs", 0.0)),
			"cooldown_secs": float(d.get("cooldown_secs", 0.0)),
			"resource_cost": float(d.get("resource_cost", 0.0)),
			"vfx_id": str(d.get("vfx_id", "")),
		})
	return out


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
		"cooldowns": _normalize_cooldowns(raw.get("cooldowns", [])),
		"consumable_cooldowns": _normalize_group_cooldowns(raw.get("consumable_cooldowns", [])),
		"casting": raw.get("casting", {}) if typeof(raw.get("casting")) == TYPE_DICTIONARY else {},
	}


## `[{cooldown_group, remaining_secs}]` -> `{"potion": 12.5}` (absent group = ready).
static func _normalize_group_cooldowns(raw: Variant) -> Dictionary:
	var out := {}
	if typeof(raw) != TYPE_ARRAY:
		return out
	for entry in raw:
		if typeof(entry) == TYPE_DICTIONARY:
			out[str(entry.get("cooldown_group", ""))] = float(entry.get("remaining_secs", 0.0))
	return out


## `[{slot, remaining_secs}]` -> `{"q": 3.2, ...}` (absent slot = ready).
static func _normalize_cooldowns(raw: Variant) -> Dictionary:
	var out := {}
	if typeof(raw) != TYPE_ARRAY:
		return out
	for entry in raw:
		if typeof(entry) == TYPE_DICTIONARY:
			out[str(entry.get("slot", "")).to_lower()] = float(entry.get("remaining_secs", 0.0))
	return out


static func vec2_from_dict(d: Variant) -> Vector3:
	if typeof(d) != TYPE_DICTIONARY:
		return Vector3.ZERO
	var dict: Dictionary = d
	return Vector3(float(dict.get("x", 0.0)), 0.0, float(dict.get("z", 0.0)))
