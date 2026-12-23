class_name PlaygroundHUD
extends Control
## Practice controls share the game client's real hotbar, targeting and server clock.
## Only the running totals and interface state are local.

signal command_requested(command: Dictionary)
signal skill_clicked(slot: String)
signal leave_requested
signal reconnect_requested
signal effects_toggled(enabled: bool)
signal rings_toggled(enabled: bool)

const DATA := "res://data/playground.json"
const ICONS := "res://data/playground/"
const INK := Color("11161bec")
const EDGE := Color("746044")
const GOLD := Color("edc686")
const PAPER := Color("fff2d9")
const MUTED := Color("b8c2cf")
const GREEN := Color("8fdfb0")
const DANGER := Color("ff9680")
const ENCOUNTERS := {"targets": "Targets", "allies": "Allies", "boss": "Boss fight"}

var roster: Array = []
var spells: Dictionary = {}
var current_class := ""
var encounter := "targets"
var start_phase := 1
var free_cast := true
var death_protection := false
var effects_enabled := true
var rings_enabled: bool:
	get:
		return _rings.button_pressed
var evolved := false
var level := 10
var ready_to_play := false
var _local_hero: WorldEntity
var _forms: PanelContainer
var _base_form: Button
var _evolved_form: Button
var _mode_buttons: Dictionary = {}
var _hero_buttons: Dictionary = {}
var _skill_buttons: Dictionary = {}
var _level: SpinBox
var _rules: Button
var _protection: Button
var _effects: Button
var _rings: Button
var _phases: HBoxContainer
var _foe_name: Label
var _foe_hp: ProgressBar
var _foe_values: Label
var _focus: PanelContainer
var _health: ProgressBar
var _power: ProgressBar
var _health_text: Label
var _power_text: Label
var _name: Label
var _totals: Label
var _last_event: Label
var _hint: Label
var _reset: Button
var _notice: Label
var _cast_progress: ProgressBar
var _status: PanelContainer
var _status_text: Label
var _retry: Button
var _phase := 1
var _damage := 0.0
var _healing := 0.0
var _taken := 0.0
var _cast_count := 0
var _last_notice := 0
var _finished := ""
var _boss_seen := false
var _level_wait: Timer


static func read_catalog() -> Dictionary:
	if not FileAccess.file_exists(DATA):
		return {}
	return JSON.parse_string(FileAccess.get_file_as_string(DATA)) as Dictionary


## Gallery links use short slugs while the server expects a catalog class ID.
static func find_hero(heroes: Array, requested: String) -> Dictionary:
	for entry in heroes:
		if requested == entry.id or requested == entry.slug or requested in entry.get("aliases", []):
			return entry
	return heroes[0] if not heroes.is_empty() else {}


func setup(classes: Array, requested: String, requested_level: int) -> void:
	var data := read_catalog()
	roster = data.get("roster", [])
	spells = data.get("spells", {})
	if roster.is_empty():
		for entry in classes:
			roster.append({"id": entry.id, "label": entry.display_name, "slug": entry.id})
	current_class = str(find_hero(roster, requested).id)
	level = clampi(requested_level, 1, 100)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	_build_header()
	_build_encounters()
	_build_forms()
	_build_action_bar()
	_build_connection()
	connecting()


func hero_data(id: String) -> Dictionary:
	for entry in roster:
		if entry.id == id:
			return entry
	return {}


func connecting() -> void:
	ready_to_play = false
	_status.show()
	_status_text.text = "Opening private arena…"
	_retry.hide()


func disconnected(reason: String) -> void:
	if _retry.visible:
		return
	ready_to_play = false
	_status.show()
	_status_text.text = reason
	_retry.show()


