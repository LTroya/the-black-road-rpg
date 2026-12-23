class_name GameHUD
extends CanvasLayer
## Layer 3 thin HUD: connection bar, server telemetry, player & target vitals,
## Q/W/E/R/D intent buttons, combat feed, and floating combat text overlay.

signal connect_ws_requested(url: String, wire_format: GameTransport.WireFormat, hello_options: Dictionary)
signal start_mock_requested(hello_options: Dictionary)
signal hero_class_changed(hello_options: Dictionary)
signal disconnect_requested()
signal playground_requested()
signal map_guide_requested()
signal map_hero_requested()
signal map_travel_requested()
signal map_walk_requested(destination: Vector3)
signal site_requested()
## Potion belt button `index` (0-3) was clicked.
signal consumable_slot_clicked(index: int)
signal ability_slot_clicked(slot: String)
signal toggle_camera_lock_requested()
signal online_requested()
signal character_window_requested()

const MAX_LOG_LINES := 6
## The whole HUD is drawn at this scale (floating combat text is not), so it covers less of
## the world; anchors still follow the screen edges.
const UI_SCALE := 0.85
const MINIMAP_SIZE := 176.0
const MAX_TOASTS := 4
const TOAST_SECS := 5.5

var _floating_layer: Control = null
var _hud_root: Control = null
var _top_bar: PanelContainer
var _desktop_rows: VBoxContainer
var _control_hint: Label
var _map_run := false
var _map_spells: Dictionary = {}
var _minimap: ZoneMap = null
var _full_map: ZoneMap = null
var _site_prompt: Button
var _attack_move_hint: Label = null
var _status_label: Label = null
var _zone_label: Label = null
var _telemetry_label: Label = null
var _url_input: LineEdit = null
var _name_input: LineEdit = null
var _class_select: OptionButton = null
var _level_input: SpinBox = null
var _format_select: OptionButton = null
var _lock_btn: Button = null
var _class_ids: Array[String] = []

var _target_panel: PanelContainer = null
var _target_name_label: Label = null
var _target_hp_bar: ProgressBar = null
var _target_hp_text: Label = null
var _target_status_label: Label = null

var _player_name_label: Label = null
var _player_hp_bar: ProgressBar = null
var _player_hp_text: Label = null
var _player_res_bar: ProgressBar = null
var _player_res_text: Label = null
var _player_xp_bar: ProgressBar = null
var _player_xp_text: Label = null
var _player_level: int = 0

var _ability_buttons: Dictionary = {}
var _belt_buttons: Array[Button] = []
var _cast_bar: ProgressBar = null
var _cast_label: Label = null

var _log_label: RichTextLabel = null
var _announce_box: VBoxContainer = null
var _announce_title: Label = null
var _announce_subtitle: Label = null
var _announce_tween: Tween = null
var _log_entries: Array[String] = []
var _toast_box: VBoxContainer = null
var _account_label: Label = null
## ProgressBar -> server value it eases toward (drops fast, fills smoothly).
var _bar_targets: Dictionary = {}
## class id -> resource type, so the offline mock hero shows the right bar.
var _class_resources: Dictionary = {}
var _class_ranges: Dictionary = {}
var _target_res_wrap: Control = null
var _target_res_bar: ProgressBar = null
var _target_res_text: Label = null
var _target_id: int = 0
var _left_column: VBoxContainer = null
var _party_panel: PanelContainer = null
var _party_list: VBoxContainer = null
## entity id -> {name, hp, res, hp_text}
var _party_rows: Dictionary = {}
var _quest_panel: PanelContainer = null
var _quest_list: VBoxContainer = null
## quest_id -> QuestView (server-built; the HUD only renders it).
var _quests: Dictionary = {}
var _quest_order: Array = []
## Boss bar across the top while a boss is in the zone.
var _boss_panel: PanelContainer = null
var _boss_name_label: Label = null
var _boss_phase_label: Label = null
var _boss_hp_bar: ProgressBar = null
var _boss_hp_text: Label = null
var _boss_id: int = 0


func _ready() -> void:
	_build_ui()


func set_default_ws_url(url: String) -> void:
	if _url_input != null:
		_url_input.text = url


func show_game_controls(shown: bool) -> void:
	_hud_root.visible = shown


## The map is already connected to the wiki's server. Replace the desktop
## connection form with navigation and the normal world actions.
func show_map_controls(spells: Dictionary) -> void:
	_map_run = true
	_map_spells = spells
	_desktop_rows.hide()
	_top_bar.offset_bottom = 62
	var controls := HBoxContainer.new()
	controls.add_theme_constant_override("separation", 12)
	_top_bar.add_child(controls)
	if OS.has_feature("web"):
		var guide := UiKit.button("‹  Map guide")
		guide.pressed.connect(func() -> void: map_guide_requested.emit())
		controls.add_child(guide)
		var choose := UiKit.button("Change hero")
		choose.tooltip_text = "Leave this run and choose a new hero"
		choose.pressed.connect(func() -> void: map_hero_requested.emit())
		controls.add_child(choose)
	_zone_label = UiKit.label("", 18, UiKit.GOLD)
	_zone_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_zone_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	controls.add_child(_zone_label)
	controls.add_child(UiKit.label("Solo  ·  Unsaved", 14, UiKit.MUTED))
	var trail := UiKit.button("Map  [M]")
	trail.pressed.connect(toggle_full_map)
	controls.add_child(trail)
	var travel := UiKit.button("Travel  [T]")
	travel.pressed.connect(func() -> void: map_travel_requested.emit())
	controls.add_child(travel)
	var hero := UiKit.button("Hero  [I]")
	hero.pressed.connect(func() -> void: character_window_requested.emit())
	controls.add_child(hero)
	_lock_btn.reparent(controls)
	_control_hint.text = "Right-click to move or attack  ·  S to stop  ·  Q W E R for skills"
	for potion in _belt_buttons:
		potion.custom_minimum_size = Vector2(85, 48)
		potion.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART


func set_map_skills(hero: WorldEntity) -> void:
	for slot in _ability_buttons:
		var btn: Button = _ability_buttons[slot]
		var info := hero.ability_for_slot(slot)
		btn.visible = not info.is_empty()
		if btn.visible:
			btn.custom_minimum_size = Vector2(89, 48)
			btn.add_theme_constant_override("icon_max_width", 38)
			btn.add_theme_font_size_override("font_size", 13)
			PlaygroundHUD.style_skill(btn, info, _map_spells, hero.resource_type)


func clear_floating_text() -> void:
	UiKit.clear(_floating_layer)


func set_available_classes(classes: Array) -> void:
	if _class_select == null:
		return
	_class_select.clear()
	_class_ids.clear()
	_class_resources.clear()
	_class_ranges.clear()
	for entry in classes:
		if typeof(entry) == TYPE_DICTIONARY:
			var cid := str(entry.get("id", ""))
			var label := str(entry.get("display_name", cid))
			if not cid.is_empty():
				_class_ids.append(cid)
				_class_resources[cid] = str(entry.get("resource_type", ""))
				if entry.has("attack_range"):
					_class_ranges[cid] = float(entry["attack_range"])
				_class_select.add_item(label)


