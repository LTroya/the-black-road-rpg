class_name MainClient
extends Node3D
## Root Layer 3 thin client coordinator for Black Road RPG (Milestone 1).
##
## Architectural invariant:
## - Never computes authoritative movement, damage, loot, or cooldowns.
## - Translates player input into `Protocol.intent_*` payloads wrapped in `ClientMessage::Intent`.
## - Applies incoming `ServerMessage`s (`Welcome`, `EntitySpawned`, `EntityDespawned`, `Snapshot`,
##   `Pong`, `Error`) to interpolated `WorldEntity` visuals, VFX, and HUD.

const ENTITY_SCENE: PackedScene = preload("res://scenes/entities/world_entity.tscn")
const PRODUCTION_WS_URL := "wss://blackroad.brokenbutfine.xyz/ws"
const DEFAULT_LOCAL_WS_URL := "ws://127.0.0.1:8100/ws"

@onready var zone_manager: ZoneManager = $ZoneManager
@onready var entities_root: Node3D = $EntitiesRoot
@onready var vfx_root: Node3D = $VfxRoot
@onready var iso_camera: IsometricCamera = $IsometricCamera
@onready var input_controller: InputController = $InputController
@onready var ws_transport: WebSocketTransport = $WebSocketTransport
@onready var mock_transport: MockServerTransport = $MockServerTransport
@onready var hud: GameHUD = $HUD

var _active_transport: GameTransport = null
var _entities: Dictionary = {} # int -> WorldEntity
var _descriptors: Dictionary = {} # int -> EntityDescriptor dict

var _local_entity_id: int = 0
var _selected_entity_id: int = 0
var _hovered_entity_id: int = 0

var _last_tick: int = 0
var _last_rtt_ms: int = -1
var _snapshot_times: Array[float] = []
var _telemetry_timer: float = 0.0


func _ready() -> void:
	zone_manager.ensure_zone_loaded(ZoneManager.DEFAULT_ZONE_ID)
	input_controller.camera = iso_camera.get_camera()
	hud.set_available_classes(_load_class_choices())

	_wire_transport(ws_transport)
	_wire_transport(mock_transport)
	_wire_input()
	_wire_hud()
	iso_camera.lock_changed.connect(func(locked: bool) -> void: hud.set_camera_locked(locked))

	var env_url := OS.get_environment("BLACK_ROAD_WS_URL").strip_edges()
	var cli_ws := _get_cli_arg_value("--ws=")
	var cli_fmt := _get_cli_arg_value("--format=").to_lower()
	var force_mock := OS.get_cmdline_user_args().has("--mock") or OS.get_cmdline_args().has("--mock")
	var is_exported_build := OS.has_feature("template")  # Godot 4: "template" = exported build (no "standalone" tag)
	var default_url := PRODUCTION_WS_URL if is_exported_build else DEFAULT_LOCAL_WS_URL
	var initial_url := cli_ws if not cli_ws.is_empty() else (env_url if not env_url.is_empty() else default_url)
	var wire_fmt := GameTransport.WireFormat.MSGPACK if cli_fmt == "msgpack" else GameTransport.WireFormat.JSON
	hud.set_default_ws_url(initial_url)

	if not force_mock and (is_exported_build or not cli_ws.is_empty() or not env_url.is_empty()):
		_connect_websocket(initial_url, wire_fmt, hud.get_hello_options())
	else:
		# Default to Local 30Hz Mock when launched in editor/headless without a game-server URL,
		# so Milestone 1 click-to-move & target dummy combat are immediately playable.
		_start_local_mock(hud.get_hello_options())


func _process(delta: float) -> void:
	_telemetry_timer += delta
	if _telemetry_timer >= 0.2:
		_telemetry_timer = 0.0
		hud.set_telemetry(
			_last_tick,
			_compute_snapshot_hz(),
			Engine.get_frames_per_second(),
			_entities.size(),
			_last_rtt_ms
		)


func _wire_transport(transport: GameTransport) -> void:
	transport.connected.connect(_on_transport_connected.bind(transport))
	transport.disconnected.connect(_on_transport_disconnected.bind(transport))
	transport.connection_error.connect(_on_transport_error.bind(transport))
	transport.welcome_received.connect(_on_welcome_received.bind(transport))
	transport.entity_spawned.connect(_on_entity_spawned.bind(transport))
	transport.entity_despawned.connect(_on_entity_despawned.bind(transport))
	transport.snapshot_received.connect(_on_snapshot_received.bind(transport))
	transport.pong_received.connect(_on_pong_received.bind(transport))
	transport.server_error_received.connect(_on_server_error.bind(transport))


