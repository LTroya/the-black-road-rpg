extends "../sculpt.gd"
## Fragments of a pilgrims' toll road. All measurements in metres. Preserve the
## base footprint on each variant so the pivot can scale to the Welcome shape.

const ASHLAR := ["655e50", "6c6658", "626154", "797064", "705e4d"]
const GREENSTONE := ["445047", "566049", "474739"]
const DARK := Color("322a28")
const BRONZE := Color("865934")
const GILT := Color("c48f49")
const EDGE := Color("e1b264")
const OXIDE := Color("4b6459")
const EMBER := Color("ff7e1a")
const FLARE := Color("ffd557")


func plinth(width: float, depth: float) -> void:
	block(Vector3(0, -0.08, 0), Vector3(width, 0.33, depth), pick(GREENSTONE))
	block(Vector3.UP * 0.24, Vector3(width * 0.85, 0.15, depth * 0.85), pick(ASHLAR), 0.03)


func fire() -> ArrayMesh:
	plinth(1.2, 1.2)
	block(Vector3.UP * 0.38, Vector3(0.88, 0.61, 0.88), pick(ASHLAR))
	block(Vector3.UP * 0.98, Vector3(1.08, 0.18, 1.08), pick(ASHLAR), 0.047)
	turn(Vector3.UP * 1.16, [Vector2(0.35, 0), Vector2(0.32, 0.11), Vector2(0.23, 0.14),
			Vector2(0.31, 0.21), Vector2(0.52, 0.46), Vector2(0.56, 0.49), Vector2(0.56, 0.59),
			Vector2(0.48, 0.61), Vector2(0.43, 0.49)],
			[DARK, BRONZE, GILT, DARK, BRONZE, GILT, BRONZE, EDGE, DARK], 12)
	for i in 8:
		var a := i * TAU / 8
		stem([radial(a, 0.31, 1.32), radial(a, 0.5, 1.56), radial(a, 0.56, 1.8),
				radial(a, 0.63, 2.02)], [0.072, 0.105, 0.075, 0.004], [DARK, BRONZE, BRONZE, EDGE], 4)
		var p := radial(a, 0.574, 1.705)
		stem([p, p + radial(a, 0.05)], [0.05, 0.033], [GILT, EDGE], 6)
	turn(Vector3.UP * 1.715, [Vector2(0.46, 0), Vector2(0.37, 0.12)], [EMBER, FLARE], 10, Vector2(1.2, 0))
	# Each tongue bends independently from its fixed foot in the coals.
	for i in 11:
		var a := TAU * i / 11.0
		var reach := rand(0.12, 0.32) if i > 0 else 0.0
		var bottom := radial(a, reach, 1.77)
		var h := rand(0.37, 0.91) if i else 1.24
		var width := rand(0.087, 0.18) if i else 0.255
		var prev := PackedVector3Array()
		var pigment := [FLARE, FLARE, EMBER, Color("ef4116")]
		for j in 4:
			var t: float = [0, 0.29, 0.68, 1.0][j]
			var center := bottom + Vector3(0.17 * t, h * t, 0) + radial(a, sin(t * PI) * 0.121)
			var row := PackedVector3Array()
			for k in 5:
				row.append(center + radial(k * TAU / 5, width * (1.0 - t * t)))
			if j:
				join(prev, row, pigment[j - 1], pigment[j], Vector2(1.36, -(t - 0.3)), Vector2(1.26, -t))
			prev = row
	return mesh()


func wall() -> ArrayMesh:
	# A full bed course, then a broken and slightly staggered crown.
	var fall_left := rng.randf() < 0.5
	for row in 4:
		var x := -2.0
		while x < 1.73:
			var length := minf(2.0 - x, rand(0.67, 1.2) if x > -1.9 or row % 2 == 0 else 0.44)
			if 2.0 - x - length < 0.25:
				length = 2.0 - x
			var mid := x + length * 0.5
			var crown := 1.65 + (mid if fall_left else -mid) * 0.85 + rand(-0.46, 0.51)
			if row == 0 or row < crown:
				var top := row + 1 >= crown
				var color := pick(GREENSTONE if row == 0 or top and rand(0, 1) > 0.62 else ASHLAR)
				var pos := Vector3(mid, -0.064 + row * 0.407, rand(-0.052, 0.052))
				var tilt := Vector2(rand(-0.16, 0.16), rand(-0.09, 0.09)) if top else Vector2.ZERO
				var size := Vector3(length - 0.023, 0.42, 0.91 - row * 0.06)
				block(pos, size, color, 0.05, rand(0.12, 0.25), tilt)
				if top and rand(0, 1) > 0.46:
					size += Vector3(0.04, -0.235, 0.12)
					block(pos + Vector3.UP * 0.395, size, color * 1.09, 0.035, 0.15, tilt)
			x += length
	return mesh()


