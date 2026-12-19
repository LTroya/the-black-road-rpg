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
## Short player-facing text for `rpg_core::casting::CastError` and `rpg_core::world::TravelError` codes.
const CAST_ERROR_TEXT := {
	"too_far_from_waypoint": "Stand at the waypoint stone",
	"in_combat": "Can't travel during a fight",
	"waypoint_not_reachable": "Waypoint not discovered yet",
	"already_there": "You are already here",
	"on_cooldown": "Not ready yet",
	"not_enough_resource": "Not enough resource",
	"no_valid_target": "No valid target",
	"already_casting": "Already casting",
	"unknown_ability_slot": "No ability on that key",
	"caster_dead": "You are dead",
	"too_far_from_altar": "Stand at the altar",
	"titan_already_awake": "The Titan is already awake",
	"unknown_altar": "There is no altar here",
	"consumable_on_cooldown": "Potion not ready yet",
	"consumable_no_effect": "It would have no effect now",
	"no_consumable_left": "None left on your belt",
	"level_too_low": "Your level is too low",
	"dead": "You are dead",
	"already_in_room": "This hero is already in the match",
	"equip_requirements": "You can't wear that yet",
	"bag_full": "Your bag is full",
	"wrong_slot": "That doesn't go there",
	"unknown_bag_item": "That item is gone",
	"empty_slot": "Nothing worn there",
	"not_sandbox": "Saved heroes use the inventory (I)",
	"no_stat_points": "No stat points left",
	"zero_allocation": "Pick a stat to raise",
}
## Goodbyes a game-server room sends before it lets the hero go (the socket closes right after).
const ROOM_GOODBYE_TEXT := {
	"lobby_closed": "The host closed the lobby. Everything you earned there is saved.",
	"server_stopping": "The game server is restarting. Your loot is saved; enter the world again from the lobby (L) in a moment.",
	"room_idle": "The match room closed after everyone left.",
	"stale_join_token": "That join ticket was already used. Press \"Enter world\" in the lobby (L) for a fresh one.",
	"missing_join_token": "Lobby rooms need a join ticket from your lobby (L).",
	"rate_limited": "Disconnected for sending too many commands. Enter the world again from the lobby (L).",
}
## A walk to the waypoint stone or an altar that hasn't arrived by then is dropped, so the
## travel menu or the Titan never pop up later just because the hero wandered past.
const PENDING_WALK_SECS := 15.0
## Bosses farther than this from the hero don't take over the top bar.
const BOSS_BAR_RANGE := 45.0
## Ranged auto-attack bolt (presentation only; abilities keep their own vfx_id styles).
const RANGED_BOLT_COLOR := Color(0.62, 0.8, 1.0)
const DOT_POPUP_COLOR := Color(0.72, 0.5, 1.0)
const BAKED_CLASSES_PATH := "res://data/classes.json"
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
var _cast_vfx: Dictionary = {} # caster id -> AbilityVfx wind-up shown during a cast time

var control_plane: ControlPlaneApi = null
var online_panel: OnlinePanel = null
var character_window: CharacterWindow = null
var travel_menu: TravelMenu = null
var playground: PlaygroundHUD = null
var _return_to_mock := false
## `Welcome.waypoint` of the current zone (`{}` = no stone) and its dais.
var _waypoint: Dictionary = {}
var _waypoint_stone: WaypointStone = null
var _walking_to_waypoint: bool = false
## `Welcome.altars` of the current zone, their props, and the altar the hero is walking to.
var _altars: Array = []
var _altar_nodes: Dictionary = {} # boss_id -> TitanAltar
var _walking_to_altar: String = ""
var _walk_expires_at: float = 0.0
## Last announced phase per boss entity ("Phase 2 · Fracture"), shown on the boss bar.
var _boss_phases: Dictionary = {}
var _rise_pending: Dictionary = {} # boss entity id awakened before its spawn arrived
## Join token payload of the online match we are in (empty while in sandbox / mock).
var _online_join: Dictionary = {}
var _online_character: Dictionary = {}
var _ability_casters_this_tick: Dictionary = {}

var _last_tick: int = 0
## Server timeline that entities interpolate on (see `SnapshotClock`).
var _snapshot_clock := SnapshotClock.new()
var _last_rtt_ms: int = -1
var _snapshot_times: Array[float] = []
var _telemetry_timer: float = 0.0
var _map_timer: float = 0.0
## How often (s) the minimap and the full map redraw entity markers.
const MAP_REFRESH_SECS := 0.1


func _ready() -> void:
	var practice_launch := OS.has_feature("web") or OS.get_cmdline_user_args().has("--playground")
	zone_manager.ensure_zone_loaded("playground" if practice_launch else ZoneManager.DEFAULT_ZONE_ID)
	input_controller.camera = iso_camera.get_camera()
	hud.set_available_classes(_load_class_choices())

	_wire_transport(ws_transport)
	_wire_transport(mock_transport)
	_wire_input()
	_wire_hud()
	_setup_online()
	iso_camera.lock_changed.connect(func(locked: bool) -> void: hud.set_camera_locked(locked))
	get_viewport().gui_focus_changed.connect(_on_gui_focus_changed)

	var env_url := OS.get_environment("BLACK_ROAD_WS_URL").strip_edges()
	var cli_ws := _get_cli_arg_value("--ws=")
	var cli_fmt := _get_cli_arg_value("--format=").to_lower()
	var force_mock := OS.get_cmdline_user_args().has("--mock") or OS.get_cmdline_args().has("--mock")
	var is_exported_build := OS.has_feature("template")  # Godot 4: "template" = exported build (no "standalone" tag)
	var default_url := PRODUCTION_WS_URL if is_exported_build else DEFAULT_LOCAL_WS_URL
	var initial_url := cli_ws if not cli_ws.is_empty() else (env_url if not env_url.is_empty() else default_url)
	var wire_fmt := GameTransport.WireFormat.MSGPACK if cli_fmt == "msgpack" else GameTransport.WireFormat.JSON
	hud.set_default_ws_url(initial_url)

	if practice_launch:
		_start_playground(_get_cli_arg_value("--class="), 10)
	elif not force_mock and (is_exported_build or not cli_ws.is_empty() or not env_url.is_empty()):
		_connect_websocket(initial_url, wire_fmt, hud.get_hello_options())
	else:
		# Default to Local 30Hz Mock when launched in editor/headless without a game-server URL,
		# so Milestone 1 click-to-move & target dummy combat are immediately playable.
		_start_local_mock(hud.get_hello_options())


func _unhandled_key_input(event: InputEvent) -> void:
	var key := event as InputEventKey
	if key == null or not key.pressed or key.echo:
		return
	if playground != null:
		if key.ctrl_pressed or key.meta_pressed or key.alt_pressed:
			return
		match key.keycode:
			KEY_C:
				if playground.ready_to_play:
					_set_practice_hud(not hud.visible)
					get_viewport().set_input_as_handled()
			KEY_ESCAPE:
				if not hud.visible:
					_set_practice_hud(true)
					get_viewport().set_input_as_handled()
			KEY_F:
				playground.reset_fight()
				get_viewport().set_input_as_handled()
			KEY_H:
				playground.refill()
				get_viewport().set_input_as_handled()
		return
	if key.is_action_pressed("toggle_map"):
		hud.toggle_full_map()
		get_viewport().set_input_as_handled()
		return
	match key.keycode:
		KEY_I:
			_toggle_character_window()
			get_viewport().set_input_as_handled()
		KEY_L:
			_toggle_online_panel()
			get_viewport().set_input_as_handled()
		KEY_T:
			use_waypoint()
			get_viewport().set_input_as_handled()
		KEY_G:
			use_altar()
			get_viewport().set_input_as_handled()
		KEY_ESCAPE:
			if hud.is_full_map_visible():
				hud.set_full_map_visible(false)
				get_viewport().set_input_as_handled()
			elif character_window.visible or online_panel.visible or travel_menu.visible:
				character_window.visible = false
				online_panel.visible = false
				travel_menu.visible = false
				get_viewport().set_input_as_handled()