func get_ws_url() -> String:
	return _url_input.text if _url_input != null else ""


func get_wire_format() -> GameTransport.WireFormat:
	if _format_select == null:
		return GameTransport.WireFormat.JSON
	return _format_select.get_selected_id() as GameTransport.WireFormat


func get_hello_options() -> Dictionary:
	var hero_name := _name_input.text.strip_edges() if _name_input != null else "Vanguard"
	if hero_name.is_empty():
		hero_name = "Vanguard"
	var class_id := "spartan_warlord"
	if _class_select != null and _class_select.selected >= 0 and _class_select.selected < _class_ids.size():
		class_id = _class_ids[_class_select.selected]
	return {
		"display_name": hero_name,
		"class_id": class_id,
		"level": get_sandbox_level(),
		"resource_type": _class_resources.get(class_id, ""),
		# Only the offline sandbox reads this; online heroes get it from the server descriptor.
		"attack_range": float(_class_ranges.get(class_id, 0.0)),
	}


## Sandbox hero level sent in Hello (online heroes take theirs from the signed join token).
func get_sandbox_level() -> int:
	return int(_level_input.value) if _level_input != null else 1


func set_sandbox_level(level: int) -> void:
	if _level_input != null:
		_level_input.value = level


func set_connection_state(connected: bool, label: String, is_mock: bool = false) -> void:
	if _status_label == null:
		return
	_status_label.text = label
	if connected:
		var col := Color(0.95, 0.76, 0.30) if is_mock else Color(0.28, 0.90, 0.52)
		_status_label.add_theme_color_override("font_color", col)
	else:
		_status_label.add_theme_color_override("font_color", Color(0.92, 0.38, 0.34))


func set_zone_name(zone_title: String) -> void:
	if _zone_label != null:
		_zone_label.text = zone_title if _map_run else "Zone: %s" % zone_title


func set_telemetry(tick: int, snap_hz: float, fps: int, entity_count: int, rtt_ms: int = -1) -> void:
	if _telemetry_label != null:
		var rtt_str := ("%dms" % rtt_ms) if rtt_ms >= 0 else "--"
		_telemetry_label.text = "Tick #%d | %.1fHz | RTT %s | %d FPS | %d ent" % [tick, snap_hz, rtt_str, fps, entity_count]


func set_camera_locked(locked: bool) -> void:
	if _lock_btn != null:
		_lock_btn.text = "Cam: Locked [Y]" if locked else "Cam: Free [Y]"


func update_player_vitals(entity: WorldEntity) -> void:
	if _player_hp_bar == null:
		return
	if entity == null:
		_player_name_label.text = "No Hero Entity"
		set_bar(_player_hp_bar, 1.0, 0.0, true)
		_player_hp_text.text = "0 / 0"
		set_bar(_player_res_bar, 1.0, 0.0, true)
		_player_res_text.text = "0 / 0"
		return

	if _player_level > 0:
		_player_name_label.text = "%s  ·  Level %d" % [entity.display_name, _player_level]
	else:
		_player_name_label.text = "%s (#%d)" % [entity.display_name, entity.entity_id]
	set_bar(_player_hp_bar, entity.max_hp, entity.hp)
	_player_hp_text.text = "HP  %d / %d" % [roundi(entity.hp), roundi(entity.max_hp)]

	set_bar(_player_res_bar, entity.max_resource, entity.resource)
	set_bar_color(_player_res_bar, WorldEntity.resource_color(entity.resource_type))
	_player_res_text.text = "%s  %d / %d" % [WorldEntity.resource_name(entity.resource_type), roundi(entity.resource), roundi(entity.max_resource)]
	update_hotbar(entity)


## Experience bar under the resource bar; `progress` is the server's `XpProgress`.
func set_xp_progress(progress: Dictionary) -> void:
	if _player_xp_bar == null:
		return
	_player_level = int(progress.get("level", 1))
	var to_next := int(progress.get("to_next", 0))
	var into_level := int(progress.get("into_level", 0))
	if to_next <= 0:
		_player_xp_bar.max_value = 1.0
		_player_xp_bar.value = 1.0
		_player_xp_text.text = "Level %d  ·  MAX" % _player_level
	else:
		_player_xp_bar.max_value = float(to_next)
		_player_xp_bar.value = float(clampi(into_level, 0, to_next))
		_player_xp_text.text = "Lv %d   %d / %d XP" % [_player_level, into_level, to_next]


func get_xp_text() -> String:
	return _player_xp_text.text if _player_xp_text != null else ""


## Labels Q/W/E/R/D from the server hotbar and shows cooldowns / missing resource / cast bar.
func update_hotbar(entity: WorldEntity) -> void:
	for slot in _ability_buttons.keys():
		var btn: Button = _ability_buttons[slot]
		var info: Dictionary = entity.ability_for_slot(slot) if entity != null else {}
		if info.is_empty():
			btn.text = "%s\n—" % slot.to_upper()
			btn.disabled = true
			btn.modulate = Color(1, 1, 1, 0.45)
			btn.tooltip_text = ""
			continue
		var remaining := float(entity.cooldowns.get(slot, 0.0))
		var affordable := entity.resource + 0.01 >= float(info.get("resource_cost", 0.0))
		var name_text := str(info.get("display_name", ""))
		var caption := str(roundi(float(info.resource_cost))) if _map_run and btn.icon != null else name_text
		btn.text = "%s\n%s" % [slot.to_upper(), ("%.1fs" % remaining) if remaining > 0.0 else caption]
		btn.disabled = remaining > 0.0
		btn.modulate = Color(1, 1, 1) if affordable else Color(1.0, 0.55, 0.55)
		if not _map_run:
			btn.tooltip_text = "%s · cost %d · cd %.0fs" % [name_text, roundi(float(info.get("resource_cost", 0.0))), float(info.get("cooldown_secs", 0.0))]

	_update_belt(entity)

	var cast: Dictionary = entity.casting if entity != null else {}
	_cast_bar.visible = not cast.is_empty()
	if not cast.is_empty():
		var total := maxf(0.01, float(cast.get("total_secs", 1.0)))
		var left := float(cast.get("remaining_secs", 0.0))
		_cast_bar.max_value = total
		_cast_bar.value = total - left
		var info := entity.ability_by_id(str(cast.get("ability_id", "")))
		_cast_label.text = "%s  %.1fs" % [str(info.get("display_name", cast.get("ability_id", ""))), left]


## Potion belt: name, how many are left and the shared group cooldown.
func _update_belt(entity: WorldEntity) -> void:
	for i in _belt_buttons.size():
		var btn := _belt_buttons[i]
		var slot: Dictionary = entity.belt_slot(i) if entity != null else {}
		if slot.is_empty():
			btn.text = "%d\n—" % (i + 1)
			btn.disabled = true
			btn.modulate = Color(1, 1, 1, 0.35)
			btn.tooltip_text = ""
			continue
		var quantity := int(slot.get("quantity", -1))
		var remaining := entity.consumable_cooldown(slot)
		var count := "" if quantity < 0 else " ×%d" % quantity
		var label := ("%.0fs" % ceilf(remaining)) if remaining > 0.0 else str(slot.get("display_name", ""))
		btn.text = "%d%s\n%s" % [i + 1, count, label]
		btn.disabled = remaining > 0.0 or quantity == 0
		btn.modulate = UiKit.rarity_color(str(slot.get("rarity", "common"))) if quantity != 0 else Color(1, 1, 1, 0.4)
		btn.tooltip_text = "%s\n%s\nCooldown %.0fs (shared: %s)" % [slot.get("display_name", ""), slot.get("description", ""), float(slot.get("cooldown_secs", 0.0)), slot.get("cooldown_group", "")]


