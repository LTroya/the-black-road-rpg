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


func _press(key: Key, shift := false) -> void:
	var event := InputEventKey.new()
	event.pressed = true
	event.shift_pressed = shift
	event.keycode = key
	client._unhandled_key_input(event)


func _run() -> void:
	if not OS.get_cmdline_user_args().has("--playground") or not FileAccess.file_exists(PlaygroundHUD.DATA):
		push_error("Run scripts/bake-client-data.py and pass -- --playground --ws=<game server>")
		quit(2)
		return
	var format_arg := MainClient._get_cli_arg_value("--format=").to_lower()
	if format_arg not in ["", "json", "msgpack"]:
		push_error("Expected --format=json or --format=msgpack")
		quit(2)
		return
	var wire := GameTransport.WireFormat.MSGPACK if format_arg == "msgpack" else GameTransport.WireFormat.JSON
	client = load("res://scenes/main.tscn").instantiate()
	# Playground connects using the HUD's format selector. Set it after the HUD
	# builds its controls and before the parent opens the practice connection.
	var hud: GameHUD = client.get_node("HUD")
	hud.ready.connect(func(): hud._format_select.select(hud._format_select.get_item_index(wire)), CONNECT_ONE_SHOT)
	root.add_child(client)
	ui = client.playground
	if await _until(func(): return ui != null and ui.ready_to_play, "Joined a private room", 10000):
		_check(client.ws_transport._wire_format == wire, "Practice joined via " + client.ws_transport.get_transport_label())
		await _test_controls()
	client._disconnect_active()
	client.queue_free()
	await process_frame
	print("=== Playground: %d passed, %d failed ===" % [passed, failed])
	quit(0 if failed == 0 else 1)


