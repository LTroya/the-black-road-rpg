extends "buildings.gd"
## The service fronts have different silhouettes from the game camera. Striped linen
## and produce at the market, an open hearth at the forge, paper and wax at the board.

const FRUIT := ["d84223", "e6a737", "af3143", "7eac44", "ec6630"]


func awning(p: Vector3, w: float, d: float, ink: Color) -> void:
	var n := 9
	for i in n:
		var x := w * (i * 2.0 / n - 1.0)
		var step := 2.0 * w / n
		var stripe := ink if i % 2 == 0 else IVORY
		var a := p + Vector3(x, 0, -d)
		for j in 5:
			var t := float(j + 1) / 5
			var b := p + Vector3(x, 0.15 * t * t - 0.83 * t, (2 * t - 1) * d)
			var delta := Vector3.RIGHT * step
			quad(a, a + delta, b + delta, b, stripe, stripe * 0.93)
			spar(a, b, 0.014, stripe * 0.77)
			a = b
		var mid := a + Vector3(step * 0.5, -0.47, 0.084)
		var low := a + Vector3(0, -0.34, 0.055)
		var across := Vector3.RIGHT * step
		quad(a, a + across, low + across, low, stripe * 0.77, stripe, Vector2.ZERO, Vector2(0, 0.5))
		triangle(low, low + across, mid, stripe, stripe * 0.97, Vector2(0, 0.5), Vector2(0, 0.83))
		stem([mid, mid + Vector3.DOWN * 0.105], [0.06, 0.017], [GILT, GOLD], 5, Vector2(0, 0.85))
	spar(p + Vector3(-w - 0.12, -0.71, d), p + Vector3(w + 0.12, -0.71, d), 0.084, BEAM)


func market(color: Color) -> ArrayMesh:
	for side in [-1, 1]:
		for front in [-1, 1]:
			var top := 2.56 if front == 1 else 3.18
			var p := Vector3(side * 2.29, 0, front * 1.07)
			timber(p, Vector3(0.164, top, 0.16), OAK)
			block(p, Vector3(0.28, 0.33, 0.28), PIER)
			turn(p + Vector3.UP * (top - 0.26), [Vector2(0.145, 0), Vector2(0.109, 0.23), Vector2(0.151, 0.29),
					Vector2(0.014, 0.53)], [BRONZE, GILT, GOLD, IVORY], 6)
			var tip := p + Vector3.UP * top
			spar(tip - Vector3.UP * 0.75, tip + Vector3(-side * 0.67, -0.12, 0), 0.072, OAK)
	awning(Vector3.UP * 3.11, 2.58, 1.4, color)
	for i in 16:
		var x := (i - 7.5) * 0.264
		timber(Vector3(x, 0, 0.85), Vector3(0.25, 0.81, 0.14), pick(WOOD))
	block(Vector3(0, 0.8, 0.76), Vector3(4.44, 0.147, 1.12), OAK)
	timber(Vector3(0, 0.23, 0.94), Vector3(4.37, 0.16, 0.08), BEAM)
	for i in 5:
		var x := (i - 2) * 0.86
		var at := Vector3(x, 0.935, 0.79)
		var food := Color(FRUIT[i])
		for k in [-1, 1]:
			timber(at + Vector3(k * 0.4, 0, 0), Vector3(0.053, 0.18, 0.88), pick(WOOD))
			timber(at + Vector3(0, 0, k * 0.43), Vector3(0.84, 0.17, 0.046), pick(WOOD))
		for j in 15:
			var f := at + Vector3(rand(-0.28, 0.28), 0.04 + j * 0.013, rand(-0.32, 0.32))
			turn(f, [Vector2(0.1, 0), Vector2(0.128, 0.084), Vector2(0.067, 0.197)],
					[food * 0.62, food, food * 1.23], 5)
		var silk := color if i % 2 == 0 else TEAL
		var p := Vector3(x, 0, -0.64)
		turn(p, [Vector2(0.34, 0), Vector2(0.36, 0.75), Vector2(0.39, 0.82), Vector2(0.36, 1.03),
				Vector2(0.29, 1.35), Vector2(0.12, 1.44)], [OAK, BEAM, GILT, silk, silk * 1.21, IVORY], 8)
	# The gilded sunrise doubles as the merchant's hanging sign.
	rosette(Vector3(0, 2.03, 1.48), 0.356, Vector2(0.19, 0))
	return mesh()


