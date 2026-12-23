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
	_test_valley_backlog()
	_test_entity_snapshot_interpolation()
	_test_snapshot_clock_and_smooth_follow()
	_test_character_rigs()
	_test_character_showcase()
	_test_spartan_motion()
	_test_monsters_and_ashen_road()
	_test_ability_protocol_and_hotbar()
	_test_ability_vfx_and_status_visuals()
	_test_mock_server_30hz_loop()
	_test_main_scene_instantiation()
	_test_control_plane_api_parsing()
	_test_online_lobby_room()
	_test_character_window_paper_doll()

	var live_url := OS.get_environment("BLACK_ROAD_LIVE_WS").strip_edges()
	if not live_url.is_empty():
		_test_live_game_server_roundtrip(live_url, GameTransport.WireFormat.JSON)
		_test_live_game_server_roundtrip(live_url, GameTransport.WireFormat.MSGPACK)
		_test_live_waypoint_travel(live_url)
		_test_live_titan_awakening(live_url)
		_test_live_potion_belt(live_url)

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

	var setup := {"action": "restart", "class_id": "warlock", "level": 10, "encounter": "boss", "phase": 2}
	var practice := Protocol.intent_playground(setup)
	_assert(practice == {"type": "playground", "command": setup}, "Restart sends the server a class, level and encounter")
	var view := {"encounter": "boss", "phases": ["Stirring", "Rootbound"], "start_phase": 2}
	_assert(Protocol.normalize_welcome({"playground": view}).playground == view, "Welcome preserves playground phase choices")
	_assert(Protocol.normalize_welcome({}).playground.is_empty(), "Normal rooms have no playground controls")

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
	_assert(w_parsed.data["waypoint"].is_empty(), "A Welcome without a waypoint stone normalizes to {}")
	raw_welcome["waypoint"] = {
		"pos": {"x": -8.5, "z": -1.0},
		"use_radius": 4.5,
		"destinations": [{"zone_id": "ashen_road", "display_name": "The Ashen Road", "route": "road", "recommended_level_min": 1, "recommended_level_max": 25}],
	}
	var wp: Dictionary = Protocol.parse_server_payload(raw_welcome).data["waypoint"]
	_assert(wp["pos"] == Vector3(-8.5, 0.0, -1.0) and is_equal_approx(wp["use_radius"], 4.5), "Parses Welcome.waypoint position and use radius")
	_assert(wp["destinations"].size() == 1 and wp["destinations"][0]["zone_id"] == "ashen_road" and wp["destinations"][0]["route"] == "road", "Parses waypoint destinations")
	_assert(Protocol.intent_travel_waypoint("ashen_road") == {"type": "travel_waypoint", "destination_zone": "ashen_road"}, "Builds ClientIntent::TravelWaypoint")
	_assert(w_parsed.data["altars"].is_empty(), "A Welcome without Titans has no altars")
	raw_welcome["altars"] = [
		{"boss_id": "boss_shattered_colossus", "display_name": "The Shattered Colossus", "pos": {"x": 0.0, "z": 14.0}, "use_radius": 4.5,
			"summoning_item_id": "stone_kronos_echo", "summoning_item_name": "Echo of the Titan Stone", "ready": true, "stones_carried": null},
		{"boss_id": "boss_other", "display_name": "Other", "pos": {"x": 1.0, "z": 2.0}, "use_radius": 4.5,
			"summoning_item_id": "stone_x", "summoning_item_name": "X", "ready": false, "stones_carried": 2},
	]
	var altars: Array = Protocol.parse_server_payload(raw_welcome).data["altars"]
	_assert(altars.size() == 2 and altars[0]["pos"] == Vector3(0.0, 0.0, 14.0) and altars[0]["ready"], "Parses Welcome.altars position and readiness")
	_assert(altars[0]["stones_carried"] == -1 and altars[1]["stones_carried"] == 2 and not altars[1]["ready"], "Sandbox heroes carry no stone count; persisted heroes carry theirs")
	_assert(Protocol.intent_awaken_titan("boss_shattered_colossus") == {"type": "awaken_titan", "boss_id": "boss_shattered_colossus"}, "Builds ClientIntent::AwakenTitan")
	raw_welcome.erase("altars")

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


func _test_valley_backlog() -> void:
	var ws := WebSocketTransport.new()
	var received := []
	ws.snapshot_received.connect(func(s: Dictionary) -> void: received.append(s.tick))
	ws.entity_despawned.connect(func(id: int) -> void: received.append("gone %d" % id))
	ws.welcome_received.connect(func(w: Dictionary) -> void: received.append(w.zone_id))
	var backlog := WebSocketTransport.RENDER_PACKETS
	var motion := {"msg": "snapshot", "entities": [], "events": [], "tick": 1}
	for binary in [false, true]:
		received.clear()
		var send := func(payload: Dictionary, remaining: int) -> void:
			var bytes := MsgPack.encode(payload) if binary else JSON.stringify(payload).to_utf8_buffer()
			ws._handle_packet(bytes, not binary, remaining)
		send.call(motion, backlog + 4)
		send.call({"msg": "snapshot", "entities": [], "events": [{"type": "loot_dropped"}], "tick": 2}, backlog + 3)
		send.call({"msg": "entity_despawned", "entity_id": 34}, backlog + 2)
		send.call({"msg": "welcome", "zone_id": "sanctuary_town", "entities": []}, backlog + 1)
		send.call(motion, backlog)
		send.call({"msg": "snapshot", "entities": [], "events": [], "tick": 5}, backlog - 1)
		_assert(received == [2, "gone 34", "sanctuary_town", 5],
				"Backlog keeps loot, despawn, travel and recent positions in order (binary=%s)" % binary)
	ws.free()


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


func _test_snapshot_clock_and_smooth_follow() -> void:
	var clock := SnapshotClock.new()
	clock.set_tick_rate(30.0)
	_assert(not clock.is_synced(), "SnapshotClock waits for its first snapshot")
	# Ticks 300.. sent every 1/30 s; arrivals jitter by 0-40 ms.
	var jitter := [0.0, 0.04, 0.0, 0.035, 0.002, 0.0, 0.03, 0.01, 0.0, 0.04]
	for i in 60:
		clock.observe(300 + i, 5.0 + i / 30.0 + float(jitter[i % jitter.size()]))
	_assert(is_equal_approx(clock.server_time_of(330), 11.0), "Snapshots are stamped with tick / tick rate")
	var d := clock.delay()
	_assert(d > 1.5 / 30.0 and d <= SnapshotClock.MAX_DELAY_SECS, "The render delay covers a tick plus the observed jitter (%.3f s)" % d)
	var local := 5.0 + 59.0 / 30.0 + 0.04
	var rt := clock.render_time(local)
	_assert(rt < clock.server_time_of(359) and rt > clock.server_time_of(359) - 0.3, "Render time trails the newest tick (%.3f vs %.3f)" % [rt, clock.server_time_of(359)])
	_assert(is_equal_approx(clock.render_time(local + 0.1) - rt, 0.1), "Render time advances with the local clock, not with arrivals")
	clock.observe(10, 70.0)
	_assert(absf(clock.render_time(70.0) - (clock.server_time_of(10) - clock.delay())) < 0.001, "A new room's tick numbers resync the clock")

	# Two snapshots landing in one frame still play back a tick apart.
	var ent := WorldEntity.new()
	root.add_child(ent)
	ent.configure(1, WorldEntity.VisualRole.LOCAL_PLAYER, "Tester")
	ent.push_snapshot({"id": 1, "pos": Vector3(0.0, 0.0, 0.0), "hp": 100.0, "max_hp": 100.0}, 1.0, 10.0)
	ent.push_snapshot({"id": 1, "pos": Vector3(0.2, 0.0, 0.0), "hp": 100.0, "max_hp": 100.0}, 1.0, 10.0 + 1.0 / 30.0)
	var mid := ent.sample_interpolated_pose(10.0 + 0.5 / 30.0)
	_assert(Vector3(mid["pos"]).is_equal_approx(Vector3(0.1, 0.0, 0.0)), "Bunched snapshots interpolate on server time")
	ent.push_snapshot({"id": 1, "pos": Vector3(0.25, 0.0, 0.0), "hp": 100.0, "max_hp": 100.0}, 1.0, 10.0 + 1.0 / 30.0)
	_assert(Vector3(ent.sample_interpolated_pose(11.0)["pos"]).is_equal_approx(Vector3(0.25, 0.0, 0.0)), "A repeat of the newest tick updates it in place")
	ent.free()

	# The camera eases after the hero; per-snapshot calls no longer yank it onto the hero.
	var cam := IsometricCamera.new()
	root.add_child(cam)
	var hero := Node3D.new()
	root.add_child(hero)
	cam.set_follow_target(hero)
	hero.global_position = Vector3(1.0, 0.0, 0.0)
	cam.set_follow_target(hero)
	_assert(cam.global_position.is_equal_approx(Vector3.ZERO), "Re-following the same hero does not snap the camera")
	var other := Node3D.new()
	root.add_child(other)
	other.global_position = Vector3(5.0, 0.0, 5.0)
	cam.set_follow_target(other)
	_assert(cam.global_position.is_equal_approx(Vector3(5.0, 0.0, 5.0)), "A new follow target snaps the camera")
	cam.free()
	other.free()

	# Holding the move button renews the order only when it means something new.
	var input := InputController.new()
	root.add_child(input)
	input.hero = hero
	hero.global_position = Vector3.ZERO
	input._send_move(Vector2(400, 300), Vector3(6.0, 0.0, 0.0))
	_assert(not input.should_renew_hold_move(Vector2(402, 301)), "A still cursor does not re-target a walking hero")
	_assert(input.should_renew_hold_move(Vector2(420, 300)), "Moving the cursor re-targets")
	hero.global_position = Vector3(5.0, 0.0, 0.0)
	_assert(input.should_renew_hold_move(Vector2(400, 300)), "Nearly there: the order is extended toward the cursor")
	hero.global_position = Vector3(2.0, 0.0, 0.0)
	input._track_hero(0.0)
	input._track_hero(0.3)
	_assert(input.should_renew_hold_move(Vector2(400, 300)), "A hero that stopped (blocked) gets the order again")
	input.free()
	hero.free()


func _rigid_on_socket(rig: CharacterRig, part: StringName, socket: StringName) -> bool:
	for mesh in rig.meshes:
		if mesh.name != part or mesh.skin == null:
			continue
		for surface in mesh.mesh.get_surface_count():
			var arrays := mesh.mesh.surface_get_arrays(surface)
			var vertices: PackedVector3Array = arrays[Mesh.ARRAY_VERTEX]
			var indices: PackedInt32Array = arrays[Mesh.ARRAY_BONES]
			var weights: PackedFloat32Array = arrays[Mesh.ARRAY_WEIGHTS]
			if vertices.is_empty() or weights.size() != 4 * vertices.size() or indices.size() != weights.size():
				return false
			for start in range(0, weights.size(), 4):
				var attached := false
				for i in range(start, start + 4):
					if is_zero_approx(weights[i]):
						continue
					if attached or not is_equal_approx(weights[i], 1.0) or mesh.skin.get_bind_name(indices[i]) != socket:
						return false
					attached = true
				if not attached:
					return false
		return mesh.mesh.get_surface_count() > 0
	return false


func _check_sword_arm(player: AnimationPlayer, skeleton: Skeleton3D, clip: String) -> void:
	var shoulder := skeleton.find_bone("UpperArm_R")
	var elbow := skeleton.find_bone("Forearm_R")
	var wrist := skeleton.find_bone("Hand_R")
	var minimum := 180.0
	var maximum := 0.0
	var biggest_change := 0.0
	var biggest_turn := 0.0
	var prior_rotation := Quaternion.IDENTITY
	var prior_forearm := Quaternion.IDENTITY
	var previous := 0.0
	var rear := skeleton.find_bone("Foot_R")
	var front := skeleton.find_bone("Foot_L")
	var rest := skeleton.get_bone_global_rest(rear)
	# A point near the back boot's toe, carried by the ankle as its heel rises.
	var toe := rest.basis.inverse() * Vector3(-0.095, -0.105, 0.194)
	var ground_error := 0.0
	var slide := 0.0
	player.play(clip, 0.0)
	player.seek(0.0, true)
	var start := skeleton.get_bone_global_pose(front).origin
	player.seek(8.0 / 30.0, true)
	var plant := skeleton.get_bone_global_pose(front).origin
	for i in range(roundi(player.current_animation_length * 30.0) + 1):
		player.seek(i / 30.0, true)
		var joint := skeleton.get_bone_global_pose(elbow).origin
		var upper := joint - skeleton.get_bone_global_pose(shoulder).origin
		var lower := skeleton.get_bone_global_pose(wrist).origin - joint
		var bend := rad_to_deg(upper.angle_to(lower))
		var rotation := skeleton.get_bone_global_pose(shoulder).basis.get_rotation_quaternion()
		var forearm := skeleton.get_bone_global_pose(elbow).basis.get_rotation_quaternion()
		minimum = minf(minimum, bend)
		maximum = maxf(maximum, bend)
		if i > 0:
			biggest_change = maxf(biggest_change, absf(bend - previous))
			biggest_turn = maxf(biggest_turn, rad_to_deg(rotation.angle_to(prior_rotation)))
			biggest_turn = maxf(biggest_turn, rad_to_deg(forearm.angle_to(prior_forearm)))
		prior_rotation = rotation
		prior_forearm = forearm
		previous = bend
		ground_error = maxf(ground_error, absf((skeleton.get_bone_global_pose(rear) * toe).y))
		if i >= 8 and i <= 12:
			slide = maxf(slide, skeleton.get_bone_global_pose(front).origin.distance_to(plant))
	_assert(minimum > 15.0 and maximum - minimum > 25.0 and biggest_change < 25.0,
		"%s flexes the sword elbow without locking or snapping (peak %.1f deg/frame)" % [clip, biggest_change])
	_assert(biggest_turn < 60.0, "%s carries the sword arm through the turn without flipping (%.1f deg/frame)" % [clip, biggest_turn])
	_assert(plant.z > start.z + 0.6 and slide < 0.005 and plant.y < 0.14 and ground_error < 0.05,
		"%s plants the leading boot through impact and rolls over the grounded rear toe (%.3f m)" % [clip, ground_error])
	_assert(skeleton.get_bone_global_pose(front).origin.distance_to(start) < 0.005,
		"%s recovers to the same guard" % clip)


