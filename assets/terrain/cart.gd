extends "sculpt.gd"
## A working wayfarer's cart and the same trade goods abandoned along the road.

const IRON := Color("484244")
const BRASS := Color("df9e46")
const OAK := Color("694128")
const PLANK := ["95502c", "a76638", "b07341", "935731"]


func wheel(at: Vector3, broken: bool) -> void:
	var frame := pose
	pose *= Transform3D(Basis(Vector3.RIGHT, PI * 0.5), at)
	turn(Vector3.ZERO, [Vector2(0.14, -0.15), Vector2(0.16, 0.08), Vector2(0.1, 0.19)],
			[OAK, IRON, BRASS], 10)
	for i in 12:
		var a := TAU * i / 12.0
		var b := TAU * (i + 1) / 12.0
		if broken and i in [7, 8, 9, 10]:
			continue
		stem([radial(a, 0.11), radial(a, 0.55)], [0.05, 0.034], [OAK, pick(PLANK)], 5)
		stem([radial(a, 0.55), radial(b, 0.55)], [0.085, 0.085], [OAK, pick(PLANK)], 6)
		stem([radial(a, 0.61), radial(b, 0.61)], [0.05, 0.05], [IRON, IRON], 5)
	pose = frame


func cart(ruined: bool) -> ArrayMesh:
	if ruined:
		pose = Transform3D(Basis(Vector3.FORWARD, 0.26), Vector3.DOWN * 0.26)
	for x in [-0.93, 0.93]:
		stem([Vector3(x, 0.65, -1), Vector3(x, 0.65, 1)], [0.11, 0.11], [IRON, IRON])
		for z in [-0.86, 0.86]:
			wheel(Vector3(x, 0.65, z), ruined and x > 0.0)
	for j in 6:
		block(Vector3(0, 0.69, -0.61 + 0.245 * j), Vector3(2.94, 0.15, 0.238), pick(PLANK), 0.023, 0.06)
	for side in [-1, 1]:
		block(Vector3(-1.66, 0.49, side * 0.5), Vector3(1.35, 0.18, 0.14), OAK)
		for row in 3:
			var timber := pick(PLANK)
			var y := 0.84 + 0.206 * row
			if not ruined or row == 0 or side < 0:
				block(Vector3(0, y, side * 0.685), Vector3(2.78, 0.19, 0.12), timber, 0.018, 0.05)
			block(Vector3(side * 1.38, y, 0), Vector3(0.125, 0.19, 1.3), timber, 0.019, 0.05)
		for x in [-1.26, 1.26, 0.0]:
			block(Vector3(x, 0.7, side * 0.76), Vector3(0.11, 0.89, 0.09), OAK)
			block(Vector3(x, 1.32, side * 0.761), Vector3(0.13, 0.14, 0.11), BRASS)
	if not ruined:
		for x in [-0.88, -0.21, 0.61]:
			var a := Vector3(x, 0.82, rand(-0.19, 0.19))
			turn(a, [Vector2(0.3, 0), Vector2(0.38, 0.46), Vector2(0.35, 0.77), Vector2(0.25, 0.95),
					Vector2(0.064, 1.05), Vector2(0.13, 1.17)], ["947044", "c38751", "d7a85e", "edd18e", "78512f", "d6ae70"], 8)
	else:
		for i in 8:
			var p := Vector3(rand(-1.1, 1.1), 0.77, rand(-0.43, 0.43))
			stem([p, p + Vector3(rand(-0.51, 0.43), rand(0.41, 1.32), -0.16)], [0.14, 0.12],
					["312329", "423235"], 7)
	return mesh()