func board() -> ArrayMesh:
	for x in [-1.71, 1.71]:
		block(Vector3(x, 0, 0), Vector3(0.38, 2.78, 0.4), BEAM)
		block(Vector3(x, 0, 0), Vector3(0.61, 0.51, 0.58), PIER)
		timber(Vector3(x, 0.48, 0), Vector3(0.49, 0.085, 0.45), GILT)
		for y in [0.82, 2.06]:
			timber(Vector3(x, y, 0), Vector3(0.46, 0.175, 0.45), INK)
	for i in 6:
		timber(Vector3(0, 0.87 + i * 0.259, 0), Vector3(3.36, 0.246, 0.19), pick(WOOD))
	for i in 8:
		var frame := pose
		place(Vector3((i % 4 - 1.5) * 0.71, 1.4 + (i / 4) * 0.66, 0.13 + i * 0.017))
		pose.basis = Basis(Vector3.FORWARD, rand(-0.18, 0.18))
		timber(Vector3(0, -0.37, 0), Vector3(0.55, 0.635, 0.026), CREAM if i % 3 else IVORY)
		for j in 4:
			timber(Vector3(0, 0.04 - j * 0.057, 0.017), Vector3(rand(0.21, 0.41), 0.019, 0.016), OAK)
		stem([Vector3(0.14, -0.24, 0), Vector3(0.14, -0.24, 0.047)], [0.077, 0.064], [RUST, VERMILION], 7)
		timber(Vector3(0, 0.14, 0), Vector3(0.063, 0.07, 0.08), GILT)
		pose = frame
	roof(Vector3.UP * 2.49, 2.13, 0.68, 0.62, TEAL, 3)
	return mesh()


func workshop(forge: bool) -> ArrayMesh:
	var d := 2.13 if forge else 1.22
	var w := 2.94
	block(Vector3.ZERO, Vector3(2 * w, 0.31, 2 * d), PIER)
	block(Vector3(0, 0.3, -d + 0.41), Vector3(w * 2, 2.84, 0.802), OAK if not forge else PIER)
	for x in [-2.76, 2.76]:
		for z in [-d + 0.21, d - 0.2]:
			block(Vector3(x, 0.26, z), Vector3(0.4, 2.94, 0.4), BEAM)
			block(Vector3(x, 0.28, z), Vector3(0.59, 0.66, 0.62), STONE)
			block(Vector3(x, 0.91, z), Vector3(0.51, 0.16, 0.53), GILT)
			spar(Vector3(x, 2.03, z), Vector3(x * 0.67, 3.16, z), 0.135, OAK)
		timber(Vector3(x, 2.91, 0), Vector3(0.39, 0.23, d * 2), OAK)
	timber(Vector3(0, 2.89, d - 0.21), Vector3(5.86, 0.27, 0.38), BEAM)
	if forge:
		roof(Vector3(0, 3.13, -0.6), w + 0.28, d - 0.38, d * 0.63, COPPER, 5)
	else:
		roof(Vector3.UP * 3.13, w + 0.28, d + 0.28, d * 0.66, SLATE, 5)
	if forge:
		hearth()
	else:
		for i in 9:
			var iron := Color("a3adb3") if i % 3 else Color("bb7744")
			var p := Vector3((i - 4) * 0.51, 0.35, 0)
			timber(p, Vector3(0.37, 1.42, 0.71), pick(WOOD))
			timber(p + Vector3.UP * 0.88, Vector3(0.398, 0.12, 0.78), iron)
		timber(Vector3(0, 1.45, 0), Vector3(4.86, 0.16, 0.91), OAK)
		pennant(Vector3(0, 3.06, d + 0.24), 1.18, 1.4, RUST)
	return mesh()


func hearth() -> void:
	var p := Vector3(-1.35, 0.25, 0.39)
	block(p, Vector3(2.34, 3.23, 2.01), BRONZE)
	block(p + Vector3.UP * 2.46, Vector3(2.51, 0.32, 2.21), STONE)
	chimney(p + Vector3(0, 2.79, -0.19), 3.42, true)
	var mouth := p + Vector3(0, 0.16, 1.072)
	arch(mouth, 0.85, 0.94, Color("6b2015"), 0.21, GLOW)
	block(mouth + Vector3.DOWN * 0.24, Vector3(2.26, 0.38, 1.11), PIER)
	for i in 17:
		var at := mouth + Vector3(rand(-0.62, 0.62), 0.15, rand(0.17, 0.49))
		var h := rand(0.48, 1.31)
		stem([at, at + Vector3.UP * h * 0.44, at + Vector3(0.15, h, -0.14)],
				[0.177, 0.123, 0.017], [SUN, Color("ff8f17"), Color("ea3712")], 5, Vector2(1.43, -0.63))
	for i in 6:
		var pole := Vector3(0.76 + i * 0.31, 0.32, -0.71)
		var shaft := pole + Vector3(-0.39, rand(1.72, 2.36), -0.31)
		spar(pole, shaft, 0.068, OAK)
		stem([shaft, shaft + Vector3.UP * 0.27], [0.174, 0.015], [GILT, STONE], 5)
	# Forged-steel anvil on its own heavy stump.
	var center := Vector3(1.46, 0.32, 1.59)
	turn(center, [Vector2(0.64, 0), Vector2(0.49, 0.63), Vector2(0.51, 0.69), Vector2(0.47, 0.83)], [OAK, COPPER, INK, BEAM], 9)
	block(center + Vector3.UP * 0.83, Vector3(0.91, 0.14, 0.71), INK)
	block(center + Vector3.UP * 0.95, Vector3(0.64, 0.29, 0.52), SLATE)
	block(center + Vector3.UP * 1.21, Vector3(1.21, 0.28, 0.61), Color("637082"))
	stem([center + Vector3(-0.52, 1.37, 0), center + Vector3(-1.11, 1.45, 0)], [0.186, 0.026], [SLATE, STONE], 6)
