extends RefCounted
## A single field drives the terrain material, foliage density and the maps seen by the player.
## The channels store bare ground, blight, sun through the clouds, and deposits of cold ash.
## Paths, clearings and waypoints follow the level designer's data in zones.toml.

const SIZE := 1024
var half_extent: float
var pixels := Image.create_empty(SIZE, SIZE, false, Image.FORMAT_RGBA8)
var boss: Vector2
var waypoint: Vector2
var choir_stones: Array[Vector2] = []
var lanes: Array[Vector4] = []
var widths: PackedFloat32Array
var glades: Array[Vector3] = []
var noise := FastNoiseLite.new()


static func point(row: Dictionary) -> Vector2:
	return Vector2(row.x, row.z)


func _init(zone: Dictionary) -> void:
	half_extent = zone.half_extent
	noise.seed = 22305
	noise.frequency = 1.0
	noise.fractal_octaves = 4
	noise.noise_type = FastNoiseLite.TYPE_SIMPLEX_SMOOTH
	boss = point(zone.bosses[0].spawn_pos)
	waypoint = point(zone.waypoint_pos)
	for lane in zone.clear_lanes:
		var a := point(lane.from)
		var b := point(lane.to)
		lanes.append(Vector4(a.x, a.y, b.x, b.y))
		widths.append(lane.half_width * 0.73)
	for obstacle in zone.obstacles:
		if obstacle.kind == "standing_stone":
			choir_stones.append(point(obstacle.pos) - boss)
	for spawn in zone.spawns:
		var p := point(spawn.pos)
		glades.append(Vector3(p.x, p.y, 2.65 + spawn.get("spread", 0.0) * 0.74))


func sample(p: Vector2) -> Color:
	var texel := Vector2i((p / (half_extent * 2.0) + Vector2(0.5, 0.5)) * SIZE)
	return pixels.get_pixelv(texel.clampi(0, SIZE - 1))


func paint(folder: String) -> Error:
	var chart := Image.create_empty(SIZE, SIZE, false, Image.FORMAT_RGB8)
	# Filter once per scanline. Far-off lanes and glades cannot contribute to the falloff.
	for z in SIZE:
		var depth := (float(z + 0.5) / SIZE - 0.5) * half_extent * 2.0
		var paths := PackedInt32Array()
		for i in lanes.size():
			var l := lanes[i]
			var margin := widths[i] + 4.0
			if depth >= minf(l.y, l.w) - margin and depth <= maxf(l.y, l.w) + margin:
				paths.append(i)
		var camps: Array[Vector3] = []
		for c in glades:
			if absf(c.y - depth) < c.z + 10.0:
				camps.append(c)
		for x in SIZE:
			var p := (Vector2(x + 0.5, z + 0.5) / SIZE - Vector2(0.5, 0.5)) * (half_extent * 2.0)
			var edge := maxf(absf(p.x), absf(p.y))
			var n := noise.get_noise_2dv(p * 0.24)
			var grain := noise.get_noise_2dv(p * 1.14)
			var wind := noise.get_noise_2dv(p * Vector2(0.043, 0.087))
			var ash := noise.get_noise_2dv(p * Vector2(0.092, 0.24) + Vector2(2, -4))
			var trail := minf(p.distance_to(waypoint) - 2.2, p.length() - 3.35)
			for i in paths:
				var l := lanes[i]
				var near := Geometry2D.get_closest_point_to_segment(p, Vector2(l.x, l.y), Vector2(l.z, l.w))
				trail = minf(trail, p.distance_to(near) - widths[i])
			var clearing := 100.0
			for c in camps:
				clearing = minf(clearing, p.distance_to(Vector2(c.x, c.y)) - c.z)
			var altar := p.distance_to(boss)
			var blight := maxf(1.0 - smoothstep(5.0, 17.5, altar + n * 3.0),
					0.62 * (1.0 - smoothstep(0.2, 7.0, clearing + n * 2.4)))
			# The surviving kilns lie under a western ash drift. Fungi crowd the eastern springs.
			var east := smoothstep(19.0, 58.0, p.x + 18.0 * wind) * (1.0 - smoothstep(6, 49, p.y))
			blight = maxf(blight, east * (0.55 + 0.39 * ash))
			var soot := smoothstep(17.0, 48.0, -p.x) * smoothstep(4.0, 29.0, -p.y + wind * 21.0)
			var verge := minf(minf(trail, clearing), altar - 8.95)
			var wear := 1.0 - smoothstep(-0.85, 1.4, verge + 1.48 * n + 0.88 * grain)
			# Sweeps of ash break up the unpaved ground away from the road.
			var veil := smoothstep(-0.14, 0.67, ash + 0.25 * n + 0.21 * grain)
			veil = maxf(veil, soot * (0.72 + 0.24 * n))
			var scrub := smoothstep(0.09, 0.85, n * 0.75 + ash * 0.5 + grain * 0.35 + wind * 0.48)
			var dust := maxf(wear, scrub * 0.87)
			var light := clampf(0.56 + 0.69 * wind + 0.21 * n + wear * 0.18 - smoothstep(half_extent - 7, half_extent + 2, edge) * 0.5, 0.0, 1.0)
			pixels.set_pixel(x, z, Color(dust, blight, light, veil))

			var map_color := Color("394437").lerp(Color("393544"), blight)
			map_color = map_color.lerp(Color("63413a"), soot * 0.75)
			map_color = map_color.lerp(Color("826148"), 0.75 * wear + scrub * 0.28)
			map_color = map_color.lerp(Color("736053"), 1.0 - smoothstep(7.0, 9.3, altar))
			var route := 1.0 - smoothstep(-0.78, 0.48, trail + n * 0.46)
			map_color = map_color.lerp(Color("ac8658"), route * 0.93)
			if absf(altar - 8.4) < 0.28 or absf(altar - 6.35) < 0.16:
				map_color = map_color.lerp(Color("c39c6a"), 0.85)
			chart.set_pixel(x, z, map_color * (0.79 + light * 0.23 + grain * 0.16 + n * 0.24 - smoothstep(half_extent - 3, half_extent, edge) * 0.46))
	var error := pixels.save_png(folder + "field.png")
	if error != OK:
		return error
	return chart.save_png(folder + "chart.png")