func _test_spartan_motion() -> void:
	# Sample the imported tracks, including any leading hold introduced by the exporter.
	var rig := CharacterRig.create("rig_spartan_warlord")
	if rig == null:
		_assert(false, "Spartan motion test requires a rig")
		return
	root.add_child(rig)
	var skeletons := rig.find_children("*", "Skeleton3D", true, false)
	if skeletons.size() != 1 or rig._player == null:
		_assert(false, "Spartan has one animated skeleton")
		rig.free()
		return
	var skeleton := skeletons[0] as Skeleton3D
	for bone in ["Foot_R", "Foot_L", "Socket_Hand_R", "Socket_Hand_L", "Cape_03", "Root",
			"Clavicle_R", "UpperArm_R", "Forearm_R", "Hand_R", "Crest_02"]:
		if skeleton.find_bone(bone) < 0:
			_assert(false, "Spartan motion requires %s" % bone)
			rig.free()
			return
	var player := rig._player
	player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	_assert(_rigid_on_socket(rig, &"Equip_Sword", &"Socket_Hand_R"), "Spartan sword follows the right grip rigidly")
	_assert(_rigid_on_socket(rig, &"Equip_Shield", &"Socket_Hand_L"), "Spartan shield follows its forearm socket rigidly")
	var skills := {
		"spartan_shield_bash": "Shield_Bash", "spartan_phalanx_strike": "Phalanx_Strike",
		"spartan_war_cry": "War_Cry", "spartan_aegis_wall": "Aegis_Wall",
	}
	for ability_id in skills:
		_assert(rig.cast_clip_for(ability_id) == skills[ability_id], "%s uses its own Spartan motion" % ability_id)
	_assert(rig.signature_clips().size() == skills.size(), "Melee variants stay out of the four skill slots")
	var hand := skeleton.find_bone("Socket_Hand_R")
	var shield := skeleton.find_bone("Socket_Hand_L")
	var hem := skeleton.find_bone("Cape_03")
	player.play("Idle", 0.0)
	player.seek(0.0, true)
	var resting_hem := skeleton.get_bone_global_pose(hem).origin
	var guard := skeleton.get_bone_global_pose(shield).origin
	player.play("Shield_Bash", 0.0)
	player.seek(0.5, true)
	_assert(skeleton.get_bone_global_pose(shield).origin.z > guard.z + 0.4, "The shield leads the bash")
	player.play("Phalanx_Strike", 0.0)
	player.seek(0.3, true)
	var windup := skeleton.get_bone_global_pose(hand).origin
	player.seek(0.6, true)
	var sweep := skeleton.get_bone_global_pose(hand).origin
	_assert(sweep.x - windup.x > 0.7 and absf(sweep.y - windup.y) < 0.35, "Phalanx Strike sweeps the blade across the body")
	player.play("War_Cry", 0.0)
	player.seek(0.55, true)
	_assert(skeleton.get_bone_global_pose(hand).origin.y > 1.6 and skeleton.get_bone_global_pose(shield).origin.y > guard.y + 0.2,
		"War Cry lifts both weapons")
	player.play("Aegis_Wall", 0.0)
	player.seek(0.6, true)
	var raised_shield := skeleton.get_bone_global_pose(shield).origin
	_assert(raised_shield.y > guard.y + 0.1 and absf(raised_shield.x) < 0.18, "Aegis Wall covers the chest")
	var run := rig.clip_length("Run")
	_assert(is_equal_approx(run, 0.6), "Spartan runs a complete stride in 0.6 s at reference speed")
	player.play("Run", 0.0)
	player.seek(0.0, true)
	var run_hem := skeleton.get_bone_global_pose(hem).origin
	var collar := skeleton.find_bone("Clavicle_R")
	var hair := skeleton.find_bone("Crest_02")
	var collar_start := skeleton.get_bone_pose_rotation(collar)
	var hair_start := skeleton.get_bone_pose_rotation(hair)
	player.seek(run * 0.5, true)
	_assert(collar_start.angle_to(skeleton.get_bone_pose_rotation(collar)) > deg_to_rad(5.0),
		"The sword shoulder moves independently of the chest")
	# The crest lags the heel strike by two frames.
	player.seek(2.0 / 30.0, true)
	_assert(hair_start.angle_to(skeleton.get_bone_pose_rotation(hair)) > deg_to_rad(2.0),
		"The crest trails the helmet as a foot lands")
	_assert(run_hem.z < resting_hem.z - 0.25, "Spartan cape trails the moving hero")
	player.seek(run, true)
	_assert(skeleton.get_bone_global_pose(hem).origin.distance_to(run_hem) < 0.001, "Cape motion loops without a jump")
	var frame := 1.0 / 30.0
	# During heel contact, backward boot travel should cancel the entity's forward travel.
	for side in ["R", "L"]:
		var foot := skeleton.find_bone("Foot_" + str(side))
		var start := 0.0 if side == "R" else run * 0.5
		player.seek(start, true)
		var plant := skeleton.get_bone_global_pose(foot).origin
		player.seek(start + frame, true)
		var next := skeleton.get_bone_global_pose(foot).origin
		var slide := next.z - plant.z + CharacterRig.RUN_REFERENCE_SPEED * frame
		_assert(maxf(plant.y, next.y) < 0.16 and absf(slide) < 0.025, "Spartan %s boot holds on contact" % side)

	player.play("Attack_Slash", 0.0)
	player.seek(6 * frame, true)
	var raised := skeleton.get_bone_global_pose(hand).origin
	player.seek(9 * frame, true)
	var strike := skeleton.get_bone_global_pose(hand).origin
	player.seek(12 * frame, true)
	var finish := skeleton.get_bone_global_pose(hand).origin
	_assert(skeleton.get_bone_global_pose(skeleton.find_bone("Root")).origin.length() < 0.001,
		"The attack step leaves the simulation root stationary")
	_assert(raised.y > 1.6 and strike.z > 1.0 and finish.y < 0.95 and finish.x > 0.0,
		"Spartan raises the sword, reaches forward and follows through across his body")

	for clip in ["Attack_Thrust", "Attack_Rising", "Attack_Slash"]:
		_check_sword_arm(player, skeleton, clip)
	_assert(rig.play_attack() and rig.current_clip() == "Attack_Thrust", "Melee opens with a forward cut")
	_assert(not rig.play_attack(), "An overlapping attack does not consume the next motion")
	# Advance real playback so the blend from the previous guard also runs.
	for i in 20:
		player.advance(frame * 0.5)
	var point := skeleton.get_bone_global_pose(hand).origin
	_assert(point.z > 0.9 and point.y > 1.0 and point.y < 1.3, "The point drives forward near waist height")
	rig.update_locomotion(CharacterRig.RUN_REFERENCE_SPEED)
	_assert(rig.current_clip() == "Attack_Thrust", "The first cut reaches extension before returning to a run")
	player.seek(14 * frame, true)
	rig.update_locomotion(CharacterRig.RUN_REFERENCE_SPEED)
	_assert(rig.current_clip() == "Run", "The first cut can transition to a run after contact")
	_assert(rig.play_attack() and rig.current_clip() == "Attack_Rising", "The second hit sweeps up from low guard")
	player.seek(11 * frame, true)
	rig.update_locomotion(CharacterRig.RUN_REFERENCE_SPEED)
	_assert(rig.current_clip() == "Attack_Rising", "The turn completes before movement can take over")
	player.seek(16 * frame, true)
	rig.update_locomotion(CharacterRig.RUN_REFERENCE_SPEED)
	_assert(rig.current_clip() == "Run", "The pivot releases into movement")
	_assert(rig.play_attack() and rig.current_clip() == "Attack_Slash", "The third attack uses the overhead cut")
	player.seek(8 * frame, true)
	rig.update_locomotion(CharacterRig.RUN_REFERENCE_SPEED)
	_assert(rig.current_clip() == "Attack_Slash", "Movement preserves the downward cut")
	player.seek(14 * frame, true)
	rig.update_locomotion(0.0)
	_assert(rig.current_clip() == "Attack_Slash", "A stationary swing returns to guard")
	_assert(rig.attack_clip(false) == "Attack_Thrust", "The overhead cut completes the three-hit sequence")
	rig.update_locomotion(CharacterRig.RUN_REFERENCE_SPEED)
	_assert(rig.current_clip() == "Run", "Changing targets can blend the recovery into a run")
	rig.play_oneshot("Shield_Bash")
	player.seek(rig.clip_length("Shield_Bash") * 0.75, true)
	rig.update_locomotion(CharacterRig.RUN_REFERENCE_SPEED)
	_assert(rig.current_clip() == "Shield_Bash", "Clips without a recovery cue retain priority")
	player.advance(rig.clip_length("Shield_Bash") * 0.26)
	_assert(rig.current_clip() == "Run", "A moving bash returns directly to the running stride")
	_check_moving_action(rig, skeleton)
	rig.free()


func _check_moving_action(rig: CharacterRig, skeleton: Skeleton3D) -> void:
	if rig._stride == null:
		_assert(false, "The imported Spartan rig enables moving actions")
		return
	var player := rig._player
	var foot := skeleton.find_bone("Foot_L")
	var chest := skeleton.find_bone("Chest")
	var pose_time := 9.0 / 30.0
	player.play("Run", 0.0)
	player.seek(pose_time, true)
	var expected := skeleton.get_bone_global_pose(foot).origin
	player.seek(0.1, true)
	rig.play_oneshot("War_Cry")
	rig.update_locomotion(CharacterRig.RUN_REFERENCE_SPEED, 0.2)
	player.advance(0.2)
	player.seek(0.55, true)
	var facing := skeleton.get_bone_global_pose(chest).basis.get_rotation_quaternion()
	# Apply the modifier synchronously before the engine restores the base pose.
	rig._stride._process_modification_with_delta(0.0)
	_assert(skeleton.get_bone_global_pose(foot).origin.distance_to(expected) < 0.003,
		"A running skill continues the previous step at the same speed")
	_assert(facing.angle_to(skeleton.get_bone_global_pose(chest).basis.get_rotation_quaternion()) < 0.005,
		"The stride layer preserves the skill's upper-body direction")
	rig.cancel_oneshot()
	_assert(rig.current_clip() == "Run" and is_equal_approx(player.current_animation_position, pose_time),
		"Interrupting a moving cast resumes the same footstep")
	rig.set_dead(true)
	_assert(not rig._stride.active and rig.current_clip() == "Death", "Death clears the stride layer")


func _test_character_rigs() -> void:
	var class_ids: Array = []
	var classes := MainClient._load_class_choices()
	for c in classes:
		class_ids.append(str(c["id"]))
		if c["id"] == "warlock":
			_assert(c["display_name"] == "Warlock", "Warlock appears under its new name in the class picker")
	_assert(class_ids.has("ranger") and class_ids.has("warlock") and class_ids.size() >= 6, "The class list comes from data/classes.toml (%s)" % [class_ids])
	for entry in classes:
		var rig_id := "rig_%s" % entry.id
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
		var ranged := float(entry.attack_range) >= WorldEntity.RANGED_ATTACK_MIN_RANGE
		_assert(rig.attack_clip(true) == ("Attack_Cast" if ranged else "Attack_Slash"), "%s ranged auto-attack clip is %s" % [rig_id, rig.attack_clip(true)])
		var opener := "Attack_Thrust" if clips.has("Attack_Thrust") else "Attack_Slash"
		_assert(rig.attack_clip(false) == opener, "%s melee auto-attack opens with %s" % [rig_id, opener])
		_assert(not rig.meshes.is_empty(), "%s has skinned meshes" % rig_id)
		_test_paired_rig(rig, ranged)
		rig.free()

	var ranger := CharacterRig.create("rig_ranger")
	var warlock := CharacterRig.create("rig_warlock")
	if ranger != null and warlock != null:
		var ranger_map := {"ranger_piercing_arrow": "Piercing_Arrow", "ranger_hunters_mark": "Hunters_Mark",
			"ranger_snare_volley": "Snare_Volley", "ranger_heartseeker": "Heartseeker"}
		var warlock_map := {"warlock_withering_hex": "Withering_Hex", "warlock_blight_bloom": "Blight_Bloom",
			"warlock_dark_mending": "Dark_Mending", "warlock_reap": "Reap"}
		var mapped := true
		for ability_id in ranger_map:
			mapped = mapped and ranger.cast_clip_for(ability_id) == ranger_map[ability_id]
		for ability_id in warlock_map:
			mapped = mapped and warlock.cast_clip_for(ability_id) == warlock_map[ability_id]
		_assert(mapped, "Ranger and Warlock abilities map to their signature clips")
	for rig in [ranger, warlock]:
		if rig != null:
			rig.free()
	var baked := MainClient._classes_from_json('[{"id": "ranger", "display_name": "Ranger", "resource_type": "energy"}, {"bad": 1}]')
	_assert(baked.size() == 1 and baked[0]["display_name"] == "Ranger" and baked[0]["resource_type"] == "energy", "The baked classes.json of an exported build parses (and skips junk)")

	var titan := CharacterRig.create("rig_shattered_colossus")
	_assert(titan != null, "CharacterRig loads the Shattered Colossus")
	if titan != null:
		var titan_clips := titan.clips()
		_assert(titan_clips.has("Death") and titan_clips.has("Run"), "The Titan ships the base clips")
		_assert(titan.cast_clip_for("colossus_gravity_collapse") == "Gravity_Collapse" and titan.cast_clip_for("colossus_shard_rain") == "Shard_Rain", "Titan skills map to their signature clips")
		_assert(titan.cast_clip_for("awaken_rise") == "Awaken_Rise" and titan.cast_clip_for("roar") == "Roar", "The Titan rises when awakened and roars on phase changes")
		_assert(titan.bounds.size.y > 4.0, "The Titan stands over 4 m tall (%.1f m)" % titan.bounds.size.y)
		titan.free()
	var shardling := CharacterRig.create("rig_colossus_shardling")
	_assert(shardling != null and shardling.clips().has("Attack_Slash"), "CharacterRig loads the Colossus Shardling")
	if shardling != null:
		_assert(shardling.bounds.size.y < 1.8, "Shardlings are small (%.1f m)" % shardling.bounds.size.y)
		shardling.free()

	var cinderling := CharacterRig.create("rig_cinderling")
	_assert(cinderling != null and cinderling.clips().has("Attack_Slash"), "CharacterRig loads the Cinderling")
	if cinderling != null:
		_assert(cinderling.bounds.size.y < 1.8, "Cinderlings are small (%.1f m)" % cinderling.bounds.size.y)
		cinderling.free()
	var harpy := CharacterRig.create("rig_ashwing_harpy")
	var brood := CharacterRig.create("rig_ashwing_broodmother")
	_assert(harpy != null and brood != null, "CharacterRig loads the Ashwing Harpy and Broodmother")
	if harpy != null and brood != null:
		_assert(brood.cast_clip_for("broodmother_cinder_dive") == "Cinder_Dive", "The Broodmother dives with its signature clip")
		_assert(brood.bounds.size.y > harpy.bounds.size.y * 1.1, "The Broodmother stands taller (%.2f vs %.2f m)" % [brood.bounds.size.y, harpy.bounds.size.y])
	for rig in [harpy, brood]:
		if rig != null:
			rig.free()
	var phoenix := CharacterRig.create("rig_cinder_phoenix")
	_assert(phoenix != null, "CharacterRig loads the Cinder Phoenix")
	if phoenix != null:
		_assert(phoenix.cast_clip_for("phoenix_flame_rake") == "Flame_Rake" and phoenix.cast_clip_for("phoenix_ember_burst") == "Ember_Burst", "Phoenix skills map to their signature clips")
		_assert(phoenix.cast_clip_for("phoenix_fire_rain") == "Fire_Rain" and phoenix.cast_clip_for("phoenix_pyre_dive") == "Pyre_Dive", "The Phoenix rains fire and dives once reborn")
		_assert(phoenix.bounds.size.x > 3.0, "The Phoenix's wings span over 3 m (%.1f m)" % phoenix.bounds.size.x)
		phoenix.free()

	var votary := CharacterRig.create("rig_drowned_votary")
	var abyssal := CharacterRig.create("rig_abyssal_votary")
	_assert(votary != null and abyssal != null, "CharacterRig loads the Drowned and Abyssal Votaries")
	if votary != null and abyssal != null:
		_assert(abyssal.cast_clip_for("abyssal_undertow_sweep") == "Undertow_Sweep", "The Abyssal Votary sweeps with its signature clip")
		_assert(abyssal.bounds.size.y > votary.bounds.size.y * 1.1, "The elite Votary stands taller (%.2f vs %.2f m)" % [abyssal.bounds.size.y, votary.bounds.size.y])
	for rig in [votary, abyssal]:
		if rig != null:
			rig.free()
	var warden := CharacterRig.create("rig_echo_warden")
	_assert(warden != null, "CharacterRig loads the Echo Warden")
	if warden != null:
		_assert(warden.cast_clip_for("warden_echo_wave") == "Echo_Wave" and warden.cast_clip_for("warden_resounding_toll") == "Resounding_Toll", "Echo Warden skills map to their signature clips")
		_assert(warden.cast_clip_for("warden_toll_strike") == "Toll_Strike" and warden.cast_clip_for("warden_undertow") == "Undertow", "The Warden strikes its bell and drags with the undertow")
		_assert(warden.bounds.size.y > 2.8, "The Echo Warden towers over heroes (%.1f m)" % warden.bounds.size.y)
		warden.free()

	var nova := CharacterRig.create("rig_magician")
	root.add_child(nova)
	nova.play_cast("magician_frost_nova")
	_assert(nova.current_clip() == "Frost_Nova", "play_cast maps ability id to matching signature clip")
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


func _test_paired_rig(base: CharacterRig, ranged: bool) -> void:
	var evolved := CharacterRig.create(base.rig_id + "_evolution")
	_assert(evolved != null, "%s has an evolution" % base.rig_id)
	if evolved == null:
		return
	_assert(base.clips() == evolved.clips() and base.signature_clips().size() == 4 \
		and base._impact_seconds == evolved._impact_seconds, "%s shares all actions and cues with its evolution" % base.rig_id)
	for rig in [base, evolved]:
		root.add_child(rig)
		rig._player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
		_assert(rig._stride != null, "%s can keep running through an action" % rig.rig_id)
		_assert((rig._projectile_socket >= 0) == ranged, "%s has the correct projectile attachment" % rig.rig_id)
		if ranged:
			_assert(rig.projectile_color != AbilityVfx.DEFAULT_BOLT_COLOR, "%s supplies its projectile color" % rig.rig_id)
		var cues_ok := true
		for clip in rig.clips():
			if clip in ["Idle", "Run", "Death", "Hit"]:
				continue
			var cue := float(rig._impact_seconds.get(clip, 0.0))
			if cue <= 0.0 or cue >= rig.clip_length(clip):
				cues_ok = false
				continue
			var landed := []
			rig.preview_clip(clip)
			rig.at_impact(func() -> void: landed.append(clip))
			rig._player.advance(cue - 1.0 / 120.0)
			cues_ok = cues_ok and landed.is_empty()
			rig._player.advance(1.0 / 120.0)
			cues_ok = cues_ok and landed == [clip]
			rig._player.advance(0.1)
			cues_ok = cues_ok and landed.size() == 1
		_assert(cues_ok, "%s dispatches every attack and skill once on its authored frame" % rig.rig_id)
		if rig.clips().has("Attack_Offhand"):
			_check_dual_blades(rig)
		if rig.clips().has("Phalanx_Strike"):
			_check_sword_combo(rig)
			_check_cleave_reach(rig)
		root.remove_child(rig)
	evolved.free()


func _check_dual_blades(rig: CharacterRig) -> void:
	var s := rig._skeleton
	var left := s.find_bone("Tip_Equip_Knife_L")
	var right := s.find_bone("Tip_Equip_Knife_R")
	var front := s.find_bone("Foot_L")
	_assert(left >= 0 and right >= 0 and rig._blade_trail != null,
		"%s has a separate cutting edge for each hand" % rig.rig_id)
	if left < 0 or right < 0 or rig._blade_trail == null:
		return
	_assert(_rigid_on_socket(rig, &"Equip_Knife_R", &"Socket_Hand_R") \
		and _rigid_on_socket(rig, &"Equip_Knife_L", &"Socket_Hand_L"),
		"%s holds both painted knives rigidly on their grips" % rig.rig_id)
	var chain := ["Attack_Thrust", "Attack_Offhand", "Attack_Slash"]
	_assert(rig._melee_clips == chain and rig.cast_clip_for("assassin_eviscerate") == "Eviscerate" \
		and not chain.any(func(c): return rig.signature_clips().has(c)), "%s keeps W separate from the dagger chain" % rig.rig_id)
	rig.preview_clip("Idle")
	# Verify the physical grip and timing by attack number, independent of clip names.
	for i in chain.size():
		var clip: String = chain[i]
		var main: int = [right, left, right][i]
		var guard: int = [left, right, left][i]
		var grip := s.find_bone("Socket_Hand_L" if i == 1 else "Socket_Hand_R")
		var cue := float([8, 8, 9][i]) / 30.0
		var edge: Dictionary = rig._blade_trail._clips[clip]
		_assert(is_equal_approx(rig._impact_seconds[clip], cue) and edge.tip == main and edge.grip == grip \
			and edge.start < cue and edge.end > cue and edge.color.r > edge.color.g * 2.0,
			"%s strike %d has a crimson trail on the active grip at contact" % [rig.rig_id, i + 1])
		var hits := []
		_assert(rig.attack_clip(false) == clip and rig.play_attack() and rig.current_clip() == clip \
			and not rig.play_attack(), "%s starts %s once even with a second input" % [rig.rig_id, clip])
		rig.at_impact(func(): hits.append(clip))
		# Step the crossfade before sampling the raised arm two frames before contact.
		for frame in roundi(cue * 30) - 2:
			rig._player.advance(1.0 / 30.0)
		var raised := s.get_bone_global_pose(main).origin
		rig._player.advance(2.0 / 30.0 - 0.01)
		_assert(hits.is_empty(), "%s keeps its damage pending through the wind-up" % clip)
		rig._player.advance(0.01)
		var tip := s.to_global(s.get_bone_global_pose(main).origin)
		var other := s.to_global(s.get_bone_global_pose(guard).origin)
		var plant := s.get_bone_global_pose(front).origin
		_assert(hits == [clip] and rig.blade_tip_at_contact().is_equal_approx(tip) and tip.z > 1.75 \
			and absf(tip.x) < 0.15 and other.z < 1.0, "%s %s hits with the correct hand" % [rig.rig_id, clip])
		rig._player.advance(4.0 / 30.0)
		var through := s.get_bone_global_pose(main).origin
		_assert(plant.distance_to(s.get_bone_global_pose(front).origin) < 0.005,
			"%s plants the lead boot from contact through the cut" % clip)
		if i > 0:
			var side := 1.0 if i == 1 else -1.0
			_assert(raised.y > (1.55 if i == 1 else 2.0) and through.y < 0.7 \
				and raised.x * side > 0.25 and through.x * side < -0.25,
				"%s cuts down across the target from the correct shoulder" % clip)
		_assert(hits.size() == 1 and not rig.blade_tip_at_contact().is_finite(),
			"%s recovery cannot supply a second contact" % clip)
	_assert(rig.attack_clip(false) == "Attack_Thrust", "%s returns to its opening dagger" % rig.rig_id)
	rig.play_attack()
	rig.set_dead(true)
	rig.set_dead(false)
	_assert(rig.attack_clip(false) == "Attack_Thrust", "Reviving resets the dagger sequence")