func get_belt_button_text(index: int) -> String:
	return _belt_buttons[index].text if index >= 0 and index < _belt_buttons.size() else ""


func update_target_vitals(entity: WorldEntity) -> void:
	if _target_panel == null:
		return
	if entity == null:
		_target_panel.visible = false
		_target_id = 0
		return

	_target_panel.visible = true
	# A new target snaps its bars instead of easing from the previous one.
	var fresh := entity.entity_id != _target_id
	_target_id = entity.entity_id
	_target_name_label.text = entity.display_name
	var friendly := entity.visual_role == WorldEntity.VisualRole.LOCAL_PLAYER or entity.visual_role == WorldEntity.VisualRole.ALLY
	set_bar_color(_target_hp_bar, Color(0.20, 0.76, 0.40) if friendly else Color(0.82, 0.22, 0.20))
	var health := entity.displayed_hp()
	set_bar(_target_hp_bar, entity.max_hp, health, fresh)
	var has_res := friendly and entity.max_resource > 1.0
	_target_res_wrap.visible = has_res
	if has_res:
		set_bar(_target_res_bar, entity.max_resource, entity.resource, fresh)
		set_bar_color(_target_res_bar, WorldEntity.resource_color(entity.resource_type))
		_target_res_text.text = "%s  %d / %d" % [WorldEntity.resource_name(entity.resource_type), roundi(entity.resource), roundi(entity.max_resource)]
	_target_hp_text.text = "%d / %d  (%.0f%%)" % [
		roundi(health),
		roundi(entity.max_hp),
		100.0 * clampf(health / maxf(1.0, entity.max_hp), 0.0, 1.0),
	]

	if entity.active_statuses.is_empty():
		_target_status_label.text = ""
		_target_status_label.visible = false
	else:
		var tags: PackedStringArray = []
		for st in entity.active_statuses:
			if typeof(st) == TYPE_DICTIONARY:
				tags.append("[%s x%d %.1fs]" % [str(st.get("status_id", "")), int(st.get("stacks", 1)), float(st.get("remaining_secs", 0.0))])
		_target_status_label.text = " ".join(tags)
		_target_status_label.visible = true


func push_combat_log(bbcode_line: String) -> void:
	_log_entries.append(bbcode_line)
	while _log_entries.size() > MAX_LOG_LINES:
		_log_entries.pop_front()
	if _log_label != null:
		_log_label.text = "\n".join(_log_entries)


## Big centred banner (boss phase changes). Fades out on its own.
func show_announcement(title: String, subtitle: String, color: Color, hold_secs: float = 2.6) -> void:
	if _announce_box == null:
		return
	_announce_title.text = title
	_announce_title.add_theme_color_override("font_color", color)
	_announce_subtitle.text = subtitle
	_announce_subtitle.visible = not subtitle.is_empty()
	if _announce_tween != null and _announce_tween.is_valid():
		_announce_tween.kill()
	_announce_box.modulate = Color(1, 1, 1, 0)
	_announce_box.scale = Vector2(1.15, 1.15)
	_announce_box.visible = true
	_announce_tween = create_tween()
	_announce_tween.set_parallel(true)
	_announce_tween.tween_property(_announce_box, "modulate:a", 1.0, 0.18)
	_announce_tween.tween_property(_announce_box, "scale", Vector2.ONE, 0.25).set_trans(Tween.TRANS_BACK).set_ease(Tween.EASE_OUT)
	_announce_tween.chain().tween_property(_announce_box, "modulate:a", 0.0, 0.6).set_delay(hold_secs)


func get_announcement_text() -> String:
	return _announce_title.text if _announce_title != null and _announce_box.visible else ""


func _build_announcement(root: Control) -> void:
	_announce_box = VBoxContainer.new()
	_announce_box.name = "Announcement"
	_announce_box.set_anchors_preset(Control.PRESET_CENTER_TOP)
	_announce_box.offset_left = -420
	_announce_box.offset_right = 420
	_announce_box.offset_top = 270
	_announce_box.offset_bottom = 370
	_announce_box.pivot_offset = Vector2(420, 50)
	_announce_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_announce_box.alignment = BoxContainer.ALIGNMENT_CENTER
	_announce_box.visible = false
	root.add_child(_announce_box)

	_announce_title = Label.new()
	_announce_title.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_announce_title.add_theme_font_size_override("font_size", 40)
	_announce_title.add_theme_constant_override("outline_size", 10)
	_announce_title.add_theme_color_override("font_outline_color", Color(0.05, 0.03, 0.03))
	_announce_box.add_child(_announce_title)

	_announce_subtitle = Label.new()
	_announce_subtitle.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_announce_subtitle.add_theme_font_size_override("font_size", 20)
	_announce_subtitle.add_theme_constant_override("outline_size", 6)
	_announce_subtitle.add_theme_color_override("font_outline_color", Color(0.05, 0.03, 0.03))
	_announce_subtitle.add_theme_color_override("font_color", Color(0.92, 0.88, 0.82))
	_announce_box.add_child(_announce_subtitle)


func set_account_label(text_value: String) -> void:
	if _account_label != null:
		_account_label.text = text_value


## Loot notification card (top-right). `lines` = [[text, color], ...]. Purely presentational:
## the server already rolled and (for saved heroes) checkpointed the drop.
func show_loot_toast(title: String, lines: Array, footnote: String) -> void:
	if _toast_box == null:
		return
	var card := PanelContainer.new()
	card.mouse_filter = Control.MOUSE_FILTER_IGNORE
	card.add_theme_stylebox_override("panel", _panel_style(Color(0.10, 0.08, 0.05, 0.92), Color(0.95, 0.78, 0.30, 0.9)))
	var vb := VBoxContainer.new()
	vb.mouse_filter = Control.MOUSE_FILTER_IGNORE
	card.add_child(vb)
	var head := Label.new()
	head.text = title
	head.add_theme_font_size_override("font_size", 14)
	head.add_theme_color_override("font_color", Color(1.0, 0.84, 0.40))
	vb.add_child(head)
	for entry in lines:
		var l := Label.new()
		l.text = str(entry[0])
		l.add_theme_font_size_override("font_size", 13)
		l.add_theme_color_override("font_color", entry[1])
		vb.add_child(l)
	if not footnote.is_empty():
		var foot := Label.new()
		foot.text = footnote
		foot.add_theme_font_size_override("font_size", 10)
		foot.add_theme_color_override("font_color", Color(0.70, 0.72, 0.78))
		vb.add_child(foot)
	_toast_box.add_child(card)
	while _toast_box.get_child_count() > MAX_TOASTS:
		var oldest := _toast_box.get_child(0)
		_toast_box.remove_child(oldest)
		oldest.queue_free()
	var tween := card.create_tween()
	tween.tween_interval(TOAST_SECS)
	tween.tween_property(card, "modulate:a", 0.0, 0.5)
	tween.tween_callback(card.queue_free)


