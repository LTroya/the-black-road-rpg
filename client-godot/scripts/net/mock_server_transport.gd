class_name MockServerTransport
extends GameTransport
## Dev-only isolated 30 Hz loopback server mock for standalone Milestone 1 client testing.
##
## IMPORTANT: This script is NOT part of Layer 3 gameplay logic; it stands in for Layer 2
## (`crates/game-server`) behind the exact same `GameTransport` (`ClientMessage` -> `ServerMessage`)
## boundary so the Godot client can be developed and tested offline when `game-server` isn't running.

const TICK_RATE_HZ := 30.0
const TICK_DT := 1.0 / TICK_RATE_HZ
var _half_extent := 24.0
const HERO_ID := 2
## Mirrors `game-server`'s `ATTACK_MOVE_ACQUIRE_RADIUS`.
const MOCK_ATTACK_MOVE_RADIUS := 9.0
## Fallback for a fresh checkout before the first data bake.
const MOCK_WAYPOINT_POS := Vector3(-8.5, 0.0, -1.0)
## Baked server obstacles per zone (`scripts/bake-client-data.py`).
const BAKED_LAYOUT_PATH := "res://data/zones.json"
const BAKED_OBSTACLES_PATH := "res://data/obstacles.json"
const DUMMY_STANDARD_ID := 1
const DUMMY_ARMORED_ID := 3

const HERO_MOVE_SPEED := 6.8
const HERO_ATTACK_RANGE := 2.75
const HERO_ATTACK_INTERVAL := 1.05

var _running: bool = false
var _accumulator: float = 0.0
var _tick: int = 0
var _rng := RandomNumberGenerator.new()

var _hero_name: String = "Vanguard"
var _hero_class_id: String = "spartan_warlord"
var _hero_pos := Vector3(0.0, 0.0, 6.0)
var _hero_facing: float = PI
var _hero_move_target := Vector3(0.0, 0.0, 6.0)
var _hero_has_move_target: bool = false
var _hero_attack_target_id: int = 0
var _hero_hp: float = 1200.0
var _potion_cd: float = 0.0
var _hero_max_hp: float = 1200.0
var _hero_resource: float = 35.0
var _hero_resource_type: String = ""
## Class attack range from the class list (ranged heroes shoot from afar in the sandbox too).
var _hero_attack_range: float = HERO_ATTACK_RANGE
var _hero_max_resource: float = 100.0
var _hero_attack_cd: float = 0.0
## Offline sandbox hotbar (generic stand-ins, not class abilities: real rules live in game-server).
## `vfx_id`s reuse the live styles so the sandbox exercises the same effects.
## Sandbox potion belt (unlimited, one shared "potion" cooldown) and what each drink restores.
const MOCK_BELT := [
	{"item_template_id": "draught_minor_healing", "display_name": "Minor Healing Draught", "description": "Restores 30% of your health.", "rarity": "common", "quantity": -1, "cooldown_group": "potion", "cooldown_secs": 20.0, "required_level": 1},
	{"item_template_id": "draught_restoration", "display_name": "Restoration Draught", "description": "Restores 40% of your resource.", "rarity": "common", "quantity": -1, "cooldown_group": "potion", "cooldown_secs": 20.0, "required_level": 1},
]
const MOCK_BELT_EFFECTS := {"draught_minor_healing": [0.3, 0.0], "draught_restoration": [0.0, 0.4]}
const MOCK_POTION_COOLDOWN := 20.0

const MOCK_HOTBAR := [
	{"slot": "q", "ability_id": "mock_q_strike", "display_name": "Strike", "target_type": "single_enemy", "range": 4.5, "radius": 0.0, "cast_time_secs": 0.0, "cooldown_secs": 4.0, "resource_cost": 0.0, "vfx_id": "vfx_shield_bash"},
	{"slot": "w", "ability_id": "mock_w_cleave", "display_name": "Cleave", "target_type": "single_enemy", "range": 5.5, "radius": 0.0, "cast_time_secs": 0.0, "cooldown_secs": 6.0, "resource_cost": 0.0, "vfx_id": "vfx_eviscerate"},
	{"slot": "e", "ability_id": "mock_e_rally", "display_name": "Rally", "target_type": "self_only", "range": 0.0, "radius": 0.0, "cast_time_secs": 0.0, "cooldown_secs": 8.0, "resource_cost": 0.0, "vfx_id": "vfx_holy_mend"},
	{"slot": "r", "ability_id": "mock_r_cataclysm", "display_name": "Cataclysm", "target_type": "ground_aoe", "range": 12.0, "radius": 4.2, "cast_time_secs": 0.0, "cooldown_secs": 10.0, "resource_cost": 0.0, "vfx_id": "vfx_frost_nova"},
	{"slot": "d", "ability_id": "mock_d_dash", "display_name": "Dash", "target_type": "ground_aoe", "range": 5.0, "radius": 0.0, "cast_time_secs": 0.0, "cooldown_secs": 5.0, "resource_cost": 0.0, "vfx_id": "vfx_shadowstep"},
]

