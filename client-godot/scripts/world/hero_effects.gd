extends RefCounted
## Shared, seekable spell art. assets/vfx/bake.py writes the same mesh planes
## the Heroes viewer reads. The art never picks targets or calculates timing.

const SHADER := preload("res://assets/shaders/hero_effect.gdshader")
const FILE := "res://assets/vfx/hero_effects"
const STRIDE := 56
const FLAGS := (Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM0_SHIFT) \
		| (Mesh.ARRAY_CUSTOM_RGBA_FLOAT << Mesh.ARRAY_FORMAT_CUSTOM1_SHIFT)
static var catalog: Dictionary = JSON.parse_string(FileAccess.get_file_as_string(FILE + ".json"))
static var _bytes := PackedByteArray()
static var _meshes := {}


## One material per cast. All of its anchors share time and opacity. Vertex
## motion is on the GPU and each distinct mesh is decoded only on first use.
static func play(parent: Node3D, id: String, origin: Vector3, at: Vector3, radius: float,
		hits: Array, allies: Array, release: Vector3, cast_seconds := 0.0,
		opacity := Callable(), focus := Callable()) -> float:
	var effect: Dictionary = catalog.effects[id]
	var charging := cast_seconds > 0.0
	var layers: Dictionary = effect.windup if charging else effect.layers
	var material := ShaderMaterial.new()
	material.shader = SHADER
	var start := release if release.is_finite() else origin + Vector3.UP * 1.18
	var facing := at - origin
	facing.y = 0
	var yaw := atan2(facing.x, facing.z)
	var length := 0.0
	var point_layer: MeshInstance3D
	for anchor in layers:
		var index := int(layers[anchor])
		var mesh := _mesh(index)
		length = maxf(length, catalog.meshes[index].duration)
		match anchor:
			"hit", "ally":
				for point in (hits if anchor == "hit" else allies):
					_place(parent, anchor, mesh, material, point)
			"body":
				_place(parent, anchor, mesh, material, origin)
			"point":
				point_layer = _place(parent, anchor, mesh, material, focus.call() if focus.is_valid() else at)
			"field", "fan":
				var cone: bool = anchor == "fan"
				var extent := maxf(radius, 0.01)
				_place(parent, anchor, mesh, material, origin if cone else at,
						Basis(Vector3.UP, yaw if cone else 0.0).scaled(Vector3(extent, 1, extent)))
			"ray":
				if facing.length_squared() < 0.04:
					continue
				var end := at + Vector3.UP
				var ray := end - start
				if ray.length_squared() < 0.001:
					continue
				var basis := Basis(Quaternion(Vector3.BACK, ray.normalized()))
				basis.z *= ray.length()
				_place(parent, anchor, mesh, material, start, basis)
	var duration := cast_seconds if charging else length
	var first_frame := Engine.get_process_frames()
	var animate := func(seconds: float) -> void:
		if point_layer != null and not focus.is_null():
			if focus.is_valid():
				point_layer.global_position = focus.call()
			else:
				point_layer.visible = false
		# A slow frame can consume the entire core of a very fast hit. Sample
		# it once, then catch up without changing the animation or server clock.
		if not charging and Engine.get_process_frames() <= first_frame + 1:
			seconds = minf(seconds, 0.055)
		material.set_shader_parameter(&"age", seconds / cast_seconds if charging else seconds)
		if opacity.is_valid():
			material.set_shader_parameter(&"intensity", opacity.call())
	parent.create_tween().tween_method(animate, 0.0, duration, duration)
	return duration


static func _place(parent: Node3D, anchor: String, mesh: ArrayMesh, material: ShaderMaterial,
		point: Vector3, basis := Basis.IDENTITY) -> MeshInstance3D:
	var layer := MeshInstance3D.new()
	layer.name = "Art_" + anchor
	layer.mesh = mesh
	layer.material_override = material
	layer.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	layer.transform = Transform3D(basis, point)
	parent.add_child(layer)
	return layer


static func _mesh(index: int) -> ArrayMesh:
	if _meshes.has(index):
		return _meshes[index]
	if _bytes.is_empty():
		_bytes = FileAccess.get_file_as_bytes(FILE + ".bin")
	var desc: Dictionary = catalog.meshes[index]
	var count := int(desc.vertices)
	var start := int(desc.offset)
	var end := start + count * STRIDE
	var positions := _bytes.slice(start, start + count * 12).to_float32_array()
	var times := _bytes.slice(start + count * 12, start + count * 20).to_float32_array()
	var verts := PackedVector3Array()
	var uv := PackedVector2Array()
	var colors := PackedColorArray()
	verts.resize(count)
	uv.resize(count)
	colors.resize(count)
	for i in count:
		verts[i] = Vector3(positions[3*i], positions[3*i+1], positions[3*i+2])
		uv[i] = Vector2(times[2*i], times[2*i+1])
		var n := end - (count - i) * 4
		colors[i] = Color8(_bytes[n], _bytes[n+1], _bytes[n+2], _bytes[n+3])
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = verts
	arrays[Mesh.ARRAY_TEX_UV] = uv
	arrays[Mesh.ARRAY_CUSTOM0] = _bytes.slice(start + count * 20, start + count * 36).to_float32_array()
	arrays[Mesh.ARRAY_CUSTOM1] = _bytes.slice(start + count * 36, start + count * 52).to_float32_array()
	arrays[Mesh.ARRAY_COLOR] = colors
	arrays[Mesh.ARRAY_INDEX] = _bytes.slice(end, end + int(desc.indices) * 4).to_int32_array()
	var mesh := ArrayMesh.new()
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays, [], {}, FLAGS)
	# Wind-ups can start well above their contact pose.
	mesh.custom_aabb = mesh.get_aabb().grow(1.0).expand(Vector3.UP * 8)
	_meshes[index] = mesh
	return mesh