func waystone() -> ArrayMesh:
	block(Vector3(0, -0.09, 0), Vector3(0.6, 0.34, 0.44), pick(GREENSTONE))
	block(Vector3.UP * 0.22, Vector3(0.47, 0.69, 0.36), pick(ASHLAR), 0.046)
	block(Vector3.UP * 0.91, Vector3(0.61, 0.13, 0.51), pick(ASHLAR), 0.04)
	turn(Vector3.UP, [Vector2(0.21, 0.03), Vector2(0.16, 0.16), Vector2(0.21, 0.21)],
			[DARK, BRONZE, GILT], 6)
	turn(Vector3.UP * 1.21, [Vector2(0.1, 0), Vector2(0.128, 0.21), Vector2(0.02, 0.42)],
			[EMBER, FLARE, EDGE], 6, Vector2(0.75, 0))
	for i in 4:
		var a := PI * (i + 0.5) / 2
		stem([radial(a, 0.17, 1.2), radial(a, 0.2, 1.47), Vector3(0, 1.7, 0)],
				[0.025, 0.031, 0.021], [BRONZE, GILT, BRONZE], 4)
	return mesh()


## A bronze bell tipped onto its lip, with its clapper and broken yoke still in place.
func bell() -> ArrayMesh:
	pose = Transform3D(Basis(Vector3.RIGHT, -1.29), Vector3(0.0, 0.76, 0.99))
	var contour_points := [
		Vector2(0.17, 1.43), Vector2(0.53, 1.08), Vector2(0.6, 0.48), Vector2(0.84, 0.08),
		Vector2(1.03, 0.0), Vector2(1.05, 0.074), Vector2(1.01, 0.15), Vector2(0.9, 0.2),
		Vector2(0.86, 0.27), Vector2(0.815, 0.3), Vector2(0.72, 0.54), Vector2(0.645, 0.88),
		Vector2(0.645, 0.99), Vector2(0.69, 1.01), Vector2(0.68, 1.08), Vector2(0.62, 1.11),
		Vector2(0.61, 1.28), Vector2(0.56, 1.4), Vector2(0.4, 1.53), Vector2(0.23, 1.59)]
	turn(Vector3.ZERO, contour_points,
			[DARK, DARK, Color("423329"), BRONZE, GILT, BRONZE, OXIDE, BRONZE, GILT, BRONZE,
			OXIDE, OXIDE * 0.73, BRONZE, GILT, BRONZE, OXIDE, BRONZE, OXIDE, BRONZE, GILT], 20)
	for i in 12:
		var a := i * TAU / 12
		stem([radial(a, 0.64, 0.97), radial(a, 0.706, 0.69), radial(a, 0.813, 0.35)],
				[0.021, 0.063, 0.009], [BRONZE, GILT, BRONZE], 4)
	stem([Vector3(0, 1.55, 0), Vector3(-0.29, 0.2, 0.41), Vector3(-0.34, -0.12, 0.48)],
			[0.053, 0.072, 0.062], [DARK, OXIDE, DARK], 7)
	turn(Vector3(-0.34, -0.17, 0.48), [Vector2(0.06, -0.15), Vector2(0.17, -0.05),
			Vector2(0.145, 0.08), Vector2(0.04, 0.15)], [BRONZE, OXIDE, BRONZE, DARK], 8)
	block(Vector3.UP * 1.58, Vector3(1.27, 0.22, 0.27), Color("48352c"))
	for x in [-0.41, -0.2, 0.22, 0.42]:
		block(Vector3(x, 1.55, 0), Vector3(0.096, 0.28, 0.32), BRONZE, 0.02, 0.02)
	return mesh()


func cloth(u: float, t: float) -> Vector3:
	var tail := 0.31 * absf(u) + 0.083 * sin(21 * u) - 0.05 * sin(4.3 * u)
	return Vector3(0.59 * u + t * t * 0.39, 2.88 - t * 1.43 - pow(t, 6.0) * tail,
			0.03 + sin(u * 6.28 + t * 4.0) * 0.067 + 0.23 * sin(2.68 * t))


