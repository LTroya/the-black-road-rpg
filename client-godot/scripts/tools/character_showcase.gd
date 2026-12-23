extends Node3D
## Character showcase: every hero rig side by side, stepping through all of their animation clips.
##
## Run:   godot --path client-godot res://scenes/tools/character_showcase.tscn
## Keys:  Space = pause/resume auto-cycle · Right/N = next clip · Left = previous clip
##        V = switch forms · R = toggle turntable · 1-9, 0, - = jump to clip index
## Shots: append `-- --shots=/abs/dir` to save one PNG per step (mid-clip) and quit.

const SPACING := 2.1
const LOOP_HOLD_SECS := 2.6
const ONESHOT_PAD_SECS := 0.7

var _rigs: Array[CharacterRig] = []
var _labels: Array[Label3D] = []
var _entries: Array[Dictionary] = []
var _evolved := false
var _sequences: Array[PackedStringArray] = []
var _step: int = 0
var _take: int = 0
var _step_timer: float = 0.0
var _step_duration: float = 1.0
var _paused: bool = false
var _turntable: bool = false
var _shots_dir: String = ""
var _hud: Label = null


func _ready() -> void:
	for arg in OS.get_cmdline_user_args():
		if arg.begins_with("--shots="):
			_shots_dir = arg.trim_prefix("--shots=")
		if arg == "--evolution":
			_evolved = true
	var roster: Array = PlaygroundHUD.read_catalog().get("roster", [])
	if roster.is_empty():
		roster = MainClient._load_class_choices()
	_build_stage(roster.size())
	var x := -SPACING * (roster.size() - 1) * 0.5
	for entry in roster:
		var class_id := str(entry["id"])
		var rig := _create_rig(entry)
		if rig == null:
			push_warning("No rig for %s" % class_id)
			continue
		rig.position = Vector3(x, 0.0, 0.0)
		add_child(rig)
		_rigs.append(rig)
		_entries.append(entry)
		# Keep signature actions in the same columns for all heroes. An
		# additional basic attack gets its own step after the four skills.
		var seq := PackedStringArray(CharacterRig.BASE_CLIPS)
		var variants := CharacterRig.OPTIONAL_BASE_CLIPS.filter(rig.clips().has)
		seq.append(variants.pop_front() if not variants.is_empty() else "Idle")
		seq.append_array(rig.signature_clips())
		seq.append_array(PackedStringArray(variants))
		_sequences.append(seq)
		var label := Label3D.new()
		label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		label.font_size = 36
		label.pixel_size = 0.004
		label.outline_size = 10
		label.position = Vector3(x, 2.6, 0.0)
		add_child(label)
		_labels.append(label)
		x += SPACING
	_apply_step()
	if not _shots_dir.is_empty():
		_run_shots.call_deferred()


func _create_rig(entry: Dictionary) -> CharacterRig:
	var base := "rig_" + str(entry.id)
	var evolution := base + "_evolution"
	return CharacterRig.create(evolution if _evolved and CharacterRig.has_rig(evolution) else base)


func _update_label(i: int) -> void:
	var entry := _entries[i]
	var form := "evolution_name" if _rigs[i].rig_id.ends_with("_evolution") else "hero_name"
	var title := str(entry.get(form, entry.get("display_name", entry.id)))
	_labels[i].text = "%s\n%s" % [title, _clip_at(i)]


func _toggle_forms() -> void:
	_evolved = not _evolved
	for i in _rigs.size():
		var previous := _rigs[i]
		var next := _create_rig(_entries[i])
		if next == null:
			continue
		next.transform = previous.transform
		next.process_mode = previous.process_mode
		add_child(next)
		next.inherit_playback(previous)
		previous.hide()
		previous.queue_free()
		_rigs[i] = next
		_update_label(i)


func _process(delta: float) -> void:
	if _turntable and not _paused:
		for rig in _rigs:
			rig.rotation.y += delta * 0.8
	if _paused or not _shots_dir.is_empty():
		return
	_step_timer += delta
	if _step_timer >= _step_duration:
		_step += 1
		_apply_step()


func _unhandled_input(event: InputEvent) -> void:
	var key := event as InputEventKey
	if key == null or not key.pressed or key.echo:
		return
	match key.keycode:
		KEY_SPACE:
			_paused = not _paused
			for child in get_children():
				if child is CharacterRig or child is AbilityVfx:
					child.process_mode = PROCESS_MODE_DISABLED if _paused else PROCESS_MODE_INHERIT
		KEY_V:
			_toggle_forms()
		KEY_0:
			_step = 9
			_apply_step()
		KEY_MINUS:
			_step = 10
			_apply_step()
		KEY_RIGHT, KEY_N:
			_step += 1
			_apply_step()
		KEY_LEFT:
			_step = maxi(0, _step - 1)
			_apply_step()
		KEY_R:
			_turntable = not _turntable
			if not _turntable:
				for rig in _rigs:
					rig.rotation.y = 0.0
		_:
			if key.keycode >= KEY_1 and key.keycode <= KEY_9:
				_step = key.keycode - KEY_1
				_apply_step()
	_update_hud()


