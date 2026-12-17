@tool
extends Node3D
## Builds the stylized low-poly Ashen Road (first biome): the Black Road running north through
## ash fields, dead trees, mossy boulders, ruined waystones, and the Mossback Golem's rune circle.
##
## Solid scenery (standing stones, waystones, boulders, dead trees) is drawn from the server's
## `Welcome.obstacles` in `build_obstacles`, exactly where the server collides; everything built
## here is flat or out of reach (ground decor, embers, the cliffs past the ±40 m edge).

const PROP_ROOT_NAME := "GeneratedProps"
const ARENA_HALF_EXTENT := 40.0
const BOSS_CLEARING := Vector3(0.0, 0.0, 30.0)
const BOSS_CLEARING_RADIUS := 9.0
## Keep-out circles (x, z, radius): player spawn and the monster camps from `zones.toml`.
const KEEP_OUT: Array[Vector3] = [
	Vector3(0.0, 0.0, 6.0),
	Vector3(-11.0, 12.0, 5.0),
	Vector3(-15.0, -10.0, 5.0),
	Vector3(11.0, 13.0, 4.5),
	Vector3(14.0, 14.5, 4.0),
	Vector3(16.5, -14.0, 4.0),
	Vector3(13.5, -11.0, 5.0),
]
const ROAD_HALF_WIDTH := 3.2

var _runes: Array[MeshInstance3D] = []
var _obstacle_runes: Array[MeshInstance3D] = []
var _rune_light: OmniLight3D = null
var _time: float = 0.0


func _ready() -> void:
	_build()


func _process(delta: float) -> void:
	_time += delta
	var pulse := 0.5 + 0.5 * sin(_time * 1.6)
	for rune in _runes + _obstacle_runes:
		if is_instance_valid(rune):
			var mat := rune.material_override as StandardMaterial3D
			mat.emission_energy_multiplier = 0.9 + pulse * 0.9
	if is_instance_valid(_rune_light):
		_rune_light.light_energy = 1.4 + pulse * 0.8


func _build() -> void:
	var existing := get_node_or_null(PROP_ROOT_NAME)
	if existing != null:
		existing.queue_free()
	_runes.clear()
	_rune_light = null

	var root := Node3D.new()
	root.name = PROP_ROOT_NAME
	add_child(root)

	var mat_road := _make_mat(Color(0.035, 0.033, 0.036), 0.96)
	var mat_road_edge := _make_mat(Color(0.1, 0.095, 0.095), 0.94)
	var mat_ash := _make_mat(Color(0.15, 0.145, 0.142), 0.98)
	var mat_rock := _make_mat(Color(0.13, 0.12, 0.11), 0.93)
	var mat_rock_dark := _make_mat(Color(0.06, 0.056, 0.052), 0.95)
	var mat_moss := _make_mat(Color(0.05, 0.1, 0.03), 0.97)
	var mat_rune := _make_glow_mat(Color(0.25, 1.0, 0.18))
	var mat_ember := _make_glow_mat(Color(1.0, 0.42, 0.12))

	var rng := RandomNumberGenerator.new()
	rng.seed = 7_120_051

	# The Black Road: south edge of the arena up to the golem's clearing.
	_add_box(root, Vector3(0.0, 0.012, -6.0), Vector3(4.6, 0.024, 66.0), mat_road)
	for side in [-1.0, 1.0]:
		var z := -38.0
		while z < 21.0:
			var w := rng.randf_range(0.5, 0.9)
			var stone := _add_box(root, Vector3(side * rng.randf_range(2.4, 2.7), 0.05, z), Vector3(w, 0.1, rng.randf_range(0.7, 1.3)), mat_road_edge)
			stone.rotation.y = rng.randf_range(-0.25, 0.25)
			z += rng.randf_range(1.6, 2.6)

	# Ash drifts: flat pale discs that break up the ground plane.
	for i in range(46):
		var p := _free_spot(rng, 0.0)
		var r := rng.randf_range(1.4, 4.2)
		_add_cylinder(root, Vector3(p.x, 0.006, p.z), r, r * 1.08, 0.012, 9, mat_ash)

	# Embers drifting in the ash.
	for i in range(28):
		var p := _free_spot(rng, 0.0)
		_add_box(root, Vector3(p.x, 0.04, p.z), Vector3(0.09, 0.05, 0.09), mat_ember)

	_build_boss_clearing(root, rng, mat_rock, mat_rock_dark, mat_moss, mat_rune)
	_build_arena_edge(root, rng, mat_rock, mat_rock_dark, mat_moss)