func get_combat_log_text() -> String:
	return "\n".join(_log_entries)


func get_toast_count() -> int:
	return _toast_box.get_child_count() if _toast_box != null else 0


func _process(delta: float) -> void:
	for key in _bar_targets.keys():
		if not is_instance_valid(key):
			_bar_targets.erase(key)
			continue
		var bar := key as ProgressBar
		var target: float = _bar_targets[key]
		var rate := bar.max_value * delta * (4.0 if target < bar.value else 1.6)
		bar.value = move_toward(bar.value, target, rate)


## Points a bar at a server value; it eases there in `_process` (`snap` jumps straight to it).
func set_bar(bar: ProgressBar, max_value: float, value: float, snap: bool = false) -> void:
	var new_max := maxf(1.0, max_value)
	var target := clampf(value, 0.0, new_max)
	if snap or not _bar_targets.has(bar) or absf(bar.max_value - new_max) > 0.5:
		bar.max_value = new_max
		bar.value = target
	_bar_targets[bar] = target


static func set_bar_color(bar: ProgressBar, color: Color) -> void:
	var fill := bar.get_theme_stylebox("fill") as StyleBoxFlat
	if fill != null and fill.bg_color != color:
		fill.bg_color = color


## Small frames for every other hero in the room (HP + rage/energy/mana).
func update_party(allies: Array) -> void:
	if _party_list == null:
		return
	var seen := {}
	for ally in allies:
		var ent := ally as WorldEntity
		if ent == null:
			continue
		seen[ent.entity_id] = true
		if not _party_rows.has(ent.entity_id):
			_party_rows[ent.entity_id] = _make_party_row()
		var row: Dictionary = _party_rows[ent.entity_id]
		row.name.text = ent.display_name + ("  (dead)" if ent.hp <= 0.0 else "")
		set_bar(row.hp, ent.max_hp, ent.hp)
		row.hp_text.text = "%d / %d" % [roundi(ent.hp), roundi(ent.max_hp)]
		set_bar(row.res, ent.max_resource, ent.resource)
		set_bar_color(row.res, WorldEntity.resource_color(ent.resource_type))
		row.res.visible = ent.max_resource > 1.0
	for id in _party_rows.keys():
		if not seen.has(id):
			var gone: Dictionary = _party_rows[id]
			_bar_targets.erase(gone.hp)
			_bar_targets.erase(gone.res)
			gone.box.queue_free()
			_party_rows.erase(id)
	_party_panel.visible = not _party_rows.is_empty()


func get_party_size() -> int:
	return _party_rows.size()


func _make_party_row() -> Dictionary:
	var box := VBoxContainer.new()
	box.add_theme_constant_override("separation", 1)
	_party_list.add_child(box)
	var name_label := Label.new()
	name_label.add_theme_font_size_override("font_size", 12)
	name_label.add_theme_color_override("font_color", Color(0.86, 0.95, 0.88))
	box.add_child(name_label)
	var hp_wrap := Control.new()
	hp_wrap.custom_minimum_size = Vector2(256, 14)
	box.add_child(hp_wrap)
	var hp := _make_bar(Color(0.20, 0.76, 0.40), Color(0.09, 0.18, 0.12))
	hp.set_anchors_preset(Control.PRESET_FULL_RECT)
	hp_wrap.add_child(hp)
	var hp_text := Label.new()
	hp_text.set_anchors_preset(Control.PRESET_FULL_RECT)
	hp_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	hp_text.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	hp_text.add_theme_font_size_override("font_size", 9)
	hp_wrap.add_child(hp_text)
	var res := _make_bar(Color(0.26, 0.52, 1.0), Color(0.07, 0.09, 0.16))
	res.custom_minimum_size = Vector2(256, 6)
	box.add_child(res)
	return {"box": box, "name": name_label, "hp": hp, "hp_text": hp_text, "res": res}


## Replaces the tracker with the hero's accepted quests (`Welcome.quests`).
func set_quests(views: Array) -> void:
	_quests.clear()
	_quest_order.clear()
	for v in views:
		if typeof(v) == TYPE_DICTIONARY:
			_quests[str(v.get("quest_id", ""))] = v
			_quest_order.append(str(v.get("quest_id", "")))
	_render_quests()


## Applies one `quest_progressed` view.
func update_quest(view: Dictionary) -> void:
	var id := str(view.get("quest_id", ""))
	if not _quests.has(id):
		_quest_order.append(id)
	_quests[id] = view
	_render_quests()


func get_quest_tracker_text() -> String:
	var lines: PackedStringArray = []
	for id in _quest_order:
		lines.append(quest_lines(_quests[id]))
	return "\n".join(lines)


static func quest_lines(view: Dictionary) -> String:
	var lines: PackedStringArray = [str(view.get("display_name", "")) + ("  (complete)" if bool(view.get("completed", false)) else "")]
	for obj in view.get("objectives", []):
		lines.append("  %s %d/%d" % [str(obj.get("label", "")), int(obj.get("current", 0)), int(obj.get("target", 1))])
	return "\n".join(lines)


func _render_quests() -> void:
	if _quest_list == null:
		return
	for child in _quest_list.get_children():
		_quest_list.remove_child(child)
		child.queue_free()
	_quest_panel.visible = not _quest_order.is_empty()
	var title := Label.new()
	title.text = "Quests"
	title.add_theme_font_size_override("font_size", 14)
	title.add_theme_color_override("font_color", Color(0.92, 0.74, 0.36))
	_quest_list.add_child(title)
	for id in _quest_order:
		var view: Dictionary = _quests[id]
		var done := bool(view.get("completed", false))
		var name_label := Label.new()
		name_label.text = str(view.get("display_name", id)) + ("  ✔" if done else "")
		name_label.add_theme_font_size_override("font_size", 13)
		name_label.add_theme_color_override("font_color", Color(0.4, 0.9, 0.55) if done else Color(0.92, 0.9, 0.84))
		_quest_list.add_child(name_label)
		for obj in view.get("objectives", []):
			var line := Label.new()
			var current := int(obj.get("current", 0))
			var target := int(obj.get("target", 1))
			line.text = "   %s  %d/%d" % [str(obj.get("label", "")), current, target]
			line.add_theme_font_size_override("font_size", 12)
			line.add_theme_color_override("font_color", Color(0.62, 0.66, 0.74) if current < target else Color(0.4, 0.9, 0.55))
			_quest_list.add_child(line)
		if done:
			var hint := Label.new()
			hint.text = "   Turn in from the Hero window (I)"
			hint.add_theme_font_size_override("font_size", 11)
			hint.add_theme_color_override("font_color", Color(0.62, 0.66, 0.74))
			_quest_list.add_child(hint)