func banner() -> ArrayMesh:
	plinth(0.85, 0.85)
	turn(Vector3.ZERO, [Vector2(0.24, 0.37), Vector2(0.19, 0.49), Vector2(0.13, 0.5),
			Vector2(0.072, 0.61), Vector2(0.057, 2.86), Vector2(0.113, 3.0), Vector2(0.065, 3.1)],
			[DARK, BRONZE, GILT, DARK, BRONZE, GILT, BRONZE], 8)
	stem([Vector3(-0.8, 2.94, 0), Vector3(0.8, 2.94, 0)], [0.05, 0.05], [GILT, BRONZE], 8)
	turn(Vector3.UP * 3.05, [Vector2(0.05, 0), Vector2(0.14, 0.15), Vector2(0.018, 0.47)],
			[BRONZE, GILT, EDGE], 4)
	# Split woven hem and an open diamond, the same mark that is cut into the choir floor.
	for i in 16:
		var u0 := float(i) / 8.0 - 1.0
		var u1 := u0 + 0.125
		for j in 18:
			var v0 := float(j) / 18.0
			var v1 := v0 + 1.0 / 18.0
			if j > 14 and (i == 7 or i == 13 or i == 3 and j == 17):
				continue
			var hem := i == 0 or i == 15 or j in [1, 16]
			var tone := Color("a3272b").lerp(Color("4e1123"), v1) * (0.91 + 0.09 * cos(u0 * 6.2))
			if hem:
				tone = Color("c8843a")
			var mark := absf(u0 + 0.0625) + absf(v0 - 0.38) * 2.5
			if mark > 0.42 and mark < 0.61 or i in [7, 8] and j in [6, 7, 8]:
				tone = EDGE
			quad(cloth(u0, v0), cloth(u1, v0), cloth(u1, v1), cloth(u0, v1), tone, tone,
					Vector2(0, v0 * 2), Vector2(0, v1 * 2))
	return mesh()


func dais() -> ArrayMesh:
	var blue := Color("364054")
	var silver := Color("6f8186")
	turn(Vector3.ZERO, [Vector2(1.74, -0.03), Vector2(1.69, 0.073), Vector2(1.61, 0.132),
			Vector2(1.18, 0.14), Vector2(1.14, 0.192), Vector2(1.09, 0.21), Vector2(0.97, 0.212),
			Vector2(0.92, 0.18), Vector2(0.58, 0.18), Vector2(0.42, 0.22), Vector2(0.39, 0.25)],
			[DARK, blue, silver, blue, BRONZE, GILT, BRONZE, DARK, blue, BRONZE, blue], 24)
	for i in 12:
		var a := TAU * i / 12
		pose = Transform3D(Basis(Vector3.UP, -a), radial(a, 1.46))
		block(Vector3.UP * 0.04, Vector3(0.6, 0.13, 0.64), pick(ASHLAR), 0.035, 0.14)
		if i % 3 == 0:
			block(Vector3(0.0, 0.15, 0), Vector3(0.49, 0.094, 0.41), blue, 0.033, 0.108)
			turn(Vector3.UP * 0.24, [Vector2(0.23, 0), Vector2(0.16, 0.075), Vector2(0.05, 0.09)],
					[BRONZE, GILT, blue], 4)
		else:
			block(Vector3.UP * 0.17, Vector3(0.37, 0.018, 0.074), BRONZE, 0.007, 0.03)
		stem([Vector3(-0.92, 0.19, 0), Vector3(-0.74, 0.19, 0), Vector3(-0.58, 0.19, 0)],
				[0.006, 0.037, 0.006], [BRONZE, GILT, BRONZE], 4)
	return mesh()


func crystal() -> ArrayMesh:
	var lower := PackedVector3Array()
	var upper := PackedVector3Array()
	for i in 6:
		lower.append(radial(i * TAU / 6, 0.34, -0.1))
		upper.append(radial(i * TAU / 6, 0.275, 0.23))
	var cyan := Color("53e2f2")
	var blue := Color("1461a8")
	var fx := Vector2(0.48, 0)
	join(lower, upper, blue, cyan, fx, fx, 0.24)
	for i in 6:
		var j := (i + 1) % 6
		triangle(upper[i], upper[j], Vector3.UP * 0.77, cyan * rand(0.57, 0.95), Color("dcffff"), fx, fx)
		triangle(lower[j], lower[i], Vector3.DOWN * 0.68, blue * rand(0.71, 1.42), cyan, fx, fx)
	for i in 3:
		var a := i * TAU / 3
		turn(radial(a, 0.59, -0.2), [Vector2(0.01, -0.22), Vector2(0.104, 0), Vector2(0.005, 0.27)],
				[blue, cyan, Color("e5ffff")], 4, fx)
	return mesh()
