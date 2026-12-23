extends "grove.gd"
## The crumbling rim is entirely outside the simulation square. A low lip on
## the camera side falls into the ravine instead of hiding actors at the edge.

const STONE := ["58605d", "58555b", "545156", "474753", "535256"]
const WALL := ["6e6358", "736452", "655c4d", "504e4b"]
const BRASS := Color("a47940")
const OLD := Color("515051")


## Local +Z points out of the level. Each section spans twelve metres along X.
func bank(front: bool, gap: bool) -> ArrayMesh:
	for i in 14:
		var x := -6.0 + (i + 0.5) * 12.0 / 14.0
		var depth := rand(0.32, 0.74)
		var h := rand(0.24, 0.58) if front else rand(0.47, 1.33)
		crag(Vector3(x, -0.14, depth * 1.19 + 0.24), Vector3(rand(0.53, 1.23), h, depth),
				pick(STONE), rand(0, 1) > 0.5, 6)
		if i % 2 == 0:
			crag(Vector3(x - 0.38, -0.06, 0.36), Vector3(0.42, 0.28, 0.24), pick(STONE), false, 5)
	if not front:
		for i in 6:
			var x := -6.0 + (i + 0.5) * 2.0
			var h := rand(2.67, 6.75) if not gap else rand(0.86, 1.67)
			crag(Vector3(x, -0.69, 3.04), Vector3(1.87, h, 1.85), pick(STONE), rand(0, 1) > 0.72)
			crag(Vector3(x + 0.67, -0.24, 1.75), Vector3(1.11, h * rand(0.38, 0.68), 0.95),
					pick(STONE), true, 6)
	for i in 6:
		var h := rand(4.93, 9.1) if not front else rand(1.82, 3.7)
		var x := rand(-6.0, 6.0)
		var z := rand(5.2, 11.9)
		var y := -1.4 if not front else -clampf(z * 0.77, 3.1, 8.0)
		crag(Vector3(x, y, z), Vector3(rand(1.6, 3.37), h, 2.8), pick(STONE), false)
		if i in [0, 3]:
			cap(Vector3(x, y + h * 0.71, z), rand(1.82, 2.55), rand(1.61, 2.4), Vector3(-0.48, 0, 0.47), 1)
	return mesh()


## The collapsed entrance to the old road. Its two piers and arch are beyond
## the arena edge; the blocked passage never reads as a travel interaction.
func gate() -> ArrayMesh:
	for side in [-1.0, 1.0]:
		var x: float = side * 3.97
		block(Vector3(x, -0.36, 0), Vector3(2.4, 0.86, 2.28), pick(WALL), 0.12, 0.26)
		for j in 5:
			block(Vector3(x, 0.49 + j * 0.664, 0), Vector3(1.76, 0.67, 1.64),
					pick(WALL), 0.072, 0.24)
		block(Vector3(x, 3.79, 0), Vector3(2.13, 0.26, 2.04), OLD)
		block(Vector3(x, 4.05, 0), Vector3(2.25, 0.32, 2.17), pick(WALL))
		block(Vector3(x, 4.36, 0), Vector3(1.84, 1.19, 1.73), pick(WALL), 0.065, 0.21)
		var p := Vector3(x, 0, 0.92)
		turn(p, [Vector2(0.72, 0.52), Vector2(0.58, 0.72), Vector2(0.43, 0.79), Vector2(0.41, 0.97),
				Vector2(0.36, 3.3), Vector2(0.47, 3.4), Vector2(0.56, 3.74)],
				[OLD, OLD, BRASS, OLD, pick(WALL), BRASS, OLD], 8)
		# A buttress of lower, toppled courses shoulders each pier.
		for j in 4:
			block(Vector3(x + side * (2.56 - j * 0.2), j * 0.61, 0.17),
					Vector3(3.05 - j * 0.5, 0.61, 1.4), pick(WALL), 0.068)
		for i in 9:
			var a: float = (i + 0.5) * PI / 18.0
			if side > 0 and i > 4 or side < 0 and i == 8:
				break
			var center := Vector3(cos(a) * 3.71 * side, 4.37 + sin(a) * 3.51, 0)
			pose = Transform3D(Basis(Vector3.BACK, a * side), center)
			block(Vector3(0, -0.334, 0), Vector3(1.32, 0.65, 1.54), pick(WALL), 0.079, 0.17)
			block(Vector3(0.54 * side, -0.39, 0.0), Vector3(0.36, 0.78, 1.79), OLD, 0.07)
			block(Vector3(-0.36 * side, -0.32, 0.739), Vector3(0.17, 0.62, 0.13), BRASS, 0.032, 0.02)
		pose = Transform3D.IDENTITY
	for i in 11:
		pose = Transform3D(Basis.from_euler(Vector3(rand(-0.27, 0.27), rand(-0.75, 0.75), rand(-0.58, 0.58))),
			Vector3(rand(-2.8, 2.8), rand(0, 1.2), rand(0.0, 1.11)))
		block(Vector3.ZERO, Vector3(1.34, 0.72, 1.08), pick(WALL), 0.058, 0.25)
	return mesh()