func _check_sword_combo(rig: CharacterRig) -> void:
	var skeleton := rig._skeleton
	var player := rig._player
	var tip := skeleton.find_bone("Tip_Equip_Sword")
	var chain := ["Attack_Thrust", "Attack_Rising", "Attack_Slash"]
	_assert(rig._melee_clips == chain and not rig.signature_clips().has("Attack_Rising"),
		"%s keeps all three sword attacks separate from its skills" % rig.rig_id)
	# The level-10 practice attack interval is 41 ticks. Both openers can
	# either hand off to the next move here or finish recovering to idle.
	for i in 2:
		player.play(chain[i], 0.0)
		player.seek(41.0 / 30.0, true)
		var ready := skeleton.get_bone_global_pose(tip).origin
		player.seek(player.current_animation_length, true)
		var rest := skeleton.get_bone_global_pose(tip).origin
		player.play("Idle", 0.0)
		player.seek(0.0, true)
		_assert(rest.distance_to(skeleton.get_bone_global_pose(tip).origin) < 0.05,
			"%s settles back to guard when attacks stop" % chain[i])
		player.play(chain[i + 1], 0.0)
		player.seek(0.0, true)
		_assert(ready.distance_to(skeleton.get_bone_global_pose(tip).origin) < 0.05,
			"%s prepares the blade for %s" % [chain[i], chain[i + 1]])
	player.play("Attack_Rising", 0.0)
	player.seek(6.0 / 30.0, true)
	var low := skeleton.get_bone_global_pose(tip).origin
	player.seek(11.0 / 30.0, true)
	var high := skeleton.get_bone_global_pose(tip).origin
	_assert(low.y < 0.7 and high.y > 1.7 and high.x - low.x > 2.5,
		"%s sweeps from below the knee across both shoulders" % rig.rig_id)
	var front := skeleton.find_bone("Foot_L")
	var plant := skeleton.get_bone_global_pose(front).origin
	var rearward := 0.0
	var reach := 0.0
	var drift := 0.0
	for sample in range(24, ceili(player.current_animation_length * 60)):
		player.seek(sample / 60.0, true)
		var point := skeleton.get_bone_global_pose(tip).origin
		rearward = maxf(rearward, -point.z)
		if sample >= 30:
			reach = maxf(reach, point.z)
		if sample <= 34:
			drift = maxf(drift, plant.distance_to(skeleton.get_bone_global_pose(front).origin))
	_assert(rearward > 0.05 and rearward < 0.28 and reach < 1.6 and drift < 0.005,
		"%s folds the rising cut back over a planted boot, clear of the target (%.2f back, %.2f forward, %.3f drift)" \
		% [rig.rig_id, rearward, reach, drift])
	# At 24 Hz the rising cut jumps from frame 8.75 to 10, by which time
	# the blade has passed the target. Test the actual pose at the popup.
	for fps in [15, 24, 60, 144]:
		var step := 1.0 / float(fps)
		var aligned := true
		for clip in chain:
			rig.preview_clip(clip)
			var cue := float(rig._impact_seconds[clip])
			var samples: Array[Vector3] = []
			rig.at_impact(func() -> void: samples.append(skeleton.get_bone_global_pose(tip).origin))
			for i in ceili(cue * fps - 0.00001) - 1:
				player.advance(step)
			aligned = aligned and samples.is_empty()
			player.advance(step)
			aligned = aligned and samples.size() == 1 and absf(samples[0].x) < 0.15 and samples[0].z > 2.0
			player.advance(step)
			aligned = aligned and samples.size() == 1 and player.current_animation_position > cue
		_assert(aligned, "%s shows all three contacts once and continues at %d FPS" % [rig.rig_id, fps])


func _check_cleave_reach(rig: CharacterRig) -> void:
	var s := rig._skeleton
	var tip := s.find_bone("Tip_Equip_Sword")
	var reach := []
	for clip in ["Attack_Thrust", "Attack_Rising", "Attack_Slash", "Phalanx_Strike"]:
		rig.preview_clip(clip)
		rig._player.advance(0.15)
		rig._player.seek(rig._impact_seconds[clip], true)
		reach.append(s.to_global(s.get_bone_global_pose(tip).origin).z if tip >= 0 else 0.0)
	var cleave: float = reach.pop_back()
	_assert(reach.min() > 1.98 and cleave > reach.max() + 0.08,
		"%s drives the sword farther through the target on Phalanx Strike" % rig.rig_id)


func _test_character_showcase() -> void:
	var stage = load("res://scenes/tools/character_showcase.tscn").instantiate()
	root.add_child(stage)
	var shooter := -1
	var dual := -1
	var sword := -1
	for i in stage._rigs.size():
		var rig: CharacterRig = stage._rigs[i]
		if rig.projectile_mesh != null:
			shooter = i
		if rig.clips().has("Attack_Offhand"):
			dual = i
		if rig.clips().has("Attack_Rising"):
			sword = i
	_assert(shooter >= 0 and dual >= 0 and sword >= 0 and stage._max_steps() == 11, "Showcase includes the extra melee attacks")
	if shooter >= 0 and dual >= 0 and sword >= 0:
		stage._step = 5
		stage._apply_step()
		stage._rigs[shooter]._player.advance(0.15)
		stage._toggle_forms()
		stage._rigs[shooter]._player.advance(0.26)
		_assert(stage.get_children().filter(func(n): return n is AbilityVfx).size() == 1,
			"The showcase fires the arrow after a mid-draw form switch")
		stage._step = 10
		stage._apply_step()
		_assert(stage._rigs[dual].current_clip() == "Attack_Offhand" and stage._rigs[sword].current_clip() == "Attack_Rising" \
			and stage._rigs[shooter].current_clip() == "Idle", "Shorter showcase sequences wait during the extra melee attacks")
		stage._step += 1
		stage._apply_step()
		_assert(stage._rigs.all(func(r): return r.current_clip() == "Idle"), "Every hero returns to the same step")
	stage.free()


func _check_inkcap_attack(rig: CharacterRig, frame: int) -> void:
	root.add_child(rig)
	var player := rig._player
	player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	var painted := true
	for part in rig.meshes:
		for i in part.mesh.get_surface_count():
			var mat := part.mesh.surface_get_material(i) as StandardMaterial3D
			painted = painted and mat != null and mat.albedo_texture != null
	_assert(painted, "%s imports its painted albedo on every surface" % rig.rig_id)
	var contact := frame / 30.0
	var recovery := float(rig._locomotion_after.get("Attack_Slash", 0.0))
	_assert(recovery > contact and recovery < rig.clip_length("Attack_Slash"),
		"%s can transition to a run during recovery" % rig.rig_id)
	var aligned := true
	for rate in [0.75, 1.0, 1.35]:
		rig.cancel_oneshot()
		rig.play_attack()
		player.speed_scale = rate
		var hits: Array[float] = []
		rig.at_impact(func() -> void: hits.append(player.current_animation_position))
		player.advance((contact - 0.01) / rate)
		aligned = aligned and hits.is_empty()
		player.advance(0.02 / rate)
		player.advance(0.01 / rate)
		aligned = aligned and hits.size() == 1 and is_equal_approx(hits[0], contact)
		rig.update_locomotion(4.2)
		aligned = aligned and rig.current_clip() == "Attack_Slash"
		player.seek(recovery + 0.001, true)
		rig.update_locomotion(4.2)
		aligned = aligned and rig.current_clip() == "Run"
	_assert(aligned, "%s lands one hit on frame %d at each speed and resumes running" % [rig.rig_id, frame])


func _test_monsters_and_ashen_road() -> void:
	var desc := Protocol.normalize_entity_descriptor({
		"id": 40, "display_name": "Mossback Golem",
		"kind": {"kind": "enemy", "monster_id": "mossback_golem", "visual_rig_id": "rig_cathedral_morel",
			"rank": "boss", "boss_id": "boss_mossback_golem", "level": 6},
		"pos": {"x": 0.0, "z": 30.0}, "hp": 1800.0, "max_hp": 1800.0,
	})
	_assert(desc["kind"] == "enemy" and desc["rank"] == "boss" and desc["monster_id"] == "mossback_golem", "Enemy descriptor keeps kind, rank and monster_id")
	_assert(desc["boss_id"] == "boss_mossback_golem" and int(desc["level"]) == 6, "Enemy descriptor keeps boss_id and level")

	var heights := {}
	var contacts := {"rig_cap_stalker": 8, "rig_gillblade": 9, "rig_cathedral_morel": 10}
	for rig_id in contacts.keys() + ["rig_spartan_warlord"]:
		var rig := CharacterRig.create(rig_id)
		_assert(rig != null, "CharacterRig loads %s.glb" % rig_id)
		if rig == null:
			continue
		var has_base := true
		for clip in CharacterRig.BASE_CLIPS:
			has_base = has_base and rig.clips().has(clip)
		_assert(has_base, "%s ships Idle/Run/Attack_Slash/Hit/Death" % rig_id)
		heights[rig_id] = rig.height()
		if contacts.has(rig_id):
			_check_inkcap_attack(rig, contacts[rig_id])
			if rig_id != "rig_cathedral_morel":
				_assert(rig._stride != null, "%s keeps its stride through a moving strike" % rig_id)
		rig.free()
	_assert(heights.rig_cap_stalker > 1.2 and heights.rig_cap_stalker < heights.rig_gillblade, "Gillblade towers over a Cap Stalker")
	_assert(heights.rig_cathedral_morel > heights.rig_spartan_warlord + 0.5, "Cathedral Morel towers over a hero")

	var golem := CharacterRig.create("rig_cathedral_morel")
	root.add_child(golem)
	golem._player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	for cast in [
		["mossback_ground_slam", "Ground_Slam", 28, [1.6, 1.2]],
		["mossback_boulder_toss", "Boulder_Toss", 32, [1.35, 0.99]],
		["mossback_rootquake_roar", "Roar", 31, [1.5, 1.1]],
		["mossback_triple_slam", "Ground_Slam", 28, [0.77, 0.85, 0.85]],
	]:
		var aligned := true
		for seconds in cast[3]:
			golem.play_cast_timed(cast[0], seconds)
			golem._player.advance(seconds)
			aligned = aligned and golem.current_clip() == cast[1] \
				and is_equal_approx(golem._player.current_animation_position, cast[2] / 30.0)
		_assert(aligned, "%s reaches the authored pose on every telegraph detonation" % cast[0])
	golem.cancel_oneshot()
	_assert(is_equal_approx(golem._player.speed_scale, 1.0), "Cancelling a timed one-shot restores normal playback speed")
	var stone := golem._skeleton.find_bone("Stone")
	_assert(stone >= 0, "Boulder Toss has an animated stone")
	if stone >= 0:
		golem._player.play("Boulder_Toss", 0.0)
		golem._player.seek(26.0 / 30.0, true)
		var held := golem._skeleton.get_bone_global_pose(stone)
		_assert(held.origin.y > 3.0 and held.basis.get_scale().x > 0.99, "The boss raises the boulder above its canopy")
		golem._player.seek(33.0 / 30.0, true)
		_assert(golem._skeleton.get_bone_pose_scale(stone).x < 0.001, "The carried stone disappears after release")
	golem.free()

	var boss := (load("res://scenes/entities/world_entity.tscn") as PackedScene).instantiate() as WorldEntity
	root.add_child(boss)
	boss.configure(40, WorldEntity.VisualRole.HOSTILE, "Mossback Golem", "rig_cathedral_morel", "boss")
	_assert(boss.has_rig() and boss.get_model_height() > 2.5, "Boss entity sizes itself from the golem rig")
	_assert(is_equal_approx(boss.get_model_height(), heights.rig_cathedral_morel * 1.16), "Boss rank increases visual height by 16 percent")
	boss.show_markers(false)
	boss.set_selected(true)
	_assert(not boss._selection_ring.visible and not boss._overhead_root.visible, "Clean view hides selection and overhead markers")
	boss.show_markers(true)
	_assert(boss._selection_ring.visible and boss._overhead_root.visible, "Clean view preserves the selected target")
	boss.show_selection_ring = false
	boss.set_selected(false)
	boss.set_hovered(true)
	_assert(not boss._selection_ring.visible and boss._hp_fill_mesh.is_visible_in_tree(),
		"Hiding rings keeps health bars and suppresses hover highlights")
	boss.show_selection_ring = true
	_assert(boss._selection_ring.visible, "Restoring rings shows the current hover without moving the cursor")
	boss.set_hovered(false)
	boss.set_selected(true)
	_assert(boss.get_head_world_position().y > boss.get_model_height(), "Floating combat text spawns above the boss head")
	var overhead := boss.get_node("OverheadUI") as Node3D
	_assert(overhead.position.y > boss.get_model_height(), "Boss nameplate and HP bar sit above the model")
	var shape := (boss.get_node("ClickBody/ClickShape") as CollisionShape3D).shape as CapsuleShape3D
	_assert(shape.height >= boss.get_model_height() - 0.01, "Boss click capsule covers the whole model")
	boss.free()
	_assert(WorldEntity.rank_color("elite") != WorldEntity.rank_color("") and WorldEntity.rank_color("boss") != WorldEntity.rank_color("elite"), "Elite and boss nameplates are tinted differently")
	for vfx in ["vfx_ground_slam", "vfx_boulder_toss", "vfx_rootquake"]:
		_assert(AbilityVfx.STYLES.has(vfx), "Golem skill VFX style %s exists" % vfx)
	var staggered: Dictionary = AbilityVfx.STATUS_STYLES.get("staggered", {})
	_assert(staggered.has("tint") and staggered.has("marker"), "Staggered boss is tinted and marked (punish window)")

	var hud := (load("res://scenes/ui/hud.tscn") as PackedScene).instantiate() as GameHUD
	root.add_child(hud)
	hud.show_announcement("Mossback Golem — Rootbound", "Phase 2", Color(1, 0.5, 0.2))
	_assert(hud.get_announcement_text() == "Mossback Golem — Rootbound", "Boss phase change shows a banner")
	hud.free()

	var zone_scene := load("res://scenes/zones/ashen_road.tscn") as PackedScene
	_assert(zone_scene != null, "ashen_road zone scene exists")
	if zone_scene != null:
		var zone := zone_scene.instantiate() as Node3D
		root.add_child(zone)
		var ground := zone.get_node("GroundBody/GroundMesh") as MeshInstance3D
		var size := (ground.mesh as PlaneMesh).size
		_assert(size.x >= 164.0 and size.y >= 164.0, "Ashen Road ground covers the server's ±80 m arena")
		_assert(zone.get_node("GroundBody").is_in_group("walkable_ground"), "Ashen Road ground is clickable for movement")
		_assert(zone.get_node_or_null("GeneratedProps") != null, "Ashen Road builds its props")
		_test_ashen_terrain(zone)
		zone.free()


func _test_ashen_terrain(zone: Node3D) -> void:
	var detail := zone.get_node("GeneratedProps")
	var below_warnings := true
	for part in ["ChoirFloor", "Mycelium", "Causeway0"]:
		var paving := detail.get_node(part) as MeshInstance3D
		below_warnings = below_warnings and paving != null and paving.mesh.get_aabb().end.y < 0.055
	_assert(below_warnings, "Stone, inlay and creeping roots stay under combat warnings")
	var planted := 0
	var valid := true
	for child in detail.get_children():
		if child is MultiMeshInstance3D:
			var patch: MultiMesh = child.multimesh
			var buffer := patch.buffer
			# A headless bake can retain the instance count and lose every position.
			valid = valid and buffer.size() == patch.instance_count * 12
			if not buffer.is_empty():
				valid = valid and Vector3(buffer[0], buffer[1], buffer[2]).length() > 0.0
			planted += patch.instance_count
	_assert(valid and planted > 0, "Terrain patches retain their baked transforms (%d plants and debris)" % planted)
	var chart := zone.get_meta("map_texture") as Texture2D
	_assert(chart != null and chart.get_width() == chart.get_height(), "The road has a square map chart")
	var stone := WaypointStone.new()
	zone.style_waypoint(stone)
	zone.add_child(stone)
	stone.set_in_range(true)
	_assert(stone.dais_mesh != null and stone._crystal.mesh == stone.crystal_mesh and stone._label.text.contains("press T"),
			"The carved waypoint keeps the travel prompt and the animated crystal")
	# The mock loader already returns the normalized Welcome format, including
	# Vector3 positions and rotations in radians.
	if FileAccess.file_exists(MockServerTransport.BAKED_OBSTACLES_PATH):
		var list := MockServerTransport.baked_zone_obstacles("ashen_road")
		_assert(list.any(func(o): return o.kind == "ruined_wall" and not is_zero_approx(o.rotation))
				and list.any(func(o): return o.kind == "inkcap" and o.pos.x > 0)
				and list.any(func(o): return o.kind == "inkcap" and o.pos.x < 0),
				"Baked Ashen Road includes angled ruins and inkcaps on both sides of the road")
		zone.build_obstacles(list)
		var solids := zone.get_node(ObstacleProps.ROOT_NAME)
		var matched := solids.get_child_count() == list.size()
		for i in solids.get_child_count():
			var pivot := solids.get_child(i) as Node3D
			var body := pivot.get_child(0) as MeshInstance3D
			matched = matched and body.mesh is ArrayMesh and pivot.position.is_equal_approx(list[i].pos)
			matched = matched and is_equal_approx(pivot.rotation.y, float(list[i].rotation))
			if matched:
				var size: Vector2 = body.mesh.get_meta("footprint")
				matched = (size * Vector2(body.scale.x, body.scale.z)).is_equal_approx(ObstacleProps.footprint(list[i]))
		_assert(matched, "Every baked road obstacle uses its own model at the server position and angle")
		var shadow := zone.get_node("ContactShadows") as MultiMeshInstance3D
		_assert(shadow.multimesh != null and shadow.multimesh.instance_count == list.size(), "Contact shadows follow the obstacle list")
		zone.build_obstacles([])
		_assert(shadow.multimesh == null, "Replacing a Welcome clears the old contact shadows")