func welcome(state: Dictionary, hero: WorldEntity, descriptor: Dictionary) -> void:
	_status.hide()
	_retry.hide()
	ready_to_play = true
	current_class = str(descriptor.class_id)
	level = int(descriptor.level)
	_level_wait.stop()
	_level.set_value_no_signal(level)
	encounter = str(state.encounter)
	start_phase = int(state.start_phase)
	free_cast = bool(state.free_cast)
	death_protection = bool(state.death_protection)
	_phase = start_phase
	_finished = ""
	_boss_seen = false
	_damage = 0.0
	_healing = 0.0
	_taken = 0.0
	_cast_count = 0
	_last_event.text = "No skills cast"
	_last_notice = 0
	_notice.text = ""
	_focus.hide()
	for id in _hero_buttons:
		_hero_buttons[id].set_pressed_no_signal(id == current_class)
	for mode in _mode_buttons:
		_mode_buttons[mode].set_pressed_no_signal(mode == encounter)
	_mode_buttons.boss.tooltip_text = str(state.boss_name)
	_rules.set_pressed_no_signal(free_cast)
	_protection.set_pressed_no_signal(death_protection)
	_protection.visible = encounter == "boss"
	_phases.visible = encounter == "boss"
	UiKit.clear(_phases)
	for i in state.phases.size():
		var key := _button(_phases, "%d   %s" % [i + 1, state.phases[i]], 0, 32)
		key.toggle_mode = true
		key.tooltip_text = "Restart from phase %d" % (i + 1)
		key.pressed.connect(restart.bind(current_class, encounter, i + 1))
	_local_hero = hero
	_forms.visible = CharacterRig.has_rig(hero.visual_rig_id + "_evolution")
	_select_form(evolved and _forms.visible)
	_power.add_theme_stylebox_override("fill", _style(WorldEntity.resource_color(hero.resource_type), Color.TRANSPARENT, 0, 0))
	for slot in _skill_buttons:
		var info := hero.ability_for_slot(slot)
		var btn: Button = _skill_buttons[slot]
		btn.visible = not info.is_empty()
		if info.is_empty():
			continue
		style_skill(btn, info, spells, hero.resource_type)
		btn.get_node("Title").text = str(info.display_name)
	match encounter:
		"allies":
			_hint.text = "Try an area spell between the wounded allies and the dummy.  Select the fallen ally to revive.  F resets the group."
		"boss":
			_hint.text = "Right-click to move or attack.  Watch the warning circles.  Click a phase to restart it."
		_:
			_hint.text = "Right-click to move or attack    ·    Left-click to select    ·    Q W E R to cast    ·    S to stop    ·    Scroll to zoom"
	_hint.text += "    ·    C for clean view"
	update_combat(hero, null, null)


func toggle_form() -> void:
	_select_form(not evolved)


func toggle_rings() -> void:
	_rings.button_pressed = not rings_enabled


## The choice belongs to this practice session. Reapply it when the server
## replaces the player on reset, a level change or a new hero selection.
func _select_form(use_evolution: bool) -> void:
	if not ready_to_play or not is_instance_valid(_local_hero):
		return
	if use_evolution and not _forms.visible:
		return
	if _local_hero.preview_evolution(use_evolution):
		evolved = use_evolution
	else:
		evolved = false
	_base_form.set_pressed_no_signal(not evolved)
	_evolved_form.set_pressed_no_signal(evolved)
	var chapter := hero_data(current_class)
	var base_name := str(chapter.get("hero_name", chapter.get("label", _local_hero.display_name)))
	var advanced_name := str(chapter.get("evolution_name", base_name))
	_base_form.icon = _texture(current_class)
	_evolved_form.icon = _texture(current_class + "_evolution")
	_base_form.tooltip_text = base_name + "\nV switches appearance without restarting the fight."
	_evolved_form.tooltip_text = advanced_name + "\nV switches appearance. Stats and skills stay the same."
	var title := advanced_name if evolved else base_name
	_local_hero.set_preview_name(title)
	_name.text = "%s  ·  Lv. %d" % [title, level]
	for entry in roster:
		var btn: Button = _hero_buttons[entry.id]
		btn.icon = _texture(str(entry.id) + ("_evolution" if evolved else ""))
		btn.tooltip_text = str(entry.get("evolution_name" if evolved else "hero_name", entry.label))


func choose_hero(id: String) -> void:
	var mode := encounter
	# Keep an ongoing boss test, otherwise offer support heroes patients on arrival.
	if mode != "boss":
		mode = "allies" if hero_data(id).get("role") == "healer" else "targets"
	restart(id, mode, start_phase if mode == "boss" else 1)


func restart(id: String, mode: String, phase: int) -> void:
	if not ready_to_play:
		return
	_level_wait.stop()
	command_requested.emit({"action": "restart", "class_id": id, "level": int(_level.value),
		"encounter": mode, "phase": phase})


func reset_fight() -> void:
	restart(current_class, encounter, start_phase)


func refill() -> void:
	if ready_to_play and _finished.is_empty():
		command_requested.emit({"action": "refill"})
		show_notice("Restored health, resource and skills", GREEN)