var _hero_ability_cds := {"q": 0.0, "w": 0.0, "e": 0.0, "r": 0.0, "d": 0.0}

var _dummies: Dictionary = {}
## Offline stand-in for the server's XP bar (flat 100 per level; the real curve is server-side).
const MOCK_XP_PER_LEVEL := 100
const MOCK_XP_PER_KILL := 40
var _hero_level: int = 1
var _hero_xp_into: int = 0
## Stand-in for the room's point budget (5 per level, like `rpg_core::stats`); stats untouched.
var _hero_allocated := {"strength": 0, "agility": 0, "intelligence": 0}
var _pending_events: Array = []


func _ready() -> void:
	_rng.seed = 0xB1AC04D


func connect_to_endpoint(
	_endpoint: String = "local://mock-30hz",
	_wire_format: WireFormat = WireFormat.JSON,
	hello_options: Dictionary = {}
) -> void:
	_hero_name = str(hello_options.get("display_name", "Vanguard")).strip_edges()
	if _hero_name.is_empty():
		_hero_name = "Vanguard"
	_hero_class_id = str(hello_options.get("class_id", "spartan_warlord")).strip_edges()
	_hero_resource_type = str(hello_options.get("resource_type", ""))
	var class_range := float(hello_options.get("attack_range", 0.0))
	_hero_attack_range = class_range if class_range > 0.0 else HERO_ATTACK_RANGE
	_reset_world()
	var layout := baked_layout()
	var town: Dictionary = layout.get("sanctuary_town", {})
	var road: Dictionary = layout.get("ashen_road", {})
	_half_extent = float(town.get("half_extent", 24.0))
	var sites := Protocol.normalize_sites(town.get("sites", []))
	for site in sites:
		if site.service == "training":
			_dummies[DUMMY_STANDARD_ID].pos = site.pos
	_running = true
	connected.emit("local://mock-30hz")

	var descriptors: Array = [
		{
			"id": HERO_ID,
			"display_name": _hero_name,
			"kind": "player",
			"class_id": _hero_class_id,
			"resource_type": _hero_resource_type,
			"visual_rig_id": "rig_%s" % _hero_class_id,
			"level": _start_level(hello_options),
			"xp": _mock_xp_progress(),
			"boss_id": "",
			"pos": _hero_pos,
			"facing_radians": _hero_facing,
			"hp": _hero_hp,
			"max_hp": _hero_max_hp,
			"resource": _hero_resource,
			"max_resource": _hero_max_resource,
			"attack_range": _hero_attack_range,
			"move_speed": HERO_MOVE_SPEED,
			"active_statuses": [],
			"abilities": MOCK_HOTBAR.duplicate(true),
			"consumables": MOCK_BELT.duplicate(true),
		}
	]
	for id in _dummies.keys():
		var d: Dictionary = _dummies[id]
		descriptors.append({
			"id": id,
			"display_name": d["name"],
			"kind": "training_dummy",
			"class_id": "",
			"visual_rig_id": "",
			"level": 1,
			"boss_id": "",
			"pos": d["pos"],
			"facing_radians": d["facing"],
			"hp": d["hp"],
			"max_hp": d["max_hp"],
			"resource": 0.0,
			"max_resource": 100.0,
			"attack_range": 0.0,
			"move_speed": 0.0,
			"active_statuses": [],
		})

	welcome_received.emit({
		"your_entity_id": HERO_ID,
		"tick_rate_hz": int(TICK_RATE_HZ),
		"zone_id": "sanctuary_town",
		"half_extent": _half_extent,
		"zone_name": town.get("display_name", "Sanctuary Outpost"),
		"sites": sites,
		"room_id": "00000000-0000-0000-0000-000000000001",
		"entities": descriptors,
		"waypoint": {
			"pos": Protocol.vec2_from_dict(town.waypoint_pos) if town.has("waypoint_pos") else MOCK_WAYPOINT_POS,
			"use_radius": 4.5,
			"destinations": [{"zone_id": "ashen_road", "display_name": "The Ashen Road", "route": "road", "recommended_level_min": 1, "recommended_level_max": int(road.get("recommended_level_max", 12))}],
		},
		"obstacles": baked_zone_obstacles("sanctuary_town"),
	})
	_emit_snapshot()


