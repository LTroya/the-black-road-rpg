@tool
extends Node3D
## Builds stylized low-poly Sanctuary Outpost props (cobblestone Black Road path,
## courtyard walls, waypoint dais, warm flickering braziers, and training rack accents)
## using pure built-in meshes & StandardMaterial3D for frictionless cross-platform export.

const PROP_ROOT_NAME := "GeneratedProps"

var _flame_lights: Array[OmniLight3D] = []
var _flame_meshes: Array[MeshInstance3D] = []
var _waypoint_crystal: MeshInstance3D = null
var _time: float = 0.0


func _ready() -> void:
	_build_courtyard()


func _process(delta: float) -> void:
	_time += delta
	for i in range(_flame_lights.size()):
		var light := _flame_lights[i]
		if is_instance_valid(light):
			light.light_energy = 2.6 + sin(_time * 7.0 + float(i) * 1.7) * 0.35
	for i in range(_flame_meshes.size()):
		var flame := _flame_meshes[i]
		if is_instance_valid(flame):
			var s := 1.0 + sin(_time * 9.5 + float(i) * 2.1) * 0.1
			flame.scale = Vector3(1.0, s, 1.0)
	if is_instance_valid(_waypoint_crystal):
		_waypoint_crystal.rotation.y += delta * 0.85
		_waypoint_crystal.position.y = 1.65 + sin(_time * 2.2) * 0.14


func _build_courtyard() -> void:
	var existing := get_node_or_null(PROP_ROOT_NAME)
	if existing != null:
		existing.queue_free()

	_flame_lights.clear()
	_flame_meshes.clear()
	_waypoint_crystal = null

	var root := Node3D.new()
	root.name = PROP_ROOT_NAME
	add_child(root)

	var mat_stone_dark := _make_mat(Color(0.18, 0.19, 0.23), 0.92, 0.05)
	var mat_stone_mid := _make_mat(Color(0.28, 0.29, 0.34), 0.88, 0.05)
	var mat_road := _make_mat(Color(0.13, 0.13, 0.16), 0.95, 0.04)
	var mat_trim_gold := _make_mat(Color(0.76, 0.58, 0.26), 0.45, 0.55)
	var mat_wood := _make_mat(Color(0.32, 0.21, 0.13), 0.9, 0.0)
	var mat_iron := _make_mat(Color(0.22, 0.24, 0.28), 0.42, 0.72)

	# Stylized dark obsidian "Black Road" stone strip running north-south through town.
	_add_box(root, Vector3(0.0, 0.015, 0.0), Vector3(5.2, 0.03, 38.0), mat_road)
	# Courtyard training ring slab in the center.
	_add_cylinder(root, Vector3(0.0, 0.025, -1.0), 8.2, 8.5, 0.05, 16, mat_stone_mid)
	_add_cylinder(root, Vector3(0.0, 0.035, -1.0), 7.5, 7.6, 0.04, 16, mat_stone_dark)

	# Courtyard perimeter pillars & low stone walls (framing the 18x18 playable yard).
	var pillar_coords := [
		Vector3(-12.0, 0.0, -11.0),
		Vector3(12.0, 0.0, -11.0),
		Vector3(-12.0, 0.0, 11.0),
		Vector3(12.0, 0.0, 11.0),
		Vector3(-12.0, 0.0, 0.0),
		Vector3(12.0, 0.0, 0.0),
		Vector3(-5.0, 0.0, -11.0),
		Vector3(5.0, 0.0, -11.0),
	]
	for p in pillar_coords:
		_add_pillar(root, p, mat_stone_mid, mat_stone_dark, mat_trim_gold)

	# Low perimeter stone curbs along north, west, east edges.
	_add_box(root, Vector3(-12.0, 0.45, 0.0), Vector3(0.9, 0.9, 22.0), mat_stone_dark)
	_add_box(root, Vector3(12.0, 0.45, 0.0), Vector3(0.9, 0.9, 22.0), mat_stone_dark)
	_add_box(root, Vector3(-8.5, 0.45, -11.0), Vector3(7.0, 0.9, 0.9), mat_stone_dark)
	_add_box(root, Vector3(8.5, 0.45, -11.0), Vector3(7.0, 0.9, 0.9), mat_stone_dark)

	# Four glowing warm braziers around the training ring.
	var brazier_coords := [
		Vector3(-7.6, 0.0, -7.2),
		Vector3(7.6, 0.0, -7.2),
		Vector3(-7.6, 0.0, 5.2),
		Vector3(7.6, 0.0, 5.2),
	]
	for b in brazier_coords:
		_add_brazier(root, b, mat_iron, mat_stone_dark)

	# Sanctuary Waypoint Dais (west side of the courtyard).
	_add_waypoint(root, Vector3(-8.5, 0.0, -1.0), mat_stone_mid, mat_trim_gold)

	# Weapon rack & crate cluster on east side for classic WC3 town training camp flavor.
	_add_box(root, Vector3(9.2, 0.55, -2.5), Vector3(1.1, 1.1, 1.1), mat_wood)
	_add_box(root, Vector3(9.6, 0.4, -1.1), Vector3(0.8, 0.8, 0.8), mat_wood)
	_add_box(root, Vector3(9.2, 1.4, -2.5), Vector3(0.6, 0.6, 0.6), mat_wood)