func _change_rules() -> void:
	free_cast = _rules.button_pressed
	death_protection = _protection.button_pressed
	command_requested.emit({"action": "rules", "free_cast": free_cast, "death_protection": death_protection})


func show_notice(message: String, color: Color = PAPER, seconds: float = 1.8) -> void:
	_notice.text = message
	_notice.add_theme_color_override("font_color", color)
	_last_notice = Time.get_ticks_msec() + roundi(seconds * 1000.0)


func update_combat(hero: WorldEntity, selected: WorldEntity, boss: WorldEntity) -> void:
	if not ready_to_play or hero == null:
		return
	_meter(_health, _health_text, hero.hp, hero.max_hp, "Health")
	_meter(_power, _power_text, hero.resource, hero.max_resource, WorldEntity.resource_name(hero.resource_type))
	_totals.text = "%d damage    ·    %d healed    ·    %d taken" % [roundi(_damage), roundi(_healing), roundi(_taken)]
	var focus := boss if encounter == "boss" else selected
	_boss_seen = _boss_seen or boss != null
	_focus.visible = focus != null and focus != hero
	if _focus.visible:
		_foe_name.text = focus.display_name
		_meter(_foe_hp, _foe_values, focus.displayed_hp(), focus.max_hp, "")
		if focus.visual_role == WorldEntity.VisualRole.ALLY:
			_foe_hp.modulate = Color("8cd6b0")
		else:
			_foe_hp.modulate = Color("ef816a")
	for i in _phases.get_child_count():
		_phases.get_child(i).set_pressed_no_signal(i + 1 == _phase)
	if _finished.is_empty():
		if hero.hp <= 0:
			_finished = "Defeated"
		elif encounter == "boss" and boss == null and _boss_seen:
			_finished = "Victory"
		if not _finished.is_empty():
			show_notice(_finished + "    ·    Press F to retry", GOLD if hero.hp > 0 else DANGER, 86400.0)
	if Time.get_ticks_msec() > _last_notice:
		_notice.text = ""
	_update_skills(hero)


func record_event(event: Dictionary, hero: WorldEntity) -> void:
	if not ready_to_play:
		return
	match event.get("type", ""):
		"damage_dealt":
			if int(event.source) == hero.entity_id:
				_damage += float(event.amount)
			if int(event.target) == hero.entity_id:
				_taken += float(event.amount)
		"healing_done":
			if int(event.source) == hero.entity_id:
				_healing += float(event.amount)
		"ability_resolved":
			if int(event.caster) == hero.entity_id:
				_cast_count += 1
				var info := hero.ability_by_id(str(event.ability_id))
				_last_event.text = "%s    ·    %d cast%s" % [info.get("display_name", ""), _cast_count, "" if _cast_count == 1 else "s"]
		"cast_interrupted":
			if int(event.caster) == hero.entity_id:
				show_notice("Cast interrupted", DANGER)
		"boss_phase_changed":
			_phase = int(event.phase)
			show_notice("Phase %d   ·   %s" % [_phase, event.name], GOLD)
		"boss_telegraph":
			var inside := bool(event.get("safe_inside", false))
			show_notice("Get inside the circle" if inside else "Move out of the circle", GREEN if inside else DANGER, float(event.detonate_in_secs))


func _update_skills(hero: WorldEntity) -> void:
	for slot in _skill_buttons:
		var btn: Button = _skill_buttons[slot]
		if not btn.visible:
			continue
		var remaining := float(hero.cooldowns.get(slot, 0))
		var info := hero.ability_for_slot(slot)
		var cost := float(info.get("resource_cost", 0))
		btn.disabled = hero.hp <= 0 or remaining > 0
		var subtitle := btn.get_node("Cost") as Label
		subtitle.text = "%.1fs" % remaining if remaining > 0 else ("Free" if free_cast else "%d %s" % [int(cost), hero.resource_type])
		subtitle.add_theme_color_override("font_color", DANGER if not free_cast and hero.resource < cost else MUTED)
	_cast_progress.visible = not hero.casting.is_empty()
	if _cast_progress.visible:
		_cast_progress.max_value = float(hero.casting.total_secs)
		_cast_progress.value = _cast_progress.max_value - float(hero.casting.remaining_secs)


