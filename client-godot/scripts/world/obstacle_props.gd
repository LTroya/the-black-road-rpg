class_name ObstacleProps
extends RefCounted
## Shared helpers for drawing a zone's solid scenery from the server's `Welcome.obstacles`
## (`rpg_core::navigation`). The server collides against exactly these shapes, so every zone
## props script draws one prop per obstacle (by `kind`) and never invents solid props of its own:
## what blocks a hero is what is on screen.

const ROOT_NAME := "ObstacleProps"


## Replaces `owner`'s previous obstacle props with an empty root to build into.
static func reset_root(owner: Node3D) -> Node3D:
	var existing := owner.get_node_or_null(ROOT_NAME)
	if existing != null:
		owner.remove_child(existing)
		existing.queue_free()
	var root := Node3D.new()
	root.name = ROOT_NAME
	owner.add_child(root)
	return root


## A generator seeded by the obstacle itself, so the same obstacle always looks the same.
static func rng_for(o: Dictionary) -> RandomNumberGenerator:
	var rng := RandomNumberGenerator.new()
	var p: Vector3 = o.get("pos", Vector3.ZERO)
	rng.seed = hash("%s|%.2f|%.2f" % [o.get("kind", ""), p.x, p.z])
	return rng


## Ground footprint (x, z): the circle's diameter or the rectangle's full extents.
static func footprint(o: Dictionary) -> Vector2:
	if o.get("shape", "circle") == "rect":
		return Vector2(float(o.get("half_x", 0.5)) * 2.0, float(o.get("half_z", 0.5)) * 2.0)
	var d := float(o.get("radius", 0.5)) * 2.0
	return Vector2(d, d)


## A pivot at the obstacle's position, turned like the server shape (props build under it).
static func pivot(root: Node3D, o: Dictionary) -> Node3D:
	var node := Node3D.new()
	node.position = o.get("pos", Vector3.ZERO)
	node.rotation.y = float(o.get("rotation", 0.0))
	root.add_child(node)
	return node


## A plain block or column filling the footprint, for kinds a zone has no art for.
static func add_fallback(root: Node3D, o: Dictionary, mat: Material) -> MeshInstance3D:
	return add_fallback_at(pivot(root, o), o, mat)


## `add_fallback` under an existing `pivot` of this obstacle.
static func add_fallback_at(pivot_node: Node3D, o: Dictionary, mat: Material) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	var size := footprint(o)
	var height := 1.6
	if o.get("shape", "circle") == "rect":
		var box := BoxMesh.new()
		box.size = Vector3(size.x, height, size.y)
		mi.mesh = box
	else:
		var cyl := CylinderMesh.new()
		cyl.top_radius = size.x * 0.42
		cyl.bottom_radius = size.x * 0.5
		cyl.height = height
		cyl.radial_segments = 8
		mi.mesh = cyl
	mi.material_override = mat
	mi.position = Vector3(0.0, height * 0.5, 0.0)
	pivot_node.add_child(mi)
	return mi


static func default_material() -> StandardMaterial3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = Color(0.2, 0.2, 0.22)
	mat.roughness = 0.92
	return mat