func _add_pillar(parent: Node3D, pos: Vector3, mat_body: Material, mat_base: Material, mat_trim: Material) -> void:
	_add_box(parent, pos + Vector3(0.0, 0.35, 0.0), Vector3(1.6, 0.7, 1.6), mat_base)
	_add_box(parent, pos + Vector3(0.0, 2.2, 0.0), Vector3(1.1, 3.0, 1.1), mat_body)
	_add_box(parent, pos + Vector3(0.0, 3.85, 0.0), Vector3(1.5, 0.35, 1.5), mat_trim)


func _add_brazier(parent: Node3D, pos: Vector3, mat_iron: Material, mat_base: Material) -> void:
	_add_cylinder(parent, pos + Vector3(0.0, 0.25, 0.0), 0.72, 0.85, 0.5, 8, mat_base)
	_add_cylinder(parent, pos + Vector3(0.0, 0.9, 0.0), 0.58, 0.32, 0.85, 8, mat_iron)

	var flame_mat := StandardMaterial3D.new()
	flame_mat.albedo_color = Color(1.0, 0.62, 0.18)
	flame_mat.emission_enabled = true
	flame_mat.emission = Color(1.0, 0.48, 0.12)
	flame_mat.emission_energy_multiplier = 3.2
	flame_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED

	var flame := MeshInstance3D.new()
	var cone := CylinderMesh.new()
	cone.top_radius = 0.04
	cone.bottom_radius = 0.36
	cone.height = 0.85
	cone.radial_segments = 6
	flame.mesh = cone
	flame.material_override = flame_mat
	flame.position = pos + Vector3(0.0, 1.55, 0.0)
	parent.add_child(flame)
	_flame_meshes.append(flame)

	var light := OmniLight3D.new()
	light.position = pos + Vector3(0.0, 2.15, 0.0)
	light.light_color = Color(1.0, 0.68, 0.34)
	light.light_energy = 2.6
	light.omni_range = 10.5
	light.omni_attenuation = 1.4
	parent.add_child(light)
	_flame_lights.append(light)


func _add_waypoint(parent: Node3D, pos: Vector3, mat_stone: Material, mat_gold: Material) -> void:
	_add_cylinder(parent, pos + Vector3(0.0, 0.18, 0.0), 1.65, 1.9, 0.36, 8, mat_stone)
	_add_cylinder(parent, pos + Vector3(0.0, 0.38, 0.0), 1.25, 1.35, 0.08, 8, mat_gold)

	var crystal_mat := StandardMaterial3D.new()
	crystal_mat.albedo_color = Color(0.28, 0.84, 1.0)
	crystal_mat.emission_enabled = true
	crystal_mat.emission = Color(0.22, 0.76, 1.0)
	crystal_mat.emission_energy_multiplier = 2.4
	crystal_mat.roughness = 0.2

	var crystal := MeshInstance3D.new()
	var prism := PrismMesh.new()
	prism.size = Vector3(0.65, 1.25, 0.65)
	crystal.mesh = prism
	crystal.material_override = crystal_mat
	crystal.position = pos + Vector3(0.0, 1.65, 0.0)
	parent.add_child(crystal)
	_waypoint_crystal = crystal

	var wp_light := OmniLight3D.new()
	wp_light.position = pos + Vector3(0.0, 2.0, 0.0)
	wp_light.light_color = Color(0.32, 0.82, 1.0)
	wp_light.light_energy = 2.0
	wp_light.omni_range = 8.0
	parent.add_child(wp_light)


func _add_box(parent: Node3D, pos: Vector3, size: Vector3, mat: Material) -> void:
	var mi := MeshInstance3D.new()
	var mesh := BoxMesh.new()
	mesh.size = size
	mi.mesh = mesh
	mi.material_override = mat
	mi.position = pos
	parent.add_child(mi)


func _add_cylinder(parent: Node3D, pos: Vector3, top_r: float, bot_r: float, h: float, segs: int, mat: Material) -> void:
	var mi := MeshInstance3D.new()
	var mesh := CylinderMesh.new()
	mesh.top_radius = top_r
	mesh.bottom_radius = bot_r
	mesh.height = h
	mesh.radial_segments = segs
	mi.mesh = mesh
	mi.material_override = mat
	mi.position = pos
	parent.add_child(mi)


func _make_mat(color: Color, roughness: float, metallic: float) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.albedo_color = color
	m.roughness = roughness
	m.metallic = metallic
	return m
