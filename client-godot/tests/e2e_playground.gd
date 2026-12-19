extends SceneTree
## Run against a game server after baking the client data. No account or lobby needed.
## godot --headless --path client-godot --script res://tests/e2e_playground.gd -- --playground --ws=ws://127.0.0.1:8100/ws

var client: MainClient
var ui: PlaygroundHUD
var passed := 0
var failed := 0


func _initialize() -> void:
	_run.call_deferred()


func _check(ok: bool, label: String) -> void:
	if ok:
		passed += 1
		print("[PASS] ", label)
	else:
		failed += 1
		push_error("[FAIL] " + label)


func _until(condition: Callable, label: String, timeout_ms := 5000) -> bool:
	var until := Time.get_ticks_msec() + timeout_ms
	while not condition.call() and Time.get_ticks_msec() < until:
		await process_frame
	var ok := bool(condition.call())
	_check(ok, label)
	return ok


func _hero() -> WorldEntity:
	return client._entities[client._local_entity_id]


func _press(key: Key) -> void:
	var event := InputEventKey.new()
	event.pressed = true
	event.keycode = key
	client._unhandled_key_input(event)


func _run() -> void:
	if not OS.get_cmdline_user_args().has("--playground") or not FileAccess.file_exists(PlaygroundHUD.DATA):
		push_error("Run scripts/bake-client-data.py and pass -- --playground --ws=<game server>")
		quit(2)
		return
	client = load("res://scenes/main.tscn").instantiate()
	root.add_child(client)
	ui = client.playground
	if await _until(func(): return ui != null and ui.ready_to_play, "Joined a private room", 10000):
		await _test_controls()
	client._disconnect_active()
	client.queue_free()
	await process_frame
	print("=== Playground: %d passed, %d failed ===" % [passed, failed])
	quit(0 if failed == 0 else 1)


func _test_controls() -> void:
	_check(client.zone_manager.current_zone_id == "playground", "Practice court loaded")
	_check(ui.roster.size() == 6 and ui.spells.size() == 24, "Full roster and active skills are baked")
	_press(KEY_C)
	_check(not client.hud.visible and not _hero()._overhead_root.visible, "Clean view hides the HUD and names")
	_press(KEY_ESCAPE)
	_check(client.hud.visible and _hero()._overhead_root.visible, "Escape restores controls")

	for entry in ui.roster:
		var previous := client._selected_entity_id
		ui._hero_buttons[entry.id].pressed.emit()
		if not await _until(func(): return ui.current_class == entry.id and client._selected_entity_id != previous, "Selected " + str(entry.label)):
			return
		_check(_hero().has_rig() and _hero().abilities.size() == 4, "Rig and hotbar for " + str(entry.label))
		_check(ui.encounter == ("allies" if entry.role == "healer" else "targets"), "Suitable practice targets")
		for ability in _hero().abilities:
			var button: Button = ui._skill_buttons[ability.slot]
			var before := ui._cast_count
			_check(button.visible and button.icon != null and button.tooltip_text.contains(ability.display_name), "Icon and description for " + str(ability.display_name))
			button.pressed.emit()
			if not await _until(func(): return ui._cast_count > before, "Resolved " + str(ability.display_name)):
				print(ui._notice.text)
				return
			_check(client.vfx_root.get_children().any(func(v): return v is AbilityVfx and v.visible), "Visible skill effect")
		if entry.role == "healer":
			_check(ui._healing > 0 and client._practice_target(true) == null, "Healed and revived the patients")
		else:
			_check(ui._damage > 0, "Damage counted in this encounter")
		_check(_hero().cooldowns.is_empty(), "Free casts have no cooldown")

	ui._level.value = 15
	if not await _until(func(): return ui.level == 15, "Changing level restarts the fight"):
		return
	_check(ui._damage == 0.0 and ui._cast_count == 0, "Changing level clears totals")
	ui._rules.button_pressed = false
	ui._rules.pressed.emit()
	ui._effects.button_pressed = false
	ui._skill_buttons.q.pressed.emit()
	if not await _until(func(): return ui._cast_count == 1 and _hero().cooldowns.has("q"), "Normal cooldown with effects muted"):
		return
	_check(client.vfx_root.get_child_count() == 0, "No spell effects when muted")
	_press(KEY_H)
	await _until(func(): return _hero().cooldowns.is_empty() and _hero().resource == _hero().max_resource, "Refill restores cooldowns and resources")

	ui._mode_buttons.boss.pressed.emit()
	if not await _until(func(): return ui.encounter == "boss" and client._zone_boss() != null, "Boss fight"):
		return
	_check(not ui.free_cast and ui._phases.get_child_count() == 3, "Boss has normal costs and three practice phases")
	ui._protection.button_pressed = true
	ui._protection.pressed.emit()
	ui._phases.get_child(2).pressed.emit()
	if not await _until(func(): return ui.start_phase == 3 and client._entities.size() > 2, "Final phase summons adds"):
		return
	_check(ui.death_protection and not ui.effects_enabled, "Rule and VFX choices retained")
	await _until(func(): return client.vfx_root.get_children().any(func(v): return v is TelegraphRing), "Warning circles survive muted spell effects", 12000)
	var old_id := client._selected_entity_id
	_press(KEY_F)
	await _until(func(): return client._selected_entity_id != old_id and ui.start_phase == 3, "Reset repeats the chosen phase")
	_check(client.vfx_root.get_child_count() == 0, "Reset clears the previous telegraph")
