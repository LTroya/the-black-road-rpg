@tool
extends Node3D
## Builds the Cinderwood (levels 10-24): a forest that burnt and never stopped smouldering.
## Charred trunks split by ember cracks, ash drifts, glowing fissures, smoking stumps and a burnt
## trail climbing north (up the screen, negative z) to the Cinder Phoenix's pyre: a nest of
## crossed logs on a bed of embers inside a ring of burnt trunks.
##
## Solid scenery (charred trunks, stumps, the pyre's ring of trunks) is drawn from the server's
## `Welcome.obstacles` in `build_obstacles`, exactly where the server collides; everything built
## here is flat, low or past the ±40 m edge.

const PROP_ROOT_NAME := "GeneratedProps"
const ARENA_HALF_EXTENT := 40.0
const PYRE := Vector3(0.0, 0.0, -30.0)
const PYRE_RADIUS := 9.0
## Keep-out circles (x, z, radius): entrance, waypoint and the camps from `zones.toml`.
const KEEP_OUT: Array[Vector3] = [
	Vector3(0.0, 0.0, 6.0),
	Vector3(-3.5, -1.5, 3.0),
	Vector3(-12.0, 10.0, 5.0),
	Vector3(13.0, 12.0, 5.0),
	Vector3(-15.0, -6.0, 5.0),
	Vector3(14.0, -8.0, 5.0),
	Vector3(-14.0, -18.0, 5.0),
	Vector3(15.0, -19.0, 5.0),
	Vector3(-20.0, -26.0, 4.0),
	Vector3(20.0, -26.0, 4.0),
]
const TRAIL_HALF_WIDTH := 2.8

var _embers: Array[StandardMaterial3D] = []
var _pyre_light: OmniLight3D = null
var _time: float = 0.0


func _ready() -> void:
	_build()


func _process(delta: float) -> void:
	_time += delta
	var flicker := 0.5 + 0.3 * sin(_time * 2.3) + 0.2 * sin(_time * 5.1)
	for mat in _embers:
		mat.emission_energy_multiplier = 0.7 + flicker * 0.8
	if is_instance_valid(_pyre_light):
		_pyre_light.light_energy = 1.8 + flicker * 1.2


func _build() -> void:
	var existing := get_node_or_null(PROP_ROOT_NAME)
	if existing != null:
		existing.queue_free()
	_embers.clear()
	_pyre_light = null
	var root := Node3D.new()
	root.name = PROP_ROOT_NAME
	add_child(root)

	var rng := RandomNumberGenerator.new()
	rng.seed = 9_317_204
	var mat_trail := _mat(Color(0.05, 0.04, 0.035), 0.97)
	var mat_ash := _mat(Color(0.2, 0.19, 0.185), 0.98)
	var mat_char := _mat(Color(0.035, 0.03, 0.028), 0.9)
	var mat_char_light := _mat(Color(0.09, 0.075, 0.065), 0.9)
	var mat_ember := _glow(Color(1.0, 0.32, 0.05))
	var mat_coal := _glow(Color(1.0, 0.5, 0.12))

	# The burnt trail from the entrance up to the pyre.
	_box(root, Vector3(0.0, 0.012, -9.0), Vector3(TRAIL_HALF_WIDTH * 2.0, 0.024, 40.0), mat_trail)
	for side in [-1.0, 1.0]:
		var z := -26.0
		while z < 10.0:
			var log := _cylinder(root, Vector3(side * rng.randf_range(2.9, 3.3), 0.12, z), 0.12, 0.14, rng.randf_range(0.9, 1.6), 6, mat_char)
			log.rotation = Vector3(PI * 0.5, rng.randf_range(-0.3, 0.3), 0.0)
			z += rng.randf_range(2.5, 4.0)

	# Ash drifts over the forest floor.
	for i in range(40):
		var p := _free_spot(rng, 0.0)
		var r := rng.randf_range(1.2, 3.6)
		_cylinder(root, Vector3(p.x, 0.006, p.z), r, r * 1.08, 0.012, 9, mat_ash)

	# Glowing fissures: zigzag cracks in the ground.
	for i in range(16):
		var p := _free_spot(rng, 0.5)
		var a := rng.randf_range(0.0, TAU)
		for k in range(rng.randi_range(3, 5)):
			var length := rng.randf_range(0.8, 1.6)
			var seg := _box(root, Vector3(p.x, 0.02, p.z), Vector3(0.12, 0.03, length), mat_ember)
			seg.rotation.y = a
			p += Vector3(sin(a), 0.0, cos(a)) * length * 0.5
			a += rng.randf_range(-0.9, 0.9)
			p += Vector3(sin(a), 0.0, cos(a)) * length * 0.5

	# Embers drifting in the air.
	for i in range(40):
		var p := _free_spot(rng, 0.0)
		_box(root, Vector3(p.x, rng.randf_range(0.3, 3.5), p.z), Vector3(0.07, 0.07, 0.07), mat_coal)

	_build_pyre(root, rng, mat_char, mat_char_light, mat_ember, mat_coal)
	_build_arena_edge(root, rng, mat_char, mat_char_light, mat_ember)