func _build_header() -> void:
	var top := _panel(Vector2.ZERO, Rect2(0, 0, 0, 83), true)
	var row := UiKit.row(9)
	top.add_child(row)
	var mark := TextureRect.new()
	mark.texture = preload("res://icon.svg")
	mark.custom_minimum_size = Vector2(48, 48)
	mark.expand_mode = TextureRect.EXPAND_IGNORE_SIZE
	mark.stretch_mode = TextureRect.STRETCH_KEEP_ASPECT_CENTERED
	row.add_child(mark)
	var title := VBoxContainer.new()
	title.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	row.add_child(title)
	title.add_child(UiKit.label("P L A Y G R O U N D", 17, GOLD))
	title.add_child(UiKit.label("Solo   /   No saves", 14, MUTED))
	_space(row)
	for entry in roster:
		var btn := _button(row, str(entry.label), 122, 54)
		btn.toggle_mode = true
		btn.icon = _texture(str(entry.id))
		btn.add_theme_constant_override("icon_max_width", 40)
		btn.pressed.connect(choose_hero.bind(str(entry.id)))
		_hero_buttons[entry.id] = btn
	_space(row)
	row.add_child(UiKit.label("Lv.", 16, MUTED))
	_level = UiKit.spin(1, 100, level, 84)
	_level.tooltip_text = "Change level and restart this encounter"
	_level.get_line_edit().focus_mode = Control.FOCUS_CLICK
	_level.get_line_edit().text_submitted.connect(func(_text: String) -> void:
		_level.get_line_edit().release_focus())
	_level_wait = Timer.new()
	_level_wait.one_shot = true
	_level_wait.wait_time = 0.45
	_level_wait.timeout.connect(reset_fight)
	add_child(_level_wait)
	_level.value_changed.connect(func(_value: float) -> void: _level_wait.start())
	row.add_child(_level)
	_reset = _button(row, "Reset   F", 94, 44)
	_reset.tooltip_text = "Restart this setup with fresh targets and no active effects"
	_reset.pressed.connect(reset_fight)
	var leave := _button(row, "Heroes" if OS.has_feature("web") else "Leave", 80, 44)
	leave.pressed.connect(func() -> void: leave_requested.emit())


func _build_encounters() -> void:
	var modes := UiKit.row(5)
	_panel(Vector2.ZERO, Rect2(22, 100, 334, 58)).add_child(modes)
	for mode in ENCOUNTERS:
		var btn := _button(modes, str(ENCOUNTERS[mode]), 98, 40)
		btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		btn.toggle_mode = true
		btn.pressed.connect(func() -> void: restart(current_class, mode, 1))
		_mode_buttons[mode] = btn
	var tools := UiKit.row(5)
	_panel(Vector2(1, 0), Rect2(-468, 100, 446, 58)).add_child(tools)
	_rules = _switch(tools, "Free casts", "Ignore skill costs and cooldowns. Cast times and aiming stay active.")
	_rules.pressed.connect(_change_rules)
	_protection = _switch(tools, "Death guard", "Stop at 1 HP while practicing mechanics.")
	_protection.pressed.connect(_change_rules)
	_effects = _switch(tools, "VFX", "Toggle skill effects. Boss warning circles remain visible.")
	_effects.toggled.connect(func(on: bool) -> void:
		effects_enabled = on
		effects_toggled.emit(on))
	_effects.set_pressed_no_signal(true)
	_rings = _switch(tools, "Rings", "Shift+C toggles selection and cosmetic skill rings. Health bars and boss warnings stay visible.")
	_rings.set_pressed_no_signal(true)
	_rings.toggled.connect(rings_toggled.emit)
	var refill_btn := _button(tools, "Refill   H", 85, 40)
	refill_btn.pressed.connect(refill)
	refill_btn.tooltip_text = "Restore health, resource and skill cooldowns without moving"
	_focus = _panel(Vector2(0.5, 0), Rect2(-235, 100, 470, 64))
	var focus_stack := VBoxContainer.new()
	_focus.add_child(focus_stack)
	var row := UiKit.row()
	focus_stack.add_child(row)
	_foe_name = UiKit.label("", 17, PAPER)
	row.add_child(_foe_name)
	_space(row)
	_foe_values = UiKit.label("", 15, MUTED)
	row.add_child(_foe_values)
	_foe_hp = _bar(focus_stack, Color.WHITE, 8)
	_phases = UiKit.row(5)
	_phases.alignment = BoxContainer.ALIGNMENT_CENTER
	focus_stack.add_child(_phases)
	_focus.hide()
	_notice = UiKit.label("", 23, PAPER)
	_notice.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_notice.add_theme_constant_override("outline_size", 7)
	_notice.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_place(_notice, Vector2(0.5, 1), Rect2(-360, -203, 720, 38))


