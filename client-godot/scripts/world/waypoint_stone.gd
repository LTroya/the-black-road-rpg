class_name WaypointStone
extends Node3D
## A zone's waypoint dais, placed where the server's `Welcome.waypoint.pos` says. Presentation
## only: the server decides who may travel (distance, discoveries, combat).

const RING_IDLE := Color(0.22, 0.76, 1.0)
const RING_READY := Color(0.45, 1.0, 0.8)

var _crystal: MeshInstance3D = null
var _ring_mat: StandardMaterial3D = null
var _light: OmniLight3D = null
var _label: Label3D = null
var _time: float = 0.0
var in_range: bool = false


## Zone scenes can supply a matched pair before the stone enters the tree.
var dais_mesh: Mesh
var crystal_mesh: Mesh
var surface: Material
var ring_height := 0.43
var light_strength := 2.0


func _ready() -> void:
	if dais_mesh != null:
		var dais := MeshInstance3D.new()
		dais.mesh = dais_mesh
		dais.material_override = surface
		add_child(dais)
	else:
		_add_default_dais()

	_ring_mat = StandardMaterial3D.new()
	_ring_mat.albedo_color = RING_IDLE
	_ring_mat.emission_enabled = true
	_ring_mat.emission = RING_IDLE
	_ring_mat.emission_energy_multiplier = 1.2
	_ring_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	var ring := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = 1.0
	torus.outer_radius = 1.12
	torus.rings = 24
	torus.ring_segments = 6
	ring.mesh = torus
	ring.material_override = _ring_mat
	ring.position.y = ring_height
	add_child(ring)

	_crystal = MeshInstance3D.new()
	if crystal_mesh != null:
		_crystal.mesh = crystal_mesh
		_crystal.material_override = surface
	else:
		_set_default_crystal()
	_crystal.position = Vector3(0.0, 1.65, 0.0)
	add_child(_crystal)

	_light = OmniLight3D.new()
	_light.position = Vector3(0.0, 2.0, 0.0)
	_light.light_color = Color(0.32, 0.82, 1.0)
	_light.light_energy = light_strength
	_light.omni_range = 8.0
	add_child(_light)

	_label = Label3D.new()
	_label.text = "Waypoint"
	_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_label.no_depth_test = true
	_label.font_size = 64
	_label.outline_size = 10
	_label.modulate = Color(0.75, 0.92, 1.0)
	_label.position = Vector3(0.0, 2.9, 0.0)
	add_child(_label)


func _process(delta: float) -> void:
	_time += delta
	if is_instance_valid(_crystal):
		_crystal.rotation.y += delta * (2.2 if in_range else 0.85)
		_crystal.position.y = 1.65 + sin(_time * 2.2) * 0.14


func set_in_range(value: bool) -> void:
	if value == in_range:
		return
	in_range = value
	var col := RING_READY if in_range else RING_IDLE
	_ring_mat.albedo_color = col
	_ring_mat.emission = col
	_ring_mat.emission_energy_multiplier = 2.6 if in_range else 1.2
	_light.light_energy = light_strength * (1.5 if in_range else 1.0)
	_label.text = "Waypoint — press T" if in_range else "Waypoint"


func _add_default_dais() -> void:
	var stone := _mat(Color(0.30, 0.30, 0.33), 0.9)
	var gold := _mat(Color(0.78, 0.6, 0.26), 0.45)
	_add_cylinder(Vector3(0.0, 0.18, 0.0), 1.65, 1.9, 0.36, 8, stone)
	_add_cylinder(Vector3(0.0, 0.38, 0.0), 1.25, 1.35, 0.08, 8, gold)


func _set_default_crystal() -> void:
	var crystal_mat := StandardMaterial3D.new()
	crystal_mat.albedo_color = Color(0.28, 0.84, 1.0)
	crystal_mat.emission_enabled = true
	crystal_mat.emission = Color(0.22, 0.76, 1.0)
	crystal_mat.emission_energy_multiplier = 2.4
	crystal_mat.roughness = 0.2
	var prism := PrismMesh.new()
	prism.size = Vector3(0.65, 1.25, 0.65)
	_crystal.mesh = prism
	_crystal.material_override = crystal_mat


func _add_cylinder(pos: Vector3, top_r: float, bot_r: float, h: float, segs: int, mat: Material) -> void:
	var mi := MeshInstance3D.new()
	var mesh := CylinderMesh.new()
	mesh.top_radius = top_r
	mesh.bottom_radius = bot_r
	mesh.height = h
	mesh.radial_segments = segs
	mi.mesh = mesh
	mi.material_override = mat
	mi.position = pos
	add_child(mi)


static func _mat(color: Color, roughness: float) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = color
	m.roughness = roughness
	return m
