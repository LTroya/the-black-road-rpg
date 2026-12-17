extends SceneTree
## Headless verification suite for `client-godot` (Milestone 1).
## Run with: `godot --headless --path client-godot --script res://tests/run_tests.gd`
##
## Optional live Layer 2 test:
##   `BLACK_ROAD_LIVE_WS=ws://127.0.0.1:8100/ws godot --headless --path client-godot --script res://tests/run_tests.gd`

var _passed: int = 0
var _failed: int = 0
var _ran: bool = false


func _process(_delta: float) -> bool:
	if _ran:
		return true
	_ran = true
	print("=== Black Road RPG :: client-godot Milestone 1 Test Suite ===")
	_test_msgpack_roundtrip()
	_test_protocol_client_messages_and_intents()
	_test_protocol_server_messages()
	_test_entity_snapshot_interpolation()
	_test_character_rigs()
	_test_mock_server_30hz_loop()
	_test_main_scene_instantiation()

	var live_url := OS.get_environment("BLACK_ROAD_LIVE_WS").strip_edges()
	if not live_url.is_empty():
		_test_live_game_server_roundtrip(live_url, GameTransport.WireFormat.JSON)
		_test_live_game_server_roundtrip(live_url, GameTransport.WireFormat.MSGPACK)

	print("=== Summary: %d passed, %d failed ===" % [_passed, _failed])
	quit(0 if _failed == 0 else 1)
	return true


func _assert(cond: bool, msg: String) -> void:
	if cond:
		_passed += 1
		print("  [PASS] %s" % msg)
	else:
		_failed += 1
		push_error("  [FAIL] %s" % msg)


func _test_msgpack_roundtrip() -> void:
	var sample := {
		"msg": "snapshot",
		"tick": 4201,
		"zone_id": "sanctuary_town",
		"entities": [
			{
				"id": 1,
				"pos": {"x": -3.25, "z": 7.5},
				"facing_radians": 1.57,
				"hp": 1200.0,
				"max_hp": 1200.0,
				"resource": 50.0,
				"max_resource": 100.0,
				"active_statuses": [],
			}
		],
		"events": [
			{
				"type": "damage_dealt",
				"source": 1,
				"target": 2,
				"amount": 118.5,
				"is_crit": true,
				"blocked": 0.0,
			}
		],
		"neg": -42,
		"flag": false,
		"empty": null,
	}
	var encoded := MsgPack.encode(sample)
	_assert(encoded.size() > 20, "MsgPack encodes complex ServerMessage payload")
	var decoded := MsgPack.decode(encoded)
	_assert(decoded.ok, "MsgPack decodes encoded buffer cleanly")
	var d: Dictionary = decoded.value
	_assert(int(d["tick"]) == 4201, "MsgPack preserves uint/int tick")
	_assert(str(d["zone_id"]) == "sanctuary_town", "MsgPack preserves strings")
	_assert(int(d["neg"]) == -42, "MsgPack preserves negative ints")
	_assert(d["flag"] == false and d["empty"] == null, "MsgPack preserves bool and null")
	_assert(is_equal_approx(float(d["entities"][0]["pos"]["x"]), -3.25), "MsgPack preserves float64 coordinates")
	_assert(d["events"][0]["is_crit"] == true, "MsgPack preserves nested event fields")


func _test_protocol_client_messages_and_intents() -> void:
	var hello := Protocol.msg_hello("Leonidas", "spartan_warlord", 10)
	_assert(hello["msg"] == "hello" and hello["class_id"] == "spartan_warlord" and int(hello["level"]) == 10, "ClientMessage::Hello matches rpg-core schema")

	var move := Protocol.intent_move_to(Vector3(4.5, 99.0, -2.25))
	var wrapped := Protocol.msg_intent(move)
	_assert(wrapped["msg"] == "intent" and wrapped["intent"]["type"] == "move_to", "ClientMessage::Intent wraps MoveTo")
	_assert(is_equal_approx(float(move["pos"]["x"]), 4.5) and is_equal_approx(float(move["pos"]["z"]), -2.25), "MoveTo flattens Vector3 to Vec2 {x, z}")

	var atk := Protocol.intent_attack_entity(2)
	_assert(atk["type"] == "attack_entity" and int(atk["target"]) == 2, "AttackEntity matches rpg-core schema")

	var stop_i := Protocol.intent_stop()
	_assert(stop_i["type"] == "stop", "Stop intent matches rpg-core schema")

	var cast := Protocol.intent_cast_ability("Q", Protocol.cast_target_entity(2))
	_assert(cast["type"] == "cast_ability" and cast["slot"] == "q", "CastAbility lowercases HotkeySlot")
	_assert(cast["target"]["kind"] == "entity" and int(cast["target"]["entity_id"]) == 2, "CastTarget::Entity matches serde tag")

	var ping := Protocol.msg_ping(12345)
	_assert(ping["msg"] == "ping" and int(ping["client_time_ms"]) == 12345, "ClientMessage::Ping matches rpg-core schema")


