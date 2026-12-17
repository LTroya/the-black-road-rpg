@tool
extends Node3D
## Placeholder ruins for zones that have no hand-built biome yet (Sunken Temple, Titan Sanctum):
## broken colonnades, rubble, glowing pools and an optional rune circle, tinted per zone.
##
## Presentation only and walkable everywhere: the server has no obstacles here, so props stay low
## or sit outside the play area.

const PROP_ROOT_NAME := "GeneratedProps"
const ARENA_HALF_EXTENT := 40.0
const ENTRANCE_CLEARING := 7.0

@export var stone_color: Color = Color(0.2, 0.22, 0.24)
@export var accent_color: Color = Color(0.2, 0.9, 0.85)
@export var pools: int = 10
@export var rune_circle: bool = false
## Centre of the rune circle on the avenue (negative = ahead of the entrance, up the screen).
@export var rune_circle_z: float = 26.0
@export var layout_seed: int = 41

var _glows: Array[StandardMaterial3D] = []
var _time: float = 0.0


func _ready() -> void:
	_build()


func _process(delta: float) -> void:
	_time += delta
	var pulse := 0.5 + 0.5 * sin(_time * 1.3)
	for mat in _glows:
		mat.emission_energy_multiplier = 0.3 + pulse * 0.4


func _build() -> void:
	var existing := get_node_or_null(PROP_ROOT_NAME)
	if existing != null:
		existing.queue_free()
	_glows.clear()
	var root := Node3D.new()
	root.name = PROP_ROOT_NAME
	add_child(root)

	var rng := RandomNumberGenerator.new()
	rng.seed = layout_seed
	var mat_stone := _mat(stone_color, 0.9)
	var mat_dark := _mat(stone_color * 0.55, 0.95)
	var mat_glow := _glow(accent_color)

	# Flagstone avenue north from the entrance.
	_box(root, Vector3(0.0, 0.01, 4.0), Vector3(6.0, 0.02, 70.0), mat_dark)

	# Colonnades on both sides: some pillars intact, most broken.
	for side in [-1.0, 1.0]:
		var z := -30.0
		while z < 34.0:
			var h := 4.2 if rng.randf() < 0.3 else rng.randf_range(0.6, 2.4)
			var x: float = side * 6.5
			_box(root, Vector3(x, 0.2, z), Vector3(1.6, 0.4, 1.6), mat_dark)
			_box(root, Vector3(x, 0.4 + h * 0.5, z), Vector3(1.0, h, 1.0), mat_stone)
			if h < 2.5 and rng.randf() < 0.6:
				var fallen := _box(root, Vector3(x + side * rng.randf_range(1.6, 2.6), 0.4, z + rng.randf_range(-1.0, 1.0)), Vector3(0.9, 0.9, 2.6), mat_stone)
				fallen.rotation.y = rng.randf_range(-0.6, 0.6)
			z += 8.0

	# Rubble and glowing pools (flat, so they never suggest an obstacle).
	for i in range(40):
		var p := _free_spot(rng)
		var s := rng.randf_range(0.4, 1.4)
		var rock := _box(root, p + Vector3(0.0, s * 0.25, 0.0), Vector3(s, s * 0.5, s * rng.randf_range(0.7, 1.3)), mat_dark if rng.randf() < 0.5 else mat_stone)
		rock.rotation = Vector3(rng.randf_range(-0.2, 0.2), rng.randf_range(0, TAU), rng.randf_range(-0.2, 0.2))
	for i in range(pools):
		var p := _free_spot(rng)
		var r := rng.randf_range(1.2, 3.2)
		_cylinder(root, p + Vector3(0.0, 0.015, 0.0), r, r, 0.03, 12, mat_glow)

	if rune_circle:
		var c := Vector3(0.0, 0.0, rune_circle_z)
		var gate_dir := -signf(rune_circle_z)
		_cylinder(root, c + Vector3(0.0, 0.02, 0.0), 9.0, 9.0, 0.04, 32, mat_dark)
		for i in range(12):
			var a := TAU * float(i) / 12.0
			if sin(a) * gate_dir > 0.9:
				continue  # gate facing the entrance (the Titan altar stands there)
			var at := c + Vector3(cos(a), 0.0, sin(a)) * 10.5
			_box(root, at + Vector3(0.0, 2.2, 0.0), Vector3(1.2, 4.4, 0.8), mat_stone).rotation.y = -a
			_box(root, at + Vector3(0.0, 2.6, 0.0) - Vector3(cos(a), 0.0, sin(a)) * 0.42, Vector3(0.18, 1.4, 0.04), mat_glow).rotation.y = -a + PI * 0.5
		_cylinder(root, c + Vector3(0.0, 0.05, 0.0), 7.6, 7.6, 0.02, 32, mat_glow)
		var light := OmniLight3D.new()
		light.position = c + Vector3(0.0, 3.0, 0.0)
		light.light_color = accent_color
		light.light_energy = 2.4
		light.omni_range = 16.0
		root.add_child(light)

	# Walls of fallen masonry beyond the arena edge.
	var edge := ARENA_HALF_EXTENT + 2.0
	var t := -edge
	while t <= edge:
		for p in [Vector3(t, 0, -edge), Vector3(t, 0, edge), Vector3(-edge, 0, t), Vector3(edge, 0, t)]:
			var h := rng.randf_range(2.0, 5.0)
			_box(root, p + Vector3(0.0, h * 0.5, 0.0), Vector3(3.2, h, 3.2), mat_stone if rng.randf() < 0.5 else mat_dark).rotation.y = rng.randf_range(-0.3, 0.3)
		t += 3.4


func _free_spot(rng: RandomNumberGenerator) -> Vector3:
	var limit := ARENA_HALF_EXTENT - 2.0
	for _attempt in range(40):
		var p := Vector3(rng.randf_range(-limit, limit), 0.0, rng.randf_range(-limit, limit))
		if absf(p.x) < 4.0 or p.length() < ENTRANCE_CLEARING:
			continue
		return p
	return Vector3(limit, 0.0, limit)


func _box(parent: Node3D, pos: Vector3, size: Vector3, mat: Material) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = size
	mi.mesh = box
	mi.material_override = mat
	mi.position = pos
	parent.add_child(mi)
	return mi


func _cylinder(parent: Node3D, pos: Vector3, top_r: float, bot_r: float, h: float, segs: int, mat: Material) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var cyl := CylinderMesh.new()
	cyl.top_radius = top_r
	cyl.bottom_radius = bot_r
	cyl.height = h
	cyl.radial_segments = segs
	cyl.rings = 1
	mi.mesh = cyl
	mi.material_override = mat
	mi.position = pos
	parent.add_child(mi)
	return mi


func _mat(color: Color, roughness: float) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.roughness = roughness
	return mat


func _glow(color: Color) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color * 0.25
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 1.4
	_glows.append(mat)
	return mat
