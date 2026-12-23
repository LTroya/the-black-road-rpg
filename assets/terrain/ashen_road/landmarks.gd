extends "grove.gd"
## Larger landmarks break the trail at each outer camp, keeping a clear fighting apron.
## The colony and rock palette are inherited from the roadside kit.


func crown() -> ArrayMesh:
	roots(Vector3.ZERO, 1.86, 11, true)
	cap(Vector3.ZERO, 5.2, 2.68, Vector3(0.24, 0, -0.14), 2)
	for i in 7:
		var a := i * TAU / 7
		var high := 1.1 + (i % 3) * 1.28
		cap(radial(a, 0.59), high, high * 0.29 + 0.46, radial(a, 0.89), 2 if i % 3 == 2 else 1)
		cap(radial(a, 1.16), 0.62, 0.46, radial(a, 0.39), 1)
	return mesh()


func spire() -> ArrayMesh:
	for i in 9:
		var a := i * TAU / 9
		var h := 6.3 if i == 0 else rand(0.8, 3.9)
		var p := Vector3.ZERO if i == 0 else radial(a, 1.09)
		var r := 0.84 if i == 0 else 0.46
		var line := radial(a, 0.32) + Vector3.UP
		stem([p, p + line * h * 0.35, p + line * h * 0.81, p + line * h, p + line * (h + 0.09)],
				[r * 1.13, r, r * 0.83, r * 0.71, r * 0.57],
				["363145", "3b3441", "575061", "635867", "c49e7c"], 5)
		var ember := p + line * h * 0.57
		stem([ember, ember + line * 0.077], [r * 0.93, r * 0.93],
				["e45521", "ff932b"], 5, Vector2(0.62, 0.0))
		crag(radial(a, 1.49), Vector3(0.49, 0.62, 0.49), pick(SHALE), i % 4 == 0)
	return mesh()


func ribs() -> ArrayMesh:
	for i in 10:
		var x := -3.33 + 0.74 * i
		var size := 0.62 + sin(i * PI / 10) * 0.45
		var p := Vector3(x, 0.05, cos(x) * 0.14)
		crag(p, Vector3(0.54, 0.84, 0.51) * size, Color("a08968"), i % 4 == 0)
		for s in [-1, 1]:
			var spine := []
			var radii := []
			var long: bool = i % 4 != 2 and (s < 0 or i % 2 == 0)
			var count := 9 if long else rng.randi_range(3, 6)
			for j in count:
				var t := j * 0.359
				var calc := Vector3(-0.28 * t + sin(i) * 0.07, 1.52 * (1 - cos(t)), s * (0.35 + sin(t) * 1.2))
				spine.append(p + calc * size)
				radii.append((0.205 - 0.016 * j) * size if j < count - 1 else 0.031)
			stem(spine, radii, ["63524a", "947458", "b48e6a", "d1b17f", "e7d097"], 7)
		if i % 3 == 0:
			cap(p + Vector3.FORWARD * 0.48, 1.2, 0.61, Vector3.RIGHT * 0.3, 1)
	return mesh()


func kiln() -> ArrayMesh:
	# Ring courses taper into a chimney. Leave a gap for the glowing firebox.
	var soot := ["47383b", "583d39", "6e4638", "724638", "504044"]
	var profile := [1.74, 1.75, 1.71, 1.56, 1.38, 1.06, 0.74, 0.67, 0.81]
	for j in profile.size():
		var r: float = profile[j]
		var count := 16 if j < 5 else 10
		for i in count:
			var a := TAU * (i + (j % 2) * 0.5) / count
			if j < 3 and sin(a) > 0.9:
				continue
			pose = Transform3D(Basis(Vector3.UP, PI / 2.0 - a), radial(a, r - 0.21, j * 0.37 - 0.1))
			block(Vector3.ZERO, Vector3(TAU * (r - 0.12) / count, 0.389, 0.53), pick(soot), 0.049, 0.08)
	pose = Transform3D.IDENTITY
	turn(Vector3.ZERO, [Vector2(1.48, 0), Vector2(1.19, 1.02), Vector2(0.51, 2.11),
			Vector2(0.47, 2.93)], ["2b2026", "251a24", "372232", "2d181c"], 13)
	turn(Vector3.UP * 2.94, [Vector2(0.4, 0), Vector2(0.36, 0.06)], ["ff7129","fbad41"], 10, Vector2(0.88, 0))
	for i in 16:
		var p := Vector3(rand(-0.51, 0.51), 0, rand(1.37, 1.62))
		stem([p, p + Vector3(0.11, 0.29, 0.07), p + Vector3(0.04, rand(0.33, 0.87), -0.18)],
				[0.17, 0.145, 0.012], ["ff9f2b", "ff631a", "a9260e"], 5, Vector2(0.96, -0.52))
	for i in 6:
		var p := radial(TAU * i / 6, 0.25, 3.0)
		stem([p, p + Vector3(0.11, rand(0.12, 0.55), -0.15)], [0.14, 0.025],
				["ffd63d", "eb6733"], 5, Vector2(1.1, -0.9))
	return mesh()