static func baked_layout() -> Dictionary:
	if FileAccess.file_exists(BAKED_LAYOUT_PATH):
		var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(BAKED_LAYOUT_PATH))
		if parsed is Dictionary:
			return parsed
	return {}


## The zone's server obstacles as baked by `scripts/bake-client-data.py` (raw `ObstacleDef`s, the
## shape the server sends), so the offline town looks like the real one; `[]` when not baked.
## The sandbox itself does not collide against them.
static func baked_zone_obstacles(zone_id: String) -> Array:
	if not FileAccess.file_exists(BAKED_OBSTACLES_PATH):
		return []
	var parsed: Variant = JSON.parse_string(FileAccess.get_file_as_string(BAKED_OBSTACLES_PATH))
	if typeof(parsed) != TYPE_DICTIONARY:
		return []
	var list: Variant = (parsed as Dictionary).get(zone_id, [])
	return Protocol.normalize_obstacles(list)


func disconnect_transport(reason: String = "Stopped local sandbox") -> void:
	if not _running:
		return
	_running = false
	disconnected.emit(reason)


func is_transport_connected() -> bool:
	return _running


func get_transport_label() -> String:
	return "Local 30 Hz Mock"


func send_ping() -> bool:
	if not _running:
		return false
	pong_received.emit(0, _tick)
	return true


func send_intent(intent: Dictionary) -> bool:
	if not _running:
		return false

	var intent_type := str(intent.get("type", ""))
	match intent_type:
		"move_to":
			var pos := Protocol.vec2_from_dict(intent.get("pos", {}))
			_hero_move_target = _clamp_arena(pos)
			_hero_has_move_target = true
			_hero_attack_target_id = 0
			return true
		"attack_move":
			# Stand-in for the server rule: the nearest target dummy within reach, else walk.
			var dest := _clamp_arena(Protocol.vec2_from_dict(intent.get("pos", {})))
			var best_id := 0
			var best_dist := MOCK_ATTACK_MOVE_RADIUS
			for id in _dummies.keys():
				var dist: float = Vector3(_dummies[id]["pos"]).distance_to(_hero_pos)
				if dist <= best_dist:
					best_dist = dist
					best_id = int(id)
			_hero_attack_target_id = best_id
			_hero_has_move_target = best_id == 0
			_hero_move_target = dest
			return true
		"attack_entity":
			var target_id := int(intent.get("target", 0))
			if _dummies.has(target_id):
				_hero_attack_target_id = target_id
				_hero_has_move_target = false
				return true
			return false
		"stop":
			_hero_has_move_target = false
			_hero_attack_target_id = 0
			return true
		"travel_waypoint":
			server_error_received.emit("sandbox_only", "The offline sandbox has a single zone: connect to a game server to travel.")
			return false
		"cast_ability":
			_handle_mock_ability(
				str(intent.get("slot", "")).to_lower(),
				intent.get("target", {})
			)
			return true
		"use_consumable":
			return _handle_mock_drink(str(intent.get("item_template_id", "")))
		"allocate_stats":
			return _handle_mock_allocate(intent.get("points", {}))
		_:
			return true


func _process(delta: float) -> void:
	if not _running:
		return
	_accumulator += minf(delta, 0.25)
	while _accumulator >= TICK_DT:
		_accumulator -= TICK_DT
		step_tick(TICK_DT)