func _build_quest_tracker(root: Control) -> void:
	_left_column = VBoxContainer.new()
	_left_column.name = "LeftColumn"
	_left_column.offset_left = 12
	_left_column.offset_right = 292
	_left_column.offset_top = 96
	_left_column.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_left_column.add_theme_constant_override("separation", 8)
	root.add_child(_left_column)

	_party_panel = PanelContainer.new()
	_party_panel.name = "PartyFrames"
	_party_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_party_panel.visible = false
	_party_panel.add_theme_stylebox_override("panel", _panel_style(Color(0.07, 0.08, 0.11, 0.78), Color(0.36, 0.62, 0.42, 0.6)))
	_left_column.add_child(_party_panel)
	_party_list = VBoxContainer.new()
	_party_list.add_theme_constant_override("separation", 4)
	_party_panel.add_child(_party_list)

	_quest_panel = PanelContainer.new()
	_quest_panel.name = "QuestTracker"
	_quest_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_quest_panel.visible = false
	_quest_panel.add_theme_stylebox_override("panel", _panel_style(Color(0.07, 0.08, 0.11, 0.72), Color(0.72, 0.56, 0.26, 0.5)))
	_left_column.add_child(_quest_panel)
	_quest_list = VBoxContainer.new()
	_quest_list.add_theme_constant_override("separation", 2)
	_quest_panel.add_child(_quest_list)


func _build_toasts(root: Control) -> void:
	_toast_box = VBoxContainer.new()
	_toast_box.name = "LootToasts"
	_toast_box.anchor_left = 1.0
	_toast_box.anchor_right = 1.0
	_toast_box.offset_left = -300
	_toast_box.offset_right = -14
	_toast_box.offset_top = 92 + MINIMAP_SIZE + 10
	_toast_box.offset_bottom = 640
	_toast_box.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_toast_box.add_theme_constant_override("separation", 6)
	root.add_child(_toast_box)


func spawn_floating_text(camera: Camera3D, world_pos: Vector3, text_value: String, color: Color, is_crit: bool = false) -> void:
	if _floating_layer == null or camera == null:
		return
	var popup := FloatingCombatText.new()
	_floating_layer.add_child(popup)
	popup.setup(camera, world_pos, text_value, color, is_crit)


func _build_ui() -> void:
	# Floating text layer sits beneath interactive HUD chrome and ignores mouse input.
	_floating_layer = Control.new()
	_floating_layer.name = "FloatingCombatTextLayer"
	_floating_layer.set_anchors_preset(Control.PRESET_FULL_RECT)
	_floating_layer.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(_floating_layer)

	var root := Control.new()
	root.name = "HUDRoot"
	root.mouse_filter = Control.MOUSE_FILTER_IGNORE
	add_child(root)
	_hud_root = root
	_fit_hud_root()
	if root.get_viewport() != null:
		root.get_viewport().size_changed.connect(_fit_hud_root)

	_build_top_bar(root)
	_build_target_frame(root)
	_build_bottom_action_bar(root)
	_build_combat_log(root)
	_build_announcement(root)
	_build_toasts(root)
	_build_quest_tracker(root)
	_build_boss_bar(root)
	_build_maps(root)


## Keeps the scaled HUD root covering the whole screen.
func _fit_hud_root() -> void:
	if _hud_root == null or not _hud_root.is_inside_tree():
		return
	_hud_root.scale = Vector2(UI_SCALE, UI_SCALE)
	_hud_root.position = Vector2.ZERO
	_hud_root.size = _hud_root.get_viewport_rect().size / UI_SCALE


func _build_maps(root: Control) -> void:
	_minimap = ZoneMap.new()
	_minimap.name = "Minimap"
	_minimap.anchor_left = 1.0
	_minimap.anchor_right = 1.0
	_minimap.offset_left = -MINIMAP_SIZE - 12.0
	_minimap.offset_right = -12.0
	_minimap.offset_top = 92.0
	_minimap.offset_bottom = 92.0 + MINIMAP_SIZE
	root.add_child(_minimap)

	_site_prompt = UiKit.button("")
	_site_prompt.name = "SitePrompt"
	_site_prompt.hide()
	_site_prompt.set_anchors_preset(Control.PRESET_CENTER_BOTTOM)
	_site_prompt.offset_left = -156
	_site_prompt.offset_right = 156
	_site_prompt.offset_top = -225
	_site_prompt.offset_bottom = -185
	_site_prompt.add_theme_color_override("font_color", UiKit.GOLD)
	_site_prompt.pressed.connect(func() -> void: site_requested.emit())
	root.add_child(_site_prompt)

	_full_map = ZoneMap.new()
	_full_map.name = "ZoneMapFull"
	_full_map.detailed = true
	_full_map.anchor_left = 0.5
	_full_map.anchor_right = 0.5
	_full_map.anchor_top = 0.5
	_full_map.anchor_bottom = 0.5
	_full_map.offset_left = -430.0
	_full_map.offset_right = 430.0
	_full_map.offset_top = -300.0
	_full_map.offset_bottom = 300.0
	_full_map.visible = false
	_full_map.walk_requested.connect(func(destination: Vector3) -> void:
		_full_map.hide()
		map_walk_requested.emit(destination)
	)
	root.add_child(_full_map)

	_attack_move_hint = Label.new()
	_attack_move_hint.text = "ATTACK-MOVE: click the ground or a monster  (Esc / right-click cancels)"
	_attack_move_hint.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_attack_move_hint.add_theme_font_size_override("font_size", 14)
	_attack_move_hint.add_theme_color_override("font_color", Color(1.0, 0.55, 0.35))
	_attack_move_hint.add_theme_color_override("font_outline_color", Color(0, 0, 0))
	_attack_move_hint.add_theme_constant_override("outline_size", 4)
	_attack_move_hint.anchor_left = 0.5
	_attack_move_hint.anchor_right = 0.5
	_attack_move_hint.anchor_top = 1.0
	_attack_move_hint.anchor_bottom = 1.0
	_attack_move_hint.offset_left = -300.0
	_attack_move_hint.offset_right = 300.0
	_attack_move_hint.offset_top = -214.0
	_attack_move_hint.offset_bottom = -194.0
	_attack_move_hint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_attack_move_hint.visible = false
	root.add_child(_attack_move_hint)


## Zone layout for both maps (after every `Welcome`).
func set_map_zone(title: String, obstacles: Array, waypoint: Dictionary, altars: Array,
		chart: Texture2D = null, half_extent := 40.0, sites: Array = []) -> void:
	for m in [_minimap, _full_map]:
		if m != null:
			m.set_zone(title, obstacles, waypoint, altars, chart, half_extent, sites)


func show_site_prompt(site: Dictionary, guest: bool) -> void:
	_site_prompt.visible = not site.is_empty()
	if site.is_empty():
		return
	var action := "Visit"
	if site.service == "training":
		action = "Attack"
	elif guest:
		action = "Inspect"
	_site_prompt.text = "[F]  %s  ·  %s" % [action, site.display_name]
	_site_prompt.tooltip_text = site.hint


