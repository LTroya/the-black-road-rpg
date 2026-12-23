extends "../sculpt.gd"
## The tumbled causeway and choir floor are real bevelled surfaces. Keep the highest
## inlay below the server telegraphs and the player targeting reticle.

const ROAD := ["695f55", "807464", "776c5e", "86735c", "6e695a", "5c5c56"]
const BORDER := ["82796a", "88795d", "787566", "998666", "73705d"]
const VAULT := ["535360", "515461", "60596a", "5b5962", "585360"]
const COLD := ["45444e", "434150", "504858", "40414c"]
const GOLD := Color("bc9458")
const BRASS := Color("866848")
const INK := Color("39313b")
const INLAY := 0.044


func flag(outline: PackedVector2Array, base: Color, level: float, cut: float) -> void:
	var center := Vector2.ZERO
	for p in outline:
		center += p
	center /= outline.size()
	for i in outline.size():
		outline[i] -= center
	var origin := Vector3(center.x, 0.0, center.y)
	var edge := contour(origin, outline, -0.008)
	var border := contour(origin, outline, level - 0.011, cut * 0.49)
	var top := contour(origin, outline, level, cut)
	join(edge, border, base * 0.32, base * 0.67)
	join(border, top, base * 0.79, base * 1.18, Vector2.ZERO, Vector2.ZERO, 0.08)
	lid(top, origin + Vector3.UP * level, base * 1.03, base * rand(0.79, 1.02))


func shard(pos: Vector2, size: Vector2, angle: float, palette: Array, level: float) -> void:
	var shape := corners(size.x, size.y, minf(size.x, size.y) * rand(0.17, 0.37))
	for i in shape.size():
		shape[i] = pos + shape[i].rotated(angle) + Vector2(rand(-0.018, 0.018), rand(-0.02, 0.02))
	flag(shape, pick(palette), level, minf(0.067, size.x * 0.15))


func road(start: float, end: float) -> ArrayMesh:
	# Broken pairs of kerbs. At the junctions the stone shoulder gives way to dirt.
	for side in [-1.0, 1.0]:
		var z := start
		while z < end - 0.25:
			var span := minf(end - z, rand(0.61, 1.46))
			var crossing := absf(z + 2.7) < 1.8 or absf(z - 4.55) < 1.6
			if rand(0, 1) > (0.74 if crossing else 0.11):
				var x: float = side * (2.49 + 0.13 * sin(z * 0.54) + rand(-0.1, 0.1))
				shard(Vector2(x, z + span * 0.5), Vector2(rand(0.41, 0.63), span - 0.061),
						rand(-0.12, 0.12), BORDER, rand(0.022, 0.037))
				if rand(0, 1) < 0.37:
					shard(Vector2(x + side * 0.5, z + span * 0.36), Vector2(rand(0.21, 0.34), span * 0.5),
							rand(-0.4, 0.4), ROAD, 0.017)
			z += span
	# Groups of surviving larger paving stones; a worn wheel track between them.
	var row := start
	while row < end - 0.38:
		var depth := minf(end - row, rand(0.49, 0.91))
		var x := -2.08
		var offset := rand(-0.04, 0.04)
		while x < 1.77:
			var span := minf(2.08 - x, rand(0.73, 1.5))
			var mid := Vector2(x + span * 0.5, row + depth * 0.5)
			var wear := 0.38 + 0.18 * sin(row * 0.89) + 0.2 * cos(row * 0.46 + mid.x)
			if absf(mid.x) < 0.64:
				wear += 0.14
			if absf(row - 18.8) < 1.8 or absf(row + 7.0) < 1.5:
				wear -= 0.38
			if rand(0, 1) > wear:
				shard(mid, Vector2(span - 0.052, depth - 0.055), offset, ROAD, rand(0.014, 0.031))
			x += span
		row += depth
	return mesh()


## The pointed lancets echo the split caps and gills. Use interrupted engraving,
## without a luminous closed line that could be mistaken for a boss warning.
func trace(a: Vector3, b: Vector3, width: float, ink: Color, height := INLAY) -> void:
	var delta := (b - a).normalized().cross(Vector3.UP) * width * 0.5
	var y := Vector3.UP * height
	quad(y + a - delta, y + b - delta, y + b + delta, y + a + delta, ink, ink)


func garland(r: float, width: float, ink: Color, count: int, skip := 0) -> void:
	for i in count:
		if skip > 0 and i % skip == 0:
			continue
		trace(radial(TAU * i / count, r), radial(TAU * (i + 1) / count, r), width, ink)


