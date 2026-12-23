extends "../sculpt.gd"
## Scorched slate, lightning-split thorn trees and the fungi invading them. The
## fruiting bodies echo the Choir's ivory spines and fluted aubergine hoods.

const SHALE := ["545253", "645c58", "514e52", "595659", "444249", "625856"]
const LICHEN := ["6d6b46", "5f663f", "616540", "767147"]
const BARK := ["4e362a", "422e2c", "443231", "5a4434"]
const PITH := Color("b48750")
const OAK := Color("574236")
const BONE := Color("e0bd8b")
const FIBER := Color("aa7e65")
const ROOT := Color("675055")
const GILL := Color("d2cc54")
const POLLEN := Color("d6ef54")
const SKINS := ["793653", "74345c", "623967", "7c3b57", "66334b"]
const INK := Color("391d39")


func crag(p: Vector3, size: Vector3, shade: Color, moss: bool, sides := 7) -> void:
	var footprint := PackedVector2Array()
	var angle := rand(0, TAU)
	var tilt := Vector2(rand(-0.3, 0.3), rand(-0.3, 0.3))
	var lean := Vector2(rand(-0.18, 0.18), rand(-0.18, 0.18))
	for i in sides:
		var a := angle + TAU * (i + rand(-0.18, 0.18)) / sides
		footprint.append(Vector2.from_angle(a) * rand(0.78, 1.07))
	var prev := PackedVector3Array()
	var last := shade * 0.44
	for j in 4:
		var ring := PackedVector3Array()
		var t: float = [-0.13, 0.33, 0.84, 1.0][j]
		for v in footprint:
			var radius: float = [1.03, 1.0, 0.85, 0.61][j] * rand(0.91, 1.1)
			var l := v * radius + lean * t
			ring.append(p + Vector3(l.x, t + t * tilt.dot(l) + rand(-0.037, 0.037), l.y) * size)
		var pigment := shade * (0.6 + t * 0.46)
		if moss and j == 3:
			pigment = pick(LICHEN)
		if j:
			join(prev, ring, last, pigment, Vector2.ZERO, Vector2.ZERO, 0.16)
		last = pigment
		prev = ring
	lid(prev, p + Vector3(lean.x, 1.05, lean.y) * size, last, last * 1.11)


func boulder() -> ArrayMesh:
	var color := pick(SHALE)
	crag(Vector3(-0.14, 0, -0.1), Vector3(0.93, rand(0.82, 1.58), 0.86), color, rng.randf() > 0.31)
	for i in 5:
		var a := i * TAU / 5.0 + rand(-0.32, 0.32)
		var r := rand(0.22, 0.49)
		crag(radial(a, 1.04 - r), Vector3(r, rand(0.69, 1.73) * r, r),
				pick(SHALE), rand(0, 1) < 0.45, 6)
	for i in 9:
		var a := rand(0, TAU)
		crag(radial(a, rand(0.86, 1.19)), Vector3(1, 0.6, 0.7) * rand(0.045, 0.16), color, false, 4)
	return mesh()


func roots(p: Vector3, size: float, count: int, pale: bool) -> void:
	for i in count:
		var a := i * TAU / count + rand(-0.32, 0.32)
		var scale := size * rand(0.8, 1.12)
		var tone := FIBER if pale else pick(BARK)
		stem([p + radial(a, 0.17, 0.79) * scale, p + radial(a + 0.07, 0.39, 0.29) * scale,
				p + radial(a - 0.12, 0.75, 0.12) * scale, p + radial(a + 0.14, 1.17, 0.069) * scale,
				p + radial(a - 0.05, 1.49, -0.017) * scale],
				[0.085 * scale, 0.182 * scale, 0.106 * scale, 0.038 * scale, 0.005],
				[tone, tone * 0.89, tone, tone * 0.77, tone * 0.33], 5)


