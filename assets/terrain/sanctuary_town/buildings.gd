extends "town_kit.gd"
## Houses, civic buildings and guard towers share mortared foundations, lantern windows,
## eaves and slate courses. Keep doorways on the local +Z face and drive yaw from the zone.


func roof(p: Vector3, w: float, d: float, rise: float, shade: Color,
		rows := 7, curled := true) -> void:
	var frame := pose
	var columns := maxi(4, roundi(w * 3.3))
	for side in 2:
		pose = frame
		place(p, PI * side)
		# The eaves lift slightly at either end. Offset joints on alternate courses.
		quad(Vector3(-w, rise, 0), Vector3(w, rise, 0), Vector3(w, 0, d), Vector3(-w, 0, d), INK, BEAM)
		timber(Vector3(0, -0.186, d - 0.135), Vector3(w * 2 + 0.12, 0.27, 0.29), OAK)
		timber(Vector3(0, -0.08, d + 0.015), Vector3(w * 2 + 0.19, 0.085, 0.059), GILT)
		for i in rows:
			var start := i / float(rows)
			var end := (i + 1.1) / float(rows)
			var shift := 0.5 if i % 2 else 0.0
			for j in (columns + i % 2):
				var x := w * (2 * maxf(0.0, (j - shift) / columns) - 1)
				var x2 := w * (2 * minf(1.0, (j + 1 - shift) / columns) - 1)
				var y1 := 0.052 + (1 - start) * rise
				var y2 := 0.119 + (1 - end) * rise
				var a := Vector3(x, y1, d * start)
				var b := Vector3(x2, y1, d * start)
				var c := Vector3(x2, y2, d * end)
				var f := Vector3(x, y2, d * end)
				var lift := 0.14 if curled else 0.0
				var bow := lift * pow(absf(x / w), 5.0)
				var bow2 := lift * pow(absf(x2 / w), 5.0)
				a.y += bow
				f.y += bow
				b.y += bow2
				c.y += bow2
				var tile := shade * rand(0.87, 1.135)
				var tip := f.lerp(c, rand(0.39, 0.59)) + Vector3(0, -0.026, rand(0.042, 0.107))
				quad(a, b, c, f, tile * 0.74, tile * 1.17)
				triangle(f, c, tip, tile * 1.14, tile * 1.21)
				var drop := Vector3.DOWN * 0.07
				quad(f, tip, tip + drop, f + drop, tile * 0.9, tile * 0.47)
				quad(tip, c, c + drop, tip + drop, tile * 0.86, tile * 0.51)
		for x in [-w, w]:
			spar(Vector3(x, rise + 0.17, 0), Vector3(x, 0.16, d + 0.06), 0.13, OAK)
			spar(Vector3(x, rise + 0.23, 0), Vector3(x, 0.23, d + 0.09), 0.048, GOLD)
	pose = frame
	var ridge := p + Vector3.UP * (rise + 0.1)
	spar(ridge - Vector3.RIGHT * (w + 0.12), ridge + Vector3.RIGHT * (w + 0.12), 0.19, shade * 0.84)
	for x in [-w, w, 0.0]:
		spar(ridge + Vector3.RIGHT * (x - 0.12), ridge + Vector3.RIGHT * (x + 0.12), 0.23, GILT)
		if curled and x != 0.0:
			var at: Vector3 = ridge + Vector3.RIGHT * x
			stem([at, at + Vector3(signf(x) * 0.27, 0.11, 0), at + Vector3(signf(x) * 0.43, 0.46, 0)],
					[0.19, 0.15, 0.023], [BRONZE, GILT, GOLD], 6)


func gable(p: Vector3, w: float, h: float, ink: Color, trim: bool) -> void:
	var l := p + Vector3.LEFT * w
	var r := p + Vector3.RIGHT * w
	var peak := p + Vector3.UP * h
	triangle(l, peak, r, ink * 0.69, ink)
	spar(l, peak, 0.14, OAK)
	spar(r, peak, 0.14, OAK)
	spar(l, r, 0.16, BEAM)
	if trim:
		for k in range(-2, 3):
			var bottom := p + Vector3.RIGHT * (w * k / 3.0)
			spar(bottom, bottom + Vector3.UP * h * (1 - absf(k) / 3.0), 0.087, OAK)