func _test_controls() -> void:
	_check(client.zone_manager.current_zone_id == "playground", "Practice court loaded")
	_check(ui.roster.size() == 6 and ui.spells.size() == 24, "Full roster and active skills are baked")
	var target: WorldEntity = client._entities[client._selected_entity_id]
	_check(ui.rings_enabled and _hero()._selection_ring.visible and target._selection_ring.visible,
		"The hero and selected target start with their rings")
	_press(KEY_C, true)
	_check(not ui.rings_enabled and not _hero()._selection_ring.visible and not target._selection_ring.visible \
		and _hero()._hp_fill_mesh.is_visible_in_tree() and target._hp_fill_mesh.is_visible_in_tree() \
		and client.hud.visible and ui._skill_buttons.q.is_visible_in_tree() and ui.effects_enabled,
		"Shift+C hides rings while keeping health bars, skills and effects")
	_press(KEY_C)
	_check(not client.hud.visible and not _hero()._overhead_root.visible, "Clean view hides the HUD and names")
	_press(KEY_ESCAPE)
	_check(client.hud.visible and _hero()._overhead_root.visible and not _hero()._selection_ring.visible,
		"Escape restores controls and keeps rings hidden")
	ui._rings.button_pressed = true
	_check(_hero()._selection_ring.visible and target._selection_ring.visible and client._selected_entity_id == target.entity_id,
		"The Rings button restores highlights without changing the target")
	ui._rings.button_pressed = false

	_press(KEY_V)
	_check(ui.evolved and _hero()._rig.rig_id.ends_with("_evolution"), "V switches forms")
	ui._base_form.pressed.emit()
	_check(not ui.evolved and _hero()._rig.rig_id == _hero().visual_rig_id, "The Hero button restores the base model")
	for evolved in [false, true]:
		if evolved:
			ui._evolved_form.pressed.emit()
		for entry in ui.roster:
			var previous := client._selected_entity_id
			ui._hero_buttons[entry.id].pressed.emit()
			if not await _until(func(): return ui.current_class == entry.id and client._selected_entity_id != previous, "Selected " + str(entry.label)):
				return
			_check(_hero().has_rig() and _hero().abilities.size() == 4, "Rig and hotbar for " + str(entry.label))
			var name := str(entry.evolution_name if evolved else entry.hero_name)
			var active_id := _hero().visual_rig_id + ("_evolution" if evolved else "")
			_check(ui.evolved == evolved and _hero()._rig.rig_id == active_id and ui._name.text.begins_with(name) \
				and _hero()._name_label.text == name, "Model and both names for " + name)
			_check(ui._base_form.icon != null and ui._evolved_form.icon != null and ui._forms.visible, "Both form portraits are available")
			_check(ui.encounter == ("allies" if entry.role == "healer" else "targets"), "Suitable practice targets")
			if ui.encounter == "allies":
				var fallen := client._practice_target(true)
				_check(fallen != null and (fallen.get_node("ClickBody").collision_layer & InputController.ENTITY_COLLISION_MASK) != 0,
					"Fallen allies can still be selected for resurrection")
			var clips := _hero()._rig.clips()
			if clips.has("Attack_Offhand") or clips.has("Attack_Rising"):
				var sequence := ["Attack_Thrust", "Attack_Rising", "Attack_Slash"] if clips.has("Attack_Rising") \
					else ["Attack_Thrust", "Attack_Offhand", "Attack_Slash"]
				if not await _test_melee_rotation(sequence):
					return
			for ability in _hero().abilities:
				var button: Button = ui._skill_buttons[ability.slot]
				var before := ui._cast_count
				_check(button.visible and button.icon != null and button.tooltip_text.contains(ability.display_name), "Icon and description for " + str(ability.display_name))
				button.pressed.emit()
				if not await _until(func(): return ui._cast_count > before, "Resolved " + str(ability.display_name)):
					print(ui._notice.text)
					return
				_check(_hero()._rig.current_clip() == _hero()._rig.cast_clip_for(ability.ability_id), "Matching clip for " + name + " " + str(ability.slot))
				var art := client.vfx_root.get_children().filter(func(v):
					return v is AbilityVfx and v.visible and v.name == "Vfx_" + str(ability.vfx_id))
				_check(art.size() == 1 and art[0].get_children().any(func(part):
					return part is MeshInstance3D and part.material_override is ShaderMaterial and part.is_visible_in_tree()),
					"Matching effect on " + name + " " + str(ability.display_name))
				if ability.get("vfx_id") == "vfx_sanctuary_mark" and not art.is_empty():
					_check(art[0].get_child_count() == 5 and art[0].has_node("Art_hit") and art[0].has_node("Art_ally") \
						and ui._damage > 0 and ui._healing > 0, "Field, dummy hit and three living allies on the same pulse")
				if ability.get("vfx_id") == "vfx_shadow_dance":
					_test_shadow_dance_rings(name)
			if entry.role == "healer":
				_check(ui._healing > 0 and ui._damage > 0 and client._practice_target(true) == null,
					"Healed and revived the patients while hitting the dummy")
				client._on_select_entity_requested(_hero().entity_id)
				var count := ui._cast_count
				ui._skill_buttons.w.pressed.emit()
				if not await _until(func(): return ui._cast_count > count, "Mend with the caster selected"):
					return
				var lift := client.vfx_root.get_node_or_null("Vfx_vfx_holy_mend/Art_point") as Node3D
				_check(lift != null and lift.global_position.distance_to(_hero().global_position) < 0.05,
					"Clicking Holy Mend respects an explicit self target even with patients nearby")
			else:
				_check(ui._damage > 0, "Damage counted in this encounter")
			_check(_hero().cooldowns.is_empty(), "Free casts have no cooldown")

	ui._level.value = 15
	if not await _until(func(): return ui.level == 15, "Changing level restarts the fight"):
		return
	_check(ui.evolved and _hero()._rig.rig_id.ends_with("_evolution"), "Level changes retain the evolution preview")
	_check(ui._damage == 0.0 and ui._cast_count == 0, "Changing level clears totals")
	ui._rules.button_pressed = false
	ui._rules.pressed.emit()
	ui._effects.button_pressed = false
	ui._skill_buttons.q.pressed.emit()
	if not await _until(func(): return ui._cast_count == 1 and _hero().cooldowns.has("q"), "Normal cooldown with effects muted"):
		return
	_check(client.vfx_root.get_child_count() == 0, "No spell effects when muted")
	var same := _hero()
	var damage := ui._damage
	var resource := same.resource
	_press(KEY_V)
	_check(not ui.evolved and _hero() == same and same.cooldowns.has("q") and same.resource == resource \
		and ui._damage == damage and ui._cast_count == 1, "Changing form preserves the hero, costs, cooldowns and totals")
	_press(KEY_H)
	await _until(func(): return _hero().cooldowns.is_empty() and _hero().resource == _hero().max_resource, "Refill restores cooldowns and resources")

	# Even with spell effects hidden, a ranged strike needs its release and flight time.
	var old_instance := same.get_instance_id()
	_press(KEY_F)
	if not await _until(func(): return _hero().get_instance_id() != old_instance, "Fresh practice targets"):
		return
	client._on_attack_entity_requested(client._selected_entity_id)
	if not await _until(func(): return _hero()._rig.current_clip() == "Attack_Cast", "Ranged attack wind-up"):
		return
	_check(ui._damage == 0, "A muted bolt has no early hit")
	_press(KEY_V)
	_check(ui.evolved and ui._damage == 0, "Switching form keeps the bolt pending")
	if not await _until(func(): return ui._damage > 0.0, "Muted projectile still lands"):
		return
	client._on_stop_requested()
	_check(client.vfx_root.get_child_count() == 0, "Muted flight creates no visible bolt")

	ui._mode_buttons.boss.pressed.emit()
	if not await _until(func(): return ui.encounter == "boss" and client._zone_boss() != null, "Boss fight"):
		return
	var boss := client._zone_boss()
	_check(boss.has_rig() and boss._rig.rig_id == "rig_cathedral_morel", "Mossback uses the Cathedral Morel rig")
	_check(not ui.free_cast and ui._phases.get_child_count() == 3, "Boss has normal costs and three practice phases")
	ui._protection.button_pressed = true
	ui._protection.pressed.emit()
	ui._phases.get_child(2).pressed.emit()
	if not await _until(func(): return ui.start_phase == 3 and client._entities.size() > 2, "Final phase summons adds"):
		return
	_check(client._entities.values().any(func(e): return e.rank == "elite" and e.has_rig() and e._rig.rig_id == "rig_gillblade"),
		"Earthshatter summons a Gillblade")
	_check(ui.death_protection and not ui.effects_enabled, "Rule and VFX choices retained")
	_check(not ui.rings_enabled and client._entities.values().all(func(e): return not e.show_selection_ring and not e._selection_ring.visible),
		"Rings stay off through hero swaps, resets, boss phases and newly summoned enemies")
	await _until(func(): return client.vfx_root.get_children().any(func(v): return v is TelegraphRing and v.is_visible_in_tree()),
		"Boss warnings remain visible with rings and spell effects off", 12000)
	var old_id := client._selected_entity_id
	_press(KEY_F)
	await _until(func(): return client._selected_entity_id != old_id and ui.start_phase == 3, "Reset repeats the chosen phase")
	_check(client.vfx_root.get_child_count() == 0, "Reset clears the previous telegraph")
	await _test_defeated_target()