func step_tick(dt: float) -> void:
	_tick += 1
	_hero_attack_cd = maxf(0.0, _hero_attack_cd - dt)
	for slot in _hero_ability_cds.keys():
		_hero_ability_cds[slot] = maxf(0.0, float(_hero_ability_cds[slot]) - dt)
	_potion_cd = maxf(0.0, _potion_cd - dt)

	if _hero_attack_target_id != 0 and _dummies.has(_hero_attack_target_id):
		var dummy: Dictionary = _dummies[_hero_attack_target_id]
		var dummy_pos: Vector3 = dummy["pos"]
		var to_target := dummy_pos - _hero_pos
		to_target.y = 0.0
		var dist := to_target.length()
		if dist > 0.001:
			_hero_facing = atan2(to_target.x, to_target.z)
		if dist > _hero_attack_range:
			var step := minf(HERO_MOVE_SPEED * dt, dist - _hero_attack_range + 0.05)
			_hero_pos = _clamp_arena(_hero_pos + to_target.normalized() * step)
		elif _hero_attack_cd <= 0.0:
			_perform_auto_attack(_hero_attack_target_id)
	elif _hero_has_move_target:
		var to_dest := _hero_move_target - _hero_pos
		to_dest.y = 0.0
		var dist := to_dest.length()
		if dist <= 0.08:
			_hero_pos = _hero_move_target
			_hero_has_move_target = false
		else:
			_hero_facing = atan2(to_dest.x, to_dest.z)
			var step := minf(HERO_MOVE_SPEED * dt, dist)
			_hero_pos = _clamp_arena(_hero_pos + to_dest.normalized() * step)

	for id in _dummies.keys():
		var d: Dictionary = _dummies[id]
		d["out_of_combat_secs"] = float(d["out_of_combat_secs"]) + dt
		var next_statuses: Array = []
		for st in d["statuses"]:
			var rem := float(st["remaining_secs"]) - dt
			if rem > 0.0:
				st["remaining_secs"] = rem
				next_statuses.append(st)
		d["statuses"] = next_statuses

		if float(d["out_of_combat_secs"]) > 5.0 and float(d["hp"]) < float(d["max_hp"]):
			var heal := minf(float(d["max_hp"]) - float(d["hp"]), float(d["max_hp"]) * 0.35 * dt)
			d["hp"] = float(d["hp"]) + heal
		_dummies[id] = d

	_emit_snapshot()


func _perform_auto_attack(target_id: int) -> void:
	_hero_attack_cd = HERO_ATTACK_INTERVAL
	_hero_resource = minf(_hero_max_resource, _hero_resource + 8.0)
	_apply_damage(target_id, _rng.randf_range(58.0, 82.0), 0.22)


func _handle_mock_ability(slot: String, target: Variant) -> void:
	var origin := _hero_pos
	var events_before := _pending_events.size()
	_run_mock_ability(slot, target)
	for i in range(events_before, _pending_events.size()):
		var ev: Dictionary = _pending_events[i]
		if str(ev.get("type", "")) != "ability_cast_started":
			continue
		var cast_target: Dictionary = ev.get("target", {})
		var pos := _hero_pos
		var targets: Array = []
		if str(cast_target.get("kind", "")) == "entity" and _dummies.has(int(cast_target.get("entity_id", 0))):
			pos = _dummies[int(cast_target["entity_id"])]["pos"]
			targets.append(int(cast_target["entity_id"]))
		elif str(cast_target.get("kind", "")) == "point":
			pos = Protocol.vec2_from_dict(cast_target.get("pos", {}))
		var info: Dictionary = {}
		for entry in MOCK_HOTBAR:
			if entry["slot"] == slot:
				info = entry
		_pending_events.append({
			"type": "ability_resolved",
			"caster": HERO_ID,
			"ability_id": str(ev.get("ability_id", "")),
			"vfx_id": str(info.get("vfx_id", "")),
			"origin": Protocol.vec2_dict(origin),
			"pos": Protocol.vec2_dict(pos),
			"radius": float(info.get("radius", 0.0)),
			"targets": targets,
		})
		break


