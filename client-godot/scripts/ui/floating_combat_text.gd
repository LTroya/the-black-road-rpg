class_name FloatingCombatText
extends Label
## 3D-projected floating damage / crit / blocked / heal popup rendered in HUD overlay space.

var _world_anchor: Vector3 = Vector3.ZERO
var _camera: Camera3D = null
var _elapsed: float = 0.0
var _duration: float = 0.95
var _drift_x: float = 0.0
var _rise_pixels: float = 54.0


func setup(camera: Camera3D, world_pos: Vector3, text_value: String, color: Color, is_crit: bool = false) -> void:
	_camera = camera
	_world_anchor = world_pos
	text = text_value
	_drift_x = randf_range(-24.0, 24.0)
	_duration = 1.15 if is_crit else 0.9
	_rise_pixels = 68.0 if is_crit else 48.0

	mouse_filter = Control.MOUSE_FILTER_IGNORE
	horizontal_alignment = HORIZONTAL_ALIGNMENT_CENTER
	add_theme_font_size_override("font_size", 28 if is_crit else 20)
	add_theme_color_override("font_color", color)
	add_theme_color_override("font_outline_color", Color(0.05, 0.05, 0.07, 0.95))
	add_theme_constant_override("outline_size", 6 if is_crit else 4)
	_update_screen_pos(0.0)


func _process(delta: float) -> void:
	_elapsed += delta
	if _elapsed >= _duration:
		queue_free()
		return
	var t := _elapsed / _duration
	_update_screen_pos(t)
	var fade_start := 0.55
	if t > fade_start:
		modulate.a = clampf(1.0 - (t - fade_start) / (1.0 - fade_start), 0.0, 1.0)


func _update_screen_pos(t: float) -> void:
	if not is_instance_valid(_camera):
		return
	if _camera.is_position_behind(_world_anchor):
		visible = false
		return
	visible = true
	var screen := _camera.unproject_position(_world_anchor)
	var ease_out := 1.0 - pow(1.0 - t, 3.0)
	position = screen + Vector2(_drift_x * t - size.x * 0.5, -_rise_pixels * ease_out - 24.0)
