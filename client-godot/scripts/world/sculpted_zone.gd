@tool
extends Node3D
## Static walkable detail comes from the offline terrain bake. Only the server's
## Welcome supplies solid props. No client collision bodies sit above GroundBody.

@export var scenery_material: ShaderMaterial
@export var verge_material: ShaderMaterial
var _variants: Dictionary = {}


func _prepare(library: MeshLibrary) -> void:
	var extent: float = $GeneratedProps.get_meta("half_extent")
	for material: ShaderMaterial in [scenery_material, verge_material, $GroundBody/GroundMesh.material_override]:
		material.set_shader_parameter("half_extent", extent)
	for node: GeometryInstance3D in $GeneratedProps.get_children():
		node.material_override = verge_material
	for id in library.get_item_list():
		var kind := library.get_item_name(id)
		if not _variants.has(kind):
			_variants[kind] = []
		_variants[kind].append(library.get_item_mesh(id))
	# Preview the same layout when an artist opens this scene in the editor.
	# Generated children have no owner and are never saved into the scene.
	if Engine.is_editor_hint():
		build_obstacles(MockServerTransport.baked_zone_obstacles(scene_file_path.get_file().get_basename()))


## Follow the interpolated hero, even when the camera is panned away from them.
func reveal_hero(hero: Node3D) -> void:
	var focus := hero.global_position + Vector3.UP if is_instance_valid(hero) else Vector3.DOWN * 100.0
	scenery_material.set_shader_parameter("hero_focus", focus)


func build_obstacles(obstacles: Array) -> void:
	var props := ObstacleProps.reset_root(self)
	_contact_shadows(obstacles)
	var fallback := ObstacleProps.default_material()
	for o in obstacles:
		var kind := str(o.get("kind", ""))
		if not _variants.has(kind):
			ObstacleProps.add_fallback(props, o, fallback)
			continue
		var rng := ObstacleProps.rng_for(o)
		var options: Array = _variants[kind]
		var pivot := ObstacleProps.pivot(props, o)
		var body := MeshInstance3D.new()
		body.mesh = options[rng.randi_range(0, options.size() - 1)]
		var size := ObstacleProps.footprint(o) / Vector2(body.mesh.get_meta("footprint"))
		body.scale = Vector3(size.x, clampf(sqrt(size.x * size.y), 0.78, 1.24), size.y)
		if o.get("shape") == "circle":
			var angle := 0.56 if kind in ["road_banner", "bell", "kiln", "lantern"] else PI
			body.rotation.y = rng.randf_range(-angle, angle)
		body.material_override = scenery_material
		pivot.add_child(body)
		_dress_base(pivot, o, kind, rng, body.scale.y)


func _dress_base(_pivot: Node3D, _obstacle: Dictionary, _kind: String,
		_rng: RandomNumberGenerator, _height: float) -> void:
	pass


func _glow(parent: Node3D, at: Vector3, color: Color, energy: float, reach: float) -> void:
	var light := OmniLight3D.new()
	light.position = at
	light.light_color = color
	light.light_energy = energy
	light.omni_range = reach
	light.omni_attenuation = 1.54
	parent.add_child(light)


func style_waypoint(stone: WaypointStone) -> void:
	stone.dais_mesh = _variants["dais"][0]
	stone.crystal_mesh = _variants["crystal"][0]
	stone.surface = scenery_material
	stone.ring_height = 0.213
	stone.light_strength = 0.54


## One batch for all contact shadows. Rebuild it on every Welcome, including a
## replacement with no solids, so an earlier layout can never leave marks.
func _contact_shadows(obstacles: Array) -> void:
	var shadows := $ContactShadows as MultiMeshInstance3D
	if obstacles.is_empty():
		shadows.multimesh = null
		return
	var batch := MultiMesh.new()
	batch.transform_format = MultiMesh.TRANSFORM_3D
	batch.mesh = PlaneMesh.new()
	batch.instance_count = obstacles.size()
	for i in obstacles.size():
		var o: Dictionary = obstacles[i]
		var span := ObstacleProps.footprint(o) * 0.74 + Vector2(0.82, 0.82)
		var basis := Basis(Vector3.UP, float(o.get("rotation", 0.0)))
		var origin: Vector3 = o.get("pos", Vector3.ZERO)
		basis = basis.scaled_local(Vector3(span.x, 1.0, span.y))
		batch.set_instance_transform(i, Transform3D(basis, origin + Vector3.UP * 0.051))
	shadows.multimesh = batch