func _test_ability_protocol_and_hotbar() -> void:
	var desc := Protocol.normalize_entity_descriptor({
		"id": 3, "display_name": "Merlin",
		"kind": {"kind": "player", "class_id": "magician", "visual_rig_id": "rig_magician", "level": 1},
		"pos": {"x": 0, "z": 0},
		"abilities": [
			{"slot": "q", "ability_id": "magician_frost_nova", "display_name": "Frost Nova", "target_type": "ground_aoe", "range": 11.0, "radius": 4.5, "cast_time_secs": 0.0, "cooldown_secs": 8.0, "resource_cost": 50.0, "vfx_id": "vfx_frost_nova"},
			{"slot": "w", "ability_id": "magician_meteor_strike", "display_name": "Meteor Strike", "target_type": "ground_aoe", "range": 12.0, "radius": 5.0, "cast_time_secs": 1.1, "cooldown_secs": 14.0, "resource_cost": 90.0, "vfx_id": "vfx_meteor_strike"},
		],
	})
	_assert(desc["abilities"].size() == 2 and desc["abilities"][1]["display_name"] == "Meteor Strike", "Normalizes the server hotbar on entity descriptors")
	var snap := Protocol.normalize_entity_snapshot({
		"id": 3, "pos": {"x": 0, "z": 0},
		"cooldowns": [{"slot": "q", "remaining_secs": 6.5}],
		"casting": {"ability_id": "magician_meteor_strike", "remaining_secs": 0.4, "total_secs": 1.1},
		"active_statuses": [{"status_id": "chilled", "stacks": 1, "remaining_secs": 5.0, "shield": 0.0}],
	})
	_assert(is_equal_approx(float(snap["cooldowns"]["q"]), 6.5), "Normalizes per-slot cooldowns")
	_assert(str(snap["casting"]["ability_id"]) == "magician_meteor_strike", "Keeps the in-progress cast for the cast bar")

	var hud: GameHUD = (load("res://scenes/ui/hud.tscn") as PackedScene).instantiate() if ResourceLoader.exists("res://scenes/ui/hud.tscn") else GameHUD.new()
	root.add_child(hud)
	var ent := WorldEntity.new()
	root.add_child(ent)
	ent.configure(3, WorldEntity.VisualRole.LOCAL_PLAYER, "Merlin")
	ent.push_snapshot(desc, 1.0)
	snap["resource"] = 60.0
	snap["max_resource"] = 400.0
	ent.push_snapshot(snap, 1.1)
	hud.update_player_vitals(ent)
	var q: Button = hud._ability_buttons["q"]
	var w: Button = hud._ability_buttons["w"]
	var e: Button = hud._ability_buttons["e"]
	_assert(q.disabled and q.text.contains("6.5s"), "HUD shows the Q cooldown countdown")
	_assert(w.text.contains("Meteor Strike") and w.modulate.g < 1.0, "HUD labels W and flags it as unaffordable (60 < 90)")
	_assert(e.disabled, "HUD disables slots the class has no ability for")
	_assert(hud._cast_bar.visible, "Cast bar shows while casting")
	ent.free()
	hud.free()


func _test_ability_vfx_and_status_visuals() -> void:
	var holder := Node3D.new()
	root.add_child(holder)
	var ids: Array = AbilityVfx.STYLES.keys()
	ids.append("vfx_unknown_future_ability")
	var built := 0
	for vfx_id in ids:
		var fx := AbilityVfx.spawn_resolved(holder, str(vfx_id), Vector3.ZERO, Vector3(4, 0, 0), 3.0, [Vector3(4, 0, 0)])
		if fx.get_child_count() > 0:
			built += 1
	_assert(built == ids.size(), "Every vfx style (and the fallback) builds an effect")
	var art: Dictionary = AbilityVfx.HeroEffects.catalog
	_assert(art.version == 1 and art.effects.size() == 24, "All six hotbars have authored skill artwork")
	for id in art.effects:
		var effect: Dictionary = art.effects[id]
		var hits := [Vector3(3, 1.0, 0)]
		var allies := [Vector3(1, 0, 0)]
		var fx := AbilityVfx.spawn_resolved(holder, id, Vector3.ZERO, Vector3(3, 0, 0), 4.0,
				hits, Vector3(0.2, 1.45, -0.3), Callable(), allies)
		for anchor in effect.layers:
			var layer := fx.get_node_or_null("Art_" + str(anchor)) as MeshInstance3D
			_assert(layer != null and layer.mesh is ArrayMesh and layer.mesh.get_surface_count() == 1 \
				and layer.material_override is ShaderMaterial and layer.transform.is_finite(),
				"%s draws %s as one finite mesh" % [id, anchor])
			if anchor == "field":
				_assert(layer.position == Vector3(3, 0, 0) and layer.scale.is_equal_approx(Vector3(4, 1, 4)),
					"%s respects the actual radius without stretching height" % id)
			elif anchor == "ray":
				_assert(layer.position.is_equal_approx(Vector3(0.2, 1.45, -0.3)) \
					and layer.to_global(Vector3.BACK).is_equal_approx(hits[0]), "%s starts on the release socket" % id)
		if not effect.windup.is_empty():
			var windup := AbilityVfx.spawn_cast(holder, id, Vector3(4, 0, 0), 3, 0.9)
			_assert(windup.get_child_count() == effect.windup.size(), "%s wind-up has no impact layer" % id)
			windup.cancel()
			_assert(not windup.visible and windup.is_queued_for_deletion(), "%s interrupted cast disappears immediately" % id)
	for status in ["bleeding", "shadow_dance", "arcane_overload"]:
		_assert(AbilityVfx.STATUS_STYLES.has(status), "Status %s is visible on the hero" % status)
	var wind_up := AbilityVfx.spawn_cast(holder, "vfx_meteor_strike", Vector3(4, 0, 0), 5.0, 1.1)
	_assert(wind_up.get_child_count() > 0, "Cast-time wind-up (falling meteor) builds")
	wind_up.show_cosmetic_rings(false)
	_assert(wind_up.get_child(0).is_visible_in_tree(), "Hiding cosmetic rings preserves cast indicators")
	holder.free()

	var ent := WorldEntity.new()
	root.add_child(ent)
	ent.configure(9, WorldEntity.VisualRole.DUMMY, "Dummy")
	ent.push_snapshot({"id": 9, "pos": Vector3.ZERO, "hp": 100.0, "max_hp": 100.0, "active_statuses": [
		{"status_id": "chilled", "stacks": 1, "remaining_secs": 5.0, "shield": 0.0},
		{"status_id": "exposed", "stacks": 1, "remaining_secs": 5.0, "shield": 0.0},
		{"status_id": "aegis_barrier", "stacks": 1, "remaining_secs": 5.0, "shield": 300.0},
	]}, 1.0)
	_assert(ent._status_overlay != null, "Chilled tints the entity")
	_assert(ent._shield_bubble != null, "A shield status shows a bubble")
	_assert(ent._status_markers.has("exposed"), "Exposed shows a marker")
	ent.push_snapshot({"id": 9, "pos": Vector3.ZERO, "hp": 100.0, "max_hp": 100.0, "active_statuses": [
		{"status_id": "shadow_dance", "stacks": 1, "remaining_secs": 8.0, "shield": 0.0},
	]}, 1.05)
	_assert(ent._status_overlay != null and ent._status_overlay.albedo_color == AbilityVfx.STATUS_STYLES.shadow_dance.tint \
		and ent._status_markers.is_empty(), "Shadow Dance keeps its purple tint without an overhead marker")
	ent.push_snapshot({"id": 9, "pos": Vector3.ZERO, "hp": 100.0, "max_hp": 100.0, "active_statuses": []}, 1.1)
	_assert(ent._status_overlay == null and ent._shield_bubble == null and ent._status_markers.is_empty(), "Status visuals clear when statuses expire")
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


func _test_live_stat_points(main: MainClient) -> void:
	_assert(Protocol.intent_allocate_stats({"agility": 1}) == {"type": "allocate_stats", "points": {"strength": 0, "agility": 1, "intelligence": 0}}, "+AGI sends one agility point to the room")
	var win := main.character_window
	_assert(win.live_points.has("stat_points") and win.in_live_room, "The room tells the hero its point budget when it joins")
	main._handle_combat_event({"type": "stat_points_updated", "entity": main._local_entity_id, "stat_points": 10, "allocated": {"strength": 2, "agility": 0, "intelligence": 0}, "stats": {"max_hp": 512.0}})
	main._toggle_character_window()
	var text := _label_text(win)
	_assert(text.contains("10 stat points") and text.contains("512"), "The sandbox window shows the points to spend and the live stats")
	var asked: Array = []
	win.live_points_requested.connect(func(points: Dictionary) -> void: asked.append(points))
	for b in win.find_children("*", "Button", true, false):
		if b.text == "+STR":
			b.pressed.emit()
	_assert(asked == [{"strength": 1}], "+STR on a sandbox hero asks the room (%s)" % [asked])
	main._handle_combat_event({"type": "level_up", "entity": main._local_entity_id, "level": 4, "max_hp": 600.0, "max_resource": 100.0, "stat_points": 14})
	_assert(int(win.live_points.get("stat_points", 0)) == 14, "A level-up refreshes the points left")
	main._toggle_character_window()

	# Live town: a quest accepted from the Hero window mid-match reaches the tracker through the room.
	var before := main.hud.get_quest_tracker_text()
	var grove := {"quest_id": "q_town_test", "display_name": "Town Errand", "completed": false, "objectives": [{"label": "Slay wolves", "current": 0, "target": 3}]}
	main._handle_combat_event({"type": "quests_updated", "entity": main._local_entity_id + 999, "quests": [grove]})
	_assert(main.hud.get_quest_tracker_text() == before, "Another hero's quest list is ignored")
	main._handle_combat_event({"type": "quests_updated", "entity": main._local_entity_id, "quests": [grove]})
	_assert(main.hud.get_quest_tracker_text().contains("Town Errand") and main.hud.get_quest_tracker_text().contains("0/3"), "quests_updated replaces the tracker")
	main._handle_combat_event({"type": "quests_updated", "entity": main._local_entity_id, "quests": []})
	_assert(not main.hud.get_quest_tracker_text().contains("Town Errand"), "An abandoned quest leaves the tracker")

	# The offline mock keeps the same budget: 5 points a level.
	var mock := MockServerTransport.new()
	root.add_child(mock)
	mock.connect_to_endpoint("local://mock", GameTransport.WireFormat.JSON, {"level": 3})
	var errors: Array = []
	mock.server_error_received.connect(func(code: String, _m: String) -> void: errors.append(code))
	_assert(mock.send_intent(Protocol.intent_allocate_stats({"intelligence": 4})) and mock._unspent_points() == 6, "The mock spends points at level 3")
	_assert(not mock.send_intent(Protocol.intent_allocate_stats({"strength": 7})) and errors == ["no_stat_points"], "The mock refuses more points than are left")
	mock.queue_free()


func _test_sandbox_bag(main: MainClient) -> void:
	_assert(Protocol.intent_equip_sandbox_item(7) == {"type": "equip_sandbox_item", "uid": 7}, "Equip from the sandbox bag sends the item's uid")
	_assert(Protocol.intent_unequip_sandbox_item("ring1") == {"type": "unequip_sandbox_item", "slot": "ring1"}, "Unequip sends the slot")
	var win := main.character_window
	_assert(win.sandbox_mode, "A hero without a lobby is a sandbox hero")
	var hood := {"uid": 2, "item_template_id": "grovewarden_hood", "quantity": 1, "display_name": "Grovewarden Hood", "description": "", "rarity": "uncommon",
		"kind": "armor", "equip_slot": "helm", "requirements": {"min_level": 1}, "stat_modifiers": [{"stat": "max_hp", "op": "flat", "value": 40.0}], "set_id": "grovewarden_set", "can_equip": true}
	var talon := {"uid": 3, "item_template_id": "cinderborn_talon", "quantity": 1, "display_name": "Cinderborn Talon", "description": "", "rarity": "rare",
		"kind": "weapon", "equip_slot": "weapon", "requirements": {"min_level": 16, "min_agility": 30}, "stat_modifiers": [], "set_id": null, "can_equip": false}
	var bark := {"uid": 4, "item_template_id": "mat_living_bark", "quantity": 3, "display_name": "Living Bark", "description": "", "rarity": "common",
		"kind": "material", "equip_slot": null, "requirements": {}, "stat_modifiers": [], "set_id": null, "can_equip": false}
	var mail := hood.duplicate(true)
	mail.merge({"uid": 1, "item_template_id": "grovewarden_barkmail", "display_name": "Grovewarden Barkmail", "equip_slot": "chest"}, true)
	var bag := {"type": "sandbox_bag_updated", "recipient": main._local_entity_id, "backpack": [hood, talon, bark], "equipped": [{"slot": "chest", "item": mail}],
		"sets": [{"display_name": "Grovewarden Regalia", "pieces_equipped": 1, "active_tiers": []}], "stats": {"max_hp": 260.0, "armor": 40.0, "crit_chance": 0.05}}
	main._handle_combat_event({"type": "sandbox_bag_updated", "recipient": main._local_entity_id + 999, "backpack": [], "equipped": []})
	_assert(win.sandbox_bag.is_empty(), "Another hero's bag update is ignored")
	main._handle_combat_event(bag)
	_assert(win.sandbox_bag.get("backpack", []).size() == 3, "The local hero's bag update is kept for the character window")
	main._toggle_character_window()
	var text := _label_text(win)
	_assert(text.contains("Sandbox hero") and text.contains("Grovewarden Barkmail") and text.contains("Living Bark x3") and text.contains("Sandbox bag 3/30"), "I shows the sandbox paper doll and bag without logging in")
	_assert(text.contains("Grovewarden Regalia: 1 pieces") and text.contains("260"), "The window shows the server's stats and set progress for this gear")
	var equip_buttons: Array = win.find_children("*", "Button", true, false).filter(func(b: Button) -> bool: return b.text == "Equip")
	_assert(equip_buttons.size() == 2 and not equip_buttons[0].disabled and equip_buttons[1].disabled, "Gear offers Equip, disabled when the hero can't wear it; materials offer none")
	_assert(equip_buttons[1].tooltip_text == "Requires level 16, 30 Agility", "A disabled Equip says what is missing (%s)" % equip_buttons[1].tooltip_text)
	var asked: Array = []
	win.sandbox_equip_requested.connect(func(uid: int) -> void: asked.append(uid))
	win.sandbox_unequip_requested.connect(func(slot: String) -> void: asked.append(slot))
	equip_buttons[0].pressed.emit()
	for b in win.find_children("*", "Button", true, false):
		if b.text == "Unequip":
			b.pressed.emit()
	_assert(asked == [2, "chest"], "Equip and Unequip ask the server by uid and slot (%s)" % [asked])
	main._toggle_character_window()
	var sandbox_toasts := main.hud.get_toast_count()
	main._handle_combat_event({"type": "loot_dropped", "recipient": main._local_entity_id, "source": 0, "items": [{"item_template_id": "grovewarden_hood", "quantity": 1}], "gold": 0, "saved": false})
	_assert(main.hud.get_toast_count() == sandbox_toasts + 1, "Sandbox loot still pops a toast")


