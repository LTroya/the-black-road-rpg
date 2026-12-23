extends RefCounted
## Bake the promenades and worn limestone sets once. R is street coverage, G is
## the stone edge and value, B is sunlight, A is the warm/cool variation per set.

const SIZE := 1024
var half_extent: float
var waypoint: Vector2
var yard: Vector2
var lanes: Array[Vector4] = []
var widths: Array[float] = []
var pixels := Image.create_empty(SIZE, SIZE, false, Image.FORMAT_RGBA8)
var noise := FastNoiseLite.new()


static func point(p: Dictionary) -> Vector2:
	return Vector2(p.x, p.z)


func _init(zone: Dictionary) -> void:
	half_extent = zone.half_extent
	waypoint = point(zone.waypoint_pos)
	for site in zone.sites:
		if site.service == "training":
			yard = point(site.pos)
	for lane in zone.clear_lanes:
		var a := point(lane.from)
		var b := point(lane.to)
		lanes.append(Vector4(a.x, a.y, b.x, b.y))
		widths.append(lane.half_width)
	noise.seed = 18149
	noise.frequency = 1.0
	noise.fractal_octaves = 3
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH


func sample(p: Vector2) -> Color:
	var uv := Vector2i((p / (2.0 * half_extent) + Vector2(0.5, 0.5)) * SIZE)
	return pixels.get_pixelv(uv.clampi(0, SIZE - 1))


func stone(p: Vector2, grain: float) -> Vector2:
	# Offset alternate courses, vary width and grade and sink the mortar at the seams.
	var coord := p * Vector2(1.36, 2.14)
	coord += Vector2(sin(p.y * 0.72), cos(p.x * 0.73)) * 0.11 + Vector2(0.089, 0.081) * grain
	coord.x += 0.5 * posmod(floori(coord.y), 2)
	var inset := (coord - coord.floor() - Vector2(0.5, 0.5)).abs()
	var cell := coord.floor()
	var wear := noise.get_noise_2dv(cell * 1.73)
	var lip := maxf(inset.x, inset.y) + maxf(0.0, inset.x + inset.y - 0.75) * 0.38
	var bevel := 1.0 - smoothstep(0.405 + wear * 0.022, 0.5, lip)
	var value := 0.17 + 0.56 * bevel + 0.19 * wear + 0.084 * grain
	return Vector2(value, 0.5 + 0.63 * noise.get_noise_2dv(cell + Vector2(0.7, -1.9)))


func paint(dest: String) -> Error:
	var chart := Image.create_empty(SIZE, SIZE, false, Image.FORMAT_RGB8)
	for y in SIZE:
		var z := (2.0 * (y + 0.5) / SIZE - 1.0) * half_extent
		var nearby := PackedInt32Array()
		for i in lanes.size():
			var l := lanes[i]
			var reach := widths[i] + 2.0
			if z >= minf(l.y, l.w) - reach and z <= maxf(l.y, l.w) + reach:
				nearby.append(i)
		for x in SIZE:
			var p := Vector2((2.0 * (x + 0.5) / SIZE - 1.0) * half_extent, z)
			var trail := minf(p.length() - 4.07, minf(p.distance_to(yard) - 3.28, p.distance_to(waypoint) - 2.63))
			for i in nearby:
				var l := lanes[i]
				var nearest := Geometry2D.get_closest_point_to_segment(p, Vector2(l.x, l.y), Vector2(l.z, l.w))
				trail = minf(trail, p.distance_to(nearest) - widths[i])
			var edge := maxf(absf(p.x), absf(p.y))
			var grain := noise.get_noise_2dv(p * 1.49)
			var n := noise.get_noise_2dv(p * 0.35)
			var light := 0.59 + noise.get_noise_2dv(p * 0.125) * 0.47 + n * 0.3 - smoothstep(19.0, half_extent + 1, edge) * 0.32
			var street := 1.0 - smoothstep(-0.3, 0.85, trail + n * 0.89 + grain * 0.55)
			var block := stone(p, grain)
			pixels.set_pixel(x, y, Color(street, block.x, light, block.y))
			var ink := Color("3b523e").lerp(Color("a17b51"), street)
			if absf(p.length() - 2.66) < 0.19 or absf(p.distance_to(yard) - 2.67) < 0.14:
				ink = Color("eec078")
			chart.set_pixel(x, y, ink * (0.64 + light * 0.38 + n * 0.22 + grain * 0.127))
	var result := pixels.save_png(dest + "field.png")
	if result != OK:
		return result
	return chart.save_png(dest + "chart.png")