## One prop per server obstacle: charred trunks (taller round the pyre), smouldering stumps.
func build_obstacles(obstacles: Array) -> void:
	var root := ObstacleProps.reset_root(self)
	var mat_char := _mat(Color(0.035, 0.03, 0.028), 0.9)
	var mat_char_light := _mat(Color(0.09, 0.075, 0.065), 0.9)
	var mat_ember := _glow(Color(1.0, 0.32, 0.05))
	var mat_coal := _glow(Color(1.0, 0.5, 0.12))
	for o in obstacles:
		var rng := ObstacleProps.rng_for(o)
		var pos: Vector3 = o["pos"]
		match str(o.get("kind", "")):
			"charred_trunk":
				var near_pyre := Vector2(pos.x - PYRE.x, pos.z - PYRE.z).length() < PYRE_RADIUS + 2.0
				var h := rng.randf_range(4.5, 6.5) if near_pyre else 0.0
				_add_burnt_tree(root, pos, mat_char, mat_char_light, mat_ember, rng, h, float(o["radius"]) * 0.7)
			"stump":
				var r := float(o["radius"])
				var h := rng.randf_range(0.35, 0.8)
				var stump := ObstacleProps.pivot(root, o)
				_cylinder(stump, Vector3(0.0, h * 0.5, 0.0), r * 0.85, r, h, 7, mat_char)
				_cylinder(stump, Vector3(0.0, h + 0.01, 0.0), r * 0.7, r * 0.7, 0.03, 7, mat_coal)
			_:
				ObstacleProps.add_fallback(root, o, mat_char)


## The phoenix's pyre at the top of the trail: an ember bed, a nest of crossed logs round its rim
## and a ring of burnt trunks open toward the trail (south).
func _build_pyre(root: Node3D, rng: RandomNumberGenerator, mat_char: Material, mat_light: Material, mat_ember: Material, mat_coal: Material) -> void:
	var c := PYRE
	_cylinder(root, Vector3(c.x, 0.015, c.z), PYRE_RADIUS - 1.0, PYRE_RADIUS - 0.6, 0.02, 24, _mat(Color(0.12, 0.11, 0.105), 0.98))
	# A bed of dark coals with a few hot ones, not a lake of fire: the boss must stand out on it.
	_cylinder(root, Vector3(c.x, 0.03, c.z), 4.2, 4.4, 0.03, 20, _mat(Color(0.06, 0.035, 0.03), 0.9))
	for i in range(26):
		var a := rng.randf_range(0.0, TAU)
		var d := sqrt(rng.randf()) * 4.0
		var r := rng.randf_range(0.18, 0.4)
		_cylinder(root, c + Vector3(cos(a) * d, 0.05, sin(a) * d), r, r * 1.1, 0.03, 6, mat_ember if i % 3 else mat_coal)
	for i in range(18):
		var a := TAU * float(i) / 18.0
		var pos := c + Vector3(cos(a), 0.0, sin(a)) * 4.9
		var log := _cylinder(root, pos + Vector3(0.0, 0.22 + 0.12 * float(i % 2), 0.0), 0.16, 0.2, rng.randf_range(2.2, 3.0), 6, mat_char if i % 3 else mat_light)
		log.rotation = Vector3(PI * 0.5, -a + rng.randf_range(-0.35, 0.35), 0.0)
	for i in range(10):
		var a := rng.randf_range(0.0, TAU)
		var d := rng.randf_range(0.5, 3.6)
		_box(root, c + Vector3(cos(a) * d, 0.08, sin(a) * d), Vector3(0.25, 0.12, 0.25), mat_coal)
	# Its ring of burnt trunks is made of server obstacles (`build_obstacles`).
	_pyre_light = OmniLight3D.new()
	_pyre_light.light_color = Color(1.0, 0.5, 0.15)
	_pyre_light.omni_range = 13.0
	_pyre_light.position = c + Vector3(0.0, 2.5, 0.0)
	root.add_child(_pyre_light)


