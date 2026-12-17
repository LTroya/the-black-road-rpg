class_name ClickIndicator
extends Node3D
## Expanding ground pulse ring spawned on move/attack click intents.

var _elapsed: float = 0.0
var _duration: float = 0.36
var _ring: MeshInstance3D = null
var _mat: StandardMaterial3D = null


func setup(world_pos: Vector3, color: Color) -> void:
	global_position = Vector3(world_pos.x, 0.06, world_pos.z)
	_ring = MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = 0.28
	torus.outer_radius = 0.38
	torus.rings = 20
	torus.ring_segments = 6
	_ring.mesh = torus
	_ring.scale = Vector3(1.0, 0.2, 1.0)

	_mat = StandardMaterial3D.new()
	_mat.albedo_color = color
	_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_ring.material_override = _mat
	add_child(_ring)


func _process(delta: float) -> void:
	_elapsed += delta
	if _elapsed >= _duration:
		queue_free()
		return
	var t := _elapsed / _duration
	var s := lerpf(0.45, 1.55, 1.0 - pow(1.0 - t, 2.0))
	if _ring != null:
		_ring.scale = Vector3(s, 0.2, s)
	if _mat != null:
		_mat.albedo_color.a = clampf(1.0 - t, 0.0, 1.0) * 0.9