func chimney(p: Vector3, height: float, hot := false) -> void:
	block(p, Vector3(1.17, height, 1.04), PIER, 0.085)
	for i in ceili(height * 1.9):
		var y := i / 1.9
		if i % 2:
			timber(p + Vector3(0, y, 0), Vector3(1.26, 0.16, 1.14), BRONZE)
		for j in 2:
			timber(p + Vector3((j - 0.5) * 0.57, y, 0.53), Vector3(0.52, 0.45, 0.085), pick(ASHLAR))
	var top := p + Vector3.UP * height
	block(top, Vector3(1.42, 0.2, 1.33), STONE)
	block(top + Vector3.UP * 0.19, Vector3(1.27, 0.29, 1.18), COPPER)
	timber(top + Vector3.UP * 0.48, Vector3(0.91, 0.018, 0.84), VERMILION if hot else INK, GLOW if hot else Vector2.ZERO)
	if hot:
		for i in 19:
			var a := rand(0, TAU)
			var spark := top + radial(a, rand(0.05, 0.49), rand(0.62, 2.27))
			stem([spark, spark + Vector3(0.041, 0.12, 0.021)], [0.026, 0.011], [GOLD, COPPER], 4, Vector2(1.62, -1))


func house(kind: String, w: float, d: float, h: float, tiles: Color) -> ArrayMesh:
	var hall := kind == "hall"
	var vault := kind == "vault"
	var inn := kind == "inn"
	var frame := pose
	var rise := d * (0.89 if hall else 0.78)
	var walls := STONE if vault else PLASTER
	block(Vector3(0, -0.1, 0), Vector3(w * 2, 0.96, d * 2), PIER)
	block(Vector3.UP * 0.82, Vector3(w * 2 - 0.32, h - 0.79, d * 2 - 0.32), walls)
	for side in 4:
		pose = frame
		place(Vector3.ZERO, side * PI / 2)
		var width := w if side % 2 == 0 else d
		var depth := d if side % 2 == 0 else w
		var count := ceili(width * 1.93)
		for i in count:
			var x := width * ((2 * i + 1) / float(count) - 1)
			timber(Vector3(x, 0.25, depth), Vector3(width * 2 / count - 0.021, 0.49, 0.12), pick(ASHLAR))
		block(Vector3(0, 0.81, depth - 0.04), Vector3(width * 2 + 0.18, 0.18, 0.26), STONE, 0.037)
		for x in [-width + 0.14, width - 0.14]:
			block(Vector3(x, 0.92, depth - 0.142), Vector3(0.34, h - 0.94, 0.34), PIER if vault else OAK)
			timber(Vector3(x, h - 0.61, depth - 0.12), Vector3(0.4, 0.16, 0.4), GILT)
			if vault:
				for j in 5:
					timber(Vector3(x, 1 + j * 0.51, depth - 0.11), Vector3(0.48, 0.27, 0.45), STONE)
		for y in [h - 0.21, 2.71]:
			timber(Vector3(0, y, depth - 0.07), Vector3(width * 2 + 0.21, 0.19, 0.23), PIER if vault else BEAM)
		for x in [-width * 0.66, width * 0.66]:
			window(Vector3(x, 1.21, depth - 0.081), 0.35, 0.85)
			if h > 4.15:
				window(Vector3(x, 3.04, depth - 0.081), 0.34, 0.56)
		if side % 2 == 1:
			gable(Vector3(0, h - 0.09, depth - 0.12), width, rise, walls, true)
		elif side == 0:
			door(depth, vault)
		else:
			spar(Vector3(-width + 0.2, 0.85, depth - 0.1), Vector3(width - 0.2, h, depth - 0.1), 0.12, OAK)
	pose = frame
	roof(Vector3.UP * h, w + 0.33, d + 0.37, rise, tiles, 7)
	chimney(Vector3(w * 0.63, h - 0.14, -d * 0.39), rise + 0.58)
	# A projecting attic faces the square, breaking the silhouette of the long roof.
	var bay := 1.48 if hall or inn else 1.12
	var lintel := h - 0.61
	var peak := 2.22 if hall else 1.6
	block(Vector3(0, 2.99, d - 0.39), Vector3(bay * 2, lintel - 2.87, 1.43), walls)
	gable(Vector3(0, lintel, d + 0.297), bay, peak, walls, true)
	place(Vector3(0, lintel, d - 0.64), PI / 2)
	roof(Vector3.ZERO, 1.24, bay + 0.14, peak, tiles, 4)
	pose = frame
	rosette(Vector3(0, lintel + 0.39, d + 0.47), 0.66 if hall else 0.43, GLOW if hall else Vector2.ZERO)
	if hall:
		tower(Vector3(-2.42, 0, -0.67), 1.37, 7.32)
		for x in [-1.5, 1.5]:
			pennant(Vector3(x, 3.82, d + 0.47), 0.71, 2.65, TEAL)
	elif inn:
		pennant(Vector3(2.85, 4.17, d + 0.46), 1.07, 2.48, VERMILION)
		for i in 13:
			timber(Vector3((i - 6) * 0.45, 2.78, d + 0.49), Vector3(0.096, 0.73, 0.09), BEAM)
		block(Vector3(0, 2.68, d), Vector3(5.85, 0.15, 1.27), OAK)
		timber(Vector3(0, 3.47, d + 0.49), Vector3(5.83, 0.12, 0.16), GILT)
	elif vault:
		for x in [-2.25, 2.25]:
			turn(Vector3(x, 0, d + 0.24), [Vector2(0.32, 0), Vector2(0.28, 0.5), Vector2(0.24, 0.93)],
					[BEAM, OAK, GILT], 7)
			turn(Vector3(x, 0.93, d + 0.24), [Vector2(0.38, 0), Vector2(0.27, 0.19)],
					[GILT, GOLD], 8)
	return mesh()