func _build_forms() -> void:
	_forms = _panel(Vector2.ZERO, Rect2(22, 166, 334, 58))
	_forms.hide()
	var row := UiKit.row(5)
	_forms.add_child(row)
	_base_form = _button(row, "Hero", 0, 40)
	_evolved_form = _button(row, "Evolution", 0, 40)
	for btn in [_base_form, _evolved_form]:
		btn.toggle_mode = true
		btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		btn.add_theme_constant_override("icon_max_width", 32)
	_base_form.pressed.connect(_select_form.bind(false))
	_evolved_form.pressed.connect(_select_form.bind(true))
	var key := UiKit.label("V", 14, GOLD)
	key.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	key.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	key.custom_minimum_size.x = 26
	key.add_theme_stylebox_override("normal", _style(INK, EDGE, 1, 3))
	row.add_child(key)


func _build_action_bar() -> void:
	var bottom := _panel(Vector2(0, 1), Rect2(0, -115, 0, 115), true)
	var row := UiKit.row(12)
	bottom.add_child(row)
	var stats := VBoxContainer.new()
	stats.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	stats.custom_minimum_size.x = 240
	row.add_child(stats)
	_name = UiKit.label("", 18, GOLD)
	stats.add_child(_name)
	_health = _bar(stats, Color("c94c46"), 23)
	_power = _bar(stats, Color.WHITE, 21)
	_health_text = _bar_label(_health)
	_power_text = _bar_label(_power)
	_space(row)
	var skills := UiKit.row(10)
	row.add_child(skills)
	for slot in Protocol.HOTKEY_SLOTS:
		var btn := _button(skills, "", 196, 84)
		btn.icon_alignment = HORIZONTAL_ALIGNMENT_LEFT
		btn.add_theme_constant_override("icon_max_width", 60)
		btn.pressed.connect(func() -> void: skill_clicked.emit(slot))
		_skill_label(btn, "Title", "", 15, PAPER, Rect2(77, 10, 115, 43)).autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		_skill_label(btn, "Cost", "", 14, MUTED, Rect2(77, 53, 115, 22))
		var key := _skill_label(btn, "Key", slot.to_upper(), 17, GOLD, Rect2(5, 51, 26, 26))
		key.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
		key.add_theme_stylebox_override("normal", _style(INK, EDGE, 1, 0))
		btn.hide()
		_skill_buttons[slot] = btn
	_space(row)
	var log_box := VBoxContainer.new()
	log_box.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	log_box.custom_minimum_size.x = 270
	row.add_child(log_box)
	log_box.add_child(UiKit.label("ENCOUNTER TOTALS", 13, GOLD))
	_totals = UiKit.label("", 14, PAPER)
	_totals.mouse_filter = Control.MOUSE_FILTER_STOP
	_totals.tooltip_text = "Server combat totals since the last reset. Healing includes overhealing."
	log_box.add_child(_totals)
	_last_event = UiKit.label("", 14, MUTED)
	log_box.add_child(_last_event)
	_hint = UiKit.label("", 16, PAPER)
	_hint.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_hint.add_theme_constant_override("outline_size", 6)
	_hint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_place(_hint, Vector2(0.5, 1), Rect2(-570, -158, 1140, 34))
	_cast_progress = _bar(self, GOLD, 6)
	_cast_progress.hide()
	_place(_cast_progress, Vector2(0.5, 1), Rect2(-405, -121, 810, 6))


func _build_connection() -> void:
	_status = _panel(Vector2(0.5, 0.5), Rect2(-245, -54, 490, 108))
	var col := VBoxContainer.new()
	col.alignment = BoxContainer.ALIGNMENT_CENTER
	_status.add_child(col)
	_status_text = UiKit.label("", 18, PAPER)
	_status_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_status_text.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	col.add_child(_status_text)
	_retry = _button(col, "Reconnect", 150, 40)
	_retry.pressed.connect(func() -> void:
		connecting()
		reconnect_requested.emit())


func _panel(anchor: Vector2, rect: Rect2, wide := false) -> PanelContainer:
	var panel := PanelContainer.new()
	panel.add_theme_stylebox_override("panel", _style(INK, EDGE, 1, 16 if wide else 9))
	_place(panel, anchor, rect)
	if wide:
		panel.anchor_right = 1
		panel.offset_right = 0
	return panel