## A dense wall of burnt trunks just past the server's ±40 m clamp.
func _build_arena_edge(root: Node3D, rng: RandomNumberGenerator, mat_char: Material, mat_light: Material, mat_ember: Material) -> void:
	var edge := ARENA_HALF_EXTENT + 2.0
	var t := -edge
	while t <= edge:
		for p in [Vector3(t, 0, -edge), Vector3(t, 0, edge), Vector3(-edge, 0, t), Vector3(edge, 0, t)]:
			var jitter := Vector3(rng.randf_range(-1.0, 1.0), 0.0, rng.randf_range(-1.0, 1.0))
			_add_burnt_tree(root, p + jitter, mat_char, mat_light, mat_ember, rng, rng.randf_range(5.0, 8.0))
		t += 2.6


func _add_burnt_tree(parent: Node3D, pos: Vector3, mat: Material, mat_light: Material, mat_ember: Material, rng: RandomNumberGenerator, height: float = 0.0, radius: float = 0.0) -> void:
	var tree := Node3D.new()
	tree.position = pos
	tree.rotation = Vector3(rng.randf_range(-0.06, 0.06), rng.randf_range(0, TAU), rng.randf_range(-0.06, 0.06))
	parent.add_child(tree)
	var h := height if height > 0.0 else rng.randf_range(3.5, 6.5)
	var r := radius if radius > 0.0 else rng.randf_range(0.22, 0.38)
	_cylinder(tree, Vector3(0.0, h * 0.5, 0.0), r * 0.45, r, h, 6, mat if rng.randf() < 0.7 else mat_light)
	# Flared roots.
	for k in range(3):
		var root_node := Node3D.new()
		root_node.rotation = Vector3(0.0, TAU * float(k) / 3.0 + rng.randf_range(-0.3, 0.3), 0.9)
		tree.add_child(root_node)
		_cylinder(root_node, Vector3(0.0, 0.35, 0.0), 0.05, r * 0.6, 0.8, 5, mat)
	# An ember crack running up one side.
	if rng.randf() < 0.6:
		var crack := _box(tree, Vector3(0.0, h * 0.3, r * 0.82), Vector3(0.08, h * 0.35, 0.04), mat_ember)
		crack.rotation.z = rng.randf_range(-0.15, 0.15)
	# Bare, broken branches.
	for i in range(rng.randi_range(1, 3)):
		var branch := Node3D.new()
		branch.position = Vector3(0.0, rng.randf_range(h * 0.5, h * 0.9), 0.0)
		branch.rotation = Vector3(0.0, rng.randf_range(0, TAU), rng.randf_range(0.5, 1.0))
		tree.add_child(branch)
		var length := rng.randf_range(0.8, 1.8)
		_cylinder(branch, Vector3(0.0, length * 0.5, 0.0), 0.03, 0.09, length, 5, mat)


## A random point inside the arena that avoids the trail, the camps and the pyre.
func _free_spot(rng: RandomNumberGenerator, margin: float) -> Vector3:
	var limit := ARENA_HALF_EXTENT - 1.5
	for _attempt in range(40):
		var p := Vector3(rng.randf_range(-limit, limit), 0.0, rng.randf_range(-limit, limit))
		if absf(p.x) < TRAIL_HALF_WIDTH + 0.8 + margin and p.z > PYRE.z and p.z < 12.0:
			continue
		if Vector2(p.x - PYRE.x, p.z - PYRE.z).length() < PYRE_RADIUS + 1.5 + margin:
			continue
		var blocked := false
		for k in KEEP_OUT:
			if Vector2(p.x - k.x, p.z - k.y).length() < k.z + margin:
				blocked = true
				break
		if not blocked:
			return p
	return Vector3(-limit, 0.0, limit)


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
	mat.albedo_color = color * 0.3
	mat.emission_enabled = true
	mat.emission = color
	mat.emission_energy_multiplier = 1.2
	_embers.append(mat)
	return mat