func _wire_input() -> void:
	input_controller.move_to_requested.connect(_on_move_to_requested)
	input_controller.attack_entity_requested.connect(_on_attack_entity_requested)
	input_controller.stop_requested.connect(_on_stop_requested)
	input_controller.select_entity_requested.connect(_on_select_entity_requested)
	input_controller.hover_entity_changed.connect(_on_hover_entity_changed)
	input_controller.cast_ability_requested.connect(_on_cast_ability_requested)


func _wire_hud() -> void:
	hud.connect_ws_requested.connect(_connect_websocket)
	hud.start_mock_requested.connect(_start_local_mock)
	hud.hero_class_changed.connect(_on_hero_class_changed)
	hud.disconnect_requested.connect(_disconnect_active)
	hud.ability_slot_clicked.connect(func(slot: String) -> void: input_controller.trigger_ability_slot(slot))
	hud.toggle_camera_lock_requested.connect(func() -> void: iso_camera.set_camera_locked(not iso_camera.camera_locked))


func _connect_websocket(url: String, wire_format: GameTransport.WireFormat, hello_options: Dictionary) -> void:
	_disconnect_active()
	_active_transport = ws_transport
	hud.set_connection_state(false, "Connecting...", false)
	hud.push_combat_log("[color=#7fb8ff]Connecting to %s (%s)...[/color]" % [url, "MsgPack" if wire_format == GameTransport.WireFormat.MSGPACK else "JSON"])
	ws_transport.connect_to_endpoint(url, wire_format, hello_options)


## The server only learns the hero class in the Hello handshake, so picking another class
## rejoins on the same transport to spawn the new hero.
func _on_hero_class_changed(hello_options: Dictionary) -> void:
	if _active_transport == mock_transport:
		_start_local_mock(hello_options)
	elif _active_transport == ws_transport:
		_connect_websocket(hud.get_ws_url(), hud.get_wire_format(), hello_options)


func _start_local_mock(hello_options: Dictionary) -> void:
	_disconnect_active()
	_active_transport = mock_transport
	mock_transport.connect_to_endpoint("local://mock-30hz", GameTransport.WireFormat.JSON, hello_options)


func _disconnect_active() -> void:
	if _active_transport != null:
		_active_transport.disconnect_transport("Switched transport")
		_active_transport = null
	_clear_world_entities()
	hud.set_connection_state(false, "Disconnected", false)


