extends "town_kit.gd"
## Civic furniture and trees. The water and spray use the same paint channel
## as the scenery shader, with a separate range outside the cloth and fire weights.

const WATER := Vector2(0.24, 2.0)
const SPRAY := Vector2(0.47, 2.6)
const AQUA := Color("45cdc4")
const FOAM := Color("abffdf")


func fountain() -> ArrayMesh:
	turn(Vector3.ZERO, [Vector2(2.14, -0.06), Vector2(2.13, 0.18), Vector2(2.02, 0.26),
			Vector2(1.97, 0.29), Vector2(1.91, 0.65), Vector2(1.69, 0.65)],
			[PIER, STONE, CREAM, PIER, STONE, TEAL], 16)
	for i in 16:
		var a := TAU * i / 16
		var frame := pose
		place(radial(a, 1.87, 0.62), PI / 2.0 - a)
		block(Vector3.ZERO, Vector3(0.731, 0.19, 0.48), pick(ASHLAR) * 1.23, 0.044, 0.045)
		pose = frame
	turn(Vector3.ZERO, [Vector2(1.69, 0.665), Vector2(1.69, 0.71)], [TEAL, AQUA], 32, WATER)
	turn(Vector3.ZERO, [Vector2(0.63, 0.62), Vector2(0.59, 0.84), Vector2(0.38, 0.97), Vector2(0.29, 1.63),
			Vector2(0.92, 1.85), Vector2(1.0, 2.08), Vector2(1.05, 2.13), Vector2(1.05, 2.24), Vector2(0.92, 2.27)],
			[TEAL, STONE, CREAM, STONE, GILT, PIER, GILT, GOLD, TEAL], 16)
	turn(Vector3.ZERO, [Vector2(0.95, 2.24), Vector2(0.95, 2.281)], [AQUA, AQUA], 24, WATER)
	turn(Vector3.ZERO, [Vector2(0.28, 2.26), Vector2(0.21, 2.72), Vector2(0.36, 2.89), Vector2(0.4, 3.14),
			Vector2(0.23, 3.24)], [PINE, GILT, GOLD, BRONZE, GOLD], 8)
	for i in 8:
		var a := TAU * i / 8
		stem([radial(a, 0.81, 2.25), radial(a, 1.04, 2.26), radial(a, 1.18, 2.12),
				radial(a, 1.3, 1.75), radial(a, 1.39, 1.21), radial(a, 1.41, 0.68)],
				[0.12, 0.12, 0.081, 0.064, 0.055, 0.09], [AQUA, FOAM, AQUA, AQUA, AQUA, FOAM], 6, SPRAY)
		turn(radial(a, 1.41, 0.71), [Vector2(0.22, -0.04), Vector2(0.19, 0.033), Vector2(0.063, 0.1)],
				[AQUA, Color("65e5da"), FOAM], 8, SPRAY)
		stem([radial(a, 0.04, 3.2), radial(a, 0.25, 3.41), radial(a, 0.48, 3.33),
				radial(a, 0.67, 2.95), radial(a, 0.75, 2.25)], [0.064, 0.042, 0.027, 0.023, 0.016],
				[AQUA, FOAM, AQUA], 5, SPRAY)
	return mesh()


func lantern() -> ArrayMesh:
	turn(Vector3.ZERO, [Vector2(0.37, 0), Vector2(0.32, 0.36), Vector2(0.24, 0.44),
			Vector2(0.19, 0.84), Vector2(0.115, 0.93), Vector2(0.098, 2.4),
			Vector2(0.26, 2.47), Vector2(0.29, 2.56)], [PIER, STONE, GILT, INK, GILT, INK, GILT, BRONZE], 8)
	turn(Vector3.ZERO, [Vector2(0.23, 2.55), Vector2(0.31, 3.23)], [LAMP, IVORY], 6, LIT)
	for i in 6:
		var a := i * TAU / 6
		spar(radial(a, 0.244, 2.49), radial(a, 0.333, 3.26), 0.027, BRONZE)
	turn(Vector3.ZERO, [Vector2(0.42, 3.2), Vector2(0.41, 3.29), Vector2(0.23, 3.39),
			Vector2(0.064, 3.57), Vector2(0.088, 3.67), Vector2(0.012, 3.82)],
			[BRONZE, GILT, TEAL, PINE, GOLD, GILT], 6)
	return mesh()


func pillar() -> ArrayMesh:
	for i in 5:
		block(Vector3.UP * i * 0.48, Vector3(1.68, 0.48, 1.68), pick(ASHLAR))
	block(Vector3.UP * 2.38, Vector3(1.89, 0.19, 1.89), CREAM)
	block(Vector3.UP * 2.54, Vector3(1.65, 0.19, 1.65), PIER)
	turret(Vector3.UP * 2.73, 1.27, 1.2)
	return mesh()


func wall() -> ArrayMesh:
	for i in 4:
		for j in 12:
			var p := Vector3(0, 0.36 * i, (j - 5.5) * 1.4 + (i % 2) * 0.44)
			block(p, Vector3(1.18, 0.375, 1.392), pick(ASHLAR), 0.045, 0.14)
	for j in 18:
		block(Vector3(0, 1.43, j - 8.5), Vector3(1.31, 0.23, 0.985), CREAM, 0.04)
	for j in 10:
		var p := Vector3(0, 1.65, (j - 4.5) * 1.67)
		block(p, Vector3(1.19, 0.43, 0.74), STONE)
		timber(p + Vector3.UP * 0.416, Vector3(1.24, 0.096, 0.78), TEAL)
	return mesh()


