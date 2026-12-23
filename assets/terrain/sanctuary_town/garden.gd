extends "../ashen_road/undergrowth.gd"
## Low flowers and scattered foliage share the road kit's wind and paint channels.

const PETALS := ["ffaf20", "ee6635", "ffd677", "e25537", "ffefd2"]


func posy(p: Vector3, petals: Color) -> void:
	var head := p + Vector3(rand(-0.09, 0.09), rand(0.21, 0.44), rand(-0.09, 0.09))
	stem([p, head], [0.021, 0.011], ["495321", "8fa33d"], 3)
	for j in 5:
		var a := TAU * j / 5
		var toe := head + radial(a, 0.123, 0.052)
		var side := radial(a + PI / 2, 0.058)
		triangle(toe + side, toe - side, head, petals * 1.1, petals * 0.77, Vector2(0.08, 0.51), Vector2(0, 0.21))
	turn(head, [Vector2(0.05, 0), Vector2(0.041, 0.061)], ["db6012", "ffd55c"], 5, Vector2(0.2, 0.24))


func patch() -> ArrayMesh:
	var tone := pick(PETALS)
	for i in 11:
		var p := radial(rand(0, TAU), rand(0.32, 1.19))
		if i % 3 == 0:
			fern(p, rand(0.34, 0.52), 6)
		else:
			tussock(p, rand(0.38, 0.58), 12, false)
		posy(p, tone)
	litter(Vector3.ZERO, 32, 1.72)
	return mesh()


func scatter(field, corner: Vector2) -> ArrayMesh:
	for i in 172:
		var p := corner + Vector2(rand(0, 12), rand(0, 12))
		var weight: float = field.sample(p).r
		var root := Vector3(p.x, 0, p.y)
		if weight < 0.59:
			tussock(root, rand(0.2, 0.68), 12, false)
			if i % 3 == 0:
				var tone := pick(PETALS)
				for j in 5:
					posy(root + radial(rand(0, TAU), rand(0.1, 0.53)), tone)
		if weight < 0.7 or i % 6 == 0:
			litter(root + Vector3.UP * 0.005, 3, 0.64)
	return mesh()


func planter() -> ArrayMesh:
	turn(Vector3.ZERO, [Vector2(0.89, -0.06), Vector2(0.82, 0.16), Vector2(0.77, 0.2),
			Vector2(0.69, 0.48), Vector2(0.82, 0.49), Vector2(0.8, 0.67), Vector2(0.66, 0.67)],
			["4f453b", "c6ab85", "755c44", "415668", "bc8136", "d1ac77", "47362d"], 10)
	for i in 14:
		var p := radial(TAU * i / 14, rand(0.19, 0.57), 0.65)
		fern(p, rand(0.6, 0.88), 6)
		var pigment := pick(PETALS)
		for j in 3:
			posy(p + radial(rand(0.0, TAU), 0.16, rand(0.27, 0.48)), pigment)
	return mesh()