## Buttons, tabs and pickers never keep keyboard focus: Space and Enter belong to the game, not to
## whatever button was clicked last. Text fields and spin boxes keep theirs.
func _on_gui_focus_changed(control: Control) -> void:
	if control is BaseButton or control is TabBar:
		control.release_focus.call_deferred()


func _cancel_pending_walks() -> void:
	_walking_to_waypoint = false
	_walking_to_altar = ""


func _start_pending_walk() -> void:
	_walk_expires_at = Time.get_ticks_msec() / 1000.0 + PENDING_WALK_SECS


func _process(delta: float) -> void:
	if playground != null:
		return
	if (_walking_to_waypoint or not _walking_to_altar.is_empty()) and Time.get_ticks_msec() / 1000.0 > _walk_expires_at:
		_cancel_pending_walks()
	_update_waypoint_proximity()
	_update_altar_proximity()
	_map_timer += delta
	if _map_timer >= MAP_REFRESH_SECS:
		_map_timer = 0.0
		_refresh_maps()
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
	input_controller.attack_move_requested.connect(_on_attack_move_requested)
	input_controller.attack_move_armed_changed.connect(func(armed: bool) -> void: hud.set_attack_move_armed(armed))
	input_controller.attack_entity_requested.connect(_on_attack_entity_requested)
	input_controller.stop_requested.connect(_on_stop_requested)
	input_controller.select_entity_requested.connect(_on_select_entity_requested)
	input_controller.hover_entity_changed.connect(_on_hover_entity_changed)
	input_controller.cast_ability_requested.connect(_on_cast_ability_requested)
	input_controller.consumable_requested.connect(_on_consumable_requested)


func _wire_hud() -> void:
	hud.connect_ws_requested.connect(_connect_websocket)
	hud.start_mock_requested.connect(_start_local_mock)
	hud.playground_requested.connect(func() -> void:
		_start_playground(str(hud.get_hello_options().class_id), hud.get_sandbox_level()))
	hud.hero_class_changed.connect(_on_hero_class_changed)
	hud.disconnect_requested.connect(_disconnect_active)
	hud.ability_slot_clicked.connect(func(slot: String) -> void: input_controller.trigger_ability_slot(slot))
	hud.consumable_slot_clicked.connect(_on_consumable_requested)
	hud.toggle_camera_lock_requested.connect(func() -> void: iso_camera.set_camera_locked(not iso_camera.camera_locked))
	hud.online_requested.connect(_toggle_online_panel)
	hud.character_window_requested.connect(_toggle_character_window)


## Layer 1 account / lobby / economy windows. The API base URL can be overridden for local dev
## with `--api=http://127.0.0.1:8000` or `BLACK_ROAD_API_URL`.
func _setup_online() -> void:
	control_plane = ControlPlaneApi.new()
	control_plane.name = "ControlPlaneApi"
	add_child(control_plane)
	var api_override := _get_cli_arg_value("--api=")
	if api_override.is_empty():
		api_override = OS.get_environment("BLACK_ROAD_API_URL").strip_edges()
	control_plane.set_base_url(api_override)

	online_panel = OnlinePanel.new()
	online_panel.name = "OnlinePanel"
	online_panel.visible = false
	online_panel.setup(control_plane, _load_class_choices())
	hud.add_child(online_panel)

	character_window = CharacterWindow.new()
	character_window.name = "CharacterWindow"
	character_window.visible = false
	character_window.setup(control_plane)
	hud.add_child(character_window)
	character_window.sandbox_equip_requested.connect(func(uid: int) -> void:
		if _active_transport != null and _active_transport.is_transport_connected():
			_active_transport.send_intent(Protocol.intent_equip_sandbox_item(uid)))
	character_window.live_points_requested.connect(func(points: Dictionary) -> void:
		if _active_transport != null and _active_transport.is_transport_connected():
			_active_transport.send_intent(Protocol.intent_allocate_stats(points)))
	character_window.sandbox_unequip_requested.connect(func(slot: String) -> void:
		if _active_transport != null and _active_transport.is_transport_connected():
			_active_transport.send_intent(Protocol.intent_unequip_sandbox_item(slot)))

	travel_menu = TravelMenu.new()
	travel_menu.name = "TravelMenu"
	travel_menu.visible = false
	hud.add_child(travel_menu)
	travel_menu.travel_requested.connect(_on_travel_requested)

	online_panel.character_changed.connect(func(c: Dictionary) -> void:
		_online_character = c
		character_window.set_character(c)
		_refresh_account_label()
	)
	online_panel.lobby_changed.connect(func(l: Dictionary) -> void: character_window.set_lobby(l))
	online_panel.enter_world_requested.connect(_enter_online_world)
	control_plane.session_changed.connect(func(_account: Dictionary) -> void: _refresh_account_label())
	if not OS.has_feature("headless") and not OS.has_feature("web"):
		control_plane.restore_session()


func _start_playground(class_id: String, level: int) -> void:
	if playground != null:
		return
	if not _online_join.is_empty() and _active_transport != null and _active_transport.is_transport_connected():
		hud.push_combat_log("Leave your match before opening the playground.")
		return
	_return_to_mock = _active_transport == mock_transport
	_disconnect_active()
	online_panel.hide()
	character_window.hide()
	travel_menu.hide()
	hud.set_full_map_visible(false)
	hud.show_game_controls(false)
	iso_camera.set_practice_view(true)
	zone_manager.ensure_zone_loaded("playground")
	playground = PlaygroundHUD.new()
	hud.add_child(playground)
	playground.setup(_load_class_choices(), class_id, level)
	playground.leave_requested.connect(_leave_playground)
	playground.reconnect_requested.connect(_connect_playground)
	playground.skill_clicked.connect(_practice_skill_clicked)
	playground.effects_toggled.connect(_set_practice_effects)
	playground.command_requested.connect(func(command: Dictionary) -> void:
		if not ws_transport.send_intent(Protocol.intent_playground(command)):
			playground.disconnected("Connection lost. Open a fresh room to continue."))
	_connect_playground()


func _connect_playground() -> void:
	var url := hud.get_ws_url().trim_suffix("/").trim_suffix("/playground") + "/playground"
	var hello := {"display_name": "Practice", "class_id": playground.current_class, "level": playground.level}
	_connect_websocket(url, hud.get_wire_format(), hello)


func _leave_playground() -> void:
	_set_practice_hud(true)
	if OS.has_feature("web"):
		var slug := str(playground.hero_data(playground.current_class).get("slug", ""))
		_web_message("heroes", slug)
		return
	_disconnect_active()
	playground.queue_free()
	playground = null
	hud.show_game_controls(true)
	iso_camera.set_practice_view(false)
	if _return_to_mock:
		_start_local_mock(hud.get_hello_options())
	else:
		_connect_websocket(hud.get_ws_url(), hud.get_wire_format(), hud.get_hello_options())


