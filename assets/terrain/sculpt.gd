extends RefCounted
## Offline vertex-painted scenery builder. Bodies are stacks of horizontal contours or
## cross-sections along a spine. Separate faces keep crisp changes in plane under the sun.
## UV.x is emissive intensity. UV.y is wind weight (negative for flame tips).

var pose := Transform3D.IDENTITY
var rng := RandomNumberGenerator.new()
var vertices := PackedVector3Array()
var normals := PackedVector3Array()
var colors := PackedColorArray()
var effects := PackedVector2Array()
var indices := PackedInt32Array()


func _init(seed_value: int = 101) -> void:
	rng.seed = seed_value


func rand(low: float, high: float) -> float:
	return rng.randf_range(low, high)


func pick(palette: Array) -> Color:
	return Color(palette[rng.randi_range(0, palette.size() - 1)])


static func radial(a: float, radius: float, height := 0.0) -> Vector3:
	return Vector3(cos(a) * radius, height, sin(a) * radius)


func _point(p: Vector3, normal: Vector3, paint: Color, fx: Vector2) -> void:
	vertices.append(pose * p)
	normals.append(normal)
	colors.append(paint)
	effects.append(fx)


func triangle(a: Vector3, b: Vector3, c: Vector3, base: Color, tip: Color,
		fx := Vector2.ZERO, tip_fx := Vector2.ZERO) -> void:
	var n := (pose.basis * (c - a)).cross(pose.basis * (b - a)).normalized()
	if n.is_zero_approx():
		return
	var i := vertices.size()
	_point(a, n, base, fx)
	_point(b, n, base, fx)
	_point(c, n, tip, tip_fx)
	indices.append_array([i, i + 1, i + 2])


func quad(a: Vector3, b: Vector3, c: Vector3, d: Vector3, base: Color, tip: Color,
		fx := Vector2.ZERO, tip_fx := Vector2.ZERO) -> void:
	var n := (pose.basis * (d - b)).cross(pose.basis * (c - a)).normalized()
	if n.is_zero_approx():
		return
	var i := vertices.size()
	_point(a, n, base, fx)
	_point(b, n, base, fx)
	_point(c, n, tip, tip_fx)
	_point(d, n, tip, tip_fx)
	indices.append_array([i, i + 1, i + 2, i, i + 2, i + 3])


func join(lower: PackedVector3Array, upper: PackedVector3Array, base: Color, tip: Color,
		fx := Vector2.ZERO, tip_fx := Vector2.ZERO, variation := 0.0) -> void:
	for i in lower.size():
		var j := (i + 1) % lower.size()
		var v := 1.0 + (rand(-variation, variation) if variation > 0.0 else 0.0)
		quad(lower[i], lower[j], upper[j], upper[i], base * v, tip * v, fx, tip_fx)


func lid(loop: PackedVector3Array, center: Vector3, edge: Color, ink: Color, fx := Vector2.ZERO) -> void:
	for i in loop.size():
		triangle(loop[i], loop[(i + 1) % loop.size()], center, edge, ink, fx, fx)


## Lathe a profile of (radius, height) pairs. Body, mouth and mouldings share the same axis.
func turn(origin: Vector3, profile: Array, palette: Array, sides := 10,
		fx := Vector2.ZERO, step := 0.0) -> void:
	var prev := PackedVector3Array()
	for j in profile.size():
		var row := PackedVector3Array()
		for i in sides:
			row.append(origin + radial(step + TAU * i / sides, profile[j].x, profile[j].y))
		var c := Color(palette[mini(j, palette.size() - 1)])
		if j:
			join(prev, row, Color(palette[mini(j - 1, palette.size() - 1)]), c, fx, fx)
		prev = row
	lid(prev, origin + Vector3.UP * profile[-1].y, Color(palette[-1]), Color(palette[-1]), fx)


## Parallel-transport the ribs to keep bark, roots and gills from twisting at a bend.
func stem(points: Array, radii: Array, palette: Array, sides := 6,
		fx := Vector2.ZERO, grooves := 0.0) -> void:
	var prev := PackedVector3Array()
	var across := Vector3.RIGHT
	var tone: Color
	for j in points.size():
		var axis: Vector3 = (points[mini(j + 1, points.size() - 1)] - points[maxi(0, j - 1)]).normalized()
		if absf(axis.dot(across)) > 0.995:
			across = Vector3.UP if absf(axis.y) < 0.8 else Vector3.BACK
		var other := across.cross(axis).normalized()
		across = axis.cross(other)
		var row := PackedVector3Array()
		for i in sides:
			var angle := TAU * i / sides
			var reach: float = radii[j] * (1.0 - (i % 2) * grooves)
			row.append(points[j] + (cos(angle) * across + sin(angle) * other) * reach)
		var c := Color(palette[mini(j, palette.size() - 1)])
		if j:
			join(prev, row, tone, c, fx, fx, 0.065)
		prev = row
		tone = c
	lid(prev, points[-1], tone, tone, fx)


## A chipped rectangle cut in the XZ plane. The polygon is clockwise from above.
func corners(width: float, depth: float, chip: float) -> PackedVector2Array:
	var corners_2d := PackedVector2Array()
	var h := Vector2(width, depth) * 0.5
	var cut := minf(chip, minf(width, depth) * 0.38)
	var outline := [Vector2(-h.x, -h.y), Vector2(h.x, -h.y), h, Vector2(-h.x, h.y)]
	for i in 4:
		var pt: Vector2 = outline[i]
		corners_2d.append(pt.move_toward(outline[i - 1], rand(0.28, 1.0) * cut))
		corners_2d.append(pt.move_toward(outline[(i + 1) % 4], rand(0.28, 1.0) * cut))
	return corners_2d


static func contour(origin: Vector3, outline: PackedVector2Array, height: float,
		inset := 0.0, tilt := Vector2.ZERO) -> PackedVector3Array:
	var loop := PackedVector3Array()
	for p in outline:
		var pt := p.move_toward(Vector2.ZERO, inset)
		loop.append(origin + Vector3(pt.x, height + tilt.dot(pt), pt.y))
	return loop


func block(origin: Vector3, size: Vector3, ink: Color, bevel := 0.06, chip := 0.14,
		tilt := Vector2.ZERO, fx := Vector2.ZERO) -> void:
	var plan := corners(size.x, size.z, chip)
	var cut := minf(minf(size.x, size.z) * 0.18, minf(size.y * 0.4, bevel))
	var foot := contour(origin, plan, 0, cut * 0.54)
	var base := contour(origin, plan, cut)
	var shoulder := contour(origin, plan, size.y - cut, 0.0, tilt)
	var top := contour(origin, plan, size.y, cut, tilt)
	join(foot, base, ink * 0.48, ink * 0.75, fx, fx)
	join(base, shoulder, ink * 0.76, ink, fx, fx, 0.09)
	join(shoulder, top, ink, ink * 1.18, fx, fx, 0.04)
	lid(top, origin + Vector3.UP * size.y, ink * 1.06, ink, fx)


func mesh() -> ArrayMesh:
	var data := []
	data.resize(Mesh.ARRAY_MAX)
	data[Mesh.ARRAY_VERTEX] = vertices
	data[Mesh.ARRAY_NORMAL] = normals
	data[Mesh.ARRAY_COLOR] = colors
	data[Mesh.ARRAY_TEX_UV] = effects
	data[Mesh.ARRAY_INDEX] = indices
	var output := ArrayMesh.new()
	output.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, data, [], {}, Mesh.ARRAY_FLAG_COMPRESS_ATTRIBUTES)
	return output
