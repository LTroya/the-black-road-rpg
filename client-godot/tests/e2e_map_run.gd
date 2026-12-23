extends SceneTree
## Bake client data and start Layer 2, then run with:
## godot --headless --path client-godot --script res://tests/e2e_map_run.gd -- --map=ashen-road --class=archer --level=9 --ws=...

var client: MainClient
var passed := 0
var failed := 0


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if ok:
		print("[PASS] ", label)
		passed += 1
	else:
		push_error("[FAIL] " + label)
		failed += 1


func _until(condition: Callable, label: String, timeout_ms := 8000) -> bool:
	var deadline := Time.get_ticks_msec() + timeout_ms
	while not condition.call() and Time.get_ticks_msec() < deadline:
		await process_frame
	var ok := bool(condition.call())
	_check(ok, label)
	return ok


func _press(key: Key) -> void:
	var event := InputEventKey.new()
	event.keycode = key
	event.pressed = true
	client._unhandled_key_input(event)


func _run() -> void:
	if MainClient._get_cli_arg_value("--map=") != "ashen-road" or MainClient._get_cli_arg_value("--ws=").is_empty():
		push_error("Pass --map=ashen-road --class=archer --level=9 --ws=<game server>")
		quit(2)
		return
	client = load("res://scenes/main.tscn").instantiate()
	root.add_child(client)
	if await _until(func(): return client._last_tick > 0, "Received the private room's first snapshot"):
		await _test_run()
	client._disconnect_active()
	client.queue_free()
	await process_frame
	await process_frame
	print("=== Map run: %d passed, %d failed ===" % [passed, failed])
	quit(1 if failed else 0)


func _test_run() -> void:
	var world := client.zone_manager
	var hud := client.hud
	var hero_id := client._local_entity_id
	var hero: Dictionary = client._descriptors[hero_id]
	var requested := MainClient._get_cli_arg_value("--class=")
	var choice := PlaygroundHUD.find_hero(PlaygroundHUD.read_catalog().roster, requested)
	_check(client.playground == null and client._online_join.is_empty(), "Ordinary combat without an account")
	_check(world.current_zone_id == "ashen_road" and world.obstacles.size() == 370 and world.half_extent == 80.0, "Real valley and scenery")
	_check(hero.class_id == choice.id and hero.display_name == choice.label, "Gallery choice reached the server")
	_check(hero.level == MainClient._get_cli_arg_value("--level=").to_int(), "Starting level from the map picker")
	_check(not hud._desktop_rows.is_visible_in_tree(), "Private runs hide connection settings")
	_check(client._zone_boss() == null, "No distant boss bar over the crossroads")
	var rigs := {}
	for ent in client._entities.values():
		var rig: String = ent.visual_rig_id
		if ent.is_hostile():
			rigs[rig] = rigs.get(rig, 0) + 1
	_check(rigs == {"rig_cap_stalker": 43, "rig_gillblade": 6, "rig_cathedral_morel": 1}, "All camps and the golem")
	var shown := 0
	for button in hud._ability_buttons.values():
		if button.visible:
			shown += 1
			_check(button.icon != null and button.tooltip_text.contains("cooldown"), "Illustrated skill with timings")
	_check(shown == hero.abilities.size(), "Only equipped skills appear")
	_press(KEY_L)
	_check(not client.online_panel.visible, "Account controls stay closed")
	_press(KEY_I)
	_check(client.character_window.visible and client.character_window.sandbox_mode, "Run inventory opens")
	_check(client.character_window._tabs.is_tab_hidden(4), "Saved quests are kept out of the temporary inventory")
	_press(KEY_ESCAPE)
	_press(KEY_M)
	var chart := world.map_texture
	_check(hud.is_full_map_visible() and chart != null and hud._full_map.chart == chart, "M opens the valley chart")
	_press(KEY_ESCAPE)
	for destination in ["sanctuary_town", "ashen_road", "cinderwood", "ashen_road"]:
		_press(KEY_T)
		if not await _until(func(): return client.travel_menu.visible, "T opens waypoint travel"):
			return
		_check(client.travel_menu.get_destination_ids().has(destination), "Found road to " + destination)
		client.travel_menu.travel_requested.emit(destination)
		if not await _until(func(): return world.current_zone_id == destination, "Travelled to " + destination):
			return
		_check(client._local_entity_id == hero_id, "Travel kept the same hero")
		if not await _until(func(): return hud.get_minimap().chart == world.map_texture, "Minimap follows the zone"):
			return
		if destination == "sanctuary_town":
			await _test_outpost()
		else:
			_check(world.sites.is_empty() and hud._full_map.sites.is_empty(), "Town services stay behind")
	_check(world.map_texture == chart and hud._full_map.chart == chart, "Returning restored the chart")
	_press(KEY_M)
	var order := InputEventMouseButton.new()
	order.button_index = MOUSE_BUTTON_RIGHT
	order.pressed = true
	order.position = hud._full_map.to_map(Vector3(0, 0, 58))
	hud._full_map._gui_input(order)
	_check(not hud.is_full_map_visible(), "Choosing the choir floor closes the map")
	if not await _until(func(): return client._zone_boss() != null, "Boss bar appears on approach", 20000):
		return
	var boss := client._zone_boss()
	_check(boss.visual_rig_id == "rig_cathedral_morel" and boss.max_hp == 1800.0, "Solo encounter with the live rig")
	client._on_attack_entity_requested(boss.entity_id)
	await _until(func(): return client.vfx_root.get_children().any(func(v): return v is TelegraphRing and v.is_visible_in_tree()), "Ground Slam warning at the choir floor", 14000)
	await _until(func(): return boss.hp < boss.max_hp, "The hero lands a server-confirmed attack")


func _test_outpost() -> void:
	var world := client.zone_manager
	var hud := client.hud
	var map := hud._full_map
	_check(world.half_extent == 24.0 and map.sites.size() == 6, "Town chart matches its six stops")
	var dummy: WorldEntity
	for ent: WorldEntity in client._entities.values():
		if ent.visual_role == WorldEntity.VisualRole.DUMMY:
			dummy = ent
	_check(dummy != null, "The training dummy is present")
	if dummy == null:
		return
	for service in ["training", "merchant"]:
		var slot := map.sites.find_custom(func(site): return site.service == service)
		if slot < 0:
			_check(false, "Missing service " + service)
			return
		_press(KEY_M)
		var order := InputEventMouseButton.new()
		order.button_index = MOUSE_BUTTON_LEFT
		order.pressed = true
		order.position = map._site_row(slot).get_center()
		map._gui_input(order)
		if not await _until(func(): return hud._site_prompt.visible and client._current_site().get("service") == service, "Walked to " + service):
			return
		_press(KEY_F)
		if service == "training":
			if not await _until(func(): return dummy.hp < dummy.max_hp, "F lands a hit on the training dummy"):
				return
			var hero: WorldEntity = client._entities[client._local_entity_id]
			_check(hero.position.distance_to(dummy.position) > 1.6, "The hero stands beside the target")
		else:
			_check(hud.get_announcement_text() == map.sites[slot].display_name and not client.character_window.visible,
					"Guest can inspect the market without opening account tabs")