func _run_mock_ability(slot: String, target: Variant) -> void:
	if not _hero_ability_cds.has(slot) or float(_hero_ability_cds[slot]) > 0.0:
		return

	var target_dict: Dictionary = target if typeof(target) == TYPE_DICTIONARY else {}
	var target_id := int(target_dict.get("entity_id", _hero_attack_target_id))
	if target_id == 0:
		target_id = DUMMY_STANDARD_ID

	match slot:
		"q":
			if not _dummies.has(target_id):
				return
			var d_pos: Vector3 = _dummies[target_id]["pos"]
			if _hero_pos.distance_to(d_pos) > 4.5:
				return
			_hero_ability_cds["q"] = 4.0
			_pending_events.append({
				"type": "ability_cast_started",
				"caster": HERO_ID,
				"ability_id": "mock_q_strike",
				"target": Protocol.cast_target_entity(target_id),
			})
			_add_dummy_status(target_id, "sundered", 6.0, 3)
			_apply_damage(target_id, _rng.randf_range(120.0, 155.0), 0.30)
		"w":
			if not _dummies.has(target_id):
				return
			var d_pos: Vector3 = _dummies[target_id]["pos"]
			if _hero_pos.distance_to(d_pos) > 5.5:
				return
			_hero_ability_cds["w"] = 6.0
			_pending_events.append({
				"type": "ability_cast_started",
				"caster": HERO_ID,
				"ability_id": "mock_w_cleave",
				"target": Protocol.cast_target_entity(target_id),
			})
			var has_sunder := _dummy_has_status(target_id, "sundered")
			_apply_damage(target_id, 210.0 if has_sunder else 135.0, 1.0 if has_sunder else 0.25)
		"e":
			_hero_ability_cds["e"] = 8.0
			var heal := 180.0
			_hero_hp = minf(_hero_max_hp, _hero_hp + heal)
			_pending_events.append({
				"type": "ability_cast_started",
				"caster": HERO_ID,
				"ability_id": "mock_e_rally",
				"target": Protocol.cast_target_self(),
			})
			_pending_events.append({
				"type": "healing_done",
				"source": HERO_ID,
				"target": HERO_ID,
				"amount": heal,
			})
		"r":
			_hero_ability_cds["r"] = 10.0
			var aoe_pos := Protocol.vec2_from_dict(target_dict.get("pos", {}))
			if str(target_dict.get("kind", "")) != "point":
				aoe_pos = _dummies[target_id]["pos"] if _dummies.has(target_id) else _hero_pos
			_pending_events.append({
				"type": "ability_cast_started",
				"caster": HERO_ID,
				"ability_id": "mock_r_cataclysm",
				"target": Protocol.cast_target_point(aoe_pos),
			})
			_pending_events.append({
				"type": "boss_telegraph",
				"boss": DUMMY_STANDARD_ID,
				"pos": Protocol.vec2_dict(aoe_pos),
				"radius": 3.5,
				"detonate_in_secs": 1.6,
			})
			for id in _dummies.keys():
				if Vector3(_dummies[id]["pos"]).distance_to(aoe_pos) <= 4.2:
					_apply_damage(id, _rng.randf_range(240.0, 310.0), 0.45)
		"d":
			_hero_ability_cds["d"] = 5.0
			var dest := Protocol.vec2_from_dict(target_dict.get("pos", {}))
			if str(target_dict.get("kind", "")) == "point":
				var dir := dest - _hero_pos
				dir.y = 0.0
				if dir.length() > 0.05:
					_hero_facing = atan2(dir.x, dir.z)
					_hero_pos = _clamp_arena(_hero_pos + dir.normalized() * minf(5.0, dir.length()))
					_hero_has_move_target = false
			_pending_events.append({
				"type": "ability_cast_started",
				"caster": HERO_ID,
				"ability_id": "mock_d_dash",
				"target": target_dict,
			})