func set_map_markers(markers: Array) -> void:
	if _minimap != null:
		_minimap.set_markers(markers)
	if _full_map != null and _full_map.visible:
		_full_map.set_markers(markers)
	elif _full_map != null:
		_full_map.markers = markers


func toggle_full_map() -> void:
	if _full_map != null:
		_full_map.visible = not _full_map.visible
		_full_map.queue_redraw()


func set_full_map_visible(shown: bool) -> void:
	if _full_map != null:
		_full_map.visible = shown


func is_full_map_visible() -> bool:
	return _full_map != null and _full_map.visible


func get_minimap() -> ZoneMap:
	return _minimap


func set_attack_move_armed(armed: bool) -> void:
	if _attack_move_hint != null:
		_attack_move_hint.visible = armed


func is_attack_move_hint_visible() -> bool:
	return _attack_move_hint != null and _attack_move_hint.visible


func _build_top_bar(root: Control) -> void:
	var bar := PanelContainer.new()
	_top_bar = bar
	bar.set_anchors_preset(Control.PRESET_TOP_WIDE)
	bar.offset_left = 10
	bar.offset_right = -10
	bar.offset_top = 8
	bar.offset_bottom = 84
	bar.add_theme_stylebox_override("panel", _panel_style(Color(0.08, 0.09, 0.13, 0.88), Color(0.68, 0.52, 0.24, 0.7)))
	root.add_child(bar)

	var rows := VBoxContainer.new()
	_desktop_rows = rows
	rows.add_theme_constant_override("separation", 4)
	bar.add_child(rows)
	var hbox := HBoxContainer.new()
	hbox.add_theme_constant_override("separation", 10)
	rows.add_child(hbox)
	# Second row: sandbox / dev connection controls (online play goes through the Online window).
	var dev := HBoxContainer.new()
	dev.add_theme_constant_override("separation", 8)
	rows.add_child(dev)
	var dev_label := Label.new()
	dev_label.text = "Sandbox:"
	dev_label.add_theme_font_size_override("font_size", 12)
	dev_label.add_theme_color_override("font_color", Color(0.62, 0.66, 0.74))
	dev.add_child(dev_label)

	var title := Label.new()
	title.text = "BLACK ROAD RPG"
	title.add_theme_font_size_override("font_size", 15)
	title.add_theme_color_override("font_color", Color(0.92, 0.74, 0.36))
	hbox.add_child(title)

	_status_label = Label.new()
	_status_label.text = "Disconnected"
	_status_label.add_theme_font_size_override("font_size", 13)
	hbox.add_child(_status_label)

	_zone_label = Label.new()
	_zone_label.text = "Zone: sanctuary_town"
	_zone_label.add_theme_font_size_override("font_size", 13)
	_zone_label.add_theme_color_override("font_color", Color(0.75, 0.80, 0.88))
	hbox.add_child(_zone_label)

	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	hbox.add_child(spacer)

	_account_label = Label.new()
	_account_label.text = "Offline sandbox"
	_account_label.add_theme_font_size_override("font_size", 12)
	_account_label.add_theme_color_override("font_color", Color(0.75, 0.80, 0.88))
	hbox.add_child(_account_label)

	var online_btn := Button.new()
	online_btn.text = "Online [L]"
	online_btn.focus_mode = Control.FOCUS_NONE
	online_btn.pressed.connect(func() -> void: online_requested.emit())
	hbox.add_child(online_btn)

	var hero_btn := Button.new()
	hero_btn.text = "Hero [I]"
	hero_btn.focus_mode = Control.FOCUS_NONE
	hero_btn.pressed.connect(func() -> void: character_window_requested.emit())
	hbox.add_child(hero_btn)

	_url_input = LineEdit.new()
	_url_input.text = "ws://127.0.0.1:8100/ws"
	_url_input.custom_minimum_size = Vector2(195, 28)
	_url_input.placeholder_text = "ws://127.0.0.1:8100/ws"
	dev.add_child(_url_input)

	_name_input = LineEdit.new()
	_name_input.text = "Vanguard"
	_name_input.custom_minimum_size = Vector2(96, 28)
	_name_input.placeholder_text = "Hero Name"
	dev.add_child(_name_input)

	_class_select = OptionButton.new()
	_class_select.custom_minimum_size = Vector2(130, 28)
	_class_select.item_selected.connect(func(_index: int) -> void: hero_class_changed.emit(get_hello_options()))
	dev.add_child(_class_select)

	var lvl_label := Label.new()
	lvl_label.text = "Lvl"
	lvl_label.add_theme_font_size_override("font_size", 12)
	lvl_label.add_theme_color_override("font_color", Color(0.62, 0.66, 0.74))
	dev.add_child(lvl_label)
	_level_input = SpinBox.new()
	_level_input.min_value = 1
	_level_input.max_value = 100
	_level_input.value = 1
	_level_input.custom_minimum_size = Vector2(70, 28)
	_level_input.tooltip_text = "Sandbox hero level (applies on Connect WS / Local Mock)"
	_level_input.get_line_edit().focus_mode = Control.FOCUS_CLICK
	dev.add_child(_level_input)

	_format_select = OptionButton.new()
	_format_select.add_item("JSON", GameTransport.WireFormat.JSON)
	_format_select.add_item("MsgPack", GameTransport.WireFormat.MSGPACK)
	dev.add_child(_format_select)

	var ws_btn := Button.new()
	ws_btn.text = "Connect WS"
	ws_btn.pressed.connect(func() -> void:
		var fmt := _format_select.get_selected_id() as GameTransport.WireFormat
		connect_ws_requested.emit(_url_input.text, fmt, get_hello_options())
	)
	dev.add_child(ws_btn)

	var mock_btn := Button.new()
	mock_btn.text = "Local Mock"
	mock_btn.pressed.connect(func() -> void: start_mock_requested.emit(get_hello_options()))
	dev.add_child(mock_btn)

	var practice_btn := UiKit.button("Playground")
	practice_btn.tooltip_text = "Practice in a private room with a temporary hero"
	practice_btn.pressed.connect(func() -> void: playground_requested.emit())
	dev.add_child(practice_btn)

	var dc_btn := Button.new()
	dc_btn.text = "Disconnect"
	dc_btn.pressed.connect(func() -> void: disconnect_requested.emit())
	dev.add_child(dc_btn)

	_lock_btn = Button.new()
	_lock_btn.text = "Cam: Locked [Y]"
	_lock_btn.pressed.connect(func() -> void: toggle_camera_lock_requested.emit())
	hbox.add_child(_lock_btn)

	_telemetry_label = Label.new()
	_telemetry_label.text = "Tick #0 | 0.0 Hz | 0 FPS"
	_telemetry_label.add_theme_font_size_override("font_size", 12)
	_telemetry_label.add_theme_color_override("font_color", Color(0.68, 0.72, 0.80))
	hbox.add_child(_telemetry_label)