func _test_defeated_target() -> void:
	ui._level.value = 100
	if not await _until(func(): return ui.level == 100 and client._zone_boss() != null, "Restarted the final phase at max level"):
		return
	var boss := client._zone_boss()
	var id := boss.entity_id
	client._on_attack_entity_requested(id)
	if not await _until(func(): return boss.hp <= 0.0, "Confirmed the finishing attack", 12000):
		return
	var cursor := client.iso_camera.get_camera().unproject_position(boss.get_node("ClickBody/ClickShape").global_position)
	_check(client.input_controller._raycast_entity(cursor) != id, "A defeated boss stops intercepting clicks immediately")
	if not await _until(func(): return ui._finished == "Victory", "Victory follows the final hit"):
		return
	var victory := ui._notice.text
	# Emulate a click sent before the client received the lethal snapshot.
	var errors: Array = []
	client.ws_transport.server_error_received.connect(func(code, _message): errors.append(code), CONNECT_ONE_SHOT)
	client.ws_transport.send_intent(Protocol.intent_attack_entity(id))
	if await _until(func(): return errors.has("invalid_attack_target"), "The server rejects an attack that arrived too late"):
		_check(ui._notice.text == victory and victory.contains("Victory") and client._selected_entity_id == 0,
			"A late rejection preserves Victory and clears no other state")
		_check(not client.hud.get_combat_log_text().contains("EntityId("), "The combat log does not expose server IDs")


func _test_shadow_dance_rings(hero_name: String) -> void:
	var burst := client.vfx_root.get_node_or_null("Vfx_vfx_shadow_dance") as AbilityVfx
	_check(burst != null, hero_name + " creates the Shadow Dance burst with Rings off")
	if burst == null:
		return
	var rings := burst.get_children().filter(func(v): return v is MeshInstance3D and v.mesh is TorusMesh)
	var motes := burst.get_children().filter(func(v): return v is CPUParticles3D)
	_check(rings.size() == 2 and rings.all(func(r): return not r.is_visible_in_tree()) \
		and motes.size() == 1 and motes[0].is_visible_in_tree() and _hero()._status_overlay != null,
		hero_name + " keeps the purple tint and motes without either ground ring")
	_press(KEY_C, true)
	_check(rings.all(func(r): return r.is_visible_in_tree()), "Shift+C restores both active Shadow Dance rings")
	ui._rings.button_pressed = false
	_check(rings.all(func(r): return not r.is_visible_in_tree()), "Rings hides both circles mid-burst")
	ui._effects.button_pressed = false
	ui._effects.button_pressed = true
	_check(burst.is_visible_in_tree() and rings.all(func(r): return not r.is_visible_in_tree()),
		"Re-enabling VFX respects the hidden rings")


func _test_melee_rotation(sequence: Array) -> bool:
	client._on_attack_entity_requested(client._selected_entity_id)
	for clip in sequence:
		var total := ui._damage
		if not await _until(func(): return _hero()._rig.current_clip() == clip, "Auto-attack starts " + clip):
			return false
		if clip == sequence.back():
			client._on_stop_requested()
			_press(KEY_V)
			_check(_hero()._rig.current_clip() == clip and _hero()._rig.attack_clip(false) == sequence.front(),
				"Swapping forms keeps the final strike and the next opener")
		_check(ui._damage == total, "No damage on the first frame of " + clip)
		if not await _until(func(): return ui._damage > total, "Confirmed melee hit for " + clip):
			return false
	_press(KEY_V)
	return true
