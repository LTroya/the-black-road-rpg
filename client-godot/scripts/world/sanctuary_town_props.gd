@tool
extends Node3D
## Builds stylized low-poly Sanctuary Outpost props (cobblestone Black Road path,
## courtyard walls, waypoint dais, warm flickering braziers, and training rack accents)
## using pure built-in meshes & StandardMaterial3D for frictionless cross-platform export.
##
## The solid architecture (pillars, walls, braziers, crates) is drawn from the server's
## `Welcome.obstacles` in `build_obstacles`, exactly where the server collides.

const PROP_ROOT_NAME := "GeneratedProps"

var _flame_lights: Array[OmniLight3D] = []
var _flame_meshes: Array[MeshInstance3D] = []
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


func _build_courtyard() -> void:
	var existing := get_node_or_null(PROP_ROOT_NAME)
	if existing != null:
		existing.queue_free()

	_flame_lights.clear()
	_flame_meshes.clear()

	var root := Node3D.new()
	root.name = PROP_ROOT_NAME
	add_child(root)

	var mat_stone_dark := _make_mat(Color(0.18, 0.19, 0.23), 0.92, 0.05)
	var mat_stone_mid := _make_mat(Color(0.28, 0.29, 0.34), 0.88, 0.05)
	var mat_road := _make_mat(Color(0.13, 0.13, 0.16), 0.95, 0.04)

	# Stylized dark obsidian "Black Road" stone strip running north-south through town.
	_add_box(root, Vector3(0.0, 0.015, 0.0), Vector3(5.2, 0.03, 38.0), mat_road)
	# Courtyard training ring slab in the center.
	_add_cylinder(root, Vector3(0.0, 0.025, -1.0), 8.2, 8.5, 0.05, 16, mat_stone_mid)
	_add_cylinder(root, Vector3(0.0, 0.035, -1.0), 7.5, 7.6, 0.04, 16, mat_stone_dark)

	# The waypoint dais (west side) is a `WaypointStone` placed from the server's `waypoint_pos`.


## One prop per server obstacle: courtyard pillars, low stone walls, braziers and crates.
func build_obstacles(obstacles: Array) -> void:
	var root := ObstacleProps.reset_root(self)
	# Every flame belongs to a brazier obstacle, rebuilt below.
	_flame_lights.clear()
	_flame_meshes.clear()
	var mat_stone_dark := _make_mat(Color(0.18, 0.19, 0.23), 0.92, 0.05)
	var mat_stone_mid := _make_mat(Color(0.28, 0.29, 0.34), 0.88, 0.05)
	var mat_trim_gold := _make_mat(Color(0.76, 0.58, 0.26), 0.45, 0.55)
	var mat_wood := _make_mat(Color(0.32, 0.21, 0.13), 0.9, 0.0)
	var mat_iron := _make_mat(Color(0.22, 0.24, 0.28), 0.42, 0.72)
	for o in obstacles:
		var size := ObstacleProps.footprint(o)
		var pivot := ObstacleProps.pivot(root, o)
		match str(o.get("kind", "")):
			"pillar":
				_add_pillar(pivot, Vector3.ZERO, size, mat_stone_mid, mat_stone_dark, mat_trim_gold)
			"wall":
				_add_box(pivot, Vector3(0.0, 0.45, 0.0), Vector3(size.x, 0.9, size.y), mat_stone_dark)
			"brazier":
				_add_brazier(pivot, Vector3.ZERO, mat_iron, mat_stone_dark)
			"crate":
				_add_box(pivot, Vector3(0.0, size.y * 0.5, 0.0), Vector3(size.x, size.y, size.y), mat_wood)
				if size.x >= 1.0:
					_add_box(pivot, Vector3(0.0, size.y + 0.3, 0.0), Vector3(0.6, 0.6, 0.6), mat_wood)
			_:
				ObstacleProps.add_fallback_at(pivot, o, mat_stone_mid)


func _add_pillar(parent: Node3D, pos: Vector3, base: Vector2, mat_body: Material, mat_base: Material, mat_trim: Material) -> void:
	_add_box(parent, pos + Vector3(0.0, 0.35, 0.0), Vector3(base.x, 0.7, base.y), mat_base)
	_add_box(parent, pos + Vector3(0.0, 2.2, 0.0), Vector3(base.x * 0.69, 3.0, base.y * 0.69), mat_body)
	_add_box(parent, pos + Vector3(0.0, 3.85, 0.0), Vector3(base.x * 0.94, 0.35, base.y * 0.94), mat_trim)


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