## Wide bar under the top bar for the zone's boss (the target frame moves down to make room).
func update_boss_bar(entity: WorldEntity, phase_text: String = "") -> void:
	if _boss_panel == null:
		return
	var shown := entity != null and entity.displayed_hp() > 0.0
	if _boss_panel.visible != shown:
		_boss_panel.visible = shown
		_target_panel.offset_top = 166 if shown else 94
		_target_panel.offset_bottom = 256 if shown else 184
	if not shown:
		_boss_id = 0
		return
	var fresh := entity.entity_id != _boss_id
	_boss_id = entity.entity_id
	_boss_name_label.text = entity.display_name.to_upper()
	_boss_phase_label.text = phase_text
	_boss_phase_label.visible = not phase_text.is_empty()
	var health := entity.displayed_hp()
	set_bar(_boss_hp_bar, entity.max_hp, health, fresh)
	_boss_hp_text.text = "%d / %d  (%.1f%%)" % [roundi(health), roundi(entity.max_hp), 100.0 * clampf(health / maxf(1.0, entity.max_hp), 0.0, 1.0)]


func get_boss_bar_text() -> String:
	if _boss_panel == null or not _boss_panel.visible:
		return ""
	return "%s %s %s" % [_boss_name_label.text, _boss_phase_label.text, _boss_hp_text.text]


func _build_boss_bar(root: Control) -> void:
	_boss_panel = PanelContainer.new()
	_boss_panel.name = "BossBar"
	_boss_panel.anchor_left = 0.5
	_boss_panel.anchor_right = 0.5
	_boss_panel.offset_left = -300
	_boss_panel.offset_right = 300
	_boss_panel.offset_top = 92
	_boss_panel.offset_bottom = 158
	_boss_panel.visible = false
	_boss_panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_boss_panel.add_theme_stylebox_override("panel", _panel_style(Color(0.10, 0.06, 0.05, 0.92), Color(1.0, 0.55, 0.18, 0.9)))
	root.add_child(_boss_panel)

	var vbox := VBoxContainer.new()
	vbox.add_theme_constant_override("separation", 3)
	_boss_panel.add_child(vbox)
	var head := HBoxContainer.new()
	vbox.add_child(head)
	_boss_name_label = Label.new()
	_boss_name_label.add_theme_font_size_override("font_size", 15)
	_boss_name_label.add_theme_color_override("font_color", Color(1.0, 0.82, 0.5))
	head.add_child(_boss_name_label)
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(spacer)
	_boss_phase_label = Label.new()
	_boss_phase_label.add_theme_font_size_override("font_size", 13)
	_boss_phase_label.add_theme_color_override("font_color", Color(1.0, 0.6, 0.3))
	head.add_child(_boss_phase_label)

	var wrap := Control.new()
	wrap.custom_minimum_size = Vector2(580, 24)
	vbox.add_child(wrap)
	_boss_hp_bar = _make_bar(Color(0.86, 0.30, 0.14), Color(0.16, 0.07, 0.05))
	_boss_hp_bar.set_anchors_preset(Control.PRESET_FULL_RECT)
	wrap.add_child(_boss_hp_bar)
	_boss_hp_text = Label.new()
	_boss_hp_text.set_anchors_preset(Control.PRESET_FULL_RECT)
	_boss_hp_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_boss_hp_text.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_boss_hp_text.add_theme_font_size_override("font_size", 12)
	wrap.add_child(_boss_hp_text)


func _build_target_frame(root: Control) -> void:
	_target_panel = PanelContainer.new()
	_target_panel.anchor_left = 0.5
	_target_panel.anchor_right = 0.5
	_target_panel.anchor_top = 0.0
	_target_panel.anchor_bottom = 0.0
	_target_panel.offset_left = -180
	_target_panel.offset_right = 180
	_target_panel.offset_top = 94
	_target_panel.offset_bottom = 184
	_target_panel.visible = false
	_target_panel.add_theme_stylebox_override("panel", _panel_style(Color(0.11, 0.08, 0.10, 0.90), Color(0.84, 0.28, 0.24, 0.85)))
	root.add_child(_target_panel)

	var vbox := VBoxContainer.new()
	vbox.add_theme_constant_override("separation", 4)
	_target_panel.add_child(vbox)

	_target_name_label = Label.new()
	_target_name_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_target_name_label.add_theme_font_size_override("font_size", 14)
	_target_name_label.add_theme_color_override("font_color", Color(0.98, 0.88, 0.84))
	vbox.add_child(_target_name_label)

	var bar_wrap := Control.new()
	bar_wrap.custom_minimum_size = Vector2(330, 22)
	vbox.add_child(bar_wrap)

	_target_hp_bar = _make_bar(Color(0.82, 0.22, 0.20), Color(0.18, 0.08, 0.09))
	_target_hp_bar.set_anchors_preset(Control.PRESET_FULL_RECT)
	bar_wrap.add_child(_target_hp_bar)

	_target_hp_text = Label.new()
	_target_hp_text.set_anchors_preset(Control.PRESET_FULL_RECT)
	_target_hp_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_target_hp_text.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_target_hp_text.add_theme_font_size_override("font_size", 12)
	bar_wrap.add_child(_target_hp_text)

	_target_res_wrap = Control.new()
	_target_res_wrap.custom_minimum_size = Vector2(330, 12)
	vbox.add_child(_target_res_wrap)
	_target_res_bar = _make_bar(Color(0.26, 0.52, 1.0), Color(0.07, 0.09, 0.16))
	_target_res_bar.set_anchors_preset(Control.PRESET_FULL_RECT)
	_target_res_wrap.add_child(_target_res_bar)
	_target_res_text = Label.new()
	_target_res_text.set_anchors_preset(Control.PRESET_FULL_RECT)
	_target_res_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_target_res_text.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_target_res_text.add_theme_font_size_override("font_size", 9)
	_target_res_wrap.add_child(_target_res_text)

	_target_status_label = Label.new()
	_target_status_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_target_status_label.add_theme_font_size_override("font_size", 11)
	_target_status_label.add_theme_color_override("font_color", Color(1.0, 0.84, 0.42))
	vbox.add_child(_target_status_label)