func crate() -> ArrayMesh:
	block(Vector3.ZERO, Vector3(1.2, 1.13, 1.16), OAK, 0.04)
	for side in 4:
		pose = Transform3D(Basis(Vector3.UP, side * PI / 2.0), Vector3.ZERO)
		for i in 5:
			timber(Vector3((i - 2) * 0.21, 0.05, 0.58), Vector3(0.202, 1.04, 0.15), pick(WOOD))
		for y in [0.06, 0.94]:
			timber(Vector3(0, y, 0.65), Vector3(1.35, 0.103, 0.07), INK)
		spar(Vector3(-0.49, 0.1, 0.66), Vector3(0.48, 1.04, 0.66), 0.09, Color("c58c4e"))
	pose = Transform3D.IDENTITY
	for i in 6:
		timber(Vector3((i - 2.5) * 0.21, 1.09, 0), Vector3(0.197, 0.1, 1.23), pick(WOOD))
	return mesh()


func rack() -> ArrayMesh:
	for x in [-1.41, 1.41]:
		block(Vector3(x, 0, 0), Vector3(0.37, 0.27, 1.16), BEAM)
		block(Vector3(x, 0.17, 0), Vector3(0.214, 1.68, 0.28), OAK)
	for y in [0.26, 1.24]:
		block(Vector3.UP * y, Vector3(3.3, 0.24, 0.28), OAK)
	for i in 5:
		var p := Vector3((i - 2) * 0.54, 0.05, 0.34)
		var tip := p + Vector3(rand(-0.24, 0.24), rand(1.96, 2.51), -0.34)
		spar(p, tip, 0.056, OAK)
		stem([tip, tip + Vector3.UP * 0.24, tip + Vector3.UP * 0.74], [0.068, 0.16, 0.01], [GILT, STONE, CREAM], 4)
	for x in [-0.72, 0.72]:
		rosette(Vector3(x, 1.01, 0.49), 0.626)
	return mesh()


func canopy(p: Vector3, r: float, tint: Color) -> void:
	var last := PackedVector3Array()
	var steps := [Vector2(0.15, -0.6), Vector2(0.83, -0.41), Vector2(1.0, 0.015), Vector2(0.79, 0.46), Vector2(0.45, 0.75)]
	for row in steps.size():
		var shape: Vector2 = steps[row]
		var points := PackedVector3Array()
		for i in 9:
			var a := TAU * i / 9 + (row % 2) * 0.35
			var tip := p + radial(a, shape.x * rand(0.83, 1.21), shape.y + rand(-0.11, 0.12)) * r
			points.append(tip)
			if row in [1, 2, 3]:
				for j in 3:
					var brush := tip + radial(a + rand(-0.61, 0.61), rand(0.05, 0.28), rand(-0.19, 0.21)) * r
					var leaf := tint * rand(0.71, 1.38)
					var side := radial(a + PI / 2.0, rand(0.13, 0.29)) * r
					var bend := radial(a, 0.34, rand(-0.29, 0.043)) * r
					triangle(brush - side, brush + side, brush + bend, leaf, leaf * 1.18, Vector2(0, 0.24), Vector2(0, 0.82))
		if row:
			for i in 9:
				var j := (i + 1) % 9
				var mid := tint * ((0.46 + 0.177 * row) * rand(0.76, 1.27))
				triangle(last[i], last[j], points[i], mid * 0.81, mid, Vector2(0, 0.23), Vector2(0, 0.29))
				triangle(last[j], points[j], points[i], mid, mid * 1.17, Vector2(0, 0.21), Vector2(0, 0.35))
		last = points
	lid(last, p + Vector3.UP * 0.89 * r, tint, tint * 1.29, Vector2(0, 0.39))


func maple(palette: Array) -> ArrayMesh:
	var h := rand(3.58, 4.57)
	var head := Vector3(0.13, h, 0.11)
	stem([Vector3.ZERO, Vector3(-0.18, 0.55, 0), Vector3(0.14, 1.73, 0.1),
			Vector3(-0.08, 2.28, 0.16), head], [0.52, 0.33, 0.24, 0.21, 0.108],
			[DARK, OAK, BEAM, OAK, BRONZE], 8, Vector2.ZERO, 0.22)
	for i in 7:
		var a := TAU * i / 7
		stem([Vector3.UP * 0.63, radial(a, 0.47, 0.16), radial(a + 0.23, 0.88, 0.017)],
				[0.107, 0.173, 0.021], [BEAM, OAK, DARK], 5)
		var p := head + radial(a, rand(0.74, 1.35), rand(-0.86, 0.46))
		var angle := p * 0.59 + radial(a - 0.25, 0.33, 0.32)
		stem([Vector3.UP * (1.51 + 0.43 * (i % 3)), angle, p], [0.159, 0.104, 0.06], [BEAM, OAK, BEAM], 6)
		canopy(p, rand(0.87, 1.19), pick(palette))
	canopy(head + Vector3.UP * 0.86, 1.42, pick(palette) * 1.13)
	return mesh()


func cypress() -> ArrayMesh:
	var h := rand(4.09, 5.16)
	turn(Vector3.ZERO, [Vector2(0.23, 0), Vector2(0.15, 1.7)], [OAK, DARK], 7)
	for i in 5:
		var p := Vector3.UP * (0.65 + i * h * 0.19)
		var r := 0.91 - i * 0.122
		turn(p, [Vector2(r * 0.77, 0), Vector2(r, 0.42), Vector2(0.06, 1.74)],
				["193733", "376050", "598051"], 8, Vector2(0, 0.27), i * 0.57)
	return mesh()