func _place(control: Control, anchor: Vector2, rect: Rect2) -> void:
	if control.get_parent() == null:
		add_child(control)
	control.anchor_left = anchor.x
	control.anchor_right = anchor.x
	control.anchor_top = anchor.y
	control.anchor_bottom = anchor.y
	control.offset_left = rect.position.x
	control.offset_top = rect.position.y
	control.offset_right = rect.end.x
	control.offset_bottom = rect.end.y


static func _style(bg: Color, edge: Color, weight: int, padding := 9) -> StyleBoxFlat:
	var style := StyleBoxFlat.new()
	style.bg_color = bg
	style.border_color = edge
	style.set_border_width_all(weight)
	style.set_corner_radius_all(5)
	style.content_margin_left = padding
	style.content_margin_right = padding
	style.content_margin_top = mini(8, padding)
	style.content_margin_bottom = mini(8, padding)
	return style


static func _button(parent: Control, title: String, width: int, height: int) -> Button:
	var btn := UiKit.button(title, width)
	btn.custom_minimum_size.y = height
	btn.size_flags_vertical = Control.SIZE_SHRINK_CENTER
	btn.add_theme_font_size_override("font_size", 16)
	btn.add_theme_color_override("font_color", PAPER)
	btn.add_theme_color_override("font_pressed_color", GOLD)
	btn.add_theme_color_override("font_hover_color", GOLD)
	btn.add_theme_stylebox_override("normal", _style(Color("202831"), Color("39434c"), 1))
	btn.add_theme_stylebox_override("hover", _style(Color("323b45"), GOLD, 1))
	btn.add_theme_stylebox_override("pressed", _style(Color("493927"), GOLD, 2))
	btn.add_theme_stylebox_override("hover_pressed", _style(Color("58452f"), GOLD, 2))
	btn.add_theme_stylebox_override("disabled", _style(Color("191b20"), Color("443935"), 1))
	btn.mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND
	parent.add_child(btn)
	return btn


static func _switch(parent: Control, title: String, tip: String) -> Button:
	var btn := _button(parent, title, 0, 40)
	btn.tooltip_text = tip
	btn.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	btn.toggle_mode = true
	return btn


static func _space(parent: Control) -> void:
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	parent.add_child(spacer)


## Both web modes use the same art and the hotbar from Welcome.
static func style_skill(btn: Button, info: Dictionary, descriptions: Dictionary, resource_type: String) -> void:
	var id := str(info.ability_id)
	btn.icon = _texture(id)
	var tip := str(descriptions.get(id, {}).get("description", ""))
	var timing := "Instant" if info.cast_time_secs <= 0 else "%.1fs cast" % info.cast_time_secs
	var reach := "  ·  %.1fm range" % info.range if info.range > 0 else ""
	var area := "  ·  %.1fm radius" % info.radius if info.radius > 0 else ""
	btn.tooltip_text = "%s\n%s\n%d %s  ·  %s  ·  %.1fs cooldown%s%s" % [
		info.display_name, tip, int(info.resource_cost), resource_type,
		timing, float(info.cooldown_secs), reach, area]


static func _texture(key: String) -> Texture2D:
	var path := ICONS + key + ".webp"
	return load(path) as Texture2D if ResourceLoader.exists(path) else null


static func _bar(parent: Control, color: Color, height: int) -> ProgressBar:
	var bar := ProgressBar.new()
	bar.custom_minimum_size.y = height
	bar.show_percentage = false
	bar.add_theme_stylebox_override("background", _style(Color("080b11"), Color.TRANSPARENT, 0, 0))
	bar.add_theme_stylebox_override("fill", _style(color, Color.TRANSPARENT, 0, 0))
	parent.add_child(bar)
	return bar


static func _bar_label(bar: ProgressBar) -> Label:
	var text := UiKit.label("", 14, PAPER)
	bar.add_child(text)
	text.set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	text.add_theme_constant_override("outline_size", 4)
	text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	return text


static func _meter(bar: ProgressBar, text: Label, value: float, maximum: float, label: String) -> void:
	bar.max_value = maximum
	bar.value = value
	text.text = "%s  %d / %d" % [label, roundi(value), roundi(maximum)]


static func _skill_label(parent: Button, key: String, text: String, size_px: int, color: Color, rect: Rect2) -> Label:
	var label := UiKit.label(text, size_px, color)
	label.name = key
	label.position = rect.position
	label.size = rect.size
	label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	parent.add_child(label)
	return label