func _apply_damage(target_id: int, raw_amount: float, crit_chance: float) -> void:
	if not _dummies.has(target_id):
		return
	var d: Dictionary = _dummies[target_id]
	var is_crit := _rng.randf() < crit_chance
	var dmg := raw_amount * (1.75 if is_crit else 1.0)
	var blocked := 0.0
	if bool(d["armored"]) and _rng.randf() < 0.45:
		blocked = snappedf(dmg * 0.28, 1.0)
		dmg = maxf(1.0, dmg - blocked)
	dmg = snappedf(dmg, 1.0)

	d["hp"] = float(d["hp"]) - dmg
	d["out_of_combat_secs"] = 0.0
	var killed := float(d["hp"]) <= 0.0
	if killed:
		d["hp"] = float(d["max_hp"])
	_dummies[target_id] = d

	_pending_events.append({
		"type": "damage_dealt",
		"source": HERO_ID,
		"target": target_id,
		"amount": dmg,
		"is_crit": is_crit,
		"blocked": blocked,
	})
	if killed:
		# Mirrors Layer 2's personal roll so the loot toast can be previewed offline (never saved).
		_pending_events.append({
			"type": "loot_dropped",
			"recipient": HERO_ID,
			"source": target_id,
			"items": [{"item_template_id": "mat_living_bark", "display_name": "Living Bark", "rarity": "common", "quantity": _rng.randi_range(1, 3)}],
			"gold": _rng.randi_range(2, 6),
			"saved": false,
		})
		_grant_mock_xp(target_id)


func _start_level(hello_options: Dictionary) -> int:
	_hero_level = maxi(1, int(hello_options.get("level", 1)))
	_hero_xp_into = 0
	_hero_allocated = {"strength": 0, "agility": 0, "intelligence": 0}
	_queue_stat_points()
	return _hero_level


func _unspent_points() -> int:
	return (_hero_level - 1) * 5 - int(_hero_allocated["strength"]) - int(_hero_allocated["agility"]) - int(_hero_allocated["intelligence"])


func _queue_stat_points() -> void:
	_pending_events.append({"type": "stat_points_updated", "entity": HERO_ID, "stat_points": _unspent_points(), "allocated": _hero_allocated.duplicate(), "stats": {"max_hp": _hero_max_hp, "max_resource": _hero_max_resource}})


func _handle_mock_allocate(points: Dictionary) -> bool:
	var asked := 0
	for key in _hero_allocated:
		asked += maxi(0, int(points.get(key, 0)))
	if asked == 0:
		server_error_received.emit("zero_allocation", "stat allocation must spend at least 1 point")
		return false
	if asked > _unspent_points():
		server_error_received.emit("no_stat_points", "insufficient stat points")
		return false
	for key in _hero_allocated:
		_hero_allocated[key] = int(_hero_allocated[key]) + maxi(0, int(points.get(key, 0)))
	_queue_stat_points()
	return true


func _mock_xp_progress() -> Dictionary:
	return {"level": _hero_level, "total_xp": (_hero_level - 1) * MOCK_XP_PER_LEVEL + _hero_xp_into, "into_level": _hero_xp_into, "to_next": MOCK_XP_PER_LEVEL}


func _grant_mock_xp(source_id: int) -> void:
	_hero_xp_into += MOCK_XP_PER_KILL
	var leveled := _hero_xp_into >= MOCK_XP_PER_LEVEL
	if leveled:
		_hero_xp_into -= MOCK_XP_PER_LEVEL
		_hero_level += 1
	_pending_events.append({"type": "xp_gained", "recipient": HERO_ID, "source": source_id, "amount": MOCK_XP_PER_KILL, "progress": _mock_xp_progress(), "saved": false})
	if leveled:
		_hero_hp = _hero_max_hp
		_pending_events.append({"type": "level_up", "entity": HERO_ID, "level": _hero_level, "max_hp": _hero_max_hp, "max_resource": _hero_max_resource, "stat_points": _unspent_points()})


func _add_dummy_status(target_id: int, status_id: String, duration: float, max_stacks: int) -> void:
	var d: Dictionary = _dummies[target_id]
	var statuses: Array = d["statuses"]
	for st in statuses:
		if str(st["status_id"]) == status_id:
			st["stacks"] = mini(max_stacks, int(st["stacks"]) + 1)
			st["remaining_secs"] = duration
			return
	statuses.append({
		"status_id": status_id,
		"stacks": 1,
		"remaining_secs": duration,
	})


func _dummy_has_status(target_id: int, status_id: String) -> bool:
	var d: Dictionary = _dummies[target_id]
	for st in d["statuses"]:
		if str(st["status_id"]) == status_id:
			return true
	return false


