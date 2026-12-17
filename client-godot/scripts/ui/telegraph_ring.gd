class_name TelegraphRing
extends Node3D
## Renders authoritative `CombatEvent::BossTelegraph` ground warning circles with a
## countdown fill disc that reaches the rim right at `detonate_in_secs`.

var _elapsed: float = 0.0
var _duration: float = 1.5
var _radius: float = 3.0
var _fill_disc: MeshInstance3D = null
var _rim_mat: StandardMaterial3D = null
var _fill_mat: StandardMaterial3D = null


func setup(world_pos: Vector3, radius: float, detonate_in_secs: float) -> void:
	global_position = Vector3(world_pos.x, 0.07, world_pos.z)
	_radius = maxf(0.5, radius)
	_duration = maxf(0.2, detonate_in_secs)

	var rim := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = _radius - 0.12
	torus.outer_radius = _radius
	torus.rings = 32
	torus.ring_segments = 6
	rim.mesh = torus
	rim.scale = Vector3(1.0, 0.18, 1.0)
	_rim_mat = StandardMaterial3D.new()
	_rim_mat.albedo_color = Color(1.0, 0.22, 0.18, 0.9)
	_rim_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_rim_mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	rim.material_override = _rim_mat
	add_child(rim)

	_fill_disc = MeshInstance3D.new()
	var cyl := CylinderMesh.new()
	cyl.top_radius = _radius
	cyl.bottom_radius = _radius
	cyl.height = 0.02
	cyl.radial_segments = 28
	_fill_disc.mesh = cyl
	_fill_disc.scale = Vector3(0.05, 1.0, 0.05)
	_fill_mat = StandardMaterial3D.new()
	_fill_mat.albedo_color = Color(0.95, 0.18, 0.14, 0.28)
	_fill_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_fill_mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_fill_disc.material_override = _fill_mat
	add_child(_fill_disc)


func _process(delta: float) -> void:
	_elapsed += delta
	if _elapsed >= _duration + 0.18:
		queue_free()
		return
	var t := clampf(_elapsed / _duration, 0.0, 1.0)
	if _fill_disc != null:
		var s := maxf(0.05, t)
		_fill_disc.scale = Vector3(s, 1.0, s)
	if _elapsed > _duration and _fill_mat != null and _rim_mat != null:
		var flash := 1.0 - clampf((_elapsed - _duration) / 0.18, 0.0, 1.0)
		_fill_mat.albedo_color = Color(1.0, 0.72, 0.28, 0.65 * flash)
		_rim_mat.albedo_color.a = flash
