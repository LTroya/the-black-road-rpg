extends "../sculpt.gd"
## Sanctuary's builders work with limestone, dark beams, glazed roof tiles and beaten brass.
## +Z is the front of an unrotated building. The catalog turns each footprint as a unit.

const PIER := Color("77716c")
const ASHLAR := ["a69c87", "928a79", "a79a81", "b1a591", "978e83", "b6a28e"]
const STONE := Color("bcad91")
const CREAM := Color("ecd09b")
const IVORY := Color("ffe6a4")
const PLASTER := Color("d7ad7e")
const OAK := Color("623826")
const BEAM := Color("49302a")
const WOOD := ["8c512d", "a96135", "b07642", "935535", "a75f2f"]
const TEAL := Color("216575")
const PINE := Color("3d7776")
const SLATE := Color("34495d")
const INK := Color("232937")
const DARK := Color("3a2b30")
const BRONZE := Color("995335")
const COPPER := Color("ba5930")
const GILT := Color("df9638")
const GOLD := Color("ffd067")
const LAMP := Color("ffc348")
const SUN := Color("ffe178")
const VERMILION := Color("bc3824")
const RUST := Color("a83923")
const GLOW := Vector2(0.62, 0)
const LIT := Vector2(1.32, 0)


func place(p: Vector3, yaw := 0.0) -> void:
	pose *= Transform3D(Basis(Vector3.UP, yaw), p)


## Simple timbers and joints used in clusters. Save the full bevels for silhouette edges.
func timber(p: Vector3, size: Vector3, color: Color, fx := Vector2.ZERO) -> void:
	var x := size.x / 2
	var z := size.z / 2
	var base := PackedVector3Array([p + Vector3(-x, 0, -z), p + Vector3(x, 0, -z),
			p + Vector3(x, 0, z), p + Vector3(-x, 0, z)])
	var top := PackedVector3Array()
	for v in base:
		top.append(v + Vector3.UP * size.y)
	join(base, top, color * 0.76, color, fx, fx, 0.065)
	quad(top[0], top[1], top[2], top[3], color * 1.06, color * 1.03, fx, fx)
	quad(base[3], base[2], base[1], base[0], color * 0.52, color * 0.52, fx, fx)


func spar(a: Vector3, b: Vector3, width: float, color: Color) -> void:
	stem([a, b], [width, width], [color * 0.86, color], 5)


func arch(p: Vector3, width: float, shoulder: float, color: Color, rim: float, fx := Vector2.ZERO) -> void:
	var top := p + Vector3.UP * shoulder
	var prev := p + Vector3.LEFT * width
	var prev_lip := prev + Vector3.LEFT * rim
	for i in 12:
		var a := PI * (1.0 - i / 10.0)
		var direction := Vector3(cos(a), sin(a), 0)
		var next := top + direction * width
		var lip := top + direction * (width + rim)
		if i == 11:
			next = p + Vector3.RIGHT * width
			lip = next + Vector3.RIGHT * rim
		triangle(prev, next, p, color, color * 0.73, fx, fx)
		var block_color := pick(ASHLAR) if i != 5 else CREAM
		quad(prev_lip, lip, next, prev, block_color, block_color * 0.74)
		var sill := Vector3.FORWARD * 0.22
		quad(prev_lip + sill, lip + sill, lip, prev_lip, block_color * 0.52, block_color)
		prev_lip = lip
		prev = next


func window(p: Vector3, w: float, height: float) -> void:
	arch(p, w, height, LAMP, 0.1, GLOW)
	var glass := p + Vector3.BACK * 0.042
	timber(glass, Vector3(0.066, height + w, 0.074), OAK)
	timber(glass + Vector3.UP * height, Vector3(2.0 * w, 0.073, 0.081), OAK)
	timber(glass + Vector3.DOWN * 0.11, Vector3(2 * w + 0.43, 0.13, 0.34), STONE)
	for i in [-1, 1]:
		var shutter := p + Vector3(i * (w + 0.22), 0.03, 0.012)
		timber(shutter, Vector3(0.25, height, 0.13), PINE)
		for y in [0.13, height - 0.16]:
			timber(shutter + Vector3(0, y, 0.05), Vector3(0.26, 0.064, 0.084), INK)