func _build_bottom_action_bar(root: Control) -> void:
	var panel := PanelContainer.new()
	panel.anchor_left = 0.5
	panel.anchor_right = 0.5
	panel.anchor_top = 1.0
	panel.anchor_bottom = 1.0
	panel.offset_left = -280
	panel.offset_right = 280
	panel.offset_top = -140
	panel.offset_bottom = -10
	panel.grow_horizontal = Control.GROW_DIRECTION_BOTH
	panel.grow_vertical = Control.GROW_DIRECTION_BEGIN
	panel.add_theme_stylebox_override("panel", _panel_style(Color(0.08, 0.09, 0.13, 0.90), Color(0.72, 0.56, 0.26, 0.85)))
	root.add_child(panel)

	var vbox := VBoxContainer.new()
	vbox.add_theme_constant_override("separation", 4)
	panel.add_child(vbox)

	_player_name_label = Label.new()
	_player_name_label.text = "Awaiting Snapshot..."
	_player_name_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_player_name_label.add_theme_font_size_override("font_size", 13)
	_player_name_label.add_theme_color_override("font_color", Color(0.92, 0.88, 0.78))
	vbox.add_child(_player_name_label)

	# HP bar
	var hp_wrap := Control.new()
	hp_wrap.custom_minimum_size = Vector2(300, 18)
	vbox.add_child(hp_wrap)
	_player_hp_bar = _make_bar(Color(0.20, 0.76, 0.40), Color(0.09, 0.18, 0.12))
	_player_hp_bar.set_anchors_preset(Control.PRESET_FULL_RECT)
	hp_wrap.add_child(_player_hp_bar)
	_player_hp_text = Label.new()
	_player_hp_text.set_anchors_preset(Control.PRESET_FULL_RECT)
	_player_hp_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_player_hp_text.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_player_hp_text.add_theme_font_size_override("font_size", 12)
	hp_wrap.add_child(_player_hp_text)

	# Resource bar
	var res_wrap := Control.new()
	res_wrap.custom_minimum_size = Vector2(300, 13)
	vbox.add_child(res_wrap)
	_player_res_bar = _make_bar(Color(0.88, 0.58, 0.18), Color(0.18, 0.13, 0.07))
	_player_res_bar.set_anchors_preset(Control.PRESET_FULL_RECT)
	res_wrap.add_child(_player_res_bar)
	_player_res_text = Label.new()
	_player_res_text.set_anchors_preset(Control.PRESET_FULL_RECT)
	_player_res_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_player_res_text.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_player_res_text.add_theme_font_size_override("font_size", 10)
	res_wrap.add_child(_player_res_text)

	# Experience bar
	var xp_wrap := Control.new()
	xp_wrap.custom_minimum_size = Vector2(300, 10)
	vbox.add_child(xp_wrap)
	_player_xp_bar = _make_bar(Color(0.62, 0.42, 0.95), Color(0.12, 0.09, 0.2))
	_player_xp_bar.set_anchors_preset(Control.PRESET_FULL_RECT)
	_player_xp_bar.value = 0.0
	xp_wrap.add_child(_player_xp_bar)
	_player_xp_text = Label.new()
	_player_xp_text.set_anchors_preset(Control.PRESET_FULL_RECT)
	_player_xp_text.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_player_xp_text.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_player_xp_text.add_theme_font_size_override("font_size", 9)
	xp_wrap.add_child(_player_xp_text)

	# Q W E R D ability hotkey bar (pure intent buttons — zero hardcoded class logic)
	var skills := HBoxContainer.new()
	skills.alignment = BoxContainer.ALIGNMENT_CENTER
	skills.add_theme_constant_override("separation", 4)
	vbox.add_child(skills)

	for slot in Protocol.HOTKEY_SLOTS:
		var btn := Button.new()
		btn.text = "%s\n—" % slot.to_upper()
		btn.custom_minimum_size = Vector2(60, 36)
		btn.focus_mode = Control.FOCUS_NONE
		btn.add_theme_font_size_override("font_size", 11)
		btn.clip_text = true
		var captured_slot: String = slot
		btn.pressed.connect(func() -> void: ability_slot_clicked.emit(captured_slot))
		skills.add_child(btn)
		_ability_buttons[slot] = btn

	# Potion belt (keys 1-4): whatever consumables the server says the hero carries.
	var gap := VSeparator.new()
	gap.custom_minimum_size = Vector2(10, 0)
	skills.add_child(gap)
	for i in InputController.BELT_SLOTS:
		var potion := Button.new()
		potion.text = "%d\n—" % (i + 1)
		potion.custom_minimum_size = Vector2(52, 36)
		potion.focus_mode = Control.FOCUS_NONE
		potion.add_theme_font_size_override("font_size", 10)
		potion.clip_text = true
		potion.text_overrun_behavior = TextServer.OVERRUN_TRIM_ELLIPSIS
		var index := i
		potion.pressed.connect(func() -> void: consumable_slot_clicked.emit(index))
		skills.add_child(potion)
		_belt_buttons.append(potion)

	# Cast bar floats just above the action bar while a cast-time ability charges.
	_cast_bar = _make_bar(Color(0.62, 0.48, 1.0), Color(0.12, 0.10, 0.2))
	_cast_bar.anchor_left = 0.5
	_cast_bar.anchor_right = 0.5
	_cast_bar.anchor_top = 1.0
	_cast_bar.anchor_bottom = 1.0
	_cast_bar.offset_left = -150
	_cast_bar.offset_right = 150
	_cast_bar.offset_top = -172
	_cast_bar.offset_bottom = -152
	_cast_bar.visible = false
	root.add_child(_cast_bar)
	_cast_label = Label.new()
	_cast_label.set_anchors_preset(Control.PRESET_FULL_RECT)
	_cast_label.horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	_cast_label.vertical_alignment = VERTICAL_ALIGNMENT_CENTER
	_cast_label.add_theme_font_size_override("font_size", 12)
	_cast_bar.add_child(_cast_label)


func _build_combat_log(root: Control) -> void:
	var panel := PanelContainer.new()
	panel.anchor_left = 0.0
	panel.anchor_right = 0.0
	panel.anchor_top = 1.0
	panel.anchor_bottom = 1.0
	panel.offset_left = 10
	panel.offset_right = 330
	panel.offset_top = -150
	panel.offset_bottom = -10
	panel.mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel.add_theme_stylebox_override("panel", _panel_style(Color(0.06, 0.07, 0.10, 0.78), Color(0.32, 0.34, 0.42, 0.55)))
	root.add_child(panel)

	var vbox := VBoxContainer.new()
	vbox.mouse_filter = Control.MOUSE_FILTER_IGNORE
	panel.add_child(vbox)

	_log_label = RichTextLabel.new()
	_log_label.bbcode_enabled = true
	_log_label.fit_content = false
	_log_label.scroll_following = true
	_log_label.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_log_label.mouse_filter = Control.MOUSE_FILTER_IGNORE
	_log_label.add_theme_font_size_override("normal_font_size", 11)
	vbox.add_child(_log_label)

	var hint := Label.new()
	hint.text = "RMB Move/Attack · A+Click Attack-move · S Stop · QWERD Skills · M Map · I Hero · L Online"
	_control_hint = hint
	hint.add_theme_font_size_override("font_size", 10)
	hint.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	hint.add_theme_color_override("font_color", Color(0.62, 0.66, 0.74))
	hint.mouse_filter = Control.MOUSE_FILTER_IGNORE
	vbox.add_child(hint)


static func _panel_style(bg: Color, border: Color) -> StyleBoxFlat:
	var s := StyleBoxFlat.new()
	s.bg_color = bg
	s.border_color = border
	s.set_border_width_all(1)
	s.set_corner_radius_all(6)
	s.content_margin_left = 10
	s.content_margin_right = 10
	s.content_margin_top = 6
	s.content_margin_bottom = 6
	return s


static func _make_bar(fill_color: Color, bg_color: Color) -> ProgressBar:
	var bar := ProgressBar.new()
	bar.show_percentage = false
	bar.step = 0.0
	var bg := StyleBoxFlat.new()
	bg.bg_color = bg_color
	bg.set_corner_radius_all(3)
	var fill := StyleBoxFlat.new()
	fill.bg_color = fill_color
	fill.set_corner_radius_all(3)
	bar.add_theme_stylebox_override("background", bg)
	bar.add_theme_stylebox_override("fill", fill)
	return bar
