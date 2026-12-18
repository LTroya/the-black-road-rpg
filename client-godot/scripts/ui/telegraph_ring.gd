class_name TelegraphRing
extends Node3D
## Renders authoritative `CombatEvent::BossTelegraph` ground warning circles with a
## countdown fill disc that reaches the rim right at `detonate_in_secs`.
##
## `safe_inside` telegraphs are inverted: the circle is the only safe ground (green) and a wide
## red band around it darkens until the detonation.

const DANGER_BAND := 11.0
const SAFE_COLOR := Color(0.32, 1.0, 0.55)

var safe_inside: bool = false
var _elapsed: float = 0.0
var _duration: float = 1.5
var _radius: float = 3.0
var _fill_disc: MeshInstance3D = null
var _rim_mat: StandardMaterial3D = null
var _fill_mat: StandardMaterial3D = null
var _danger_mat: StandardMaterial3D = null


func setup(world_pos: Vector3, radius: float, detonate_in_secs: float, inverted: bool = false) -> void:
	global_position = Vector3(world_pos.x, 0.07, world_pos.z)
	_radius = maxf(0.5, radius)
	_duration = maxf(0.2, detonate_in_secs)
	safe_inside = inverted

	_rim_mat = _unshaded(Color(SAFE_COLOR, 0.95) if safe_inside else Color(1.0, 0.22, 0.18, 0.9))
	add_child(_flat_ring(_radius - (0.18 if safe_inside else 0.12), _radius, 0.18, _rim_mat))

	_fill_disc = MeshInstance3D.new()
	var cyl := CylinderMesh.new()
	cyl.top_radius = _radius
	cyl.bottom_radius = _radius
	cyl.height = 0.02
	cyl.radial_segments = 28
	_fill_disc.mesh = cyl
	_fill_mat = _unshaded(Color(SAFE_COLOR, 0.16) if safe_inside else Color(0.95, 0.18, 0.14, 0.28))
	_fill_disc.material_override = _fill_mat
	_fill_disc.scale = Vector3.ONE if safe_inside else Vector3(0.05, 1.0, 0.05)
	add_child(_fill_disc)

	if safe_inside:
		_danger_mat = _unshaded(Color(0.95, 0.14, 0.10, 0.05))
		var band := _flat_ring(_radius, _radius + DANGER_BAND, 0.02, _danger_mat)
		band.position.y = -0.01
		add_child(band)


func _process(delta: float) -> void:
	_elapsed += delta
	if _elapsed >= _duration + 0.18:
		queue_free()
		return
	var t := clampf(_elapsed / _duration, 0.0, 1.0)
	if safe_inside:
		if _danger_mat != null:
			_danger_mat.albedo_color.a = lerpf(0.05, 0.3, t * t)
		if _elapsed > _duration:
			var flash := 1.0 - clampf((_elapsed - _duration) / 0.18, 0.0, 1.0)
			_danger_mat.albedo_color = Color(1.0, 0.6, 0.25, 0.7 * flash)
			_rim_mat.albedo_color.a = flash
			_fill_mat.albedo_color.a = 0.16 * flash
		return
	if _fill_disc != null:
		var s := maxf(0.05, t)
		_fill_disc.scale = Vector3(s, 1.0, s)
	if _elapsed > _duration and _fill_mat != null and _rim_mat != null:
		var flash := 1.0 - clampf((_elapsed - _duration) / 0.18, 0.0, 1.0)
		_fill_mat.albedo_color = Color(1.0, 0.72, 0.28, 0.65 * flash)
		_rim_mat.albedo_color.a = flash


## A flat annulus: a torus squashed onto the ground.
static func _flat_ring(inner: float, outer: float, squash: float, mat: Material) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = maxf(0.01, inner)
	torus.outer_radius = outer
	torus.rings = 48
	torus.ring_segments = 6
	mi.mesh = torus
	mi.scale = Vector3(1.0, squash / maxf(0.01, (outer - inner) * 0.5), 1.0) if outer - inner > 1.0 else Vector3(1.0, squash, 1.0)
	mi.material_override = mat
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	return mi


static func _unshaded(color: Color) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = color
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	return m