func rosette(p: Vector3, radius: float, fx := Vector2.ZERO) -> void:
	# The same eight-rayed sunrise appears on the civic seal, bell tower and central square.
	var frame := pose
	pose *= Transform3D(Basis(Vector3.RIGHT, PI / 2.0), p)
	var r := radius
	turn(Vector3.ZERO, [Vector2(r * 0.92, -0.2), Vector2(r, -0.05), Vector2(r * 0.96, 0.02),
			Vector2(r * 0.9, 0.052), Vector2(r * 0.86, 0.046)], [BRONZE, GILT, GOLD, GILT, SLATE], 16)
	for i in 8:
		var a := i * PI / 4.0
		var ax := radial(a, r * (0.79 if i % 2 == 0 else 0.62), 0.072)
		triangle(radial(a - 0.32, r * 0.35, 0.066), ax, radial(a + 0.32, r * 0.35, 0.066),
				GILT, IVORY, fx, fx)
	turn(Vector3.ZERO, [Vector2(r * 0.34, 0.055), Vector2(r * 0.29, 0.096),
			Vector2(r * 0.21, 0.15)], [BRONZE, GOLD, SUN], 10, fx)
	pose = frame


func pennant(p: Vector3, width: float, height: float, color: Color) -> void:
	spar(p + Vector3.LEFT * width * 0.64, p + Vector3.RIGHT * width * 0.64, 0.055, BRONZE)
	for i in 6:
		var x := (float(i) / 6.0 - 0.5) * width
		var x2 := x + width / 6
		var edge := GOLD if i in [0, 5] else color
		var end := Vector3(x, -height + absf(x) * 0.61, 0.15 + 0.04 * sin(i * 2.1))
		var end2 := Vector3(x2, -height + absf(x2) * 0.61, 0.15 + 0.04 * sin((i + 1) * 2.1))
		quad(p + Vector3(x, 0, 0), p + Vector3(x2, 0, 0), p + end2, p + end,
				edge * 0.72, edge * 1.1, Vector2.ZERO, Vector2(0, 1))
		quad(p + end, p + end2, p + end2 - Vector3.UP * 0.06, p + end - Vector3.UP * 0.06,
				GOLD, GILT, Vector2(0, 1), Vector2(0, 1))
	var center := p + Vector3(0, -height * 0.44, 0.133)
	var swing := Vector2(0, 0.46)
	quad(center + Vector3.UP * 0.37 * width, center + Vector3.RIGHT * width * 0.21,
			center - Vector3.UP * width * 0.39, center - Vector3.RIGHT * width * 0.21, IVORY, GILT, swing, swing)


func turret(p: Vector3, r: float, h: float, tone: Color = TEAL) -> void:
	var frame := pose
	place(p)
	turn(Vector3.ZERO, [Vector2(r, 0), Vector2(0.99 * r, h * 0.042), Vector2(0.94 * r, h * 0.066)],
			[BEAM, GILT, GOLD], 8, Vector2.ZERO, PI / 8)
	for i in 6:
		var t := i / 6.0
		var u := (i + 1) / 6.0
		var x := pow(1.0 - t, 1.28) * r
		var x2 := pow(1.0 - u, 1.28) * r
		var shade := tone * rand(0.93, 1.12)
		turn(Vector3.ZERO, [Vector2(x * 0.93 + 0.06, h * t + 0.08),
				Vector2(x * 0.92 + 0.06, h * t + 0.15), Vector2(x2 * 0.87 + 0.04, h * u + 0.165)],
				[shade * 0.47, shade * 1.28, shade * 0.85], 8, Vector2.ZERO, PI / 8)
	turn(Vector3.UP * h, [Vector2(0.142, -0.16), Vector2(0.19, 0.08), Vector2(0.08, 0.21),
			Vector2(0.16, 0.29), Vector2(0.031, 0.72)], [BRONZE, GILT, BRONZE, GOLD, IVORY], 7)
	pose = frame