func _test_protocol_server_messages() -> void:
	var raw_welcome := {
		"msg": "welcome",
		"your_entity_id": 2,
		"tick_rate_hz": 30,
		"zone_id": "sanctuary_town",
		"room_id": "00000000-0000-0000-0000-000000000001",
		"entities": [
			{
				"id": 1,
				"display_name": "Training Dummy",
				"kind": {"kind": "training_dummy"},
				"pos": {"x": 0.0, "z": 6.0},
				"facing_radians": 0.0,
				"hp": 10000.0,
				"max_hp": 10000.0,
				"resource": 0.0,
				"max_resource": 0.0,
				"attack_range": 0.0,
				"move_speed": 0.0,
			},
			{
				"id": 2,
				"display_name": "Leonidas",
				"kind": {"kind": "player", "class_id": "spartan_warlord", "visual_rig_id": "rig_spartan_warlord", "level": 1},
				"pos": {"x": 0.0, "z": 0.0},
				"facing_radians": 0.0,
				"hp": 520.0,
				"max_hp": 520.0,
				"resource": 0.0,
				"max_resource": 100.0,
				"attack_range": 2.4,
				"move_speed": 6.5,
			},
		],
	}
	var w_parsed := Protocol.parse_server_payload(raw_welcome)
	_assert(w_parsed.kind == Protocol.ParsedServerMessage.Kind.WELCOME, "Parses ServerMessage::Welcome")
	_assert(int(w_parsed.data["your_entity_id"]) == 2, "Extracts your_entity_id")
	_assert(w_parsed.data["entities"].size() == 2, "Normalizes EntityDescriptor list")
	_assert(str(w_parsed.data["entities"][0]["kind"]) == "training_dummy", "Extracts EntityKind::TrainingDummy")
	_assert(str(w_parsed.data["entities"][1]["class_id"]) == "spartan_warlord", "Extracts EntityKind::Player metadata")

	var raw_snap := {
		"msg": "snapshot",
		"tick": 90,
		"zone_id": "sanctuary_town",
		"entities": [
			{
				"id": 2,
				"pos": {"x": 2.0, "z": 5.0},
				"facing_radians": 0.5,
				"hp": 520.0,
				"max_hp": 520.0,
				"resource": 12.0,
				"max_resource": 100.0,
				"active_statuses": [{"status_id": "sundered", "stacks": 2, "remaining_secs": 4.5}],
			}
		],
		"events": [
			{"type": "damage_dealt", "source": 2, "target": 1, "amount": 75.0, "is_crit": false, "blocked": 12.0}
		],
	}
	var parsed := Protocol.parse_server_payload(raw_snap)
	_assert(parsed.kind == Protocol.ParsedServerMessage.Kind.SNAPSHOT, "Parses internally-tagged ServerMessage::Snapshot")
	_assert(parsed.data["entities"][0]["pos"] == Vector3(2.0, 0.0, 5.0), "Maps Vec2 to Vector3(x, 0, z)")

	var spawned := Protocol.parse_server_payload({
		"msg": "entity_spawned",
		"entity": raw_welcome["entities"][1],
	})
	_assert(spawned.kind == Protocol.ParsedServerMessage.Kind.ENTITY_SPAWNED and int(spawned.data["id"]) == 2, "Parses ServerMessage::EntitySpawned")

	var despawned := Protocol.parse_server_payload({"msg": "entity_despawned", "entity_id": 2})
	_assert(despawned.kind == Protocol.ParsedServerMessage.Kind.ENTITY_DESPAWNED and int(despawned.data["entity_id"]) == 2, "Parses ServerMessage::EntityDespawned")

	var pong := Protocol.parse_server_payload({"msg": "pong", "client_time_ms": 1000, "server_tick": 42})
	_assert(pong.kind == Protocol.ParsedServerMessage.Kind.PONG and int(pong.data["server_tick"]) == 42, "Parses ServerMessage::Pong")

	var err := Protocol.parse_server_payload({"msg": "error", "code": "room_full", "message": "full"})
	_assert(err.kind == Protocol.ParsedServerMessage.Kind.ERROR and str(err.data["code"]) == "room_full", "Parses ServerMessage::Error")


