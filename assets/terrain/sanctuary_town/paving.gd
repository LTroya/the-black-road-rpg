extends "../ashen_road/paving.gd"
## Reuse the bevelled flagstones of the Ashen Road, with intact brass and deep blue ceramic.

const LIMESTONE := ["b7a17b", "b6a382", "c7b390", "b9996c", "c5ab7d"]
const LAPIS := ["2a5265", "30576b", "316481", "325670"]
const TILE := ["bd762d", "d98b34", "c28236", "edaf4b"]
const ARENA := ["966343", "ae7445", "b57947", "a66942"]


func mosaic(inner: float, outer: float, segments: int, palette: Array, y: float, offset := 0.0) -> void:
	for i in segments:
		var a := (i + offset) * TAU / segments
		var b := (i + 1 + offset) * TAU / segments
		var axis := Vector2.from_angle(a)
		var next := Vector2.from_angle(b)
		flag(PackedVector2Array([axis * inner, axis * outer, next * outer, next * inner]),
				pick(palette), y, minf(0.041, (outer - inner) * 0.11))


func sunburst() -> ArrayMesh:
	pose.basis = Basis.from_scale(Vector3(0.895, 1.0, 0.895))
	mosaic(0.07, 0.72, 16, TILE, 0.033)
	mosaic(0.72, 0.83, 16, LIMESTONE, 0.03)
	mosaic(0.83, 2.35, 32, LAPIS, 0.029)
	mosaic(2.35, 2.44, 32, TILE, 0.038)
	mosaic(2.45, 2.91, 32, LIMESTONE, 0.031, 0.5)
	mosaic(2.92, 3.07, 32, LAPIS, 0.032)
	mosaic(3.08, 3.33, 32, LIMESTONE, 0.024)
	for i in 16:
		var a := i * TAU / 16
		var tip := radial(a, 2.23 if i % 2 == 0 else 1.52, 0.049)
		var foot := radial(a, 0.81, 0.041)
		triangle(foot, radial(a - 0.169, 1.04, 0.044), tip, Color("c9822e"), Color("eeba52"))
		triangle(foot, tip, radial(a + 0.169, 1.04, 0.044), Color("ffe7a1"), Color("f3bb51"))
		var center := radial(a + PI / 16.0, 2.67, 0.044)
		var along := radial(a + PI / 16.0, 0.18)
		var side := along.rotated(Vector3.UP, PI * 0.5)
		quad(center - along, center + side, center + along, center - side, Color("426782"), Color("274652"))
	turn(Vector3.ZERO, [Vector2(0.29, 0), Vector2(0.26, 0.05)], [BRASS, Color("ffe5a4")], 12)
	return mesh()


func training() -> ArrayMesh:
	var r := 2.51
	for i in range(-7, 8):
		var z := i * 0.33
		var width := sqrt(r * r - z * z)
		var shift := rand(-0.33, 0.33)
		for side in [-1, 1]:
			var x: float = side * width
			shard(Vector2((x + shift) / 2.0, z), Vector2(absf(shift - x) - 0.02, 0.324),
					0.0, ARENA, 0.025)
	mosaic(2.35, 2.56, 24, LAPIS, 0.036)
	mosaic(2.56, 2.81, 24, LIMESTONE, 0.038)
	for i in 32:
		var a := TAU * i / 32
		var next := TAU * (i + 0.85) / 32
		for n in [1.17, 1.93]:
			var stripe := Color("edc580")
			quad(radial(a, n, 0.039), radial(a, n + 0.068, 0.039),
					radial(next, n + 0.068, 0.039), radial(next, n, 0.039), stripe, stripe)
	return mesh()


func gate_road(r: float) -> ArrayMesh:
	for i in [-1, 1]:
		for j in ceili((r - 3.58) / 0.94):
			var d := 3.98 + 0.94 * j
			var z: float = i * d
			var palette := LAPIS if j % 4 == 0 else LIMESTONE
			for s in [-1, 1]:
				shard(Vector2(s * 1.97, z), Vector2(0.29, 0.87), rand(-0.03, 0.03), palette, 0.024)
	return mesh()
