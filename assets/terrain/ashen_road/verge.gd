extends RefCounted
## Cull foliage in local patches rather than rendering the entire valley or
## creating a node per leaf. Reuse each painted source mesh across all patches.

const Field = preload("field.gd")
const Sprouts = preload("undergrowth.gd")

var rng := RandomNumberGenerator.new()
var batches := {}
var field: Field
var sources: Dictionary


func _init(layout: Field) -> void:
	rng.seed = 3720041
	field = layout
	sources = {
		"Straw": Sprouts.new(322).tuft(),
		"Sorrel": Sprouts.new(420).rosette(),
		"Shale": Sprouts.new(324).chips(),
		"Spores": Sprouts.new(91).curl(),
	}
	var leaves := Sprouts.new(411)
	leaves.litter(Vector3.ZERO, 12, 0.78)
	sources["Leaves"] = leaves.mesh()


func plant(kind: String, p: Vector2, size: float, y := 0.0) -> void:
	var sector := Vector2i((p + Vector2.ONE * field.half_extent) / 10)
	var name := "%s_%d_%d" % [kind, sector.x, sector.y]
	if not batches.has(name):
		batches[name] = []
	var basis := Basis(Vector3.UP, rng.randf_range(0, TAU)).scaled(Vector3.ONE * size)
	batches[name].append(Transform3D(basis, Vector3(p.x, y, p.y)))


func sow() -> void:
	var h := field.half_extent
	for i in roundi(h * h * 1.0125):
		var seed_point := Vector2(rng.randf_range(-h, h), rng.randf_range(-h, h))
		var f := field.sample(seed_point)
		if seed_point.distance_to(field.boss) < 8.55:
			continue
		var direction := rng.randf_range(0, TAU)
		# Irregular drifts; leave the centres of clearings and the travel paths bare.
		if f.r < 0.7:
			for j in rng.randi_range(2, 6):
				var offset := Vector2(rng.randf_range(-1.0, 1.0), rng.randf_range(-0.5, 0.5))
				var p := seed_point + offset.rotated(direction)
				if field.sample(p).r > 0.8 or p.distance_to(field.boss) < 8.5:
					continue
				var roll := rng.randf()
				var kind := "Straw" if roll < 0.64 else "Sorrel"
				if roll < f.g * 0.28:
					kind = "Spores"
				plant(kind, p, rng.randf_range(0.49, 1.34) * (0.94 + f.a * 0.26))
		if rng.randf() < (0.27 if f.r > 0.84 else 0.55):
			plant("Shale", seed_point, rng.randf_range(0.54, 1.23))
		if rng.randf() < 0.52:
			plant("Leaves", seed_point, rng.randf_range(0.61, 1.35))
	var end := field.boss.y - 10.0
	for i in roundi((end + h) * 4.1):
		# Scuffed paving shoulders. Keep the loose leaves barely above the flagstones.
		var p := Vector2(rng.randf_range(2.26, 3.5), rng.randf_range(-h, end))
		p.x *= -1.0 if i % 2 else 1.0
		var k := rng.randf_range(0.41, 0.86)
		if i % 3 == 0:
			plant("Leaves", p, k, 0.031)
		elif i % 3 == 1:
			plant("Shale", p, k, 0.007)
		elif field.sample(p).r < 0.99:
			plant("Straw", p, k)
	for i in 100:
		var p := field.boss + Vector2.from_angle(rng.randf_range(0, TAU)) * rng.randf_range(8.24, 10.5)
		if absf(p.x) > 3.48 and p.y < h - 0.15:
			plant("Spores" if i % 4 == 0 else "Sorrel", p, rng.randf_range(0.45, 1.03))


func bake(root: Node3D) -> void:
	sow()
	for label: String in batches:
		var mesh := MultiMesh.new()
		mesh.transform_format = MultiMesh.TRANSFORM_3D
		mesh.mesh = sources[label.get_slice("_", 0)]
		var batch: Array = batches[label]
		mesh.instance_count = batch.size()
		# The headless renderer discards set_instance_transform. Saving the three
		# rows explicitly preserves every transform even on a machine without a GPU.
		var buffer := PackedFloat32Array()
		for t: Transform3D in batch:
			for axis in 3:
				buffer.append_array([t.basis.x[axis], t.basis.y[axis], t.basis.z[axis], t.origin[axis]])
		mesh.buffer = buffer
		var cluster := MultiMeshInstance3D.new()
		cluster.name = label
		cluster.multimesh = mesh
		cluster.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		root.add_child(cluster)
		cluster.owner = root
