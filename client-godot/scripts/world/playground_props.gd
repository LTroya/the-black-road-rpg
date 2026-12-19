extends Node3D
## An open practice court. Each burning pedestal occupies one server obstacle.
## Parapets and distant pillars stand beyond the walkable square.

const STONE := Color("3a4450")
const CAP := Color("68737d")
const IRON := Color("302e31")
const BRONZE := Color("b88042")
const FIRE := Color("f87b24")
const LIGHT := Color("ffcc66")

var _materials: Dictionary = {}
var _last_layout: Array = []


func _ready() -> void:
	for side in 4:
		var edge := Node3D.new()
		edge.rotation.y = side * PI * 0.5
		add_child(edge)
		_box(edge, Vector3(0, 0.2, -16.8), Vector3(33.2, 0.5, 1.3), STONE)
		_box(edge, Vector3(0, 0.5, -16.8), Vector3(33.2, 0.12, 1.4), CAP)
		for i in range(-3, 4):
			var x := float(i) * 5.2
			var height := 2.5 if i % 2 else 3.65
			_column(edge, Vector3(x, 0.68, -17), 0.87, 0.78, 0.38, CAP)
			_column(edge, Vector3(x, 0.87 + height * 0.5, -17), 0.65, 0.48, height, STONE)
			_column(edge, Vector3(x, 0.83 + height, -17), 0.56, 0.58, 0.14, BRONZE)
			_column(edge, Vector3(x, 1.1 + height, -17), 0.64, 0.76, 0.4, CAP)


func build_obstacles(obstacles: Array) -> void:
	if _last_layout == obstacles:
		return
	_last_layout = obstacles.duplicate(true)
	var root := ObstacleProps.reset_root(self)
	for o in obstacles:
		if o.kind != "brazier":
			ObstacleProps.add_fallback(root, o, _material(STONE))
			continue
		var base := ObstacleProps.pivot(root, o)
		base.scale = Vector3.ONE * (float(o.radius) / 0.7)
		_column(base, Vector3.UP * 0.11, 0.72, 0.68, 0.22, CAP)
		_column(base, Vector3.UP * 0.28, 0.62, 0.54, 0.12, IRON)
		_column(base, Vector3.UP * 0.39, 0.53, 0.51, 0.11, BRONZE)
		_column(base, Vector3.UP * 0.72, 0.50, 0.39, 0.62, STONE)
		_column(base, Vector3.UP * 1.03, 0.42, 0.48, 0.12, BRONZE)
		_column(base, Vector3.UP * 1.23, 0.38, 0.68, 0.33, IRON)
		_column(base, Vector3.UP * 1.40, 0.69, 0.69, 0.09, BRONZE)
		_column(base, Vector3.UP * 1.46, 0.59, 0.46, 0.08, FIRE)
		var rng := ObstacleProps.rng_for(o)
		for i in 6:
			var angle := float(i) * TAU / 6.0
			var radial := Vector3(sin(angle), 0.0, cos(angle))
			var tine := _column(base, radial * 0.65 + Vector3.UP * 1.5, 0.09, 0.0, 0.58, BRONZE)
			tine.rotate(radial.cross(Vector3.UP), -0.24)
			var wick := _column(base, radial * 0.22 + Vector3.UP * 1.77, 0.27, 0.0, 0.88, LIGHT if i % 2 else FIRE)
			wick.rotate(radial.cross(Vector3.UP), rng.randf_range(-0.35, 0.36))
			var flicker := wick.create_tween().set_loops().set_trans(Tween.TRANS_SINE)
			flicker.tween_property(wick, "scale:y", 1.52, rng.randf_range(0.25, 0.48))
			flicker.tween_property(wick, "scale:y", 0.72, rng.randf_range(0.18, 0.38))
		var light := OmniLight3D.new()
		light.position = Vector3.UP * 1.87
		light.light_color = FIRE
		light.light_energy = 2.0
		light.omni_range = 4.7
		base.add_child(light)


func _material(color: Color) -> StandardMaterial3D:
	if not _materials.has(color):
		var mat := StandardMaterial3D.new()
		mat.albedo_color = color
		mat.roughness = 0.85
		if color == FIRE or color == LIGHT:
			mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		_materials[color] = mat
	return _materials[color]


func _column(parent: Node3D, at: Vector3, bottom: float, top: float, height: float, color: Color) -> MeshInstance3D:
	var mesh := CylinderMesh.new()
	mesh.radial_segments = 8
	mesh.rings = 0
	mesh.bottom_radius = bottom
	mesh.top_radius = top
	mesh.height = height
	return _part(parent, mesh, at, color)


func _box(parent: Node3D, at: Vector3, size: Vector3, color: Color) -> void:
	var box := BoxMesh.new()
	box.size = size
	_part(parent, box, at, color)


func _part(parent: Node3D, mesh: Mesh, at: Vector3, color: Color) -> MeshInstance3D:
	var node := MeshInstance3D.new()
	node.mesh = mesh
	node.position = at
	node.material_override = _material(color)
	parent.add_child(node)
	return node