func door(depth: float, vault: bool) -> void:
	var step := Vector3(0, 0.13, depth + 0.1)
	block(step - Vector3.UP * 0.17, Vector3(2.74, 0.19, 0.64), PIER)
	block(step, Vector3(2.43, 0.15, 0.49), STONE)
	arch(step + Vector3.UP * 0.15, 0.93, 1.6, DARK, 0.22)
	for i in 10:
		var x := (i - 4.5) * 0.176
		var h := 1.52 + sqrt(0.85 - x * x)
		timber(step + Vector3(x, 0.15, 0.038), Vector3(0.163, h, 0.064), SLATE if vault else pick(WOOD))
	for s in [-1, 1]:
		for y in [0.42, 1.74]:
			timber(step + Vector3(s * 0.45, y, 0.091), Vector3(0.83, 0.118, 0.093), GILT if vault else INK)
		turn(step + Vector3(s * 0.14, 1.06, 0.16), [Vector2(0.08, 0), Vector2(0.09, 0.13)], [BRONZE, GOLD], 6)
	if vault:
		rosette(step + Vector3(0, 1.25, 0.19), 0.52)


func tower(p: Vector3, r: float, h: float) -> void:
	var frame := pose
	place(p)
	var pivot := pose
	block(Vector3.ZERO, Vector3(r * 2, h, r * 2), PIER)
	for i in 4:
		pose = pivot
		place(Vector3.ZERO, i * PI / 2)
		for x in [-r + 0.17, r - 0.17]:
			timber(Vector3(x, 0, r - 0.05), Vector3(0.34, h + 1.43, 0.32), STONE)
			for j in ceili(h / 0.94):
				timber(Vector3(x, j * 0.94, r - 0.04), Vector3(0.47, 0.41, 0.38), pick(ASHLAR))
		arch(Vector3(0, h * 0.59, r + 0.016), 0.215, 0.72, LAMP, 0.083, GLOW)
		timber(Vector3(0, h - 0.66, r), Vector3(r * 2.32, 0.21, 0.36), BEAM)
		arch(Vector3(0, h + 0.027, r - 0.05), 0.5, 0.68, LAMP, 0.11, LIT)
		timber(Vector3(0, h, r), Vector3(0.071, 1.22, 0.087), OAK)
	pose = pivot
	block(Vector3.UP * (h - 0.27), Vector3(2.22 * r, 0.24, 2.22 * r), GILT)
	timber(Vector3.UP * (h - 0.03), Vector3(2.0 * r - 0.26, 1.44, 2.0 * r - 0.26), OAK)
	turret(Vector3.UP * (h + 1.25), r * 1.81, r * 2.67)
	pose = frame