func _test_maps_and_attack_move(main: MainClient, hud: GameHUD) -> void:
	_assert(Protocol.intent_attack_move(Vector3(3.0, 0.0, -4.0)) == {"type": "attack_move", "pos": {"x": 3.0, "z": -4.0}}, "A + click sends an attack_move intent")
	_assert(is_equal_approx(hud._hud_root.scale.x, GameHUD.UI_SCALE) and hud._hud_root.size.x * GameHUD.UI_SCALE >= hud._hud_root.get_viewport_rect().size.x - 1.0, "The HUD is drawn smaller but still spans the screen")

	# Minimap: fed from the zone layout and live entities.
	main._refresh_maps()
	var mini := hud.get_minimap()
	_assert(mini != null and mini.visible and not hud.is_full_map_visible(), "The minimap is always shown; the full map starts closed")
	var kinds: Array = []
	for m in mini.markers:
		kinds.append(str(m["kind"]))
	_assert(kinds.has("hero") and kinds.count("dummy") == 2, "Minimap markers: the hero and both training dummies (%s)" % [kinds])
	_assert(not mini.obstacles.is_empty(), "Minimap draws the zone's scenery")
	_assert(mini.half_extent == 24.0 and mini.sites.size() == 6, "Sanctuary has its own size and six service stops")
	var corner := Vector3(mini.half_extent, 0.0, mini.half_extent)
	_assert(mini.to_map(-corner).distance_to(mini._map_rect().position) < 0.01 and mini.to_map(corner).distance_to(mini._map_rect().end) < 0.01, "Map corners match the current zone")
	for p in [corner, -corner, Vector3(2.7, 0, -5.9)]:
		_assert(mini.to_world(mini.to_map(p)).distance_to(p) < 0.01, "Map clicks round-trip world metres")
	_assert(ZoneMap.marker_kind(WorldEntity.VisualRole.HOSTILE, "boss", false) == "boss" and ZoneMap.marker_kind(WorldEntity.VisualRole.HOSTILE, "elite", false) == "elite" and ZoneMap.marker_kind(WorldEntity.VisualRole.HOSTILE, "", false) == "monster" and ZoneMap.marker_kind(WorldEntity.VisualRole.ALLY, "", false) == "ally", "Marker kinds follow role and rank")
	var lines := ZoneMap.destination_lines({"destinations": [{"zone_id": "ashen_road", "display_name": "The Ashen Road", "route": "road", "recommended_level_min": 1, "recommended_level_max": 12}]})
	_assert(lines.size() == 1 and lines[0].contains("The Ashen Road") and lines[0].contains("1-12") and lines[0].contains("road"), "The full map lists where the waypoint leads (%s)" % [lines])
	var press_m := InputEventKey.new()
	press_m.keycode = KEY_M
	press_m.pressed = true
	main._unhandled_key_input(press_m)
	_assert(hud.is_full_map_visible(), "M opens the full map")
	var esc := InputEventKey.new()
	esc.keycode = KEY_ESCAPE
	esc.pressed = true
	main._unhandled_key_input(esc)
	_assert(not hud.is_full_map_visible(), "Esc closes the full map")

	# A arms attack-move; the next left click on the ground sends it.
	var input: InputController = main.input_controller
	var sent: Array = []
	var on_sent := func(pos: Vector3) -> void: sent.append(pos)
	input.attack_move_requested.connect(on_sent)
	input.set_attack_move_armed(true)
	_assert(hud.is_attack_move_hint_visible(), "Pressing A shows the attack-move hint")
	input._finish_attack_move(input.get_viewport().get_visible_rect().size * 0.5 + Vector2(0, 120))
	_assert(not input.attack_move_armed and not hud.is_attack_move_hint_visible(), "The click ends the attack-move targeting")
	_assert(sent.size() == 1, "Clicking the ground while armed issues an attack-move")
	input.attack_move_requested.disconnect(on_sent)

	# The offline sandbox answers it like the server: the nearest dummy in reach.
	var mock := MockServerTransport.new()
	mock.connect_to_endpoint("local://test")
	mock._hero_pos = Vector3(0, 0, 14) # Outside both practice targets’ acquisition radii.
	mock.send_intent(Protocol.intent_attack_move(Vector3(0.0, 0.0, 30.0)))
	_assert(mock._hero_attack_target_id == 0 and mock._hero_has_move_target, "Sandbox attack-move with nothing in reach is a walk")
	mock._hero_pos = Vector3(3.0, 0.0, 0.0)
	mock.send_intent(Protocol.intent_attack_move(Vector3(6.0, 0.0, 0.0)))
	_assert(mock._hero_attack_target_id == MockServerTransport.DUMMY_STANDARD_ID or mock._hero_attack_target_id != 0, "Sandbox attack-move engages the nearest training dummy")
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
	_test_impact_timing(instance)

	var class_select: OptionButton = instance.get_node("HUD")._class_select
	var magician_idx := -1
	for i in class_select.item_count:
		if class_select.get_item_text(i) == "Magician":
			magician_idx = i
	class_select.select(magician_idx)
	class_select.item_selected.emit(magician_idx)
	var rigs := _live_rig_ids(entities_root)
	_assert(rigs.has("rig_magician") and not rigs.has("rig_spartan_warlord"), "Picking another class in the HUD respawns the hero with that class rig")

	var main: MainClient = instance
	var hud: GameHUD = main.hud
	_test_potion_belt(main, hud)
	_test_maps_and_attack_move(main, hud)
	_test_sandbox_bag(main)
	_test_live_stat_points(main)
	_assert(main.online_panel != null and not main.online_panel.visible, "Online panel is created hidden under the HUD")
	main._toggle_online_panel()
	_assert(main.online_panel.visible and main.online_panel.screen == OnlinePanel.Screen.LOGIN, "L opens the online panel on the login screen when logged out")
	main._toggle_character_window()
	_assert(main.character_window.visible and not main.online_panel.visible, "I swaps to the character window")
	main._toggle_character_window()

	var before := hud.get_toast_count()
	main._handle_combat_event({"type": "loot_dropped", "recipient": main._local_entity_id + 999, "source": 0, "items": [], "gold": 9, "saved": false})
	_assert(hud.get_toast_count() == before, "Other players' personal loot is not shown")
	main._handle_combat_event({
		"type": "loot_dropped", "recipient": main._local_entity_id, "source": 0, "gold": 7, "saved": true,
		"items": [{"item_template_id": "grovewarden_hood", "display_name": "Grovewarden Hood", "rarity": "rare", "quantity": 1}],
	})
	_assert(hud.get_toast_count() == before + 1, "Local hero's loot_dropped event shows a loot toast")
	var lines := MainClient.loot_lines({"gold": 3, "items": [{"item_template_id": "mat_living_bark", "display_name": "Living Bark", "quantity": 2}, {"item_template_id": "mat_amber_resin", "quantity": 1}]})
	_assert(lines.size() == 3 and lines[0][0] == "3 gold" and lines[1][0] == "Living Bark x2", "Loot lines list gold then named stacks")
	_assert(lines[2][0] == "Mat Amber Resin", "Loot lines fall back to a readable id without a display name")

	main._handle_combat_event({"type": "xp_gained", "recipient": main._local_entity_id, "source": 0, "amount": 52,
		"progress": {"level": 2, "total_xp": 160.0, "into_level": 52.0, "to_next": 172.0}, "saved": true})
	_assert(hud.get_xp_text() == "Lv 2   52 / 172 XP", "xp_gained mirrors the server's XpProgress in the HUD bar (got '%s')" % hud.get_xp_text())
	main._handle_combat_event({"type": "xp_gained", "recipient": main._local_entity_id + 999, "source": 0, "amount": 9,
		"progress": {"level": 9, "total_xp": 1, "into_level": 1, "to_next": 2}, "saved": false})
	_assert(hud.get_xp_text() == "Lv 2   52 / 172 XP", "Other players' XP does not move the local bar")
	main._handle_combat_event({"type": "level_up", "entity": main._local_entity_id, "level": 3, "max_hp": 500.0, "max_resource": 100.0, "stat_points": 10})
	_assert(hud.get_announcement_text().begins_with("Level 3!"), "A local level-up is announced (got '%s')" % hud.get_announcement_text())
	var xp := Protocol.normalize_xp({"level": 100, "total_xp": 5.0, "into_level": 0, "to_next": 0})
	hud.set_xp_progress(xp)
	_assert(hud.get_xp_text() == "Level 100  ·  MAX", "The XP bar shows MAX at the level cap")

	var stone := main.vfx_root.get_node_or_null("WaypointStone") as WaypointStone
	_assert(stone != null and stone.position == MockServerTransport.MOCK_WAYPOINT_POS, "The Welcome's waypoint stone is placed at the server position")
	main.use_waypoint()
	_assert(main._walking_to_waypoint and not main.travel_menu.visible, "T away from the stone walks the hero to it first")
	main._open_travel_menu()
	_assert(main.travel_menu.visible and main.travel_menu.get_destination_ids() == ["ashen_road"], "The travel menu lists the server's destinations")
	main._handle_combat_event({"type": "zone_travelled", "traveller": main._local_entity_id, "zone_id": "ashen_road", "display_name": "The Ashen Road"})
	_assert(hud.get_announcement_text().begins_with("The Ashen Road"), "zone_travelled announces the new zone")
	var toasts := hud.get_toast_count()
	main._handle_combat_event({"type": "waypoint_discovered", "entity": main._local_entity_id + 999, "zone_id": "ashen_road", "display_name": "The Ashen Road", "saved": false})
	main._handle_combat_event({"type": "waypoint_discovered", "entity": main._local_entity_id, "zone_id": "ashen_road", "display_name": "The Ashen Road", "saved": true})
	_assert(hud.get_toast_count() == toasts + 1, "Only the local hero's waypoint discovery shows a toast")
	var grove := {"quest_id": "q_thin_the_grove", "display_name": "Thin the Grove", "completed": false,
		"objectives": [{"label": "Slay Grovekin", "current": 2, "target": 6}]}
	hud.set_quests([grove])
	_assert(hud.get_quest_tracker_text() == "Thin the Grove\n  Slay Grovekin 2/6", "Welcome quests fill the HUD tracker (got '%s')" % hud.get_quest_tracker_text())
	var finished := grove.duplicate(true)
	finished["completed"] = true
	finished["objectives"][0]["current"] = 6
	main._handle_combat_event({"type": "quest_progressed", "entity": main._local_entity_id + 999, "quest": finished, "saved": true})
	_assert(hud.get_quest_tracker_text().ends_with("2/6"), "Other players' quest progress leaves the tracker alone")
	main._handle_combat_event({"type": "quest_progressed", "entity": main._local_entity_id, "quest": finished, "saved": true})
	_assert(hud.get_quest_tracker_text() == "Thin the Grove  (complete)\n  Slay Grovekin 6/6", "quest_progressed re-renders the tracker")
	_assert(hud.get_announcement_text().begins_with("Quest complete: Thin the Grove"), "Completing a quest is announced")
	_assert(CharacterWindow.quest_reward_text({"xp": 150, "gold": 30, "items": [{"display_name": "Living Bark", "quantity": 3}]}) == "150 XP, 30 g, Living Bark x3", "Quest rewards read as one line")
	main._set_waypoint({})
	_assert(main._waypoint_stone == null and not main.travel_menu.visible, "Zones without a waypoint remove the stone and close the menu")
	_test_periodic_ticks(main)
	_test_synced_bars(main, hud)
	_test_titan_client(main, hud)
	for zone in ["cinderwood", "sunken_temple", "titan_sanctum"]:
		main.zone_manager.ensure_zone_loaded(zone)
		_assert(main.zone_manager.current_zone_id == zone and ResourceLoader.exists("res://scenes/zones/%s.tscn" % zone), "%s has its own zone scene" % zone)
	_test_zone_obstacles(main)
	instance.free()


## Potion belt (keys 1-4): server-driven slots, quantities, shared cooldown and drink feedback.
func _test_potion_belt(main: MainClient, hud: GameHUD) -> void:
	var belt := Protocol.normalize_belt([
		{"item_template_id": "draught_minor_healing", "display_name": "Minor Healing Draught", "quantity": 3, "cooldown_group": "potion", "cooldown_secs": 20.0, "rarity": "common"},
		{"item_template_id": "elixir_of_the_grove", "display_name": "Elixir of the Grove", "quantity": null, "cooldown_group": "elixir", "cooldown_secs": 30.0},
	])
	_assert(belt.size() == 2 and int(belt[0]["quantity"]) == 3 and int(belt[1]["quantity"]) == -1, "Belt slots keep quantities (null = unlimited sandbox)")
	_assert(Protocol._normalize_group_cooldowns([{"cooldown_group": "potion", "remaining_secs": 12.5}]) == {"potion": 12.5}, "Snapshot potion cooldowns become a group map")
	_assert(Protocol.intent_use_consumable("draught_healing") == {"type": "use_consumable", "item_template_id": "draught_healing"}, "UseConsumable intent names the item template")
	var lines := CharacterWindow.consumable_effect_lines({"heal_max_hp_pct": 0.3, "cooldown_group": "potion", "cooldown_secs": 20.0, "required_level": 15})
	_assert(lines[0] == "Use: restores 30% health" and "Requires level 15" in lines, "Item tooltips explain what a potion does")

	var hero: WorldEntity = main._entities.get(main._local_entity_id, null)
	_assert(hero != null and hero.belt.size() == 2, "The offline hero gets a sandbox potion belt")
	var saved_belt: Array = hero.belt.duplicate(true)
	main._handle_combat_event({"type": "belt_updated", "entity": hero.entity_id, "consumables": [
		{"item_template_id": "draught_healing", "display_name": "Healing Draught", "quantity": 2, "cooldown_group": "potion", "cooldown_secs": 20.0, "rarity": "uncommon"}]})
	_assert(hero.belt.size() == 1 and str(hero.belt[0]["item_template_id"]) == "draught_healing" and int(hero.belt[0]["quantity"]) == 2, "Looted potions refresh the belt (belt_updated)")
	hero.belt = saved_belt
	if hero == null:
		return
	hud.update_player_vitals(hero)
	_assert(hud.get_belt_button_text(0) == "1\nMinor Healing Draught", "Belt key 1 shows the first potion (got '%s')" % hud.get_belt_button_text(0))
	_assert(hud.get_belt_button_text(3) == "4\n—", "Empty belt keys show a dash")

	var mock := main.mock_transport
	mock._hero_hp = mock._hero_max_hp * 0.25
	mock.step_tick(MockServerTransport.TICK_DT)
	var hp_before := hero.hp
	main._on_consumable_requested(0)
	mock.step_tick(MockServerTransport.TICK_DT)
	_assert(hero.hp > hp_before + 1.0, "Key 1 drinks the healing draught (%.0f -> %.0f)" % [hp_before, hero.hp])
	_assert(hero.consumable_cooldown(hero.belt_slot(1)) > 19.0, "The restoration draught shares the potion cooldown")
	hud.update_player_vitals(hero)
	_assert(hud.get_belt_button_text(1).ends_with("20s"), "Belt buttons count down the shared cooldown (got '%s')" % hud.get_belt_button_text(1))
	_assert(hud.get_combat_log_text().contains("You drank Minor Healing Draught"), "Drinking is logged")

	main._handle_combat_event({"type": "consumable_used", "entity": main._local_entity_id, "item_template_id": "draught_minor_healing",
		"display_name": "Minor Healing Draught", "hp_restored": 0.0, "resource_restored": 0.0, "status_id": null, "remaining": 2,
		"cooldown_group": "potion", "cooldown_secs": 20.0})
	hud.update_player_vitals(hero)
	_assert(hud.get_belt_button_text(0).begins_with("1 ×2"), "consumable_used updates what the hero still carries (got '%s')" % hud.get_belt_button_text(0))
	mock._potion_cd = 0.0
	mock._hero_hp = mock._hero_max_hp


## Server obstacles (`Welcome.obstacles`) become exactly one prop each, where the server collides.
func _test_zone_obstacles(main: MainClient) -> void:
	var welcome := Protocol.normalize_welcome({"your_entity_id": 2, "zone_id": "ashen_road", "entities": [], "obstacles": [
		{"kind": "boulder", "shape": "circle", "pos": {"x": 12.0, "z": -6.0}, "radius": 0.9},
		{"kind": "wall", "shape": "rect", "pos": {"x": -12.0, "z": 0.0}, "half_x": 0.45, "half_z": 11.0, "rotation_deg": 90.0},
		{"kind": "lava_lake", "shape": "hexagon", "pos": {"x": 0.0, "z": 0.0}},
	]})
	var parsed: Array = welcome["obstacles"]
	_assert(parsed.size() == 2, "Welcome keeps circle/rect obstacles and drops unknown shapes")
	_assert(parsed[0]["pos"] == Vector3(12.0, 0.0, -6.0) and is_equal_approx(parsed[0]["radius"], 0.9), "Circle obstacles keep position and radius")
	_assert(is_equal_approx(parsed[1]["rotation"], PI * 0.5) and is_equal_approx(parsed[1]["half_z"], 11.0), "Rect obstacles turn in radians like Node3D.rotation.y")

	var kinds := {
		"sanctuary_town": ["pillar", "wall", "brazier", "crate"],
		"ashen_road": ["boulder", "dead_tree", "standing_stone", "waystone", "watchfire",
				"inkcap", "bell", "ruined_wall", "road_banner"],
		"cinderwood": ["charred_trunk", "stump"],
		"sunken_temple": ["column", "rune_pillar", "rubble"],
		"titan_sanctum": ["column", "rune_pillar", "rubble"],
	}
	var circles := ["boulder", "dead_tree", "brazier", "charred_trunk", "stump", "rubble",
			"inkcap", "bell", "road_banner"]
	var road_chart := load("res://assets/terrain/ashen_road/chart.png") as Texture2D
	for zone in kinds:
		main.zone_manager.ensure_zone_loaded(zone)
		if zone in ["ashen_road", "cinderwood"]:
			main._refresh_maps()
			var chart := main.zone_manager.map_texture
			_assert((chart == road_chart) == (zone == "ashen_road") and main.hud.get_minimap().chart == chart
					and main.hud._full_map.chart == chart, "Travel refreshes both terrain charts in %s" % zone)
		var list: Array = []
		var i := 0
		for kind in kinds[zone] + ["unknown_monolith"]:
			var pos := {"x": -8.0 + 4.0 * i, "z": 15.0}
			if kind in circles:
				list.append({"kind": kind, "shape": "circle", "pos": pos, "radius": 0.7})
			else:
				list.append({"kind": kind, "shape": "rect", "pos": pos, "half_x": 0.8, "half_z": 0.5, "rotation_deg": 30.0})
			i += 1
		var obstacles := Protocol.normalize_obstacles(list)
		main.zone_manager.set_obstacles(obstacles)
		var props := main.zone_manager.obstacle_root()
		_assert(props != null and props.get_child_count() == obstacles.size(), "%s draws one prop per obstacle (unknown kinds fall back to a block)" % zone)
		if props == null:
			continue
		var placed := true
		for k in obstacles.size():
			var at := (props.get_child(k) as Node3D).position
			var want: Vector3 = obstacles[k]["pos"]
			placed = placed and Vector2(at.x - want.x, at.z - want.z).length() < 0.01
		_assert(placed, "%s props stand exactly on the server obstacles" % zone)
		main.zone_manager.set_obstacles([])
		_assert(main.zone_manager.obstacle_root().get_child_count() == 0, "%s clears its obstacle props for an empty list" % zone)

	if FileAccess.file_exists(MockServerTransport.BAKED_OBSTACLES_PATH):
		var town := MockServerTransport.baked_zone_obstacles("sanctuary_town")
		_assert(town.size() >= 10 and town.any(func(o): return o["kind"] == "wall"), "Offline sandbox gets the town's baked server obstacles")