## One prop per server obstacle: boulders (some moss-capped), dead trees, the golem circle's
## rune stones and the smouldering waystones along the road.
func build_obstacles(obstacles: Array) -> void:
	var root := ObstacleProps.reset_root(self)
	_obstacle_runes.clear()
	var mat_rock := _make_mat(Color(0.13, 0.12, 0.11), 0.93)
	var mat_rock_dark := _make_mat(Color(0.06, 0.056, 0.052), 0.95)
	var mat_moss := _make_mat(Color(0.05, 0.1, 0.03), 0.97)
	var mat_wood := _make_mat(Color(0.14, 0.11, 0.09), 0.92)
	var mat_rune := _make_glow_mat(Color(0.25, 1.0, 0.18))
	var mat_ember := _make_glow_mat(Color(1.0, 0.42, 0.12))
	for o in obstacles:
		var rng := ObstacleProps.rng_for(o)
		match str(o.get("kind", "")):
			"boulder":
				var rock := _add_rock(root, o["pos"], float(o["radius"]) * 2.0, mat_rock if rng.randf() < 0.65 else mat_rock_dark, rng)
				rock.scale = Vector3(rng.randf_range(0.88, 1.04), 1.0, rng.randf_range(0.88, 1.04))
				if rng.randf() < 0.55:
					var cap := _add_rock(rock, Vector3(0.0, 0.42, 0.0), 0.62, mat_moss, rng)
					cap.scale = Vector3(1.0, 0.32, 1.0)
			"dead_tree":
				_add_dead_tree(root, o["pos"], mat_wood, rng)
			"standing_stone":
				var size := ObstacleProps.footprint(o)
				var h := rng.randf_range(2.2, 3.6)
				var stone := _add_box(ObstacleProps.pivot(root, o), Vector3(0.0, h * 0.5, 0.0), Vector3(size.x, h, size.y), mat_rock)
				stone.rotation = Vector3(rng.randf_range(-0.1, 0.1), 0.0, rng.randf_range(-0.1, 0.1))
				var rune_mat := mat_rune.duplicate() as StandardMaterial3D
				var rune := _add_box(stone, Vector3(0.0, 0.1, size.y * 0.5 + 0.01), Vector3(0.22, h * 0.45, 0.04), rune_mat)
				_obstacle_runes.append(rune)
				if rng.randf() < 0.6:
					var cap := _add_rock(stone, Vector3(0.0, h * 0.5, 0.0), 0.7, mat_moss, rng)
					cap.scale = Vector3(1.1, 0.3, 1.0)
			"waystone":
				var size := ObstacleProps.footprint(o)
				var stone := _add_box(ObstacleProps.pivot(root, o), Vector3(0.0, 0.7, 0.0), Vector3(size.x, 1.4, size.y), mat_rock_dark)
				stone.rotation = Vector3(rng.randf_range(-0.12, 0.12), 0.0, rng.randf_range(-0.12, 0.12))
				_add_box(stone, Vector3(0.0, 0.25, size.y * 0.5 + 0.01), Vector3(0.12, 0.5, 0.02), mat_ember)
			_:
				ObstacleProps.add_fallback(root, o, mat_rock)


## The golem's rune circle at the north end of the road.
func _build_boss_clearing(root: Node3D, rng: RandomNumberGenerator, _mat_rock: Material, mat_dark: Material, mat_moss: Material, mat_rune: Material) -> void:
	var c := BOSS_CLEARING
	# Moss creeping out from the circle in patches rather than one flat lawn.
	for i in range(16):
		var a := rng.randf_range(0.0, TAU)
		var d := rng.randf_range(2.0, BOSS_CLEARING_RADIUS - 1.0)
		var r := rng.randf_range(1.0, 2.2)
		var patch := _add_cylinder(root, Vector3(c.x + cos(a) * d, 0.015, c.z + sin(a) * d), r, r * 1.1, 0.02, 8, mat_moss)
		patch.rotation.y = rng.randf_range(0.0, TAU)
	_add_cylinder(root, Vector3(c.x, 0.03, c.z), 4.4, 4.6, 0.04, 20, mat_dark)
	var ring := MeshInstance3D.new()
	var torus := TorusMesh.new()
	torus.inner_radius = 4.0
	torus.outer_radius = 4.2
	torus.rings = 32
	torus.ring_segments = 4
	ring.mesh = torus
	ring.material_override = (mat_rune as StandardMaterial3D).duplicate()
	ring.position = Vector3(c.x, 0.05, c.z)
	ring.scale = Vector3(1.0, 0.15, 1.0)
	root.add_child(ring)
	_runes.append(ring)

	# Its standing stones are server obstacles (`build_obstacles`).

	_rune_light = OmniLight3D.new()
	_rune_light.light_color = Color(0.4, 1.0, 0.3)
	_rune_light.omni_range = 11.0
	_rune_light.position = c + Vector3(0.0, 2.5, 0.0)
	root.add_child(_rune_light)