func _test_entity_snapshot_interpolation() -> void:
	var ent := WorldEntity.new()
	root.add_child(ent)
	ent.configure(1, WorldEntity.VisualRole.LOCAL_PLAYER, "Tester")
	ent.push_snapshot({"id": 1, "pos": Vector3(0.0, 0.0, 0.0), "facing_radians": 0.0, "hp": 100.0, "max_hp": 100.0}, 1.0)
	ent.push_snapshot({"id": 1, "pos": Vector3(10.0, 0.0, 0.0), "facing_radians": 1.0, "hp": 100.0, "max_hp": 100.0}, 2.0)
	_assert(ent.position.is_equal_approx(Vector3(10.0, 0.0, 0.0)), "WorldEntity snaps on teleport distances >= 8.0m")

	ent.push_snapshot({"id": 1, "pos": Vector3(12.0, 0.0, 4.0), "facing_radians": 1.5, "hp": 100.0, "max_hp": 100.0}, 3.0)
	var mid := ent.sample_interpolated_pose(2.5)
	_assert(Vector3(mid["pos"]).is_equal_approx(Vector3(11.0, 0.0, 2.0)), "WorldEntity linearly interpolates midpoint position")
	_assert(is_equal_approx(float(mid["facing"]), 1.25), "WorldEntity interpolates facing angle smoothly")
	ent.free()


func _test_character_rigs() -> void:
	for class_id in ["spartan_warlord", "assassin", "cleric", "magician"]:
		var rig_id := "rig_%s" % class_id
		var rig := CharacterRig.create(rig_id)
		_assert(rig != null, "CharacterRig loads %s.glb" % rig_id)
		if rig == null:
			continue
		var clips := rig.clips()
		var has_base := true
		for clip in CharacterRig.BASE_CLIPS:
			has_base = has_base and clips.has(clip)
		_assert(has_base, "%s ships Idle/Run/Attack_Slash/Hit/Death" % rig_id)
		_assert(not rig.signature_clips().is_empty(), "%s ships at least one signature clip" % rig_id)
		_assert(not rig.meshes.is_empty(), "%s has skinned meshes" % rig_id)
		rig.free()

	var nova := CharacterRig.create("rig_magician")
	root.add_child(nova)
	nova.play_cast("magician_frost_nova")
	_assert(nova.current_clip() == "Cast_FrostNova", "play_cast maps ability id to matching signature clip")
	_assert(not nova.play_hit(), "Hit reaction does not interrupt a running cast")
	nova.set_dead(true)
	_assert(nova.current_clip() == "Death", "set_dead plays Death")
	nova.free()

	var ent := WorldEntity.new()
	root.add_child(ent)
	ent.configure(7, WorldEntity.VisualRole.LOCAL_PLAYER, "Rigged", "rig_cleric")
	_assert(ent.has_rig(), "WorldEntity uses the class rig when visual_rig_id has a .glb")
	ent.configure(7, WorldEntity.VisualRole.LOCAL_PLAYER, "Rigged", "rig_missing")
	_assert(not ent.has_rig(), "WorldEntity falls back to the low-poly silhouette without a rig")
	ent.free()


func _test_mock_server_30hz_loop() -> void:
	var mock := MockServerTransport.new()
	var snapshots: Array = []
	var damage_events: Array = []
	mock.snapshot_received.connect(func(snap: Dictionary) -> void:
		snapshots.append(snap)
		for ev in snap.get("events", []):
			if str(ev.get("type", "")) == "damage_dealt":
				damage_events.append(ev)
	)
	mock.connect_to_endpoint("local://test")
	_assert(snapshots.size() == 1, "MockServerTransport emits initial snapshot on connect")

	mock.send_intent(Protocol.intent_attack_entity(MockServerTransport.DUMMY_STANDARD_ID))
	for _i in range(75):
		mock.step_tick(MockServerTransport.TICK_DT)
	_assert(damage_events.size() >= 1, "MockServerTransport walks hero into melee range and emits DamageDealt events")
	mock.disconnect_transport()
	mock.free()