func _test_impact_timing(main: MainClient) -> void:
	var hero: WorldEntity = main._entities[main._local_entity_id]
	var target := main._practice_target()
	var layer := main.hud._floating_layer
	# Approach across the face of the board, as in the practice room.
	var initial_pose := hero.transform
	hero.position = target.position - Vector3.RIGHT * 2.4
	hero.rotation.y = PI * 0.5
	var camera := main.iso_camera.get_camera()
	var view := camera.global_transform
	var center := (hero.position + target.position) * 0.5
	camera.look_at_from_position(center + Vector3(0, 4.7, 4.2), center - Vector3.BACK * 0.65)
	var fallback := target.weapon_contact(hero.position)
	_assert(target.melee_contact(hero.position, Vector3.INF) == fallback \
		and target.melee_contact(hero.position, hero.position) == fallback,
		"A missing or distant tip keeps the normal target point")
	var player := hero._rig._player
	player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	var damage := {"type": "damage_dealt", "source": hero.entity_id, "target": target.entity_id,
		"amount": 91.25, "is_crit": true, "blocked": 20.0, "absorbed": 16.0}
	# Sample actual imported animations at half speed. A fixed wall-clock delay
	# would fire while the weapon was still drawn back.
	for hit in [["Attack_Thrust", 10, ""], ["Attack_Rising", 9, ""], ["Attack_Slash", 9, ""],
			["Shield_Bash", 12, "spartan_shield_bash"], ["Phalanx_Strike", 16, "spartan_phalanx_strike"]]:
		var initial := layer.get_child_count()
		var fx := main.vfx_root.get_child_count()
		var skill := not str(hit[2]).is_empty()
		target._hit_flash_timer = 0.0
		if skill:
			main._ability_casters_this_tick[hero.entity_id] = true
			main._handle_combat_event({"type": "ability_cast_started", "caster": hero.entity_id, "ability_id": hit[2]})
		main._handle_combat_event(damage)
		if skill:
			main._handle_combat_event({"type": "ability_resolved", "caster": hero.entity_id,
				"ability_id": hit[2], "targets": [target.entity_id],
				"vfx_id": "vfx_" + str(hit[2]).trim_prefix("spartan_"),
				"origin": {"x": 0.0, "z": 0.0}, "pos": {"x": 2.39, "z": 0.0}, "radius": 3.2})
		player.speed_scale = 0.5
		player.advance((float(hit[1]) - 0.25) / 15.0)
		_assert(player.current_animation == hit[0] and layer.get_child_count() == initial \
			and target._hit_flash_timer == 0.0 and main.vfx_root.get_child_count() == fx,
			"%s wind-up shows no damage text, hit flash or impact effect" % hit[0])
		player.advance(0.25 / 15.0)
		_assert(layer.get_child_count() == initial + 1 and target._hit_flash_timer > 0.0 \
			and layer.get_child(initial).text == "CRIT 91! (20 blk) (16 absorbed)" \
			and main.vfx_root.get_child_count() == fx + 1,
			"%s contact shows the confirmed hit on frame %d" % [hit[0], hit[1]])
		if not skill:
			var spark: Vector3 = main.vfx_root.get_child(fx).get_child(0).global_position
			var tip := hero._rig.blade_tip_at_contact()
			_assert(tip.is_finite() and camera.unproject_position(tip).distance_to(camera.unproject_position(spark)) < 1.0 \
				and spark.distance_to(tip) > 0.05, "%s places its spark on the board at the blade's screen position" % hit[0])
		if hit[0] == "Phalanx_Strike":
			var wave := main.vfx_root.get_child(fx).get_node_or_null("Art_fan") as MeshInstance3D
			_assert(wave != null and wave.mesh is ArrayMesh and wave.mesh.get_surface_count() == 1 \
				and wave.mesh.get_aabb().size.x > 1.2 and wave.global_basis.z.is_equal_approx(Vector3.RIGHT * 3.2),
				"Phalanx Strike sends a distinct cutting wave through its cone")
		var tint := target._hit_flash_mat.albedo_color.a
		target._animate_feedback(0.05)
		_assert(tint > 0.0 and tint < 0.6 and target._hit_flash_mat.albedo_color.a < tint,
			"%s hit tint fades without hiding the target" % hit[0])
		target._animate_feedback(0.15)
		_assert(target._body_meshes[0].material_overlay == target._status_overlay, "After %s the previous overlay returns" % hit[0])
		player.advance(2.5)
		_assert(layer.get_child_count() == initial + 1, "%s recovery never duplicates the hit" % hit[0])
	hero.transform = initial_pose
	camera.global_transform = view
	# Switch between the two models while the weapon is still moving.
	var before := layer.get_child_count()
	main._handle_combat_event(damage)
	var old := hero._rig
	# Manual animation playback does not wait for a rendered skeleton frame.
	player.advance(0.24)
	old._blade_trail._sample(old._skeleton, player)
	player.advance(0.05)
	old._blade_trail._sample(old._skeleton, player)
	var time := player.current_animation_position
	var edge := old._blade_trail._tips.duplicate()
	_assert(hero.preview_evolution(true) and hero._rig.rig_id == hero.visual_rig_id + "_evolution", "Preview loads the local evolution")
	player = hero._rig._player
	_assert(player.current_animation == "Attack_Thrust" and is_equal_approx(player.current_animation_position, time) \
		and layer.get_child_count() == before, "An appearance change preserves the swing and its pending hit")
	_assert(edge.size() >= 2 and hero._rig._blade_trail._tips == edge, "The incoming form keeps the moving sword's trail")
	old._player.advance(0.4)
	_assert(layer.get_child_count() == before, "The outgoing form no longer owns the hit")
	player.advance(0.2)
	_assert(layer.get_child_count() == before + 1, "The evolved form lands the original hit once")
	main._set_practice_effects(false)
	_assert(not hero._rig._blade_trail.visible, "The VFX toggle also hides weapon trails")
	_assert(hero.preview_evolution(false) and hero._rig.attack_clip(false) == "Attack_Rising", "Returning to the hero keeps the next attack variant")
	_assert(not hero._rig._blade_trail.visible, "Changing forms keeps weapon effects muted")
	main._set_practice_effects(true)
	_assert(not target.preview_evolution(true), "A practice target cannot change form")
	_test_finishing_blow(main, hero)
	_test_melee_buff_overlap(main, target)
	_test_archer_release(main, target)
	_test_mixed_spell_cue(main, target)
	main.hud.clear_floating_text()


func _test_mixed_spell_cue(main: MainClient, target: WorldEntity) -> void:
	var cleric := WorldEntity.new()
	main.entities_root.add_child(cleric)
	cleric.configure(9796, WorldEntity.VisualRole.LOCAL_PLAYER, "Dawn Cleric", "rig_cleric")
	main._entities[cleric.entity_id] = cleric
	var spell := {"ability_id": "cleric_sanctuary_mark", "target_type": "ground_aoe", "vfx_id": "vfx_sanctuary_mark"}
	cleric.abilities = [spell]
	var layer := main.hud._floating_layer
	for evolved in [false, true]:
		var count := layer.get_child_count()
		var before := main.vfx_root.get_child_count()
		var player := cleric._rig._player
		player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
		main._ability_casters_this_tick[cleric.entity_id] = 1
		main._handle_combat_event({"type": "ability_cast_started", "caster": cleric.entity_id,
				"ability_id": spell.ability_id})
		main._handle_combat_event({"type": "healing_done", "source": cleric.entity_id,
				"target": cleric.entity_id, "amount": 48})
		main._handle_combat_event({"type": "damage_dealt", "source": cleric.entity_id,
				"target": target.entity_id, "amount": 35})
		main._handle_combat_event({"type": "ability_resolved", "caster": cleric.entity_id,
				"ability_id": spell.ability_id, "vfx_id": spell.vfx_id, "radius": 5.0,
				"targets": [target.entity_id, cleric.entity_id]})
		player.advance(10.9 / 30.0)
		_assert(layer.get_child_count() == count and main.vfx_root.get_child_count() == before,
			"Sanctuary holds both its heal and hit during the wind-up")
		if evolved:
			_assert(cleric.preview_evolution(true), "Swap the Cleric while the pulse is pending")
			player = cleric._rig._player
			player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
		player.advance(0.2 / 30.0)
		_assert(layer.get_child_count() == count + 2 and layer.get_child(count).text == "+48" \
				and layer.get_child(count+1).text == "-35" and main.vfx_root.get_child_count() == before + 1,
			"Dawn Sanctuary shows both numbers with one pulse on frame 11")
		var pulse := main.vfx_root.get_child(before)
		_assert(pulse.has_node("Art_field") and pulse.has_node("Art_ally") and pulse.has_node("Art_hit") \
				and pulse.get_child_count() == 3, "The same pulse separates friendly and hostile feedback")
		player.advance(1.9)
		_assert(layer.get_child_count() == count + 2, "A mixed pulse never creates a second hit in recovery")
	_test_windup_targets(main, cleric, target)
	main._entities.erase(cleric.entity_id)
	cleric.free()


func _test_windup_targets(main: MainClient, ally: WorldEntity, dummy: WorldEntity) -> void:
	var caster: WorldEntity = main._entities[main._local_entity_id]
	var previous := get_processed_tweens()
	var shot := main._spawn_windup(caster, {"target_type": "single_enemy", "vfx_id": "vfx_heartseeker"},
			{"kind": "entity", "entity_id": dummy.entity_id}, 1.0)
	var heal := main._spawn_windup(caster, {"target_type": "single_ally", "vfx_id": "vfx_holy_mend"},
			{"kind": "entity", "entity_id": ally.entity_id}, 0.9)
	var meteor := main._spawn_windup(caster, {"target_type": "ground_aoe", "vfx_id": "vfx_meteor_strike", "radius": 5},
			{"kind": "point", "pos": {"x": 2, "z": 3}}, 1.1)
	var board := shot.get_node("Art_point") as Node3D
	_assert((board.global_position + Vector3.UP).is_equal_approx(dummy.weapon_contact(caster.global_position)),
			"The Archer aims at the visible board before releasing")
	var start := dummy.position
	dummy.position += Vector3(1, 0, 1)
	ally.position += Vector3(2, 0, -1)
	for tween in get_processed_tweens():
		if not previous.has(tween):
			tween.custom_step(0.3)
	_assert((board.global_position + Vector3.UP).is_equal_approx(dummy.weapon_contact(caster.global_position)),
			"The charge follows a moving target's visible surface")
	_assert(heal.get_node("Art_point").global_position.is_equal_approx(ally.global_position),
			"A heal follows the intended ally during its wind-up")
	_assert(meteor.get_node("Art_field").global_position.is_equal_approx(Vector3(2, 0, 3)),
			"A ground cast stays on the chosen point")
	dummy.position = start
	for fx in [shot, heal, meteor]:
		fx.free()


func _test_melee_buff_overlap(main: MainClient, target: WorldEntity) -> void:
	var dual := WorldEntity.new()
	main.entities_root.add_child(dual)
	dual.configure(9793, WorldEntity.VisualRole.LOCAL_PLAYER, "Jackal", "rig_assassin")
	main._entities[dual.entity_id] = dual
	dual.abilities = [{"ability_id": "assassin_shadow_dance", "vfx_id": "vfx_shadow_dance"}]
	var cast := {"type": "ability_cast_started", "caster": dual.entity_id, "ability_id": "assassin_shadow_dance"}
	var resolve := {"type": "ability_resolved", "caster": dual.entity_id, "vfx_id": "vfx_shadow_dance"}
	var damage := {"type": "damage_dealt", "source": dual.entity_id, "target": target.entity_id, "amount": 17.0}
	var layer := main.hud._floating_layer
	# When both land in one snapshot the cast and resolution precede the basic.
	for hit in [[-5, "Attack_Thrust", 8], [0, "Attack_Offhand", 8], [1, "Attack_Slash", 9]]:
		var offset := int(hit[0])
		var clip := str(hit[1])
		var cue := float(hit[2]) / 30.0
		var player := dual._rig._player
		player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
		var before := layer.get_child_count()
		var fx := main.vfx_root.get_child_count()
		if offset > 0:
			main._handle_combat_event(damage)
			player.advance(offset / 30.0)
		main._ability_casters_this_tick[dual.entity_id] = 1
		main._handle_combat_event(cast)
		var previous := get_processed_tweens()
		main._handle_combat_event(resolve)
		var burst := main.vfx_root.get_child(fx)
		# A simultaneous shout supplies the normal ring fade at the same age.
		var control := AbilityVfx.spawn_resolved(dual, "vfx_resounding_toll", Vector3.ZERO, Vector3.ZERO,
			2.0, [], Vector3.INF, dual.blade_cut_weight)
		var fades := get_processed_tweens().filter(func(t): return not previous.has(t))
		var ring := burst.get_child(0).material_override as StandardMaterial3D
		var motes := burst.get_child(2).mesh.material as StandardMaterial3D
		_assert(burst.get_child(0).is_visible_in_tree() and burst.get_child(1).is_visible_in_tree(),
			"Shadow Dance rings are visible by default")
		burst.show_cosmetic_rings(false)
		control.show_cosmetic_rings(false)
		_assert(not burst.get_child(0).visible and not burst.get_child(1).visible and burst.get_child(2).visible \
			and control.get_child(0).visible and control.get_child(1).visible,
			"The toggle hides only the cosmetic burst and preserves the boss area")
		if offset <= 0:
			_assert(dual._rig.current_clip() == "Shadow_Dance", "A free buff gesture can start before a swing")
			player.advance(-offset / 30.0)
			main._handle_combat_event(damage)
		for tween in fades:
			tween.custom_step(0.04)
		_assert(is_equal_approx(motes.albedo_color.a, 1.0), "The buff is visible before %s draws its edge" % clip)
		if clip == "Attack_Offhand":
			player.advance(0.06)
			_assert(dual.preview_evolution(true), "A pending buff and left cut can change form together")
			player = dual._rig._player
			player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
		player.advance(cue - player.current_animation_position - 0.005)
		_assert(dual._rig.current_clip() == clip and layer.get_child_count() == before \
			and main.vfx_root.get_child_count() == fx + 1,
			"R at offset %d shows its buff while %s winds up" % [offset, clip])
		player.advance(0.02)
		_assert(dual._rig.current_clip() == clip and is_equal_approx(player.current_animation_position, cue) \
			and layer.get_child_count() == before + 1 and main.vfx_root.get_child_count() == fx + 2,
			"R at offset %d preserves one confirmed dagger contact" % offset)
		for tween in fades:
			tween.custom_step(0.16)
		var scale := 0.4 if clip == "Attack_Offhand" else 1.0
		var at_contact := ring.albedo_color.a
		burst.show_cosmetic_rings(true)
		_assert(burst.get_child(0).visible and burst.get_child(1).visible and ring.albedo_color.a == at_contact,
			"Restoring rings preserves the current fade during %s" % clip)
		_assert(is_equal_approx(motes.albedo_color.a, scale) and [0, 1].all(func(i):
			return is_equal_approx(burst.get_child(i).material_override.albedo_color.a,
				control.get_child(i).material_override.albedo_color.a * scale)),
			"Only the left blade softens the Shadow Dance rings and motes during %s" % clip)
		player.advance(2.0)
		for tween in fades:
			tween.custom_step(0.12)
		_assert(ring.albedo_color.a < at_contact and motes.albedo_color.a <= scale + 0.00001,
			"Returning to guard after %s cannot flash the burst again" % clip)
		_assert(layer.get_child_count() == before + 1 and dual._rig.current_clip() == "Idle",
			"Stopping after %s returns to guard with no follow-up" % clip)
	main._despawn_entity(dual.entity_id)


func _test_finishing_blow(main: MainClient, hero: WorldEntity) -> void:
	var boss := main._spawn_from_descriptor({"id": 9791, "kind": "enemy", "rank": "boss",
		"pos": hero.position + Vector3.FORWARD, "hp": 28.0, "max_hp": 200.0})
	main._on_select_entity_requested(boss.entity_id)
	var body := boss.get_node("ClickBody") as StaticBody3D
	_assert(body.collision_layer & InputController.ENTITY_COLLISION_MASK != 0, "Living enemies accept clicks")
	var entities: Array = []
	for ent in main._entities.values():
		entities.append({"id": ent.entity_id, "pos": ent.position, "hp": 0.0 if ent == boss else ent.hp})
	var player := hero._rig._player
	player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	hero._rig.play_cast("spartan_war_cry")
	player.advance(0.4)
	var layer := main.hud._floating_layer
	var count := layer.get_child_count()
	main._on_snapshot_received({"tick": main._last_tick + 1, "entities": entities, "events": [
		{"type": "damage_dealt", "source": hero.entity_id, "target": boss.entity_id, "amount": 28.0}
	]}, main._active_transport)
	_assert(hero._rig.current_clip() == "Attack_Rising" and layer.get_child_count() == count,
		"A basic attack during skill recovery starts its own swing")
	player.advance(8.9 / 30.0)
	_assert(boss.hp == 0.0 and boss.displayed_hp() == 28.0 and main._zone_boss() == boss \
		and boss._bar_bg_mesh.visible and main.hud._boss_panel.visible,
		"A lethal snapshot keeps both boss bars until contact")
	_assert(body.collision_layer == 0 and main._selected_entity_id == boss.entity_id,
		"The finishing swing keeps its target frame while clicks pass through")
	var effects := main.vfx_root.get_child_count()
	main._on_attack_entity_requested(boss.entity_id)
	main._on_attack_entity_requested(999999)
	_assert(main.vfx_root.get_child_count() == effects, "A stale attack creates no new order marker")
	player.advance(0.1 / 30.0)
	main.hud.update_boss_bar(main._zone_boss())
	_assert(main._zone_boss() == null and not main.hud._boss_panel.visible and not boss._bar_bg_mesh.visible \
		and layer.get_child_count() == count + 1, "The finishing hit and boss defeat appear together")
	main._on_snapshot_received({"tick": main._last_tick + 1, "entities": entities}, main._active_transport)
	_assert(main._selected_entity_id == 0 and not boss._selection_ring.visible,
		"The defeated target loses selection after the hit")
	boss.push_snapshot({"hp": 200.0, "pos": boss.position})
	_assert(body.collision_layer & InputController.ENTITY_COLLISION_MASK != 0, "A revived enemy accepts clicks again")
	main._despawn_entity(boss.entity_id)


func _test_archer_release(main: MainClient, target: WorldEntity) -> void:
	var shooter := WorldEntity.new()
	main.entities_root.add_child(shooter)
	shooter.configure(9792, WorldEntity.VisualRole.LOCAL_PLAYER, "Archer", "rig_ranger")
	shooter.attack_range = 9.0
	main._entities[shooter.entity_id] = shooter
	var player := shooter._rig._player
	player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	var layer := main.hud._floating_layer
	var count := layer.get_child_count()
	var first_fx := main.vfx_root.get_child_count()
	var initial := target.position
	target.position = Vector3(0, 0, 7)
	var paint := shooter._rig.projectile_mesh
	main._handle_combat_event({"type": "damage_dealt", "source": shooter.entity_id,
		"target": target.entity_id, "amount": 42.0})
	player.advance(11.8 / 30.0)
	_assert(main.vfx_root.get_child_count() == first_fx and layer.get_child_count() == count,
		"The arrow stays nocked until the draw finishes")
	var existing := get_processed_tweens()
	player.advance(0.2 / 30.0)
	var flights := get_processed_tweens().filter(func(t): return not existing.has(t))
	var bolt := main.vfx_root.get_child(first_fx)
	var tip := bolt.get_child(0) as MeshInstance3D
	var shaft := tip.get_child(0) as MeshInstance3D
	var start := shooter.get_cast_origin()
	var contact := target.weapon_contact(start) - target.global_position
	_assert(paint != null and tip.get_child_count() == 1 and tip.get_child(0).mesh == paint \
		and tip.position.is_equal_approx(start), "Frame 12 launches the painted arrow from the bow rest")
	shooter.preview_evolution(true)
	_assert(shooter._rig.projectile_mesh != null and shooter._rig.projectile_mesh != paint \
		and tip.get_child_count() == 1 and tip.get_child(0).mesh == paint,
		"Switching to the Golden Harrier leaves the original arrow in flight")
	var skeleton := shooter._rig._skeleton
	# Godot suffixes the bone when it shares its name with the painted mesh.
	var arrow := skeleton.find_bone("Arrow_2") if skeleton.find_bone("Arrow") < 0 else skeleton.find_bone("Arrow")
	_assert(arrow >= 0 and skeleton.get_bone_pose_scale(arrow).x < 0.01, "The bow releases its arrow at launch")
	target.position.x += 0.85
	var end := target.global_position + contact
	for flight in flights:
		flight.custom_step(0.08)
	_assert(shaft.is_visible_in_tree() and layer.get_child_count() == count \
		and tip.position.z > start.z and tip.position.z < end.z \
		and tip.position.y > start.lerp(end, (tip.position.z - start.z) / (end.z - start.z)).y,
		"The painted shaft arcs toward the target before damage is shown")
	for flight in flights:
		flight.custom_step(0.4)
	_assert(layer.get_child_count() == count + 1 and not tip.visible \
		and tip.global_position.is_equal_approx(end) and shaft.is_visible_in_tree() and shaft.get_parent() == bolt,
		"The arrow reaches the moving target when its damage appears")
	var local := target._model_root.to_local(shaft.global_position)
	var holds := get_processed_tweens().filter(func(t): return not existing.has(t) and not flights.has(t))
	target.position.z += 0.4
	for hold in holds:
		hold.custom_step(0.1)
	shooter._rig._player.seek(21.0 / 30.0, true)
	_assert(shaft.is_visible_in_tree() and target._model_root.to_local(shaft.global_position).is_equal_approx(local) \
		and arrow >= 0 and skeleton.get_bone_pose_scale(arrow).x > 0.95,
		"The embedded shaft follows the board while the Archer takes the next arrow")
	for hold in holds:
		if hold.is_valid():
			hold.custom_step(0.7)
	_assert(not shaft.visible and layer.get_child_count() == count + 1, "The embedded arrow fades without a second hit")
	target.position = initial
	main._despawn_entity(shooter.entity_id)