func _web_message(action: String, slug: String) -> void:
	if OS.has_feature("web"):
		var window := JavaScriptBridge.get_interface("window")
		window.parent.postMessage("black-road:" + action + ":" + slug, window.location.origin)


## A clean shot keeps spell visuals and warning circles. Keyboard aiming stays live.
func _set_practice_hud(shown: bool) -> void:
	hud.visible = shown
	for entity in _entities.values():
		entity.show_markers(shown)


func _set_practice_effects(enabled: bool) -> void:
	for entity in _entities.values():
		entity.show_status_effects = enabled
	for child in vfx_root.get_children():
		if child is AbilityVfx:
			child.visible = enabled


func _practice_skill_clicked(slot: String) -> void:
	# The cursor is over the HUD. Aim at the selection instead of the floor beneath the button.
	var target: WorldEntity = _entities.get(_selected_entity_id)
	if target == null or target == _entities.get(_local_entity_id):
		target = _practice_target()
	if target != null:
		_on_cast_ability_requested(slot, target.entity_id, target.position)
	elif _entities.has(_local_entity_id):
		_on_cast_ability_requested(slot, 0, _entities[_local_entity_id].position)


func _practice_target(fallen := false) -> WorldEntity:
	for entity in _entities.values():
		if entity.entity_id != _local_entity_id and (entity.hp <= 0) == fallen:
			return entity
	return null


func _toggle_online_panel() -> void:
	if online_panel.visible:
		online_panel.visible = false
	else:
		character_window.visible = false
		online_panel.open()


func _toggle_character_window() -> void:
	if character_window.visible:
		character_window.visible = false
	else:
		online_panel.visible = false
		character_window.open()


func _refresh_account_label() -> void:
	if control_plane == null or not control_plane.is_authenticated():
		hud.set_account_label("Offline sandbox")
		return
	var who := str(control_plane.account.get("username", ""))
	if not _online_character.is_empty():
		who += " · %s" % str(_online_character.get("name", ""))
	hud.set_account_label(who + (" · in match" if not _online_join.is_empty() else ""))


## Connects with the signed join token from the control plane; the game server takes the hero's
## class, level, allocated stats and gear from the token, never from the client.
func _enter_online_world(join: Dictionary, character: Dictionary) -> void:
	var url := str(join.get("game_server_addr", "")).strip_edges()
	if url.is_empty() or url.begins_with("ws://127.0.0.1") and OS.has_feature("template"):
		url = PRODUCTION_WS_URL
	var hello := {
		"display_name": str(character.get("name", "Hero")),
		"class_id": str(character.get("class_id", "spartan_warlord")),
		"level": int(character.get("level", 1)),
		"join_token": str(join.get("token", "")),
	}
	_connect_websocket(url, hud.get_wire_format(), hello)
	_online_join = join
	_online_character = character
	hud.set_default_ws_url(url)
	_refresh_account_label()
	hud.push_combat_log("[color=#f4d35e]Entering the online match as %s — loot is saved to your hero.[/color]" % str(character.get("name", "")))


func _connect_websocket(url: String, wire_format: GameTransport.WireFormat, hello_options: Dictionary) -> void:
	_disconnect_active()
	_online_join = {}
	_refresh_account_label()
	_active_transport = ws_transport
	hud.set_connection_state(false, "Connecting...", false)
	hud.push_combat_log("[color=#7fb8ff]Connecting to %s (%s)...[/color]" % [url, "MsgPack" if wire_format == GameTransport.WireFormat.MSGPACK else "JSON"])
	ws_transport.connect_to_endpoint(url, wire_format, hello_options)


## The server only learns the hero class in the Hello handshake, so picking another class
## rejoins on the same transport to spawn the new hero.
func _on_hero_class_changed(hello_options: Dictionary) -> void:
	if not _online_join.is_empty():
		hud.push_combat_log("[color=#a0a0b0]Online heroes keep their saved class; disconnect to try other classes in the sandbox.[/color]")
		return
	if _active_transport == mock_transport:
		_start_local_mock(hello_options)
	elif _active_transport == ws_transport:
		_connect_websocket(hud.get_ws_url(), hud.get_wire_format(), hello_options)


func _start_local_mock(hello_options: Dictionary) -> void:
	_disconnect_active()
	_online_join = {}
	_refresh_account_label()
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
	character_window.in_live_room = false
	if playground != null:
		_set_practice_hud(true)
		playground.disconnected("Disconnected. Open a new private room to continue.")