func _test_main_scene_instantiation() -> void:
	var packed := load("res://scenes/main.tscn") as PackedScene
	_assert(packed != null, "Loads res://scenes/main.tscn")
	if packed == null:
		return
	var instance := packed.instantiate()
	_assert(instance is MainClient, "Root node of main.tscn is MainClient")
	root.add_child(instance)
	_assert(instance.get_node_or_null("ZoneManager") != null, "Main scene contains ZoneManager")
	_assert(instance.get_node_or_null("IsometricCamera/Camera3D") != null, "Main scene contains IsometricCamera/Camera3D")
	_assert(instance.get_node_or_null("HUD") != null, "Main scene contains HUD")
	_assert(instance.get_node("ZoneManager").current_zone_id == "sanctuary_town", "Loads sanctuary_town zone scene on _ready")
	var entities_root := instance.get_node("EntitiesRoot")
	_assert(entities_root.get_child_count() == 3, "Spawns hero + 2 training dummies from initial 30Hz mock snapshot")
	_assert(_live_rig_ids(entities_root).has("rig_spartan_warlord"), "Default hero spawns with the Spartan Warlord rig")

	var class_select: OptionButton = instance.get_node("HUD")._class_select
	var magician_idx := -1
	for i in class_select.item_count:
		if class_select.get_item_text(i) == "Magician":
			magician_idx = i
	class_select.select(magician_idx)
	class_select.item_selected.emit(magician_idx)
	var rigs := _live_rig_ids(entities_root)
	_assert(rigs.has("rig_magician") and not rigs.has("rig_spartan_warlord"), "Picking another class in the HUD respawns the hero with that class rig")
	instance.free()


func _live_rig_ids(entities_root: Node) -> Array:
	var ids := []
	for child in entities_root.get_children():
		if child is WorldEntity and not child.is_queued_for_deletion() and child.has_rig():
			ids.append(child.visual_rig_id)
	return ids


func _test_live_game_server_roundtrip(url: String, fmt: GameTransport.WireFormat) -> void:
	var label := "MsgPack" if fmt == GameTransport.WireFormat.MSGPACK else "JSON"
	var ws := WebSocketTransport.new()
	root.add_child(ws)

	var state := {
		"welcome": {},
		"snapshots": 0,
		"damage_events": 0,
		"pong_ok": false,
		"attack_sent": false,
		"error": "",
	}
	ws.welcome_received.connect(func(w: Dictionary) -> void:
		state["welcome"] = w
		ws.send_ping()
		for ent in w.get("entities", []):
			if str(ent.get("kind", "")) == "training_dummy":
				ws.send_intent(Protocol.intent_attack_entity(int(ent["id"])))
				state["attack_sent"] = true
				break
	)
	ws.snapshot_received.connect(func(s: Dictionary) -> void:
		state["snapshots"] = int(state["snapshots"]) + 1
		for ev in s.get("events", []):
			if str(ev.get("type", "")) == "damage_dealt":
				state["damage_events"] = int(state["damage_events"]) + 1
	)
	ws.pong_received.connect(func(_rtt: int, _tick: int) -> void:
		state["pong_ok"] = true
	)
	ws.server_error_received.connect(func(code: String, msg: String) -> void:
		state["error"] = "%s: %s" % [code, msg]
	)
	ws.connection_error.connect(func(msg: String) -> void:
		state["error"] = msg
	)

	ws.connect_to_endpoint(url, fmt, {
		"display_name": "GodotTester_%s" % label,
		"class_id": "spartan_warlord",
		"level": 1,
	})

	# Pump WebSocketTransport synchronously for up to 3.0 seconds until we receive
	# Welcome + Pong + snapshots + at least one authoritative DamageDealt against the dummy.
	var start_ms := Time.get_ticks_msec()
	while Time.get_ticks_msec() - start_ms < 3000:
		ws._process(0.016)
		if int(state["damage_events"]) >= 1 and bool(state["pong_ok"]) and int(state["snapshots"]) >= 5:
			break
		OS.delay_msec(16)

	_assert(str(state["error"]).is_empty(), "Live %s WS had zero errors (%s)" % [label, str(state["error"])])
	_assert(int(state["welcome"].get("your_entity_id", 0)) > 0, "Live %s WS received Welcome with your_entity_id" % label)
	_assert(bool(state["pong_ok"]), "Live %s WS Ping/Pong succeeded" % label)
	_assert(int(state["snapshots"]) >= 3, "Live %s WS streamed 30Hz ServerSnapshots (%d received)" % [label, int(state["snapshots"])])
	_assert(int(state["damage_events"]) >= 1, "Live %s WS resolved authoritative AttackEntity -> DamageDealt" % label)

	ws.disconnect_transport()
	ws.free()