func _test_periodic_ticks(main: MainClient) -> void:
	var hero: WorldEntity = main._entities[main._local_entity_id]
	var foe_id := -1
	for id in main._entities:
		if id != main._local_entity_id:
			foe_id = id
	if hero._rig == null or foe_id < 0:
		_assert(false, "The sandbox has a rigged hero and a dummy for the DoT test")
		return
	main._ability_casters_this_tick.clear()
	hero._rig.preview_clip("Idle")
	var fx := main.vfx_root.get_child_count()
	main._handle_combat_event({"type": "damage_dealt", "source": main._local_entity_id, "target": foe_id, "amount": 12.0, "is_crit": false, "blocked": 0.0, "periodic": true})
	_assert(hero._rig.current_clip() == "Idle" and main.vfx_root.get_child_count() == fx, "A damage-over-time tick neither swings nor fires a bolt")
	var player := hero._rig._player
	player.callback_mode_process = AnimationMixer.ANIMATION_CALLBACK_MODE_PROCESS_MANUAL
	var layer := main.hud._floating_layer
	var count := layer.get_child_count()
	var foe: WorldEntity = main._entities[foe_id]
	var original := foe.hp
	foe.hp -= 40.0
	main._handle_combat_event({"type": "damage_dealt", "source": main._local_entity_id, "target": foe_id, "amount": 40.0, "is_crit": false, "blocked": 0.0})
	_assert(hero.is_ranged_attacker(), "The sandbox Magician shoots from its class attack range (%.1f m)" % hero.attack_range)
	player.advance(9.9 / 30.0)
	_assert(hero._rig.current_clip() == "Attack_Cast" and main.vfx_root.get_child_count() == fx \
		and layer.get_child_count() == count and foe.displayed_hp() == original, "Ranged wind-up holds the bolt, popup and visible health")
	var existing := get_processed_tweens()
	player.advance(0.1 / 30.0)
	var flights := get_processed_tweens().filter(func(t): return not existing.has(t))
	_assert(main.vfx_root.get_child_count() == fx + 1, "The Mage releases the bolt on frame 10")
	if main.vfx_root.get_child_count() > fx:
		var bolt := main.vfx_root.get_child(fx)
		_assert(bolt.get_child(0).position.is_equal_approx(hero.get_cast_origin()), "The bolt starts at the animated focus")
	for flight in flights:
		flight.custom_step(0.035)
	_assert(layer.get_child_count() == count and foe.displayed_hp() == original, "No damage appears while the bolt travels")
	foe.hp -= 12.0
	main._handle_combat_event({"type": "damage_dealt", "source": hero.entity_id, "target": foe_id, "amount": 12.0, "periodic": true})
	_assert(foe.displayed_hp() == original - 12.0 and layer.get_child_count() == count + 1, "A periodic tick does not reveal the bolt's damage")
	for flight in flights:
		flight.custom_step(0.32)
	_assert(layer.get_child_count() == count + 2 and foe.displayed_hp() == foe.hp, "A ranged hit appears exactly once upon arrival")
	foe.hp = original


func _test_synced_bars(main: MainClient, hud: GameHUD) -> void:
	var quad := MeshInstance3D.new()
	WorldEntity._set_bar_ratio(quad, 0.25)
	_assert(is_equal_approx(quad.scale.x, 0.25) and is_equal_approx(quad.position.x, -WorldEntity.BAR_WIDTH * 0.375), "Overhead bars shrink toward their left edge")
	quad.free()
	_assert(WorldEntity.resource_color("mana") != WorldEntity.resource_color("rage") and WorldEntity.resource_name("energy") == "Energy", "Rage, energy and mana have their own color and name")

	var hero: WorldEntity = main._entities[main._local_entity_id]
	hero._animate_bars(0.0)
	hero.hp = hero.max_hp * 0.4
	hero._animate_bars(0.016)
	_assert(is_equal_approx(hero.get_shown_hp_ratio(), 0.4), "Damage drops the overhead HP bar at once")
	hero.hp = hero.max_hp
	hero._animate_bars(0.1)
	var mid := hero.get_shown_hp_ratio()
	_assert(mid > 0.4 and mid < 1.0, "Heals fill the overhead HP bar smoothly (shown %.2f)" % mid)
	for i in 60:
		hero._animate_bars(0.05)
	_assert(is_equal_approx(hero.get_shown_hp_ratio(), 1.0), "The overhead bar settles on the server value")

	var bar := GameHUD._make_bar(Color.RED, Color.BLACK)
	root.add_child(bar)
	hud.set_bar(bar, 200.0, 200.0)
	hud.set_bar(bar, 200.0, 50.0)
	_assert(is_equal_approx(bar.value, 200.0), "HUD bars ease instead of jumping")
	for i in 30:
		hud._process(0.05)
	_assert(is_equal_approx(bar.value, 50.0), "HUD bars reach the server value")
	GameHUD.set_bar_color(bar, Color.BLUE)
	_assert((bar.get_theme_stylebox("fill") as StyleBoxFlat).bg_color == Color.BLUE, "HUD bars can be recolored by resource type")
	bar.free()

	var ally := WorldEntity.new()
	ally.configure(9001, WorldEntity.VisualRole.ALLY, "Ally Cleric", "", "")
	ally.hp = 120.0
	ally.max_hp = 300.0
	ally.resource = 40.0
	ally.max_resource = 100.0
	ally.resource_type = "mana"
	hud.update_party([ally])
	_assert(hud.get_party_size() == 1 and hud._party_panel.visible, "Allies get a party frame")
	hud.update_party([])
	_assert(hud.get_party_size() == 0 and not hud._party_panel.visible, "Party frames leave with the ally")
	ally.free()


func _test_titan_client(main: MainClient, hud: GameHUD) -> void:
	hud.set_sandbox_level(50)
	_assert(int(hud.get_hello_options()["level"]) == 50, "The sandbox level selector goes into Hello")
	hud.set_sandbox_level(1)

	var hero: WorldEntity = main._entities[main._local_entity_id]
	var far := hero.global_position + Vector3(0.0, 0.0, 20.0)
	main._set_altars([{"boss_id": "boss_shattered_colossus", "display_name": "The Shattered Colossus", "pos": far, "use_radius": 4.5,
		"summoning_item_id": "stone_kronos_echo", "summoning_item_name": "Echo of the Titan Stone", "ready": true, "stones_carried": 2}])
	var altar: TitanAltar = main._altar_nodes.get("boss_shattered_colossus", null)
	_assert(altar != null and altar.position == far and altar.awakenable, "The Welcome's altar is placed at the server position")
	main.use_altar()
	_assert(main._walking_to_altar == "boss_shattered_colossus", "G away from the altar walks the hero to it first")
	main._walk_expires_at = 0.0
	main._process(0.0)
	_assert(main._walking_to_altar.is_empty(), "A walk to the altar that never arrives expires instead of firing later")
	altar.set_in_range(true)
	_assert(altar.get_label_text().contains("Press G") and altar.get_label_text().contains("2 × Echo"), "In range the altar prompts G and shows the stones carried")

	main._handle_combat_event({"type": "titan_awakened", "boss": 4242, "boss_id": "boss_shattered_colossus", "display_name": "The Shattered Colossus",
		"awakened_by": main._local_entity_id, "stone_consumed": true})
	_assert(hud.get_announcement_text() == "The Shattered Colossus awakens!", "titan_awakened is announced (got '%s')" % hud.get_announcement_text())
	_assert(not altar.awakenable and altar.stones_carried == 1, "The altar goes dark and the local stone count drops")
	_assert(main._rise_pending.has(4242), "A Titan not spawned yet rises when its spawn arrives")
	main._handle_combat_event({"type": "altar_ready", "boss_id": "boss_shattered_colossus"})
	_assert(altar.awakenable, "altar_ready relights the altar")

	var ring := TelegraphRing.new()
	main.vfx_root.add_child(ring)
	ring.setup(Vector3.ZERO, 6.5, 2.0, true)
	_assert(ring.safe_inside and ring.get_child_count() == 3, "Safe-inside telegraphs draw a safe circle plus the danger band around it")
	ring.free()
	var plain := TelegraphRing.new()
	main.vfx_root.add_child(plain)
	plain.setup(Vector3.ZERO, 3.0, 1.0)
	_assert(not plain.safe_inside and plain.get_child_count() == 2, "Normal telegraphs keep the filling red circle")
	plain.free()
	main._handle_combat_event({"type": "boss_telegraph", "boss": 0, "pos": {"x": 0.0, "z": 0.0}, "radius": 6.5, "detonate_in_secs": 2.0,
		"skill_id": "colossus_gravity_collapse", "safe_inside": true})
	_assert(hud.get_announcement_text() == "Get inside the circle!", "Safe-inside telegraphs tell players to get close")

	var boss := WorldEntity.new()
	main.entities_root.add_child(boss)
	boss.configure(4243, WorldEntity.VisualRole.HOSTILE, "The Shattered Colossus", "", "boss")
	boss.global_position = hero.global_position + Vector3(3.0, 0.0, 0.0)
	boss.hp = 90000.0
	boss.max_hp = 180000.0
	main._entities[4243] = boss
	main._handle_combat_event({"type": "boss_phase_changed", "boss": 4243, "phase": 2, "name": "Fracture"})
	var shown := main._zone_boss()
	_assert(shown == boss, "The nearest living boss drives the boss bar")
	hud.update_boss_bar(shown, str(main._boss_phases.get(4243, "")))
	_assert(hud.get_boss_bar_text().begins_with("THE SHATTERED COLOSSUS Phase 2 · Fracture 90000 / 180000"), "The boss bar shows name, phase and HP (got '%s')" % hud.get_boss_bar_text())
	_assert(hud._target_panel.offset_top > 140, "The target frame moves below the boss bar")
	boss.hp = 0.0
	hud.update_boss_bar(main._zone_boss())
	_assert(hud.get_boss_bar_text().is_empty() and hud._target_panel.offset_top < 100, "The boss bar hides once the boss falls")
	main._entities.erase(4243)
	boss.free()
	main._set_altars([])
	_assert(main.get_altar_count() == 0, "Zones without Titans remove the altars")

	main._online_join = {"token": "t", "lobby_id": "lobby-x"}
	main._on_server_error("lobby_closed", "the host closed the lobby", main._active_transport)
	_assert(main._online_join.is_empty() and main.online_panel.visible, "A lobby_closed goodbye leaves the match and shows the lobby panel")
	main.online_panel.visible = false


func _test_control_plane_api_parsing() -> void:
	var ok := ControlPlaneApi.parse_response(HTTPRequest.RESULT_SUCCESS, 200, '{"token":"t","account":{"id":"a"}}'.to_utf8_buffer())
	_assert(ok.ok and ok.data.token == "t" and ok.error == "", "API parses 2xx JSON bodies")
	var invalid := ControlPlaneApi.parse_response(HTTPRequest.RESULT_SUCCESS, 422, '{"message":"The given data was invalid.","errors":{"name":["The name has already been taken."]}}'.to_utf8_buffer())
	_assert(not invalid.ok and invalid.error == "The name has already been taken.", "API surfaces the first validation error")
	var conflict := ControlPlaneApi.parse_response(HTTPRequest.RESULT_SUCCESS, 409, '{"message":"This trade is no longer pending."}'.to_utf8_buffer())
	_assert(conflict.error == "This trade is no longer pending.", "API surfaces abort messages")
	var empty := ControlPlaneApi.parse_response(HTTPRequest.RESULT_SUCCESS, 204, PackedByteArray())
	_assert(empty.ok and empty.data == null, "API accepts empty 204 bodies")
	var offline := ControlPlaneApi.parse_response(HTTPRequest.RESULT_CANT_CONNECT, 0, PackedByteArray())
	_assert(not offline.ok and offline.error.begins_with("Network error"), "API reports network failures without crashing")
	_assert(ControlPlaneApi.error_message(401, null).begins_with("Not logged in"), "API explains a 401 without a body")


func _test_online_lobby_room() -> void:
	var api := ControlPlaneApi.new()
	api.persist_session = false
	root.add_child(api)
	api.token = "test-token"
	api.account = {"id": "acc-host", "username": "host"}
	var panel := OnlinePanel.new()
	panel.setup(api, [{"id": "cleric", "display_name": "Cleric"}])
	root.add_child(panel)
	panel.character = {"id": "char-host", "name": "Hostia", "class_id": "cleric", "level": 1}
	panel.lobby = {
		"id": "lobby-1", "name": "Grove run", "status": "open", "host_account_id": "acc-host", "host_username": "host",
		"member_count": 2, "max_players": 4,
		"members": [
			{"character_id": "char-host", "name": "Hostia", "class_id": "cleric", "level": 1, "is_ready": true},
			{"character_id": "char-guest", "name": "Guesto", "class_id": "assassin", "level": 1, "is_ready": false},
		],
	}
	panel.screen = OnlinePanel.Screen.LOBBY_ROOM
	panel._render()
	var texts := _button_texts(panel)
	_assert(texts.has("Start match") and texts.has("Not ready") and texts.has("Close lobby"), "Lobby host sees Start / Not ready / Close")
	_assert(_label_text(panel).contains("Guesto"), "Lobby room lists party members")

	api.account = {"id": "acc-guest", "username": "guest"}
	panel.character = {"id": "char-guest", "name": "Guesto", "class_id": "assassin", "level": 1}
	panel._render()
	texts = _button_texts(panel)
	_assert(texts.has("Ready") and texts.has("Leave") and not texts.has("Start match"), "Lobby guest sees Ready / Leave but cannot start")

	var entered: Array = []
	panel.enter_world_requested.connect(func(join: Dictionary, c: Dictionary) -> void: entered.append([join, c]))
	panel._enter_world({"token": "abc", "lobby_id": "lobby-1", "game_server_addr": "wss://example/ws"})
	_assert(entered.size() == 1 and entered[0][0].token == "abc" and entered[0][1].id == "char-guest", "Entering the world hands the join token and hero to the client")

	entered.clear()
	panel._entered_lobby_id = ""
	var started := panel.lobby.duplicate(true)
	started["status"] = "in_progress"
	panel._after_start({"data": {"lobby": started, "join_token": {"token": "host-ticket", "lobby_id": "lobby-1"}}})
	_assert(entered.size() == 1 and entered[0][0].token == "host-ticket" and not panel._busy, "Start match enters the world once, without fetching a second ticket")

	var closing := started.duplicate(true)
	closing["closing"] = true
	api.account = {"id": "acc-host", "username": "host"}
	panel.screen = OnlinePanel.Screen.LOBBY_ROOM
	panel.visible = true
	panel._apply_lobby({"data": closing})
	texts = _button_texts(panel)
	_assert(_label_text(panel).contains("CLOSING") and not texts.has("Enter world") and not texts.has("Close lobby"), "A lobby closing mid-match waits for the server instead of offering Enter / Close")
	_assert(entered.size() == 1 and not panel._busy, "A closing lobby never pulls members back into the match")

	var armed_calls: Array = []
	var destroy := UiKit.confirm_button("Destroy", func() -> void: armed_calls.append(1))
	root.add_child(destroy)
	destroy.pressed.emit()
	_assert(armed_calls.is_empty() and destroy.text.begins_with("Confirm"), "Destroy/Sell only arm on the first click")
	destroy.pressed.emit()
	_assert(armed_calls.size() == 1 and destroy.text == "Destroy", "The second click confirms")
	_assert(destroy.focus_mode == Control.FOCUS_NONE, "Buttons never take keyboard focus (Space stays with the game)")
	destroy.free()
	panel.free()
	api.free()