func _emit_snapshot() -> void:
	var entities: Array = [
		{
			"id": HERO_ID,
			"pos": _hero_pos,
			"facing_radians": _hero_facing,
			"hp": _hero_hp,
			"max_hp": _hero_max_hp,
			"resource": _hero_resource,
			"max_resource": _hero_max_resource,
			"active_statuses": [],
			"cooldowns": _active_cooldowns(),
			"consumable_cooldowns": {"potion": _potion_cd} if _potion_cd > 0.0 else {},
			"casting": {},
		}
	]
	for id in _dummies.keys():
		var d: Dictionary = _dummies[id]
		entities.append({
			"id": id,
			"pos": d["pos"],
			"facing_radians": d["facing"],
			"hp": d["hp"],
			"max_hp": d["max_hp"],
			"resource": 0.0,
			"max_resource": 100.0,
			"active_statuses": d["statuses"].duplicate(true),
		})

	var events := _pending_events.duplicate(true)
	_pending_events.clear()

	snapshot_received.emit({
		"tick": _tick,
		"zone_id": "sanctuary_town",
		"entities": entities,
		"events": events,
	})


## Mirrors the server's potion rules closely enough for offline UI work (shared cooldown,
## no waste at full bars); the real checks live in `rpg_core::consumables`.
func _handle_mock_drink(item_id: String) -> bool:
	if not MOCK_BELT_EFFECTS.has(item_id):
		server_error_received.emit("not_consumable", "'%s' is not a consumable" % item_id)
		return false
	if _potion_cd > 0.0:
		server_error_received.emit("consumable_on_cooldown", "Potions are ready in %ds" % ceili(_potion_cd))
		return false
	var effect: Array = MOCK_BELT_EFFECTS[item_id]
	var healed := minf(_hero_max_hp - _hero_hp, _hero_max_hp * float(effect[0]))
	var restored := minf(_hero_max_resource - _hero_resource, _hero_max_resource * float(effect[1]))
	if healed <= 0.0 and restored <= 0.0:
		server_error_received.emit("consumable_no_effect", "It would have no effect")
		return false
	_hero_hp += healed
	_hero_resource += restored
	_potion_cd = MOCK_POTION_COOLDOWN
	var name := item_id
	for slot in MOCK_BELT:
		if slot["item_template_id"] == item_id:
			name = slot["display_name"]
	_pending_events.append({
		"type": "consumable_used",
		"entity": HERO_ID,
		"item_template_id": item_id,
		"display_name": name,
		"hp_restored": healed,
		"resource_restored": restored,
		"status_id": null,
		"remaining": null,
		"cooldown_group": "potion",
		"cooldown_secs": MOCK_POTION_COOLDOWN,
	})
	return true


func _active_cooldowns() -> Dictionary:
	var out := {}
	for slot in _hero_ability_cds.keys():
		if float(_hero_ability_cds[slot]) > 0.0:
			out[slot] = float(_hero_ability_cds[slot])
	return out


func _reset_world() -> void:
	_tick = 0
	_accumulator = 0.0
	_potion_cd = 0.0
	_hero_pos = Vector3(0.0, 0.0, 6.0)
	_hero_facing = PI
	_hero_move_target = _hero_pos
	_hero_has_move_target = false
	_hero_attack_target_id = 0
	_hero_hp = _hero_max_hp
	_hero_resource = 35.0
	_hero_attack_cd = 0.0
	for slot in _hero_ability_cds.keys():
		_hero_ability_cds[slot] = 0.0
	_pending_events.clear()

	_dummies = {
		DUMMY_STANDARD_ID: {
			"name": "Training Dummy",
			"pos": Vector3(-2.5, 0.0, -3.0),
			"facing": 0.15,
			"hp": 5000.0,
			"max_hp": 5000.0,
			"armored": false,
			"out_of_combat_secs": 0.0,
			"statuses": [],
		},
		DUMMY_ARMORED_ID: {
			"name": "Armored Dummy",
			"pos": Vector3(3.5, 0.0, -3.0),
			"facing": -0.25,
			"hp": 8000.0,
			"max_hp": 8000.0,
			"armored": true,
			"out_of_combat_secs": 0.0,
			"statuses": [],
		},
	}


func _clamp_arena(p: Vector3) -> Vector3:
	return Vector3(
		clampf(p.x, -_half_extent, _half_extent),
		0.0,
		clampf(p.z, -_half_extent, _half_extent)
	)