## Radial ribs run continuously from the underside into a scalloped, rolled rim.
func cap(origin: Vector3, height: float, radius: float, lean: Vector3, detail: int) -> void:
	var stem_width := minf(height * 0.18, radius * 0.37)
	var top := origin + lean + Vector3.UP * height
	var skin := pick(SKINS)
	var segments: int = [6, 12, 24][detail]
	var curve := Vector3(lean.z, 0.0, -lean.x)
	if detail == 0:
		stem([origin, top + Vector3.UP * radius * 0.11],
				[stem_width * 0.95, stem_width * 0.67], [ROOT, BONE], 4)
	else:
		stem([origin, origin + Vector3.UP * height * 0.22 + lean * 0.27,
				origin + Vector3.UP * height * 0.53 + lean * 0.54 + curve * 0.5, top - Vector3.UP * radius * 0.32,
				top + Vector3.UP * radius * 0.15],
				[stem_width * 1.32, stem_width * 0.87, stem_width * 0.6, stem_width * 0.82, stem_width * 1.53],
				[ROOT, FIBER, BONE, FIBER, ROOT], 10, Vector2.ZERO, 0.23)
	var prev := PackedVector3Array()
	var colors_by_row := [ROOT, GILL, POLLEN, INK, skin, skin * 1.24, skin.lerp(Color("db8768"), 0.39)]
	var strengths := [0.0, 0.24, 0.49, 0, 0, 0, 0]
	var profile := [Vector2(0.12, 0.15), Vector2(0.53, 0.045), Vector2(0.92, -0.16),
			Vector2(1.0, -0.16), Vector2(0.94, 0.005), Vector2(0.66, 0.39), Vector2(0.22, 0.55)]
	var slope := rand(-0.33, 0.33)
	var scallop := rand(0.12, 0.21)
	for j in profile.size():
		if detail == 0 and j in [1, 4, 6]:
			continue
		var row := PackedVector3Array()
		var shape: Vector2 = profile[j]
		for i in segments:
			var a := TAU * i / segments
			var ridge := 0.055 * (i % 2)
			var wave := sin(a * 3.0) * scallop + sin(a * 7.0) * 0.056 + ridge + slope * cos(a)
			var lobe := shape.x * (1.0 + 0.094 * sin(2.0 * a) - ridge)
			var y := shape.y + wave * shape.x
			row.append(top + (radial(a, lobe, y) - Vector3.RIGHT * 0.16 * shape.y) * radius)
		if j:
			var prior := maxi(0, j - (2 if not detail and j in [2, 5] else 1))
			join(prev, row, colors_by_row[prior], colors_by_row[j],
					Vector2(strengths[prior], 0), Vector2(strengths[j], 0), 0.13)
		# Mark the folds of the large hoods with tapered apricot strokes.
		if j == 5 and detail == 2:
			for i in range(0, segments, 2):
				var axis := Vector3.UP * radius * 0.013
				var toe := prev[i] + axis
				var side := prev[i].lerp(prev[(i + 1) % segments], rand(0.12, 0.39)) + axis
				var hook := row[i].lerp(prev[i], rand(0.04, 0.69)) + axis
				triangle(toe, side, hook, skin.lerp(BONE, 0.71), skin * 1.12)
				if i % 4 == 0:
					var gem := toe.lerp(hook, 0.36) + axis
					turn(gem, [Vector2(0.054, -0.031), Vector2(0.045, 0.012), Vector2(0.01, 0.056)],
							[skin, BONE, BONE], 5)
		if j == 3 and detail == 2:
			for i in range(1, segments, 5):
				var foot := row[i] - Vector3.UP * radius * rand(0.2, 0.48)
				stem([row[i], foot], [0.02, 0.007], [FIBER, GILL], 3)
				turn(foot, [Vector2(0.01, -0.06), Vector2(0.043, -0.01), Vector2(0.012, 0.055)],
						[GILL, POLLEN, POLLEN], 5, Vector2(0.9, 0.12))
		prev = row
	lid(prev, top + Vector3.UP * 0.63 * radius, skin * 1.17, skin.lerp(Color("fea172"), 0.34))


func colony() -> ArrayMesh:
	roots(Vector3.ZERO, 1.14, 7, true)
	var high := rand(1.94, 2.62)
	cap(Vector3.ZERO, high, rand(1.01, 1.27), Vector3(-0.31, 0, -0.09), 2)
	cap(Vector3(0.22, 0, 0.14), high * 0.62, 0.81, Vector3(0.54, 0, 0.23), 1)
	cap(Vector3(-0.23, 0, 0.31), high * 0.42, 0.59, Vector3(-0.29, 0, 0.25), 1)
	for i in 6:
		var a := i * TAU / 6
		var h := rand(0.2, 0.58)
		cap(radial(a, rand(0.53, 0.91)), h, h * 0.62, radial(a, h * 0.35), 0)
	return mesh()