## Broken cliffs just past the server's ±40 m clamp so the playable edge reads as terrain.
func _build_arena_edge(root: Node3D, rng: RandomNumberGenerator, mat_rock: Material, mat_dark: Material, mat_moss: Material) -> void:
	var edge := ARENA_HALF_EXTENT + 2.2
	var step := 3.4
	var t := -edge
	while t <= edge:
		for p in [Vector3(t, 0, -edge), Vector3(t, 0, edge), Vector3(-edge, 0, t), Vector3(edge, 0, t)]:
			var jitter := Vector3(rng.randf_range(-0.8, 0.8), 0.0, rng.randf_range(-0.8, 0.8))
			var rock := _add_rock(root, p + jitter, rng.randf_range(2.2, 3.8), mat_rock if rng.randf() < 0.5 else mat_dark, rng)
			rock.scale.y *= rng.randf_range(1.2, 2.0)
			if rng.randf() < 0.3:
				var cap := _add_rock(rock, Vector3(0.0, 0.45, 0.0), 0.6, mat_moss, rng)
				cap.scale = Vector3(1.0, 0.3, 1.0)
		t += step


func _add_dead_tree(parent: Node3D, pos: Vector3, mat: Material, rng: RandomNumberGenerator) -> void:
	var tree := Node3D.new()
	tree.position = pos
	tree.rotation = Vector3(rng.randf_range(-0.08, 0.08), rng.randf_range(0, TAU), rng.randf_range(-0.08, 0.08))
	parent.add_child(tree)
	var h := rng.randf_range(2.6, 4.6)
	_add_cylinder(tree, Vector3(0.0, h * 0.5, 0.0), 0.12, 0.3, h, 6, mat)
	for i in range(rng.randi_range(2, 4)):
		var y := rng.randf_range(h * 0.45, h * 0.9)
		var length := rng.randf_range(0.8, 1.6)
		var branch := Node3D.new()
		branch.position = Vector3(0.0, y, 0.0)
		branch.rotation = Vector3(0.0, rng.randf_range(0, TAU), rng.randf_range(0.6, 1.1))
		tree.add_child(branch)
		_add_cylinder(branch, Vector3(0.0, length * 0.5, 0.0), 0.04, 0.09, length, 5, mat)


## A random point inside the arena that avoids the road, the camps and the boss clearing.
func _free_spot(rng: RandomNumberGenerator, margin: float) -> Vector3:
	var limit := ARENA_HALF_EXTENT - 1.5
	for _attempt in range(40):
		var p := Vector3(rng.randf_range(-limit, limit), 0.0, rng.randf_range(-limit, limit))
		if absf(p.x) < ROAD_HALF_WIDTH + margin and p.z < BOSS_CLEARING.z:
			continue
		if Vector2(p.x - BOSS_CLEARING.x, p.z - BOSS_CLEARING.z).length() < BOSS_CLEARING_RADIUS + 1.5 + margin:
			continue
		var blocked := false
		for k in KEEP_OUT:
			if Vector2(p.x - k.x, p.z - k.y).length() < k.z + margin:
				blocked = true
				break
		if not blocked:
			return p
	return Vector3(-limit, 0.0, -limit)


func _add_rock(parent: Node3D, pos: Vector3, size: float, mat: Material, rng: RandomNumberGenerator) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var sphere := SphereMesh.new()
	sphere.radius = size * 0.5
	sphere.height = size * 0.8
	sphere.radial_segments = 7
	sphere.rings = 4
	mi.mesh = sphere
	mi.material_override = mat
	mi.position = pos + Vector3(0.0, size * 0.22, 0.0)
	mi.rotation = Vector3(rng.randf_range(-0.2, 0.2), rng.randf_range(0, TAU), rng.randf_range(-0.2, 0.2))
	mi.scale = Vector3(rng.randf_range(0.8, 1.25), 1.0, rng.randf_range(0.8, 1.25))
	parent.add_child(mi)
	return mi


func _add_box(parent: Node3D, pos: Vector3, size: Vector3, mat: Material) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var box := BoxMesh.new()
	box.size = size
	mi.mesh = box
	mi.material_override = mat
	mi.position = pos
	parent.add_child(mi)
	return mi


func _add_cylinder(parent: Node3D, pos: Vector3, top_r: float, bot_r: float, h: float, segs: int, mat: Material) -> MeshInstance3D:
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


func _make_mat(color: Color, roughness: float) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.roughness = roughness
	return mat


func _make_glow_mat(color: Color) -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color * 0.3
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 1.4
	return mat