func _on_transport_error(message: String, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	hud.set_connection_state(false, "Connection Error", false)
	hud.push_combat_log("[color=#ff6464]Connection error:[/color] %s" % message)
	if playground != null:
		_set_practice_hud(true)
		playground.disconnected("Could not connect to the practice server.")


func _on_server_error(code: String, message: String, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	if playground != null:
		if not playground.ready_to_play or ROOM_GOODBYE_TEXT.has(code):
			_set_practice_hud(true)
			playground.disconnected(message)
		else:
			playground.show_notice(str(CAST_ERROR_TEXT.get(code, message)), PlaygroundHUD.DANGER)
		return
	if ROOM_GOODBYE_TEXT.has(code):
		_on_room_goodbye(code)
		return
	var short_text := str(CAST_ERROR_TEXT.get(code, ""))
	if code == "missing_summoning_stone" and not message.is_empty():
		short_text = message.substr(0, 1).to_upper() + message.substr(1)
	if not short_text.is_empty():
		var hero: WorldEntity = _entities.get(_local_entity_id, null)
		if hero != null:
			hud.spawn_floating_text(iso_camera.get_camera(), hero.get_head_world_position() + Vector3.UP * 0.4, short_text, Color(1.0, 0.45, 0.4), false)
		hud.push_combat_log("[color=#ff8a7a]%s[/color]" % short_text)
		return
	hud.push_combat_log("[color=#ff6464]Server error [%s]:[/color] %s" % [code, message])


func _on_room_goodbye(code: String) -> void:
	hud.push_combat_log("[color=#f4d35e]%s[/color]" % str(ROOM_GOODBYE_TEXT[code]))
	_cancel_pending_walks()
	if _online_join.is_empty() and code != "stale_join_token" and code != "missing_join_token":
		return
	_online_join = {}
	_refresh_account_label()
	# Back to the lobby screen so the player sees it closing / can re-enter.
	character_window.visible = false
	travel_menu.visible = false
	online_panel.room_left(code)


func _on_pong_received(rtt_ms: int, _server_tick: int, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	_last_rtt_ms = rtt_ms


func _on_welcome_received(welcome: Dictionary, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	var previous_hero := _local_entity_id
	_clear_world_entities()
	_local_entity_id = int(welcome.get("your_entity_id", 0))
	# Travel keeps the hero (and its sandbox bag); a new hero starts with an empty bag.
	if _local_entity_id != previous_hero:
		character_window.set_sandbox_bag({})
		character_window.live_points = {}
	character_window.set_sandbox_mode(_online_join.is_empty())
	character_window.in_live_room = true
	var zone_id := str(welcome.get("zone_id", ZoneManager.DEFAULT_ZONE_ID))
	zone_manager.ensure_zone_loaded(zone_id)
	zone_manager.set_obstacles(welcome.get("obstacles", []))
	hud.set_zone_name(zone_id)

	var entities_list: Array = welcome.get("entities", [])
	for desc in entities_list:
		if typeof(desc) == TYPE_DICTIONARY:
			_spawn_from_descriptor(desc)

	var local_ent: WorldEntity = _entities.get(_local_entity_id, null)
	var local_desc: Dictionary = _descriptors.get(_local_entity_id, {})
	if local_desc.has("xp"):
		hud.set_xp_progress(local_desc["xp"])
	if local_ent != null:
		iso_camera.set_follow_target(local_ent)
		hud.update_player_vitals(local_ent)
	if playground != null:
		var setup: Dictionary = welcome.get("playground", {})
		if setup.is_empty() or local_ent == null:
			playground.disconnected("This server has no practice room.")
			return
		playground.welcome(setup, local_ent, local_desc)
		var preferred := _practice_target()
		if preferred != null:
			_on_select_entity_requested(preferred.entity_id)
		iso_camera.set_camera_locked(true)
		_web_message("ready", str(playground.hero_data(playground.current_class).get("slug", "")))

	_set_waypoint(welcome.get("waypoint", {}))
	_set_altars(welcome.get("altars", []))
	hud.set_quests(welcome.get("quests", []))

	var hz := int(welcome.get("tick_rate_hz", 30))
	_snapshot_clock.set_tick_rate(hz)
	hud.push_combat_log("[color=#9ec5fe]Joined %s as entity #%d (%d Hz)[/color]" % [zone_id, _local_entity_id, hz])


func _on_entity_spawned(descriptor: Dictionary, transport: GameTransport) -> void:
	if transport != _active_transport:
		return
	var ent := _spawn_from_descriptor(descriptor)
	if ent != null and _rise_pending.has(ent.entity_id):
		_rise_pending.erase(ent.entity_id)
		ent.trigger_cast_feedback("awaken_rise")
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
	var server_secs := _snapshot_clock.observe(_last_tick, SnapshotClock.local_now())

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
		ent.push_snapshot(raw_ent, -1.0, server_secs)

	for existing_id in _entities.keys():
		if not seen_ids.has(existing_id):
			_despawn_entity(existing_id)

	var local_ent: WorldEntity = _entities.get(_local_entity_id, null)
	if local_ent != null:
		iso_camera.set_follow_target(local_ent)
	input_controller.hero = local_ent
	var boss := _zone_boss()
	var events: Array = snapshot.get("events", [])
	if playground != null:
		playground.update_combat(local_ent, _entities.get(_selected_entity_id), boss, events)
	else:
		hud.update_player_vitals(local_ent)
		hud.update_target_vitals(_entities.get(_selected_entity_id, null))
		hud.update_party(_party_members())
		hud.update_boss_bar(boss, str(_boss_phases.get(boss.entity_id, "")) if boss != null else "")
	# Ability damage arrives before its `ability_resolved`; remember those casters so only true
	# auto-attacks get the ranged bolt.
	_ability_casters_this_tick.clear()
	for ev in events:
		if typeof(ev) == TYPE_DICTIONARY and str(ev.get("type", "")) == "ability_resolved":
			_ability_casters_this_tick[int(ev.get("caster", 0))] = true
	for ev in events:
		if typeof(ev) == TYPE_DICTIONARY:
			_handle_combat_event(ev)


## The nearest living boss to the hero (the boss bar follows it).
func _zone_boss() -> WorldEntity:
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	if hero == null:
		return null
	var best: WorldEntity = null
	var best_dist := INF if playground != null else BOSS_BAR_RANGE
	for ent in _entities.values():
		if not is_instance_valid(ent) or ent.rank != "boss" or ent.hp <= 0.0:
			continue
		var d: float = ent.global_position.distance_to(hero.global_position)
		if d <= best_dist:
			best_dist = d
			best = ent
	return best


func _party_members() -> Array:
	var allies: Array = []
	for eid in _entities.keys():
		var ent: WorldEntity = _entities[eid]
		if is_instance_valid(ent) and ent.visual_role == WorldEntity.VisualRole.ALLY:
			allies.append(ent)
	return allies


func _spawn_from_descriptor(desc: Dictionary) -> WorldEntity:
	var eid := int(desc.get("id", 0))
	if eid <= 0:
		return null
	_descriptors[eid] = desc
	var ent := _get_or_spawn_entity(eid, desc)
	var server_secs := _snapshot_clock.server_time_of(_last_tick) if _snapshot_clock.is_synced() else -1.0
	ent.push_snapshot(desc, -1.0, server_secs)
	return ent


func _get_or_spawn_entity(eid: int, raw_ent: Dictionary) -> WorldEntity:
	if _entities.has(eid):
		return _entities[eid]

	var node := ENTITY_SCENE.instantiate() as WorldEntity
	entities_root.add_child(node)
	var desc: Dictionary = _descriptors.get(eid, raw_ent)
	var role := _resolve_visual_role(eid, desc)
	var label := str(desc.get("display_name", ""))
	node.show_nameplate = playground == null or desc.get("rank", "") != "boss"
	node.configure(eid, role, label, str(desc.get("visual_rig_id", "")), str(desc.get("rank", "")))
	if playground != null and not hud.visible:
		node.show_markers(false)
	node.render_clock = _snapshot_clock
	node.show_status_effects = playground == null or playground.effects_enabled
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
		iso_camera.practice_focus = null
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

			var periodic := bool(ev.get("periodic", false))

			var src_ent: WorldEntity = _entities.get(src_id, null)
			var tgt_ent: WorldEntity = _entities.get(tgt_id, null)
			# A damage-over-time tick is the curse eating the target, not a new swing or shot.
			if src_ent != null and not periodic:
				src_ent.trigger_attack_feedback()
				if tgt_ent != null and src_ent.is_ranged_attacker() and not _ability_casters_this_tick.has(src_id) and (playground == null or playground.effects_enabled):
					AbilityVfx.spawn_bolt(vfx_root, src_ent.get_cast_origin(), tgt_ent.get_head_world_position() - Vector3.UP * 0.5, RANGED_BOLT_COLOR)
			if tgt_ent != null:
				tgt_ent.trigger_hit_feedback(is_crit, not periodic)
				var popup_txt := ("CRIT %d!" % roundi(amount)) if is_crit else ("-%d" % roundi(amount))
				if blocked > 0.5:
					popup_txt += " (%d blk)" % roundi(blocked)
				var absorbed := float(ev.get("absorbed", 0.0))
				if absorbed > 0.5:
					popup_txt += " (%d absorbed)" % roundi(absorbed)
				var col := Color(1.0, 0.78, 0.22) if is_crit else Color(1.0, 0.34, 0.28)
				if periodic:
					col = DOT_POPUP_COLOR
				hud.spawn_floating_text(cam, tgt_ent.get_head_world_position(), popup_txt, col, is_crit)

			var tgt_name := tgt_ent.display_name if tgt_ent != null else "#%d" % tgt_id
			var crit_tag := " [color=#ffd166](CRIT!)[/color]" if is_crit else ""
			var blk_tag := (" [color=#9ec5fe](%d blocked)[/color]" % roundi(blocked)) if blocked > 0.5 else ""
			var verb := "%s withers for" % tgt_name if periodic else "Hit %s for" % tgt_name
			hud.push_combat_log("[color=#ff756b]%s %d[/color]%s%s" % [verb, roundi(amount), crit_tag, blk_tag])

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
			var info: Dictionary = caster.ability_by_id(ability_id) if caster != null else {}
			if caster != null:
				caster.trigger_cast_feedback(ability_id)
			var cast_time := float(ev.get("cast_time_secs", 0.0))
			if cast_time > 0.0 and not info.is_empty() and (playground == null or playground.effects_enabled):
				_clear_cast_vfx(caster_id, false)
				var at := _cast_target_world_pos(ev.get("target", {}), caster)
				_cast_vfx[caster_id] = AbilityVfx.spawn_cast(vfx_root, str(info.get("vfx_id", "")), at, float(info.get("radius", 0.0)), cast_time)
			hud.push_combat_log("[color=#c5a3ff]Cast %s[/color]" % str(info.get("display_name", ability_id)))

		"ability_resolved":
			var caster_id := int(ev.get("caster", 0))
			_clear_cast_vfx(caster_id, false)
			if playground != null and not playground.effects_enabled:
				return
			var target_positions: Array = []
			for tid in ev.get("targets", []):
				var t: WorldEntity = _entities.get(int(tid), null)
				if t != null:
					target_positions.append(t.global_position)
			AbilityVfx.spawn_resolved(
				vfx_root,
				str(ev.get("vfx_id", "")),
				Protocol.vec2_from_dict(ev.get("origin", {})),
				Protocol.vec2_from_dict(ev.get("pos", {})),
				float(ev.get("radius", 0.0)),
				target_positions
			)

		"cast_interrupted":
			var caster_id := int(ev.get("caster", 0))
			_clear_cast_vfx(caster_id, true)
			var caster: WorldEntity = _entities.get(caster_id, null)
			if caster != null:
				caster.trigger_cast_interrupted()
			if caster_id == _local_entity_id:
				hud.push_combat_log("[color=#a0a0b0]Cast interrupted[/color]")

		"boss_telegraph":
			var pos := Protocol.vec2_from_dict(ev.get("pos", {}))
			var radius := float(ev.get("radius", 3.0))
			var detonate := float(ev.get("detonate_in_secs", 1.5))
			var safe_inside := bool(ev.get("safe_inside", false))
			var ring := TelegraphRing.new()
			vfx_root.add_child(ring)
			ring.setup(pos, radius, detonate, safe_inside)
			# The server owns the timing; the boss only plays its windup so the impact pose
			# lands when the ring detonates.
			var boss: WorldEntity = _entities.get(int(ev.get("boss", 0)), null)
			var skill_id := str(ev.get("skill_id", ""))
			if boss != null and not skill_id.is_empty():
				boss.trigger_telegraph_windup(skill_id, detonate)
			var who := boss.display_name if boss != null else "Enemy"
			if safe_inside:
				hud.show_announcement("Get inside the circle!", "%s pulls everything in — only the green ring is safe" % who, Color(0.4, 1.0, 0.6), detonate)
				hud.push_combat_log("[color=#ff5c5c]%s: get inside the green circle (%.1fs)![/color]" % [who, detonate])
			else:
				hud.push_combat_log("[color=#ff5c5c]%s is winding up an attack (%.1fs)![/color]" % [who, detonate])

		"boss_phase_changed":
			# Presentation only: the server already switched the boss's moveset.
			var phase := int(ev.get("phase", 1))
			var phase_name := str(ev.get("name", ""))
			var boss: WorldEntity = _entities.get(int(ev.get("boss", 0)), null)
			var who := boss.display_name if boss != null else "Boss"
			if boss != null and phase > 1:
				boss.trigger_cast_feedback("roar")
			if boss != null:
				_boss_phases[boss.entity_id] = "Phase %d · %s" % [phase, phase_name] if not phase_name.is_empty() else "Phase %d" % phase
			var color := Color(1.0, 0.82, 0.4) if phase <= 1 else (Color(1.0, 0.55, 0.25) if phase == 2 else Color(1.0, 0.3, 0.3))
			hud.show_announcement("%s — %s" % [who, phase_name], "Phase %d" % phase, color)
			hud.push_combat_log("[color=#ff9a4a]%s enters phase %d: %s[/color]" % [who, phase, phase_name])

		"loot_dropped":
			_on_loot_dropped(ev)

		"stat_points_updated":
			if int(ev.get("entity", 0)) == _local_entity_id:
				character_window.set_live_points(ev)

		"sandbox_bag_updated":
			if int(ev.get("recipient", 0)) == _local_entity_id:
				character_window.set_sandbox_bag(ev)

		"consumable_used":
			_on_consumable_used(ev)

		"belt_updated":
			var owner: WorldEntity = _entities.get(int(ev.get("entity", 0)), null)
			if owner != null:
				owner.belt = Protocol.normalize_belt(ev.get("consumables", []))

		"titan_awakened":
			_on_titan_awakened(ev)

		"altar_ready":
			var altar: TitanAltar = _altar_nodes.get(str(ev.get("boss_id", "")), null)
			if altar != null:
				altar.set_ready(true)
				hud.push_combat_log("[color=#ffb066]The altar burns again: the Titan can be awakened (G).[/color]")

		"xp_gained":
			_on_xp_gained(ev)

		"level_up":
			_on_level_up(ev)

		"zone_travelled":
			var zone_name := str(ev.get("display_name", ev.get("zone_id", "")))
			hud.show_announcement(zone_name, "The party arrives by waypoint", Color(0.5, 0.86, 1.0))
			hud.push_combat_log("[color=#7fd4ff]The party travelled to %s[/color]" % zone_name)

		"quest_progressed":
			if int(ev.get("entity", 0)) != _local_entity_id:
				return
			var quest: Dictionary = ev.get("quest", {}) if typeof(ev.get("quest")) == TYPE_DICTIONARY else {}
			hud.update_quest(quest)
			var quest_name := str(quest.get("display_name", ""))
			if bool(quest.get("completed", false)):
				var where := "Turn it in from the Hero window (I) → Quests" if bool(ev.get("saved", false)) else "Sandbox hero: not saved"
				hud.show_announcement("Quest complete: %s" % quest_name, where, Color(0.4, 0.9, 0.55))
				hud.push_combat_log("[color=#66e08c]Quest complete: %s[/color]" % quest_name)
			else:
				for obj in quest.get("objectives", []):
					if int(obj.get("current", 0)) > 0 and int(obj.get("current", 0)) <= int(obj.get("target", 1)):
						hud.push_combat_log("[color=#c9d4e0]%s: %s %d/%d[/color]" % [quest_name, str(obj.get("label", "")), int(obj.get("current", 0)), int(obj.get("target", 1))])

		"quests_updated":
			# A quest accepted, abandoned or turned in from the Hero window mid-match (Layer 1 → room).
			if int(ev.get("entity", 0)) == _local_entity_id:
				hud.set_quests(ev.get("quests", []))

		"waypoint_discovered":
			if int(ev.get("entity", 0)) != _local_entity_id:
				return
			var zone_name := str(ev.get("display_name", ev.get("zone_id", "")))
			var saved := bool(ev.get("saved", false))
			var footnote := "Saved to your hero: travel here from any waypoint" if saved else "Sandbox hero: discoveries are not saved"
			hud.show_loot_toast("Waypoint discovered", [[zone_name, Color(0.5, 0.86, 1.0)]], footnote)
			hud.push_combat_log("[color=#7fd4ff]Waypoint discovered: %s[/color]" % zone_name)


func _on_titan_awakened(ev: Dictionary) -> void:
	var boss_id := str(ev.get("boss_id", ""))
	var titan_name := str(ev.get("display_name", "The Titan"))
	var altar: TitanAltar = _altar_nodes.get(boss_id, null)
	if altar != null:
		altar.set_ready(false)
	var waker_id := int(ev.get("awakened_by", 0))
	var waker: WorldEntity = _entities.get(waker_id, null)
	var waker_name := waker.display_name if waker != null else "A hero"
	var consumed := bool(ev.get("stone_consumed", false))
	var stone_name := "summoning stone"
	for a in _altars:
		if str(a.get("boss_id", "")) == boss_id:
			stone_name = str(a.get("summoning_item_name", stone_name))
			if consumed and waker_id == _local_entity_id and int(a.get("stones_carried", -1)) > 0:
				a["stones_carried"] = int(a["stones_carried"]) - 1
				if altar != null:
					altar.set_stones(int(a["stones_carried"]))
	var subtitle := "%s offered the %s" % [waker_name, stone_name] if consumed else "%s woke it (sandbox: no stone needed)" % waker_name
	hud.show_announcement("%s awakens!" % titan_name, subtitle, Color(1.0, 0.6, 0.22), 3.6)
	hud.push_combat_log("[color=#ffb066]%s awakens! %s.[/color]" % [titan_name, subtitle])
	var boss_entity_id := int(ev.get("boss", 0))
	var titan: WorldEntity = _entities.get(boss_entity_id, null)
	if titan != null:
		titan.trigger_cast_feedback("awaken_rise")
	else:
		_rise_pending[boss_entity_id] = true


## The server owns the level curve: the bar just mirrors the `XpProgress` it sends.
func _on_xp_gained(ev: Dictionary) -> void:
	if int(ev.get("recipient", 0)) != _local_entity_id:
		return
	var amount := int(ev.get("amount", 0))
	hud.set_xp_progress(Protocol.normalize_xp(ev.get("progress", {})))
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	if hero != null and amount > 0:
		hud.spawn_floating_text(iso_camera.get_camera(), hero.get_head_world_position() + Vector3.UP * 0.5, "+%d XP" % amount, Color(0.74, 0.58, 1.0), false)
	hud.push_combat_log("[color=#bb99ff]+%d XP[/color]" % amount)


func _on_level_up(ev: Dictionary) -> void:
	var level := int(ev.get("level", 1))
	var who: WorldEntity = _entities.get(int(ev.get("entity", 0)), null)
	if who != null:
		who.trigger_level_up()
		hud.spawn_floating_text(iso_camera.get_camera(), who.get_head_world_position() + Vector3.UP * 0.9, "LEVEL %d" % level, Color(1.0, 0.86, 0.35), true)
	var is_local := int(ev.get("entity", 0)) == _local_entity_id
	if not is_local:
		if who != null:
			hud.push_combat_log("[color=#f4d35e]%s reached level %d[/color]" % [who.display_name, level])
		return
	var points := int(ev.get("stat_points", 0))
	var online := not _online_join.is_empty()
	var subtitle := "Fully restored"
	character_window.set_live_point_total(points)
	if points > 0:
		subtitle = "%d stat points to spend in the Hero window (I)" % points if online else "%d stat points to try in the Hero window (I) — not saved" % points
	hud.show_announcement("Level %d!" % level, subtitle, Color(1.0, 0.86, 0.35))
	hud.push_combat_log("[color=#f4d35e]You reached level %d![/color]" % level)
	if who != null:
		hud.update_player_vitals(who)
	if character_window.visible:
		get_tree().create_timer(4.0).timeout.connect(func() -> void:
			if character_window.visible:
				character_window.refresh()
		)


## Personal loot: every participant gets their own roll, so only the local hero's drop is shown.
func _on_loot_dropped(ev: Dictionary) -> void:
	if int(ev.get("recipient", 0)) != _local_entity_id:
		return
	var source: WorldEntity = _entities.get(int(ev.get("source", 0)), null)
	var lines := loot_lines(ev)
	if lines.is_empty():
		return
	var saved := bool(ev.get("saved", false))
	var footnote := "Saved to your hero — appears in your bags shortly (I)" if saved else "Sandbox: in your bag (I) to try on — not saved"
	hud.show_loot_toast("Loot from %s" % (source.display_name if source != null else "the fallen"), lines, footnote)
	var names: PackedStringArray = []
	for entry in lines:
		names.append(str(entry[0]))
	hud.push_combat_log("[color=#f4d35e]Loot: %s[/color]%s" % [", ".join(names), "" if saved else " [color=#a0a0b0](not saved)[/color]"])
	if saved and source != null:
		hud.spawn_floating_text(iso_camera.get_camera(), source.get_head_world_position() + Vector3.UP * 0.3, "+loot", Color(1.0, 0.84, 0.4), false)
	if saved and character_window.visible:
		# The game server checkpoints loot every few seconds (bosses immediately).
		get_tree().create_timer(4.0).timeout.connect(func() -> void:
			if character_window.visible:
				character_window.refresh()
		)


static func loot_lines(ev: Dictionary) -> Array:
	var lines: Array = []
	var gold := int(ev.get("gold", 0))
	if gold > 0:
		lines.append(["%d gold" % gold, Color(1.0, 0.84, 0.35)])
	for item in ev.get("items", []):
		if typeof(item) != TYPE_DICTIONARY:
			continue
		var item_name := str(item.get("display_name", ""))
		if item_name.is_empty():
			item_name = UiKit.pretty_id(str(item.get("item_template_id", "")))
		var qty := int(item.get("quantity", 1))
		lines.append([item_name if qty <= 1 else "%s x%d" % [item_name, qty], UiKit.rarity_color(item.get("rarity", "common"))])
	return lines


# ---------------------------------------------------------------------------
# Waypoints (the server validates distance, discoveries and combat)
# ---------------------------------------------------------------------------

func _set_waypoint(waypoint: Variant) -> void:
	_waypoint = waypoint if typeof(waypoint) == TYPE_DICTIONARY else {}
	_walking_to_waypoint = false
	if travel_menu != null:
		travel_menu.visible = false
	if is_instance_valid(_waypoint_stone):
		_waypoint_stone.queue_free()
	_waypoint_stone = null
	if _waypoint.is_empty():
		return
	_waypoint_stone = WaypointStone.new()
	_waypoint_stone.name = "WaypointStone"
	vfx_root.add_child(_waypoint_stone)
	_waypoint_stone.position = _waypoint.get("pos", Vector3.ZERO)


func _hero_at_waypoint() -> bool:
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	if hero == null or _waypoint.is_empty():
		return false
	var stone: Vector3 = _waypoint.get("pos", Vector3.ZERO)
	var flat := Vector3(hero.global_position.x, 0.0, hero.global_position.z)
	# A small margin so interpolation lag never opens a menu the server would refuse.
	return flat.distance_to(stone) <= float(_waypoint.get("use_radius", 4.5)) - 0.25


## T: opens the travel menu at the stone, or walks the hero there first.
func use_waypoint() -> void:
	if _waypoint.is_empty():
		hud.push_combat_log("[color=#a0a0b0]There is no waypoint in this zone.[/color]")
		return
	if travel_menu.visible:
		travel_menu.visible = false
		return
	if _hero_at_waypoint():
		_open_travel_menu()
		return
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	if hero == null or _active_transport == null or not _active_transport.is_transport_connected():
		return
	var stone: Vector3 = _waypoint.get("pos", Vector3.ZERO)
	var from_stone := Vector3(hero.global_position.x - stone.x, 0.0, hero.global_position.z - stone.z)
	var stand := stone + (from_stone.normalized() * 2.0 if from_stone.length() > 0.1 else Vector3(0.0, 0.0, 2.0))
	_active_transport.send_intent(Protocol.intent_move_to(stand))
	_spawn_click_indicator(stand, Color(0.4, 0.85, 1.0, 0.9))
	_walking_to_altar = ""
	_walking_to_waypoint = true
	_start_pending_walk()


func _open_travel_menu() -> void:
	_walking_to_waypoint = false
	character_window.visible = false
	online_panel.visible = false
	var desc: Dictionary = _descriptors.get(_local_entity_id, {})
	var level := int(desc.get("xp", {}).get("level", desc.get("level", 1)))
	travel_menu.open(_waypoint.get("destinations", []), level)


func _update_waypoint_proximity() -> void:
	if _waypoint_stone == null:
		return
	var near := _hero_at_waypoint()
	_waypoint_stone.set_in_range(near)
	if _walking_to_waypoint and near:
		_open_travel_menu()
	elif travel_menu.visible and not near:
		travel_menu.visible = false


# ---------------------------------------------------------------------------
# Titan altars (the server checks distance, the stone and whether the Titan is awake)
# ---------------------------------------------------------------------------

func _set_altars(altars: Variant) -> void:
	for node in _altar_nodes.values():
		if is_instance_valid(node):
			node.queue_free()
	_altar_nodes.clear()
	_walking_to_altar = ""
	_altars = altars if typeof(altars) == TYPE_ARRAY else []
	for a in _altars:
		var altar := TitanAltar.new()
		altar.name = "TitanAltar_%s" % str(a.get("boss_id", ""))
		vfx_root.add_child(altar)
		altar.setup(a)
		_altar_nodes[altar.boss_id] = altar


func _nearest_altar() -> Dictionary:
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	var best: Dictionary = {}
	var best_dist := INF
	for a in _altars:
		var at: Vector3 = a.get("pos", Vector3.ZERO)
		var d := 0.0 if hero == null else Vector3(hero.global_position.x, 0.0, hero.global_position.z).distance_to(at)
		if d < best_dist:
			best_dist = d
			best = a
	return best


func _hero_at_altar(altar: Dictionary) -> bool:
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	if hero == null or altar.is_empty():
		return false
	var at: Vector3 = altar.get("pos", Vector3.ZERO)
	var flat := Vector3(hero.global_position.x, 0.0, hero.global_position.z)
	return flat.distance_to(at) <= float(altar.get("use_radius", 4.5)) - 0.25


## G: awakens the nearest Titan from its altar, walking the hero there first.
func use_altar() -> void:
	var altar := _nearest_altar()
	if altar.is_empty():
		hud.push_combat_log("[color=#a0a0b0]There is no Titan altar in this zone.[/color]")
		return
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	var boss_id := str(altar.get("boss_id", ""))
	if _hero_at_altar(altar):
		_awaken(boss_id)
		return
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	if hero == null:
		return
	var at: Vector3 = altar.get("pos", Vector3.ZERO)
	var from_altar := Vector3(hero.global_position.x - at.x, 0.0, hero.global_position.z - at.z)
	var stand := at + (from_altar.normalized() * 3.0 if from_altar.length() > 0.1 else Vector3(0.0, 0.0, -3.0))
	_active_transport.send_intent(Protocol.intent_move_to(stand))
	_spawn_click_indicator(stand, Color(1.0, 0.6, 0.25, 0.9))
	_walking_to_waypoint = false
	_walking_to_altar = boss_id
	_start_pending_walk()


func _awaken(boss_id: String) -> void:
	_walking_to_altar = ""
	_active_transport.send_intent(Protocol.intent_awaken_titan(boss_id))
	hud.push_combat_log("[color=#ffb066]You place your hands on the altar...[/color]")


func _update_altar_proximity() -> void:
	if _altar_nodes.is_empty():
		return
	for a in _altars:
		var node: TitanAltar = _altar_nodes.get(str(a.get("boss_id", "")), null)
		if node == null:
			continue
		var near := _hero_at_altar(a)
		node.set_in_range(near)
		if near and _walking_to_altar == node.boss_id and _active_transport != null and _active_transport.is_transport_connected():
			_awaken(node.boss_id)


func get_altar_count() -> int:
	return _altar_nodes.size()


func _on_travel_requested(zone_id: String) -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	_active_transport.send_intent(Protocol.intent_travel_waypoint(zone_id))
	hud.push_combat_log("[color=#7fd4ff]Travelling...[/color]")


# ---------------------------------------------------------------------------
# Input -> ClientIntent emission (strictly thin Layer 3)
# ---------------------------------------------------------------------------

func _on_move_to_requested(world_pos: Vector3) -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	_walking_to_waypoint = false
	_walking_to_altar = ""
	_active_transport.send_intent(Protocol.intent_move_to(world_pos))
	_spawn_click_indicator(world_pos, Color(0.28, 0.90, 0.85, 0.92))


func _on_attack_move_requested(world_pos: Vector3) -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	_cancel_pending_walks()
	_active_transport.send_intent(Protocol.intent_attack_move(world_pos))
	_spawn_click_indicator(world_pos, Color(1.0, 0.52, 0.22, 0.95))


## Feeds the minimap and the full map: the zone layout and every entity as a marker.
func _refresh_maps() -> void:
	hud.set_map_zone(_zone_title(zone_manager.current_zone_id), zone_manager.obstacles, _waypoint, _altars)
	var markers: Array = []
	for eid in _entities.keys():
		var ent: WorldEntity = _entities[eid]
		if not is_instance_valid(ent) or ent.hp <= 0.0:
			continue
		markers.append({
			"pos": ent.global_position,
			"kind": ZoneMap.marker_kind(ent.visual_role, ent.rank, eid == _local_entity_id),
			"facing": ent.rotation.y,
			"name": ent.display_name,
		})
	hud.set_map_markers(markers)


static func _zone_title(zone_id: String) -> String:
	return zone_id.replace("_", " ").capitalize()


func _on_attack_entity_requested(entity_id: int) -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	if entity_id == _local_entity_id:
		return
	if playground != null and _entities.has(entity_id) and _entities[entity_id].visual_role == WorldEntity.VisualRole.ALLY:
		return
	_cancel_pending_walks()
	_active_transport.send_intent(Protocol.intent_attack_entity(entity_id))
	var ent: WorldEntity = _entities.get(entity_id, null)
	if ent != null:
		_spawn_click_indicator(ent.global_position, Color(0.98, 0.30, 0.24, 0.95))


func _on_stop_requested() -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	_cancel_pending_walks()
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
	if playground != null:
		iso_camera.practice_focus = next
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
	# Only *what the player pointed at* is sent; the server resolves the real target.
	# Area/direction abilities aim at the cursor, single-target ones prefer the selection.
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	var info: Dictionary = hero.ability_for_slot(slot) if hero != null else {}
	if playground != null and get_viewport().gui_get_hovered_control() != null and hovered_entity_id == 0:
		hovered_entity_id = _selected_entity_id
	if playground != null and info.get("target_type") == "single_ally" and playground.encounter == "allies":
		var dead := bool(playground.spells.get(info.get("ability_id", ""), {}).get("targets_fallen", false))
		var patient: WorldEntity = _entities.get(hovered_entity_id)
		if patient == null:
			patient = _entities.get(_selected_entity_id)
		if patient == null or (patient.hp <= 0) != dead:
			patient = _practice_target(dead)
		if patient != null:
			hovered_entity_id = patient.entity_id
	var aims_at_ground := str(info.get("target_type", "")) in ["ground_aoe", "cone", "skillshot_line"]
	var target: Dictionary
	if hovered_entity_id > 0 and hovered_entity_id != _local_entity_id:
		target = Protocol.cast_target_entity(hovered_entity_id)
	elif not aims_at_ground and _selected_entity_id > 0 and _selected_entity_id != _local_entity_id:
		target = Protocol.cast_target_entity(_selected_entity_id)
	else:
		target = Protocol.cast_target_point(ground_pos)

	_active_transport.send_intent(Protocol.intent_cast_ability(slot, target))


## Belt key 1-4: asks the server to drink that consumable (it checks stock and cooldown).
func _on_consumable_requested(index: int) -> void:
	if _active_transport == null or not _active_transport.is_transport_connected():
		return
	var hero: WorldEntity = _entities.get(_local_entity_id, null)
	var slot: Dictionary = hero.belt_slot(index) if hero != null else {}
	if slot.is_empty():
		return
	_active_transport.send_intent(Protocol.intent_use_consumable(str(slot.get("item_template_id", ""))))


func _on_consumable_used(ev: Dictionary) -> void:
	var drinker: WorldEntity = _entities.get(int(ev.get("entity", 0)), null)
	if drinker == null:
		return
	var remaining: Variant = ev.get("remaining", null)
	drinker.set_belt_quantity(str(ev.get("item_template_id", "")), -1 if remaining == null else int(remaining))
	var cam := iso_camera.get_camera()
	var head := drinker.get_head_world_position()
	var healed := float(ev.get("hp_restored", 0.0))
	var restored := float(ev.get("resource_restored", 0.0))
	if healed >= 1.0:
		hud.spawn_floating_text(cam, head, "+%d" % roundi(healed), Color(0.32, 0.96, 0.52), false)
	if restored >= 1.0:
		hud.spawn_floating_text(cam, head + Vector3.UP * 0.35, "+%d %s" % [roundi(restored), WorldEntity.resource_name(drinker.resource_type)], WorldEntity.resource_color(drinker.resource_type), false)
	var vfx := "vfx_drink_heal" if healed >= 1.0 else ("vfx_drink_restore" if restored >= 1.0 else "vfx_drink_elixir")
	AbilityVfx.spawn_resolved(vfx_root, vfx, drinker.global_position, drinker.global_position, 0.9, [drinker.global_position])
	var who := "You" if drinker.entity_id == _local_entity_id else drinker.display_name
	var left := "" if remaining == null else " (%d left)" % int(remaining)
	hud.push_combat_log("[color=#9be89b]%s drank %s%s[/color]" % [who, str(ev.get("display_name", "")), left])
	if drinker.entity_id == _local_entity_id:
		hud.update_player_vitals(drinker)


func _spawn_click_indicator(world_pos: Vector3, color: Color) -> void:
	var ind := ClickIndicator.new()
	vfx_root.add_child(ind)
	ind.setup(world_pos, color)


func _cast_target_world_pos(target: Variant, caster: WorldEntity) -> Vector3:
	var t: Dictionary = target if typeof(target) == TYPE_DICTIONARY else {}
	match str(t.get("kind", "")):
		"entity":
			var ent: WorldEntity = _entities.get(int(t.get("entity_id", 0)), null)
			if ent != null:
				return ent.global_position
		"point":
			return Protocol.vec2_from_dict(t.get("pos", {}))
	return caster.global_position if caster != null else Vector3.ZERO


func _clear_cast_vfx(caster_id: int, animate: bool) -> void:
	var fx = _cast_vfx.get(caster_id, null) # untyped: the effect may already be freed
	_cast_vfx.erase(caster_id)
	if fx != null and is_instance_valid(fx):
		if animate:
			fx.cancel()
		else:
			fx.queue_free()


func _clear_world_entities() -> void:
	input_controller.reset_orders()
	iso_camera.practice_focus = null
	hud.clear_floating_text()
	UiKit.clear(vfx_root)
	hud.set_quests([])
	for caster_id in _cast_vfx.keys():
		_clear_cast_vfx(caster_id, false)
	for ent in _entities.values():
		if is_instance_valid(ent):
			ent.queue_free()
	_entities.clear()
	_descriptors.clear()
	_local_entity_id = 0
	_selected_entity_id = 0
	_hovered_entity_id = 0
	_last_tick = 0
	_snapshot_clock.reset()
	_last_rtt_ms = -1
	_snapshot_times.clear()
	_set_waypoint({})
	_set_altars([])
	_boss_phases.clear()
	_rise_pending.clear()
	hud.update_boss_bar(null)
	hud.update_player_vitals(null)
	hud.update_target_vitals(null)
	hud.update_party([])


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
## repo, or from `res://data/classes.json` (baked by `scripts/bake-client-data.py` at export) in a
## shipped build, so the lobby/connect selector stays data-driven without hardcoding class rules.
static func _load_class_choices() -> Array:
	for p in [ProjectSettings.globalize_path("res://../data/classes.toml"), "data/classes.toml"]:
		if FileAccess.file_exists(p):
			var from_toml := _classes_from_toml(FileAccess.get_file_as_string(p))
			if not from_toml.is_empty():
				return from_toml
	if FileAccess.file_exists(BAKED_CLASSES_PATH):
		var from_json := _classes_from_json(FileAccess.get_file_as_string(BAKED_CLASSES_PATH))
		if not from_json.is_empty():
			return from_json

	# Last resort for a build exported without the baked catalog: the server still validates.
	return [
		{"id": "spartan_warlord", "display_name": "Spartan Warlord", "resource_type": "rage"},
		{"id": "cleric", "display_name": "Cleric", "resource_type": "mana"},
		{"id": "assassin", "display_name": "Assassin", "resource_type": "energy"},
		{"id": "magician", "display_name": "Magician", "resource_type": "mana"},
	]


static func _classes_from_toml(text: String) -> Array:
	var results: Array = []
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
		elif line.begins_with("resource_type ="):
			current["resource_type"] = _unquote(line.substr(15))
		elif line.begins_with("attack_range ="):
			current["attack_range"] = float(line.substr(14).strip_edges())
	if current.has("id"):
		results.append(current)
	return results


static func _classes_from_json(text: String) -> Array:
	var parsed: Variant = JSON.parse_string(text)
	var results: Array = []
	if parsed is Array:
		for c in parsed:
			if c is Dictionary and c.has("id"):
				var entry := {
					"id": str(c["id"]),
					"display_name": str(c.get("display_name", c["id"])),
					"resource_type": str(c.get("resource_type", "")),
				}
				if c.has("attack_range"):
					entry["attack_range"] = float(c["attack_range"])
				results.append(entry)
	return results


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