func _test_character_window_paper_doll() -> void:
	var api := ControlPlaneApi.new()
	root.add_child(api)
	var win := CharacterWindow.new()
	win.setup(api)
	root.add_child(win)
	win.character = {"id": "char-1", "name": "Hostia"}
	var cudgel := {
		"id": "item-1", "template_id": "grovewarden_cudgel", "quantity": 1, "effective_bind_state": "soulbound",
		"template": {"display_name": "Grovewarden Cudgel", "rarity": "uncommon", "kind": "weapon", "equip_slot": "weapon",
			"stat_modifiers": [{"stat": "attack_power", "op": "flat", "value": 18.0}], "set_id": "grovewarden_set", "description": ""},
	}
	var bark := {"id": "item-2", "template_id": "mat_living_bark", "quantity": 5, "effective_bind_state": "unbound",
		"template": {"display_name": "Living Bark", "rarity": "common", "kind": "material", "equip_slot": null, "stat_modifiers": []}}
	win._inventory = {
		"gold": 42, "capacity": {"backpack": 30, "backpack_used": 1, "bank": 60, "bank_used": 0},
		"equipment": [{"slot": "weapon", "item": cudgel}, {"slot": "helm", "item": null}],
		"backpack": [bark], "bank": [], "escrow": [],
		"bonuses": {"sets": [{"display_name": "Grovewarden Regalia", "pieces_equipped": 1, "active_tiers": [], "next_tier": 2}]},
		"base_stats": {"attack_power": 30.0, "crit_chance": 0.05}, "derived_stats": {"attack_power": 48.0, "crit_chance": 0.05},
	}
	win._render_inventory()
	var text := _label_text(win)
	_assert(text.contains("Grovewarden Cudgel") and text.contains("Living Bark x5"), "Paper-Doll shows equipped gear and backpack stacks")
	_assert(text.contains("48  (+18)"), "Stats show the gear bonus over base stats")
	_assert(text.contains("Grovewarden Regalia: 1 pieces · next at 2pc"), "Set progress is listed")
	var texts := _button_texts(win)
	_assert(texts.has("Unequip") and texts.has("Bank") and not texts.has("Equip"), "Materials offer Bank/Destroy but not Equip")
	_assert(CharacterWindow._item_tooltip(cudgel).contains("+18 Attack Power"), "Item tooltip lists stat modifiers")
	var ready_row := win._work_order_row({"id": "wo-1", "recipe_id": "forge_x", "recipe": {"display_name": "Forge X"}, "requester_name": "Bo", "tip_gold": 250, "blocked": null}, "char-1")
	_assert(_button_texts(ready_row).has("Craft") and _label_text(ready_row).contains("from Bo"), "A Work Order the crafter qualifies for offers Craft")
	var blocked_row := win._work_order_row({"id": "wo-2", "recipe_id": "forge_y", "requester_name": "Bo", "tip_gold": 0, "blocked": "crafter does not know required profession Blacksmith"}, "char-1")
	_assert(not _button_texts(blocked_row).has("Craft") and _label_text(blocked_row).contains("required profession"), "Blocked Work Orders explain why instead of offering Craft")
	ready_row.free()
	blocked_row.free()
	var confirmed := [0]
	var paid := CharacterWindow.respec_button(212, 500, func() -> void: confirmed[0] += 1)
	paid.pressed.emit()
	_assert(confirmed[0] == 0 and paid.text.begins_with("Pay"), "A paid respec asks for a second click (%s)" % paid.text)
	paid.pressed.emit()
	_assert(confirmed[0] == 1, "The second click pays for the respec")
	var free := CharacterWindow.respec_button(0, 0, func() -> void: confirmed[0] += 1)
	free.pressed.emit()
	_assert(confirmed[0] == 2 and free.text == "Reset", "Free respecs reset at once")
	var broke := CharacterWindow.respec_button(212, 100, func() -> void: pass)
	_assert(broke.disabled, "Respec is disabled when the hero cannot afford it")
	for b in [paid, free, broke]:
		b.free()

	# Mid-match (live town): gear and bank stay usable, points go through the room when the client is in it.
	win._inventory["in_match"] = true
	win._inventory["available_stat_points"] = 3
	win._inventory["allocated"] = {"strength": 2}
	win.in_live_room = false
	win._render_inventory()
	var locked: Array = win.find_children("*", "Button", true, false)
	var by_text := func(t: String) -> Array: return locked.filter(func(b: Button) -> bool: return b.text == t)
	_assert(_label_text(win).contains("changes reach your hero in the world"), "A hero in a match is told town changes reach the room")
	_assert(not by_text.call("Unequip")[0].disabled and not by_text.call("Bank")[0].disabled, "Gear and bank stay usable mid-match (live town)")
	_assert(by_text.call("+STR")[0].disabled, "Points are spent from inside the match room, not over HTTP")
	_assert(not locked.any(func(b: Button) -> bool: return b.text.begins_with("Reset")), "No respec mid-match")
	win.in_live_room = true
	win.live_points = {"stat_points": 8, "allocated": {"strength": 2}}
	win._render_inventory()
	_assert(_label_text(win).contains("8 stat points"), "Inside the match room the room's budget is shown")
	var sent: Array = []
	win.live_points_requested.connect(func(points: Dictionary) -> void: sent.append(points))
	for b in win.find_children("*", "Button", true, false):
		if b.text == "+INT":
			_assert(not b.disabled, "+INT is live inside the match room")
			b.pressed.emit()
	_assert(sent == [{"intelligence": 1}], "Mid-match points go to the room, not to Layer 1 (%s)" % [sent])
	win.in_live_room = false
	win.live_points = {}
	win._inventory.erase("in_match")

	# Every staffed counter reuses the same page as the character window.
	var stops := {"quests": win._quest_tab, "merchant": win._shop_tab, "bank": win._inv_tab,
			"orders": win._craft_tab, "professions": win._prof_tab}
	for service in stops:
		win.hide()
		win.open_service(service)
		_assert(win.visible and win._tabs.get_current_tab_control() == stops[service],
				"The %s counter opens its character tab" % service)
	win.hide()
	win.open_service("training")
	_assert(not win.visible, "The training yard leaves the player in the world")
	win._run_inventory = true
	win.open_service("bank")
	_assert(not win.visible, "A private inventory cannot open a saved bank")
	win._run_inventory = false

	# Crafting with one's own materials: Craft only for known professions, disabled below the level.
	var brew := {"id": "brew_minor_healing_draught", "profession": "alchemist", "required_profession_level": 1, "output_name": "Minor Healing Draught", "output_quantity": 3,
		"ingredients": [{"item_template_id": "mat_living_bark", "quantity": 2}], "ingredient_names": ["Living Bark"]}
	var elixir := brew.duplicate(true)
	elixir["required_profession_level"] = 10
	var forge := brew.duplicate(true)
	forge["profession"] = "blacksmith"
	var can_brew := win._recipe_row("char-1", brew, {"alchemist": 3})
	var too_low := win._recipe_row("char-1", elixir, {"alchemist": 3})
	var not_mine := win._recipe_row("char-1", forge, {"alchemist": 3})
	_assert(_button_texts(can_brew).has("Craft") and _label_text(can_brew).contains("Minor Healing Draught ×3"), "Known recipes offer Craft and show the output count")
	var low_btn: Button = too_low.find_children("*", "Button", true, false)[0]
	_assert(low_btn.disabled and low_btn.tooltip_text.contains("level 10"), "Craft is disabled below the recipe's profession level")
	_assert(_button_texts(not_mine).is_empty(), "Other professions' recipes have no Craft button")
	for row in [can_brew, too_low, not_mine]:
		row.free()

	# Merchant: stock priced by the server, Buy disabled when the purse is short, sellable stacks listed.
	bark["sell_value_gold"] = 2
	var quest_letter := {"id": "item-3", "template_id": "q_letter", "quantity": 1, "sell_value_gold": null, "template": {"display_name": "Sealed Letter", "rarity": "common", "kind": "quest_item"}}
	win._inventory["backpack"] = [bark, quest_letter]
	win._stock = [{"item_template_id": "draught_minor_healing", "price_gold": 12, "template": {"display_name": "Minor Healing Draught", "rarity": "common", "kind": "consumable"}}]
	win._render_merchant_rows("char-1")
	var shop_text := _label_text(win._shop_tab)
	var shop_buttons := _button_texts(win._shop_tab)
	_assert(shop_text.contains("you have 42 g") and shop_text.contains("Minor Healing Draught") and shop_text.contains("12 g"), "Merchant lists its stock and the hero's gold")
	_assert(shop_buttons.has("Buy 1") and shop_buttons.has("Sell 1 (2 g)") and shop_buttons.has("Sell all (10 g)"), "Merchant offers Buy and Sell buttons (%s)" % str(shop_buttons))
	_assert(not shop_text.contains("Sealed Letter"), "Items the merchant refuses are not offered for sale")
	var buy_five: Button = null
	for btn in win._shop_tab.find_children("*", "Button", true, false):
		if (btn as Button).text == "Buy 5":
			buy_five = btn
	_assert(buy_five != null and buy_five.disabled, "Buying more than the purse covers is disabled")
	win.free()
	api.free()


func _button_texts(node: Node) -> Array:
	var out := []
	for child in node.find_children("*", "Button", true, false):
		out.append((child as Button).text)
	return out


func _label_text(node: Node) -> String:
	var parts: PackedStringArray = []
	for child in node.find_children("*", "Label", true, false):
		parts.append((child as Label).text)
	return "\n".join(parts)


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
	if str(state["welcome"].get("zone_id", "")) == "ashen_road":
		var ranks := {}
		for ent in state["welcome"].get("entities", []):
			if str(ent.get("kind", "")) == "enemy" and CharacterRig.has_rig(str(ent.get("visual_rig_id", ""))):
				ranks[str(ent.get("rank", ""))] = true
		_assert(ranks.has("normal") and ranks.has("elite") and ranks.has("boss"), "Live %s WS Ashen Road sends normal, elite and boss monsters with client rigs" % label)
		var obstacles: Array = state["welcome"].get("obstacles", [])
		_assert(obstacles.size() >= 20 and obstacles.any(func(o): return o["kind"] == "standing_stone"), "Live %s WS Ashen Road Welcome carries the server's obstacles (%d)" % [label, obstacles.size()])

	ws.disconnect_transport()
	ws.free()


## Walks to the Ashen Road stone, travels to town, then walks to the town stone and travels back
## (so the shared sandbox room ends where it started).
func _test_live_waypoint_travel(url: String) -> void:
	var ws := WebSocketTransport.new()
	root.add_child(ws)
	var state := {"welcomes": [], "travelled": [], "error": "", "me": 0}
	ws.welcome_received.connect(func(w: Dictionary) -> void:
		state["welcomes"].append(w)
		state["me"] = int(w.get("your_entity_id", 0))
		var stone: Dictionary = w.get("waypoint", {})
		if not stone.is_empty():
			ws.send_intent(Protocol.intent_move_to(stone["pos"]))
	)
	ws.snapshot_received.connect(func(s: Dictionary) -> void:
		for ev in s.get("events", []):
			if str(ev.get("type", "")) == "zone_travelled":
				state["travelled"].append(str(ev.get("zone_id", "")))
	)
	ws.server_error_received.connect(func(code: String, msg: String) -> void:
		state["error"] = "%s: %s" % [code, msg]
	)
	ws.connect_to_endpoint(url, GameTransport.WireFormat.JSON, {"display_name": "GodotTraveller", "class_id": "assassin", "level": 5})

	var plan := ["sanctuary_town", "ashen_road"]
	var welcome_at := -1
	var start_ms := Time.get_ticks_msec()
	while Time.get_ticks_msec() - start_ms < 14000 and str(state["error"]).is_empty():
		ws._process(0.016)
		var seen: int = state["welcomes"].size()
		if seen > plan.size():
			break
		if seen > 0 and welcome_at != seen:
			welcome_at = seen
			start_ms = Time.get_ticks_msec() if seen > 1 else start_ms
			var walk_ms := Time.get_ticks_msec()
			# Give the hero time to walk to the stone, then ask the server to travel.
			while Time.get_ticks_msec() - walk_ms < 2600:
				ws._process(0.016)
				OS.delay_msec(16)
			ws.send_intent(Protocol.intent_travel_waypoint(plan[seen - 1]))
		OS.delay_msec(16)

	var zones: Array = []
	for w in state["welcomes"]:
		zones.append(str(w.get("zone_id", "")))
	_assert(str(state["error"]).is_empty(), "Live waypoint travel had no errors (%s)" % str(state["error"]))
	_assert(zones == ["ashen_road", "sanctuary_town", "ashen_road"], "Live waypoint travel re-sends Welcome per zone (got %s)" % str(zones))
	_assert(not state["welcomes"].is_empty() and not state["welcomes"][0].get("waypoint", {}).is_empty(), "Live Welcome carries the waypoint stone")
	_assert(state["travelled"].has("sanctuary_town"), "Live snapshots announce zone_travelled")
	ws.disconnect_transport()
	ws.free()


## Sandbox level-50 hero: Ashen Road -> Sunken Temple -> Titan Sanctum by road, then wakes the Titan
## at its altar (sandbox heroes need no stone).
func _test_live_titan_awakening(url: String) -> void:
	var ws := WebSocketTransport.new()
	root.add_child(ws)
	var state := {"welcomes": [], "awakened": {}, "boss_spawned": false, "error": ""}
	ws.welcome_received.connect(func(w: Dictionary) -> void:
		state["welcomes"].append(w)
		var stone: Dictionary = w.get("waypoint", {})
		if not w.get("altars", []).is_empty():
			ws.send_intent(Protocol.intent_move_to(w["altars"][0]["pos"] + Vector3(0.0, 0.0, 1.5)))
		elif not stone.is_empty():
			ws.send_intent(Protocol.intent_move_to(stone["pos"]))
	)
	ws.entity_spawned.connect(func(d: Dictionary) -> void:
		if str(d.get("rank", "")) == "boss":
			state["boss_spawned"] = true
	)
	ws.snapshot_received.connect(func(s: Dictionary) -> void:
		for ev in s.get("events", []):
			if str(ev.get("type", "")) == "titan_awakened":
				state["awakened"] = ev
	)
	ws.server_error_received.connect(func(code: String, msg: String) -> void:
		state["error"] = "%s: %s" % [code, msg]
	)
	ws.connect_to_endpoint(url, GameTransport.WireFormat.JSON, {"display_name": "GodotTitanTest", "class_id": "spartan_warlord", "level": 50})

	var plan := ["cinderwood", "sunken_temple", "titan_sanctum"]
	var handled := 0
	var start_ms := Time.get_ticks_msec()
	while Time.get_ticks_msec() - start_ms < 32000 and str(state["error"]).is_empty() and state["awakened"].is_empty():
		ws._process(0.016)
		var seen: int = state["welcomes"].size()
		if seen > handled:
			handled = seen
			var walk_ms := Time.get_ticks_msec()
			while Time.get_ticks_msec() - walk_ms < 3200:
				ws._process(0.016)
				OS.delay_msec(16)
			if seen <= plan.size():
				ws.send_intent(Protocol.intent_travel_waypoint(plan[seen - 1]))
			else:
				var altar: Dictionary = state["welcomes"][seen - 1].get("altars", [{}])[0]
				ws.send_intent(Protocol.intent_awaken_titan(str(altar.get("boss_id", ""))))
		OS.delay_msec(16)
	var settle_ms := Time.get_ticks_msec()
	while Time.get_ticks_msec() - settle_ms < 500:
		ws._process(0.016)
		OS.delay_msec(16)

	var zones: Array = []
	for w in state["welcomes"]:
		zones.append(str(w.get("zone_id", "")))
	_assert(str(state["error"]).is_empty(), "Live Titan run had no errors (%s)" % str(state["error"]))
	_assert(zones == ["ashen_road", "cinderwood", "sunken_temple", "titan_sanctum"], "A sandbox hero reaches the Titan Sanctum by road (got %s, %.1fs)" % [str(zones), (Time.get_ticks_msec() - start_ms) / 1000.0])
	var altars: Array = state["welcomes"][-1].get("altars", []) if not state["welcomes"].is_empty() else []
	_assert(altars.size() == 1 and altars[0]["ready"] and altars[0]["stones_carried"] == -1, "Live Welcome carries the dormant Titan's altar (sandbox: no stone count)")
	_assert(not state["awakened"].is_empty() and not bool(state["awakened"].get("stone_consumed", true)), "Using the altar awakens the Titan without consuming a stone in the sandbox")
	_assert(bool(state["boss_spawned"]), "The awakened Titan spawns as a boss entity")
	ws.disconnect_transport()
	ws.free()


## Sandbox Warlord (rage starts empty, unlimited belt): a healing draught at full HP is refused,
## a restoration draught restores rage and starts the shared potion cooldown, a second drink is refused.
func _test_live_potion_belt(url: String) -> void:
	var ws := WebSocketTransport.new()
	root.add_child(ws)
	var state := {"belt": [], "used": [], "errors": [], "cooldowns": {}, "me": 0}
	ws.welcome_received.connect(func(w: Dictionary) -> void:
		state["me"] = int(w.get("your_entity_id", 0))
		for ent in w.get("entities", []):
			if int(ent.get("id", 0)) == int(state["me"]):
				state["belt"] = ent.get("consumables", [])
	)
	ws.snapshot_received.connect(func(s: Dictionary) -> void:
		for ent in s.get("entities", []):
			if int(ent.get("id", 0)) == int(state["me"]):
				var groups: Dictionary = ent.get("consumable_cooldowns", {})
				for group in groups:
					state["cooldowns"][str(group)] = float(groups[group])
		for ev in s.get("events", []):
			if str(ev.get("type", "")) == "consumable_used" and int(ev.get("entity", 0)) == int(state["me"]):
				state["used"].append(ev)
	)
	ws.server_error_received.connect(func(code: String, _msg: String) -> void:
		state["errors"].append(code)
	)
	ws.connect_to_endpoint(url, GameTransport.WireFormat.JSON, {"display_name": "GodotDrinker", "class_id": "spartan_warlord", "level": 20})

	var step := 0
	var step_ms := Time.get_ticks_msec()
	var start_ms := Time.get_ticks_msec()
	while Time.get_ticks_msec() - start_ms < 8000 and step < 4:
		ws._process(0.016)
		if int(state["me"]) != 0 and Time.get_ticks_msec() - step_ms > 400:
			step_ms = Time.get_ticks_msec()
			match step:
				0: ws.send_intent(Protocol.intent_use_consumable("draught_minor_healing"))
				1: ws.send_intent(Protocol.intent_use_consumable("draught_restoration"))
				2: ws.send_intent(Protocol.intent_use_consumable("draught_restoration"))
			step += 1
		OS.delay_msec(16)

	var ids: Array = []
	for slot in state["belt"]:
		ids.append(str(slot.get("item_template_id", "")))
	_assert(ids.has("draught_minor_healing") and ids.has("draught_restoration"), "Live Welcome gives a sandbox hero the potion belt (%s)" % str(ids))
	_assert(state["errors"].size() >= 1 and state["errors"][0] == "consumable_no_effect", "Live server refuses a healing draught at full health (%s)" % str(state["errors"]))
	_assert(state["used"].size() == 1 and float(state["used"][0].get("resource_restored", 0.0)) > 0.0, "Live restoration draught restores rage (%s)" % str(state["used"]))
	_assert(state["errors"].has("consumable_on_cooldown"), "Live second drink hits the shared potion cooldown (%s)" % str(state["errors"]))
	_assert(float(state["cooldowns"].get("potion", 0.0)) > 0.0, "Live snapshots carry the potion group cooldown")
	ws.disconnect_transport()
	ws.free()
