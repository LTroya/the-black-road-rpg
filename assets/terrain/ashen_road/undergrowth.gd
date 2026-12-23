extends "grove.gd"
## Small wind-bent silhouettes for the verge. All sprouts are planted by the
## terrain bake or attached to the base of a server-supplied solid.

const RUSSET := ["a3531d", "d1882b", "ad691c", "da9a32", "a6421d"]
const STRAW := ["c49136", "c2a357", "a2793a", "db9c40"]
const LEAF := ["637441", "6c733e", "758449", "596742"]
const PEAT := Color("392e24")


func tussock(p: Vector3, size: float, count: int, dry: bool) -> void:
	var foliage := pick(STRAW if dry else LEAF)
	for i in count:
		var a := rand(0, TAU)
		var s := size * rand(0.67, 1.25)
		var bent := rand(0.26, 0.98)
		var foot := p + radial(a, 0.21 * bent * s, -0.025)
		var blade := radial(a + PI * 0.5, rand(0.034, 0.078) * s)
		var joint := foot + radial(a, bent * 0.24, 0.49 - 0.18 * bent) * s
		var tip := foot + (Vector3(0.17, 0.0, 0.0) + radial(a, bent * 0.73, 0.96 - 0.45 * bent)) * s
		var ink := foliage * rand(0.69, 1.13)
		var k := s * 0.87
		quad(foot + blade * 0.69, foot - blade * 0.69, joint - blade, joint + blade,
				PEAT, ink, Vector2.ZERO, Vector2(0, k * 0.27))
		triangle(joint + blade, joint - blade, tip, ink, ink * 1.36, Vector2(0, k * 0.27), Vector2(0, k))


func fern(p: Vector3, size: float, count: int) -> void:
	# Each curving frond has a lighter ridge down one side.
	var foliage := pick(LEAF)
	for i in count:
		var angle := TAU * i / count + rand(-0.23, 0.23)
		var s := size * rand(0.64, 1.27)
		var lean := rand(0.49, 1.02)
		var width := radial(angle + PI * 0.5, 0.148 * s)
		var origin := p + radial(angle, s * 0.04, -0.015)
		var point := origin + radial(angle + 0.23, lean, 0.72 - lean * 0.55) * s
		var bend := origin + radial(angle, lean * 0.57, 0.74 - lean * 0.39) * s
		var mid := bend + Vector3.UP * s * 0.06
		var tip := foliage.lerp(Color("bcaf51"), rand(0.24, 0.7))
		var ink := foliage * rand(0.83, 1.07)
		var wave := Vector2(0, s * 0.51)
		triangle(mid, bend + width, origin, ink, PEAT, wave)
		triangle(bend - width, mid, origin, ink * 0.74, PEAT, wave)
		triangle(bend + width, mid, point, ink, tip, wave, wave * 1.75)
		triangle(mid, bend - width, point, ink * 0.76, tip * 0.89, wave, wave * 1.75)


func litter(center: Vector3, count: int, span: float) -> void:
	for i in count:
		var a := rand(0, TAU)
		var c := center + radial(a, rand(0.07, span), rand(0.01, 0.027))
		var s := rand(0.044, 0.127)
		var f := radial(rand(0, TAU), s)
		var r := f.cross(Vector3.UP)
		var inc := Vector3.UP * s * 0.15
		var ink := pick(RUSSET)
		var base := c - f * 0.97
		var tip := c + f * 1.38 + inc
		for side in [-1, 1]:
			var lobe: Vector3 = c + r * side * 0.83 + f * 0.43
			var notch: Vector3 = c + r * side * 0.42 - f * 0.19
			var edge: Vector3 = c + r * side * 0.73 - f * 0.54
			if side > 0:
				triangle(tip, lobe, base, ink * 1.1, ink * 0.66)
				triangle(notch, edge, base, ink, ink * 0.71)
			else:
				triangle(lobe, tip, base, ink * 0.83, ink * 0.65)
				triangle(edge, notch, base, ink * 0.76, ink * 0.65)


func tuft() -> ArrayMesh:
	tussock(Vector3.ZERO, 0.49, 17, true)
	tussock(Vector3(0.29, 0, -0.16), 0.27, 11, false)
	return mesh()


func rosette() -> ArrayMesh:
	fern(Vector3.ZERO, 0.61, 11)
	fern(Vector3(-0.39, 0, 0.09), 0.29, 7)
	tussock(Vector3(0.29, 0, -0.07), 0.41, 9, true)
	return mesh()


func chips() -> ArrayMesh:
	for i in 7:
		var a := rand(0, TAU)
		var r := rand(0.04, 0.15)
		var p := radial(a, rand(0.11, 0.91), 0.004)
		var ring := PackedVector3Array()
		for k in 5:
			ring.append(p + radial(a + k * TAU / 5, r * rand(0.49, 1.05)))
		var tone := pick(SHALE)
		lid(ring, p + Vector3.UP * r * rand(0.33, 0.96), tone * 0.63, tone * 1.18)
	litter(Vector3.ZERO, 6, 0.86)
	return mesh()


func curl() -> ArrayMesh:
	for i in 4:
		var a := i * PI * 0.5
		var h := rand(0.14, 0.39)
		cap(radial(a, rand(0.13, 0.36)), h, h * 0.78, radial(a, h * 0.3), 0)
	tussock(Vector3(0.2, 0, -0.15), 0.33, 7, false)
	return mesh()


func collar(fungal: bool) -> ArrayMesh:
	for i in 11:
		var a := (i + rand(-0.22, 0.22)) * TAU / 11.0
		var pt := radial(a, rand(0.94, 1.36))
		if i % 3 == 0:
			fern(pt, rand(0.34, 0.63), 8)
		else:
			tussock(pt, rand(0.24, 0.52), 8, i % 3 == 1)
		if i % 2 == 0:
			crag(pt + radial(a + 0.87, 0.17), Vector3(1.17, 0.77, 0.93) * rand(0.14, 0.29),
					pick(SHALE), i % 3 == 0, 5)
		elif fungal:
			var h := rand(0.15, 0.32)
			cap(pt + radial(a, 0.26), h, h * 0.81, radial(a, 0.12), 0)
	litter(Vector3.ZERO, 21, 1.92)
	return mesh()
