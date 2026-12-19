class_name IsometricCamera
extends Node3D
## Classic WC3 / MOBA isometric camera rig:
## - Smoothly follows the local hero when locked (toggle with `Y`, snap with `Space`).
## - Mouse wheel zoom (11m - 26m).
## - Middle-mouse drag to pan freely when unlocked.

signal lock_changed(locked: bool)

@export var pitch_degrees: float = 52.0
@export var yaw_degrees: float = 0.0
@export var zoom_distance: float = 17.0
@export var min_zoom: float = 10.5
@export var max_zoom: float = 26.0
@export var zoom_step: float = 1.6
@export var follow_smoothness: float = 10.0

var camera_locked: bool = true
## In the playground, keep the duel in frame without letting a distant target pull
## the camera away from the player.
var practice_focus: Node3D = null
var _practice_view := false
var _follow_target: Node3D = null
var _target_zoom: float = 17.0
var _panning: bool = false
var _camera: Camera3D = null


func _ready() -> void:
	_target_zoom = clampf(zoom_distance, min_zoom, max_zoom)
	_camera = get_node_or_null("Camera3D") as Camera3D
	if _camera == null:
		_camera = Camera3D.new()
		_camera.name = "Camera3D"
		_camera.fov = 44.0
		_camera.near = 0.2
		_camera.far = 160.0
		add_child(_camera)
	_apply_camera_offset()


func get_camera() -> Camera3D:
	return _camera


func set_practice_view(enabled: bool) -> void:
	practice_focus = null
	_practice_view = enabled
	pitch_degrees = 44.0 if enabled else 52.0
	min_zoom = 6.0 if enabled else 10.5
	_target_zoom = 14.7 if enabled else 17.0
	set_camera_locked(true)


func _frame_position() -> Vector3:
	var center := _follow_target.global_position
	if is_instance_valid(practice_focus):
		center += ((practice_focus.global_position - center) * 0.5).limit_length(3.25)
	return Vector3(center.x, 0.0, center.z - (0.65 if _practice_view else 0.0))


## Called with every snapshot: only a *new* target snaps the camera. Snapping on each call
## yanked the camera onto the hero 30 times a second while `_process` eased it behind, so
## the whole world shook by a few pixels every frame while walking.
func set_follow_target(node: Node3D) -> void:
	if node == _follow_target:
		return
	_follow_target = node
	if _follow_target != null and camera_locked:
		global_position = _frame_position()


func snap_to_target() -> void:
	if is_instance_valid(_follow_target):
		global_position = _frame_position()


func set_camera_locked(locked: bool) -> void:
	if camera_locked == locked:
		return
	camera_locked = locked
	lock_changed.emit(camera_locked)


func _unhandled_input(event: InputEvent) -> void:
	if event.is_action_pressed("camera_toggle_lock"):
		set_camera_locked(not camera_locked)
	elif event.is_action_pressed("camera_center"):
		snap_to_target()
	elif event is InputEventMouseButton:
		var mb := event as InputEventMouseButton
		if mb.button_index == MOUSE_BUTTON_WHEEL_UP and mb.pressed:
			_target_zoom = clampf(_target_zoom - zoom_step, min_zoom, max_zoom)
		elif mb.button_index == MOUSE_BUTTON_WHEEL_DOWN and mb.pressed:
			_target_zoom = clampf(_target_zoom + zoom_step, min_zoom, max_zoom)
		elif mb.button_index == MOUSE_BUTTON_MIDDLE:
			_panning = mb.pressed
			if _panning and camera_locked:
				set_camera_locked(false)
	elif event is InputEventMouseMotion and _panning:
		var mm := event as InputEventMouseMotion
		var pan_scale := zoom_distance * 0.0018
		var right := global_transform.basis.x
		var forward := Vector3(global_transform.basis.z.x, 0.0, global_transform.basis.z.z).normalized()
		global_position -= right * mm.relative.x * pan_scale
		global_position -= forward * mm.relative.y * pan_scale


func _process(delta: float) -> void:
	if camera_locked and is_instance_valid(_follow_target):
		var goal := _frame_position()
		global_position = global_position.lerp(goal, clampf(delta * follow_smoothness, 0.0, 1.0))

	zoom_distance = lerpf(zoom_distance, _target_zoom, clampf(delta * 12.0, 0.0, 1.0))
	_apply_camera_offset()


func _apply_camera_offset() -> void:
	if _camera == null:
		return
	var pitch_rad := deg_to_rad(pitch_degrees)
	var yaw_rad := deg_to_rad(yaw_degrees)
	var horiz := cos(pitch_rad) * zoom_distance
	var vert := sin(pitch_rad) * zoom_distance
	var local_pos := Vector3(sin(yaw_rad) * horiz, vert, cos(yaw_rad) * horiz)
	_camera.position = local_pos
	_camera.look_at(global_position + Vector3(0.0, 0.8, 0.0), Vector3.UP)