func tree() -> ArrayMesh:
	var tone := pick(BARK)
	var shadow := tone * 0.72
	var light := tone * 1.37
	var bend := rand(-0.4, 0.53)
	var a := Vector3(0.17, 1.16, -0.07)
	var b := Vector3(bend, 2.19, 0.19)
	var c := b + Vector3(0.48, 1.1, 0.09)
	var d := c + Vector3(-0.27, 0.65, -0.12)
	roots(Vector3.ZERO, 1.15, 6, false)
	stem([Vector3.DOWN * 0.15, Vector3(-0.08, 0.4, 0.1), a, b, c, d],
			[0.55, 0.44, 0.31, 0.27, 0.15, 0.11], [shadow, light, tone, tone, shadow, PITH], 10, Vector2.ZERO, 0.22)
	# Splinter the crown rather than capping the trunk with a flat cylinder.
	for i in 4:
		var base := d + radial(TAU * i / 4, 0.088, -0.22)
		stem([base, base + Vector3(rand(-0.24, 0.06), rand(0.26, 0.68), -0.1)],
				[0.082, 0.009], [tone, PITH], 4)
	var start := rand(0, TAU)
	for i in 5:
		var theta := start + i * 2.37
		var attach: Vector3 = [a, a.lerp(b, 0.62), b, b.lerp(c, 0.31), c][i]
		var s := rand(0.8, 1.08) * (1.0 - i * 0.054)
		var elbow := attach + radial(theta, 0.47, 0.41) * s
		var fork := elbow + radial(theta + 0.37, rand(0.52, 1.04), 0.13) * s
		var kink := fork + radial(theta - 0.17, 0.39, 0.67) * s
		var tip := kink + radial(theta + 0.74, 0.36, rand(0.19, 0.68)) * s
		stem([attach, elbow, fork, kink, tip], [0.205 * s, 0.16 * s, 0.115 * s, 0.057, 0.009],
				[shadow, tone, light, tone, shadow], 6, Vector2.ZERO, 0.09)
		stem([fork, fork + radial(theta + 1.28, 0.54, 0.41) * s,
				fork + radial(theta + 1.48, 0.86, 0.61) * s],
				[0.087, 0.047, 0.008], [tone, shadow, OAK], 4)
		stem([kink, kink + radial(theta - 1.36, 0.32, 0.3) * s], [0.038, 0.006], [tone, shadow], 4)
	if rand(0, 1) > 0.25:
		for i in 4:
			cap(Vector3(0.09, 0.37 + 0.27 * i, 0.11), 0.13, rand(0.19, 0.32), radial(0.51 * i, 0.31), 0)
	return mesh()


## A pair of upright stone petals frames a fissure down the slab. The rune and
## spore pods sit on the standing stones, away from the playable centre.
func ward() -> ArrayMesh:
	var slate := Color("585064")
	var cold := Color("373548")
	var gold := Color("b18754")
	var lime := Vector2(0.64, 0)
	var h := rand(1.8, 2.46)
	roots(Vector3.ZERO, 0.76, 5, true)
	block(Vector3.DOWN * 0.04, Vector3(0.96, 0.29, 0.77), cold)
	block(Vector3.UP * 0.23, Vector3(0.81, 0.21, 0.68), slate)
	block(Vector3.UP * 0.44, Vector3(0.69, h - 0.44, 0.53), slate, 0.105, 0.15, Vector2(0.24, -0.07))
	block(Vector3.UP * 0.58, Vector3(0.739, 0.076, 0.58), gold, 0.019)
	for side in [-1.0, 1.0]:
		var t: float = side * 0.39
		stem([Vector3(t * 0.72, 0.29, 0), Vector3(t, h * 0.63, 0.03),
				Vector3(t * 1.31, h * 0.89, 0.0), Vector3(t * 0.97, h + 0.26, 0.035)],
				[0.16, 0.119, 0.125, 0.012], [cold, slate, FIBER, BONE], 5)
		var z: float = side * 0.276
		var foot := Vector3(0, 0.78, z)
		var tip := Vector3(0, h - 0.21, z)
		var mid := foot.lerp(tip, 0.65)
		stem([foot, mid, tip], [0.016, 0.137, 0.026], [cold, cold, cold], 4)
		var crest := Vector3(0, 0, side * 0.12)
		stem([foot.lerp(tip, 0.28) + crest, mid + crest, tip + crest],
				[0.003, 0.065, 0.005], [GILL, POLLEN, GILL], 4, lime)
	# The cradle opens towards the centre of the nave (local -X). The prongs
	# spread in opposite directions so a lamp can be seen in the gap from above.
	var bud := Vector3(-0.14, h + 0.18, 0)
	turn(bud, [Vector2(0.07, -0.26), Vector2(0.245, 0.01), Vector2(0.186, 0.23),
			Vector2(0.045, 0.48)], [ROOT, GILL, POLLEN, BONE], 7, Vector2(0.61, 0))
	for side in [-1.0, 1.0]:
		var z: float = side * rand(0.37, 0.51)
		var horn := [Vector3(0.12, h - 0.75, z * 0.36), Vector3(0.24, h - 0.08, z * 0.71),
				Vector3(0.15, h + 0.35, z), Vector3(-0.31, h + 0.83, z * 1.03),
				Vector3(-0.93, h + rand(0.86, 1.23), z * 0.77)]
		stem(horn, [0.24, 0.22, 0.15, 0.089, 0.004], [cold, ROOT, FIBER, BONE, BONE], 6)
		var barb: Vector3 = horn[2] + Vector3(0.1, 0.43, z * 0.49)
		stem([horn[1], horn[2], barb], [0.09, 0.117, 0.005], [ROOT, FIBER, BONE], 5)
	cap(Vector3(0.21, h - 0.62, 0), 0.34, 0.42, Vector3(0.33, 0, 0.03), 1)
	for i in 3:
		cap(radial(i * 1.23, 0.39), rand(0.22, 0.51), 0.22, radial(i * 1.23, 0.26), 0)
	return mesh()