func _max_steps() -> int:
	var n := 0
	for seq in _sequences:
		n = maxi(n, seq.size())
	return n


func _apply_step() -> void:
	_take += 1
	_step %= maxi(1, _max_steps())
	_step_timer = 0.0
	_step_duration = LOOP_HOLD_SECS
	for child in get_children():
		if child is AbilityVfx:
			child.queue_free()
	for i in _rigs.size():
		var clip := _clip_at(i)
		_rigs[i].preview_clip(clip)
		if clip == "Attack_Cast" and _rigs[i].projectile_mesh != null:
			_rigs[i].at_impact(_show_shot.bind(i, _take))
		_update_label(i)
		if not CharacterRig.LOOPING_CLIPS.has(clip):
			_step_duration = maxf(_step_duration, _rigs[i].clip_length(clip) + ONESHOT_PAD_SECS)
	_update_hud()


func _clip_at(i: int) -> String:
	return _sequences[i][_step] if _step < _sequences[i].size() else "Idle"


func _show_shot(i: int, take: int) -> void:
	if take != _take:
		return
	var rig := _rigs[i]
	var start := rig.projectile_origin(rig.global_position)
	var end := start + rig.global_basis.z * 3.25 + Vector3.DOWN * 0.35
	AbilityVfx.spawn_bolt(self, start, end, rig.projectile_color, Callable(), rig.projectile_mesh)


func _update_hud() -> void:
	if _hud == null:
		return
	_hud.text = "Clip %d/%d   [Space] %s   [←/→] clip   [1-9, 0, -] jump   [V] forms   [R] turntable %s" % [
		(_step % maxi(1, _max_steps())) + 1, _max_steps(),
		"resume" if _paused else "pause", "on" if _turntable else "off"]


func _run_shots() -> void:
	DirAccess.make_dir_recursive_absolute(_shots_dir)
	for s in _max_steps():
		_step = s
		_apply_step()
		# Capture mid-action for one-shots, a settled pose for loops.
		var shortest_oneshot := INF
		for i in _rigs.size():
			var clip := _clip_at(i)
			if not CharacterRig.LOOPING_CLIPS.has(clip):
				shortest_oneshot = minf(shortest_oneshot, _rigs[i].clip_length(clip))
		var wait := 0.9 if shortest_oneshot == INF else shortest_oneshot * 0.45
		await get_tree().create_timer(wait).timeout
		await RenderingServer.frame_post_draw
		var img := get_viewport().get_texture().get_image()
		img.save_png("%s/step_%02d.png" % [_shots_dir, s])
		print("showcase: saved step %d" % s)
	get_tree().quit()


func _build_stage(count: int) -> void:
	var env := WorldEnvironment.new()
	var e := Environment.new()
	e.background_mode = Environment.BG_COLOR
	e.background_color = Color(0.09, 0.10, 0.13)
	e.ambient_light_source = Environment.AMBIENT_SOURCE_COLOR
	e.ambient_light_color = Color(0.55, 0.58, 0.66)
	e.ambient_light_energy = 0.55
	e.tonemap_mode = Environment.TONE_MAPPER_FILMIC
	env.environment = e
	add_child(env)

	var sun := DirectionalLight3D.new()
	sun.rotation_degrees = Vector3(-48.0, 28.0, 0.0)
	sun.light_energy = 1.25
	sun.shadow_enabled = true
	add_child(sun)
	var rim := DirectionalLight3D.new()
	rim.rotation_degrees = Vector3(-25.0, 200.0, 0.0)
	rim.light_energy = 0.55
	rim.light_color = Color(0.70, 0.80, 1.0)
	add_child(rim)

	var ground := MeshInstance3D.new()
	var plane := PlaneMesh.new()
	plane.size = Vector2(14.0, 8.0)
	ground.mesh = plane
	var gmat := StandardMaterial3D.new()
	gmat.albedo_color = Color(0.11, 0.105, 0.10)
	gmat.roughness = 0.95
	ground.material_override = gmat
	add_child(ground)

	var cam := Camera3D.new()
	# Keep the whole roster in frame whatever the window shape (tiling WMs resize freely).
	cam.keep_aspect = Camera3D.KEEP_WIDTH
	cam.projection = Camera3D.PROJECTION_ORTHOGONAL
	cam.size = SPACING * count + 0.55
	cam.position = Vector3(0.0, 1.75, 9.2)
	add_child(cam)
	cam.look_at(Vector3(0.0, 1.0, 0.0))
	cam.current = true

	var layer := CanvasLayer.new()
	add_child(layer)
	_hud = Label.new()
	_hud.position = Vector2(16, 12)
	_hud.add_theme_font_size_override("font_size", 18)
	layer.add_child(_hud)