func course(inner: float, outer: float, count: int, offset: float, palette: Array, chipped := false) -> void:
	for i in count:
		if chipped and rand(0, 1) < 0.14:
			continue
		var a := TAU * (i + offset) / count
		var b := a + TAU / count
		var erode := rand(-0.07, 0.16) if chipped else 0.0
		var r0 := inner + 0.012
		var r1 := outer - 0.012 - erode
		var plan := PackedVector2Array()
		for pt in [
			Vector2(a + 0.028 / r0, r0 + 0.088), Vector2(a + 0.097 / r0, r0),
			Vector2((a + b) * 0.5, r0), Vector2(b - 0.095 / r0, r0),
			Vector2(b - 0.015 / r0, r0 + 0.085), Vector2(b - 0.022 / r1, r1 - 0.068),
			Vector2(b - 0.125 / r1, r1), Vector2((a + b) * 0.5, r1),
			Vector2(a + 0.102 / r1, r1), Vector2(a + 0.015 / r1, r1 - 0.112)
		]:
			plan.append(Vector2.from_angle(pt.x) * pt.y)
		plan.reverse()
		flag(plan, pick(palette), rand(0.026, 0.034), rand(0.036, 0.073))


func choir() -> ArrayMesh:
	for i in 4:
		var row := [0.24, 1.25, 2.42, 3.7, 5.14]
		course(row[i], row[i + 1], (i + 1) * 8, 0.5 if i % 2 else 0.0, VAULT)
	course(5.14, 5.76, 48, 0.0, COLD)
	course(5.76, 7.22, 48, 0.5, VAULT)
	course(7.22, 7.67, 56, 0, COLD)
	course(7.67, 8.98, 48, 0, VAULT, true)
	garland(1.31, 0.048, BRASS, 48)
	garland(5.26, 0.058, BRASS, 96, 8)
	garland(5.63, 0.04, GOLD, 96, 8)
	garland(7.49, 0.097, BRASS, 96, 12)
	for i in 12:
		var angle := i * TAU / 12.0
		var foot := radial(angle, 1.44)
		var peak := radial(angle, 4.96 if i % 2 == 0 else 4.46)
		for side in [-1.0, 1.0]:
			var stem_point := foot
			for t in [Vector2(0.13, 2.22), Vector2(0.19, 3.28), Vector2(0.124, 4.0), Vector2(0, 0)]:
				var p := radial(angle + side * t.x, t.y) if t.y else peak
				trace(stem_point, p, 0.11, INK, 0.038)
				trace(stem_point, p, 0.045, BRASS)
				stem_point = p
			var arm := radial(angle + 0.068 * side, 6.48)
			trace(radial(angle, 5.88), arm, 0.074, GOLD)
			trace(radial(angle, 7.1), arm, 0.074, GOLD)
		trace(radial(angle, 6.31), radial(angle, 6.66), 0.124, BRASS)
		for j in range(1, 8):
			var a := angle + j * TAU / 96.0
			trace(radial(a, 5.35), radial(a, 5.52), 0.063, BRASS)
	return mesh()


## Branching seams creep in from the feet of the eight stones. The two sides
## meet at a low spine, with no collision or raised rim to mask telegraphs.
func fissure(base: Vector3, bearing: float, reach: float, thickness: float, forks: int) -> void:
	var segments := 7
	var point := base
	var width := thickness
	var angle := bearing
	for j in segments:
		var t := (j + 1.0) / segments
		angle = lerpf(angle, bearing, 0.38) + rand(-0.49, 0.49)
		var end := point + radial(angle, reach / segments * rand(0.63, 1.18))
		var d := radial(angle + PI * 0.5, 1.0)
		var w := thickness * (1.0 - t * 0.99)
		var ridge := Vector3.UP * (0.046 + minf(0.005, width * 0.2))
		var foot := Vector3.UP * 0.042
		var light := Color("d5b890") * (0.87 + t * 0.18)
		var shade := Color("563d46")
		quad(point + foot - d * width, end + foot - d * w, end + ridge, point + ridge, shade, light)
		quad(point + ridge, end + ridge, end + foot + d * w, point + foot + d * width, light, INK)
		if forks and j in [1, 3]:
			var branch := angle + rand(0.53, 1.14) * (-1 if j % 2 else 1)
			fissure(end, branch, reach * rand(0.29, 0.51), width * 0.65, forks - 1)
		point = end
		width = w


func mycelium(stones: Array[Vector2]) -> ArrayMesh:
	for p in stones:
		var angle := p.angle() + PI
		for i in 4:
			var sweep := (i - 1.5) * rand(0.61, 0.96)
			var length := rand(3.34, 4.75) if i in [1, 2] else rand(1.89, 3.87)
			fissure(Vector3(p.x, 0, p.y), angle + sweep, length, rand(0.102, 0.155), 2)
	return mesh()
