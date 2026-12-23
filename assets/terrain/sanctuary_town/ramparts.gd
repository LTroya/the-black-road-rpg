extends "buildings.gd"
## Raised island defences beyond the last walkable metre. The nearer parapet is
## kept low to preserve sight of the river walk at the bottom of the screen.


func stretch(low: bool) -> ArrayMesh:
	var rows := 3 if low else 7
	var h := rows * 0.47
	block(Vector3(0, -2.9, 0), Vector3(10.15, 2.98, 1.78), PIER)
	for j in rows:
		for i in 8:
			var x := (i - 3.5) * 1.25 + (j % 2) * 0.27
			block(Vector3(x, j * 0.47, 0), Vector3(1.248, 0.469, 1.37), pick(ASHLAR), 0.047)
	for i in 9:
		var x := (i - 4.0) * 1.123
		block(Vector3(x, h, 0), Vector3(1.122, 0.21, 1.71), STONE)
		if i % 2 == 0:
			block(Vector3(x, h + 0.21, 0), Vector3(1.09, 0.76, 1.45), pick(ASHLAR))
			block(Vector3(x, h + 0.96, 0), Vector3(1.13, 0.18, 1.50), PINE)
	for i in [-1, 1]:
		var p := Vector3(i * 2.58, 0, 0)
		block(p, Vector3(0.73, h, 1.91), PIER)
		block(p + Vector3.UP * (h - 0.39), Vector3(0.82, 0.39, 2.04), STONE)
		if not low:
			pennant(p + Vector3(0, h - 0.21, 1.06), 1.27, 2.54, TEAL)
	return mesh()


func gate(low: bool) -> ArrayMesh:
	for side in [-1, 1]:
		tower(Vector3(side * 3.56, -0.6, 0), 1.45, 3.61 if low else 5.47)
		# Both leaves stand open against the inside jambs.
		block(Vector3(side * 2.07, 0, -1.09), Vector3(0.22, 3.5, 2.26), BEAM)
		for y in [0.2, 2.86]:
			timber(Vector3(side * 2.05, y, -1.12), Vector3(0.3, 0.163, 2.28), GILT)
	if not low:
		for i in 13:
			var a := i * PI / 13
			var b := (i + 1) * PI / 13
			var dir := Vector3(cos(a), sin(a), 0)
			var next := Vector3(cos(b), sin(b), 0)
			var c := Vector3.UP * 3.4
			var face := pick(ASHLAR) if i != 6 else GOLD
			var l := c + dir * 2.1
			var r := c + next * 2.1
			var depth := Vector3.BACK * 0.97
			quad(l + depth, r + depth, r - depth, l - depth, PIER, BEAM)
			for side in [-1, 1]:
				var at: Vector3 = c + side * depth
				quad(at + next * 2.1, at + dir * 2.1, at + dir * 2.73, at + next * 2.73, face, face * 1.27)
				quad(at + next * 2.73, at + dir * 2.73, Vector3(at.x + dir.x * 2.73, 6.25, at.z),
						Vector3(at.x + next.x * 2.73, 6.25, at.z), PIER, STONE)
		block(Vector3.UP * 6.21, Vector3(5.41, 0.27, 2.13), GILT)
		roof(Vector3.UP * 6.47, 2.64, 1.34, 1.01, SLATE, 4)
		rosette(Vector3(0, 5.76, 1.08), 0.66, GLOW)
	for i in 18:
		block(Vector3(0, -0.37, -i * 0.784), Vector3(4.48, 0.371, 0.765), pick(WOOD), 0.052, 0.07)
		for side in [-1, 1]:
			if i % 3 == 0:
				block(Vector3(side * 2.21, -2.42, -i * 0.784), Vector3(0.31, 3.38, 0.31), OAK)
				block(Vector3(side * 2.21, 0.89, -i * 0.784), Vector3(0.36, 0.24, 0.36), GILT)
	for side in [-1, 1]:
		timber(Vector3(2.19 * side, 0.67, -6.47), Vector3(0.25, 0.17, 13.71), BEAM)
	return mesh()


func keep(low: bool) -> ArrayMesh:
	tower(Vector3.DOWN * 1.0, 2.25, 4.21 if low else 7.03)
	return mesh()


func shore() -> ArrayMesh:
	for i in 18:
		var p := Vector3(rand(-5.85, 5.85), -3.8, rand(-2.5, 1.84))
		var h := rand(2.5, 7.18)
		var r := rand(1.21, 3.9)
		turn(p, [Vector2(r, 0), Vector2(r * 0.91, h * 0.51), Vector2(r * 0.61, h * 0.96), Vector2(r * 0.42, h)],
				["293849", "4c5063", "757c68", "76864f"], 7)
		if r > 2.23:
			var root := p + Vector3.UP * h
			for j in 4:
				var q := root + radial(rand(0, TAU), rand(0.1, 1.64))
				turn(q, [Vector2(0.29, -0.6), Vector2(0.18, 2.13)], [BEAM, OAK], 6)
				for layer in 3:
					turn(q + Vector3.UP * (0.84 + layer * 1.04),
							[Vector2(1.58 - 0.27 * layer, 0), Vector2(0.054, 2.86)], ["22483f", "507453"], 7)
	return mesh()