func _on_transport_connected(endpoint: String, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	var is_mock := (transport == mock_transport)
	hud.set_connection_state(true, transport.get_transport_label(), is_mock)
	hud.push_combat_log("[color=#5ee28a]Connected:[/color] %s" % endpoint)


func _on_transport_disconnected(reason: String, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	hud.set_connection_state(false, "Disconnected", false)
	hud.push_combat_log("[color=#e88a68]Disconnected:[/color] %s" % reason)


func _on_transport_error(message: String, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	hud.set_connection_state(false, "Connection Error", false)
	hud.push_combat_log("[color=#ff6464]Connection error:[/color] %s" % message)


func _on_server_error(code: String, message: String, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	hud.push_combat_log("[color=#ff6464]Server error [%s]:[/color] %s" % [code, message])


func _on_pong_received(rtt_ms: int, _server_tick: int, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	_last_rtt_ms = rtt_ms


func _on_welcome_received(welcome: Dictionary, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	_clear_world_entities()
	_local_entity_id = int(welcome.get("your_entity_id", 0))
	var zone_id := str(welcome.get("zone_id", ZoneManager.DEFAULT_ZONE_ID))
	zone_manager.ensure_zone_loaded(zone_id)
	hud.set_zone_name(zone_id)

	var entities_list: Array = welcome.get("entities", [])
	for desc in entities_list:
		if typeof(desc) == TYPE_DICTIONARY:
			_spawn_from_descriptor(desc)

	var local_ent: WorldEntity = _entities.get(_local_entity_id, null)
	if local_ent != null:
		iso_camera.set_follow_target(local_ent)
		hud.update_player_vitals(local_ent)

	var hz := int(welcome.get("tick_rate_hz", 30))
	hud.push_combat_log("[color=#9ec5fe]Joined %s as entity #%d (%d Hz)[/color]" % [zone_id, _local_entity_id, hz])


func _on_entity_spawned(descriptor: Dictionary, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	var ent := _spawn_from_descriptor(descriptor)
	if ent != null and ent.entity_id != _local_entity_id:
		hud.push_combat_log("[color=#8be9fd]%s entered the zone[/color]" % ent.display_name)


func _on_entity_despawned(entity_id: int, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	_despawn_entity(entity_id)


func _on_snapshot_received(snapshot: Dictionary, transport: GameTransport) -> void:
	if transport != _active_transport:
		return

	_record_snapshot_timestamp()
	_last_tick = int(snapshot.get("tick", _last_tick))

	var zone_id := str(snapshot.get("zone_id", ZoneManager.DEFAULT_ZONE_ID))
	if zone_id != zone_manager.current_zone_id:
		zone_manager.ensure_zone_loaded(zone_id)
	hud.set_zone_name(zone_id)

	var entities_data: Array = snapshot.get("entities", [])
	if _local_entity_id == 0 and not entities_data.is_empty():
		var lowest_id := int(entities_data[0].get("id", 0))
		for e in entities_data:
			lowest_id = mini(lowest_id, int(e.get("id", lowest_id)))
		_local_entity_id = lowest_id

	var seen_ids := {}
	for raw_ent in entities_data:
		var eid := int(raw_ent.get("id", 0))
		if eid <= 0:
			continue
		seen_ids[eid] = true
		var ent := _get_or_spawn_entity(eid, raw_ent)
		ent.push_snapshot(raw_ent)

	for existing_id in _entities.keys():
		if not seen_ids.has(existing_id):
			_despawn_entity(existing_id)

	var local_ent: WorldEntity = _entities.get(_local_entity_id, null)
	if local_ent != null:
		iso_camera.set_follow_target(local_ent)
	hud.update_player_vitals(local_ent)
	hud.update_target_vitals(_entities.get(_selected_entity_id, null))

	var events: Array = snapshot.get("events", [])
	for ev in events:
		if typeof(ev) == TYPE_DICTIONARY:
			_handle_combat_event(ev)


func _spawn_from_descriptor(desc: Dictionary) -> WorldEntity:
	var eid := int(desc.get("id", 0))
	if eid <= 0:
		return null
	_descriptors[eid] = desc
	var ent := _get_or_spawn_entity(eid, desc)
	ent.push_snapshot(desc)
	return ent


func _get_or_spawn_entity(eid: int, raw_ent: Dictionary) -> WorldEntity:
	if _entities.has(eid):
		return _entities[eid]

	var node := ENTITY_SCENE.instantiate() as WorldEntity
	entities_root.add_child(node)
	var desc: Dictionary = _descriptors.get(eid, raw_ent)
	var role := _resolve_visual_role(eid, desc)
	var label := str(desc.get("display_name", ""))
	node.configure(eid, role, label, str(desc.get("visual_rig_id", "")))
	_entities[eid] = node
	return node


func _despawn_entity(eid: int) -> void:
	if _entities.has(eid):
		var stale: WorldEntity = _entities[eid]
		if is_instance_valid(stale):
			stale.queue_free()
		_entities.erase(eid)
	_descriptors.erase(eid)
	if _selected_entity_id == eid:
		_selected_entity_id = 0
		hud.update_target_vitals(null)
	if _hovered_entity_id == eid:
		_hovered_entity_id = 0


func _resolve_visual_role(eid: int, desc: Dictionary) -> WorldEntity.VisualRole:
	if eid == _local_entity_id:
		return WorldEntity.VisualRole.LOCAL_PLAYER
	var kind := str(desc.get("kind", "")).to_lower()
	match kind:
		"player", "ally":
			return WorldEntity.VisualRole.ALLY
		"training_dummy", "dummy":
			return WorldEntity.VisualRole.DUMMY
		"enemy", "hostile", "boss":
			return WorldEntity.VisualRole.HOSTILE
		_:
			return WorldEntity.VisualRole.DUMMY


func _handle_combat_event(ev: Dictionary) -> void:
	var ev_type := str(ev.get("type", ""))
	var cam := iso_camera.get_camera()

	match ev_type:
		"damage_dealt":
			var src_id := int(ev.get("source", 0))
			var tgt_id := int(ev.get("target", 0))
			var amount := float(ev.get("amount", 0.0))
			var is_crit := bool(ev.get("is_crit", false))
			var blocked := float(ev.get("blocked", 0.0))

			var src_ent: WorldEntity = _entities.get(src_id, null)
			var tgt_ent: WorldEntity = _entities.get(tgt_id, null)
			if src_ent != null:
				src_ent.trigger_attack_feedback()
			if tgt_ent != null:
				tgt_ent.trigger_hit_feedback(is_crit)
				var popup_txt := ("CRIT %d!" % roundi(amount)) if is_crit else ("-%d" % roundi(amount))
				if blocked > 0.5:
					popup_txt += " (%d blk)" % roundi(blocked)
				var col := Color(1.0, 0.78, 0.22) if is_crit else Color(1.0, 0.34, 0.28)
				hud.spawn_floating_text(cam, tgt_ent.get_head_world_position(), popup_txt, col, is_crit)

			var tgt_name := tgt_ent.display_name if tgt_ent != null else "#%d" % tgt_id
			var crit_tag := " [color=#ffd166](CRIT!)[/color]" if is_crit else ""
			var blk_tag := (" [color=#9ec5fe](%d blocked)[/color]" % roundi(blocked)) if blocked > 0.5 else ""
			hud.push_combat_log("[color=#ff756b]Hit %s for %d[/color]%s%s" % [tgt_name, roundi(amount), crit_tag, blk_tag])

		"healing_done":
			var tgt_id := int(ev.get("target", 0))
			var amount := float(ev.get("amount", 0.0))
			var tgt_ent: WorldEntity = _entities.get(tgt_id, null)
			if tgt_ent != null:
				hud.spawn_floating_text(cam, tgt_ent.get_head_world_position(), "+%d" % roundi(amount), Color(0.32, 0.96, 0.52), false)
			hud.push_combat_log("[color=#58e88a]Healed #%d for +%d[/color]" % [tgt_id, roundi(amount)])

		"ability_cast_started":
			var caster_id := int(ev.get("caster", 0))
			var ability_id := str(ev.get("ability_id", ""))
			var caster: WorldEntity = _entities.get(caster_id, null)
			if caster != null:
				caster.trigger_cast_feedback(ability_id)
			hud.push_combat_log("[color=#c5a3ff]Cast %s[/color]" % ability_id)

		"boss_telegraph":
			var pos := Protocol.vec2_from_dict(ev.get("pos", {}))
			var radius := float(ev.get("radius", 3.0))
			var detonate := float(ev.get("detonate_in_secs", 1.5))
			var ring := TelegraphRing.new()
			vfx_root.add_child(ring)
			ring.setup(pos, radius, detonate)
			hud.push_combat_log("[color=#ff5c5c]Warning: AoE telegraph (%.1fs)![/color]" % detonate)

		"personal_loot_dropped":
			var item_id := str(ev.get("item_instance_id", ""))
			hud.push_combat_log("[color=#f4d35e]Personal Loot dropped: %s[/color]" % item_id)


# ---------------------------------------------------------------------------
# Input -> ClientIntent emission (strictly thin Layer 3)
# ---------------------------------------------------------------------------

func _on_move_to_requested(world_pos: Vector3) -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	_active_transport.send_intent(Protocol.intent_move_to(world_pos))
	_spawn_click_indicator(world_pos, Color(0.28, 0.90, 0.85, 0.92))


func _on_attack_entity_requested(entity_id: int) -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	if entity_id == _local_entity_id:
		return
	_active_transport.send_intent(Protocol.intent_attack_entity(entity_id))
	var ent: WorldEntity = _entities.get(entity_id, null)
	if ent != null:
		_spawn_click_indicator(ent.global_position, Color(0.98, 0.30, 0.24, 0.95))


func _on_stop_requested() -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	_active_transport.send_intent(Protocol.intent_stop())


func _on_select_entity_requested(entity_id: int) -> void:
	if _selected_entity_id == entity_id:
		return
	var prev: WorldEntity = _entities.get(_selected_entity_id, null)
	if prev != null:
		prev.set_selected(false)
	_selected_entity_id = entity_id
	var next: WorldEntity = _entities.get(_selected_entity_id, null)
	if next != null:
		next.set_selected(true)
	hud.update_target_vitals(next)


func _on_hover_entity_changed(entity_id: int) -> void:
	if _hovered_entity_id == entity_id:
		return
	var prev: WorldEntity = _entities.get(_hovered_entity_id, null)
	if prev != null:
		prev.set_hovered(false)
	_hovered_entity_id = entity_id
	var next: WorldEntity = _entities.get(_hovered_entity_id, null)
	if next != null:
		next.set_hovered(true)


func _on_cast_ability_requested(slot: String, hovered_entity_id: int, ground_pos: Vector3) -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	var target: Dictionary
	if hovered_entity_id > 0 and hovered_entity_id != _local_entity_id:
		target = Protocol.cast_target_entity(hovered_entity_id)
	elif _selected_entity_id > 0 and _selected_entity_id != _local_entity_id and (slot == "q" or slot == "w"):
		target = Protocol.cast_target_entity(_selected_entity_id)
	elif slot == "e":
		target = Protocol.cast_target_self()
	else:
		target = Protocol.cast_target_point(ground_pos)

	_active_transport.send_intent(Protocol.intent_cast_ability(slot, target))


func _spawn_click_indicator(world_pos: Vector3, color: Color) -> void:
	var ind := ClickIndicator.new()
	vfx_root.add_child(ind)
	ind.setup(world_pos, color)


func _clear_world_entities() -> void:
	for ent in _entities.values():
		if is_instance_valid(ent):
			ent.queue_free()
	_entities.clear()
	_descriptors.clear()
	_local_entity_id = 0
	_selected_entity_id = 0
	_hovered_entity_id = 0
	_last_tick = 0
	_last_rtt_ms = -1
	_snapshot_times.clear()
	hud.update_player_vitals(null)
	hud.update_target_vitals(null)


func _record_snapshot_timestamp() -> void:
	var now := Time.get_ticks_msec() * 0.001
	_snapshot_times.append(now)
	while _snapshot_times.size() > 1 and now - _snapshot_times[0] > 1.5:
		_snapshot_times.pop_front()


func _compute_snapshot_hz() -> float:
	if _snapshot_times.size() < 2:
		return 0.0
	var span := _snapshot_times[_snapshot_times.size() - 1] - _snapshot_times[0]
	if span <= 0.001:
		return 0.0
	return float(_snapshot_times.size() - 1) / span


## Reads available class IDs & display names from `../data/classes.toml` when running from the
## repo so the lobby/connect selector stays data-driven without hardcoding class rules.
static func _load_class_choices() -> Array:
	var results: Array = []
	var candidate_paths := [
		ProjectSettings.globalize_path("res://../data/classes.toml"),
		"data/classes.toml",
	]
	for p in candidate_paths:
		if FileAccess.file_exists(p):
			var text := FileAccess.get_file_as_string(p)
			var current := {}
			for raw_line in text.split("\n"):
				var line := raw_line.strip_edges()
				if line == "[[classes]]":
					if current.has("id"):
						results.append(current)
					current = {}
				elif line.begins_with("id ="):
					current["id"] = _unquote(line.substr(4))
				elif line.begins_with("display_name ="):
					current["display_name"] = _unquote(line.substr(14))
			if current.has("id"):
				results.append(current)
			if not results.is_empty():
				return results

	# Minimal fallback when exported standalone without `../data/classes.toml`.
	return [
		{"id": "spartan_warlord", "display_name": "Spartan Warlord"},
		{"id": "cleric", "display_name": "Cleric"},
		{"id": "assassin", "display_name": "Assassin"},
		{"id": "magician", "display_name": "Magician"},
	]


static func _unquote(raw: String) -> String:
	var s := raw.strip_edges()
	if s.length() >= 2 and s.begins_with("\"") and s.ends_with("\""):
		return s.substr(1, s.length() - 2)
	return s


static func _get_cli_arg_value(prefix: String) -> String:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with(prefix):
			return arg.substr(prefix.length()).strip_edges()
	for arg in OS.get_cmdline_args():
		if arg.begins_with(prefix):
			return arg.substr(prefix.length()).strip_edges()
	return ""
