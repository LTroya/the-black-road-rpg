class_name ZoneMap
extends Control
## Top-down map of the current zone: the corner minimap and the full map (M).
##
## Draws an optional terrain chart under `Welcome.obstacles` (the exact scenery the server
## collides against), the waypoint stone and its destinations, Titan altars, and live entities
## from snapshots. Screen right is world +X and screen down is world +Z, matching the camera.

signal walk_requested(destination: Vector3)

const GOLD := Color("f6cf83")
const RAISED := Color("392e28")
const PAPER := Color("e1dcd0")
const MUTED := Color("b2ab9b")
const OUTLINE := Color("19151a")
const BACKGROUND := Color(0.07, 0.065, 0.06, 0.82)
const GROUND := Color(0.24, 0.21, 0.17, 0.9)
const SCENERY := Color(0.47, 0.44, 0.40, 0.95)
const BORDER := Color(0.62, 0.52, 0.32, 0.9)
const HERO := Color(1.0, 1.0, 1.0)
const ALLY := Color(0.35, 0.95, 0.45)
const MONSTER := Color(0.95, 0.27, 0.22)
const ELITE := Color(1.0, 0.62, 0.18)
const BOSS := Color(1.0, 0.25, 0.45)
const DUMMY := Color(0.75, 0.75, 0.75)
const WAYPOINT := Color(0.35, 0.85, 1.0)
const ALTAR := Color(0.78, 0.48, 1.0)

## Full map: legend, labels and where the waypoint leads. Minimap: dots only.
@export var detailed: bool = false

var zone_title: String = ""
var half_extent := 40.0
var sites: Array = []
var chart: Texture2D
var _hover := -1
var obstacles: Array = []
var waypoint: Dictionary = {}
var altars: Array = []
## `{pos: Vector3, kind: String, facing: float, name: String}` per entity
## (kind: hero / ally / monster / elite / boss / dummy).
var markers: Array = []


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_STOP if detailed else Control.MOUSE_FILTER_IGNORE
	mouse_exited.connect(_hover_site.bind(-1))
	resized.connect(queue_redraw)


func set_zone(title: String, obstacle_list: Array, waypoint_view: Dictionary, altar_list: Array,
		terrain: Texture2D = null, limit := 40.0, services: Array = []) -> void:
	if sites != services:
		_hover = -1
	zone_title = title
	half_extent = maxf(limit, 1.0)
	sites = services
	chart = terrain
	obstacles = obstacle_list
	waypoint = waypoint_view
	altars = altar_list
	queue_redraw()


func set_markers(list: Array) -> void:
	markers = list
	queue_redraw()


## Marker kind for an entity, from what the client already knows about it.
static func marker_kind(role: int, rank: String, is_local: bool) -> String:
	if is_local:
		return "hero"
	match role:
		WorldEntity.VisualRole.ALLY, WorldEntity.VisualRole.LOCAL_PLAYER:
			return "ally"
		WorldEntity.VisualRole.DUMMY:
			return "dummy"
	match rank:
		"boss":
			return "boss"
		"elite":
			return "elite"
	return "monster"


## Where the waypoint leads, one line per destination (shown on the full map).
static func destination_lines(view: Dictionary) -> Array[String]:
	var out: Array[String] = []
	for d in view.get("destinations", []):
		var route := "road" if str(d.get("route", "")) == "road" else "waypoint"
		out.append("%s  (lv %d-%d, %s)" % [
			str(d.get("display_name", d.get("zone_id", "?"))),
			int(d.get("recommended_level_min", 1)),
			int(d.get("recommended_level_max", 1)),
			route,
		])
	return out


## Map-space point (pixels inside this control) for a world position.
func to_map(world: Vector3) -> Vector2:
	var r := _map_rect()
	var s := r.size.x / (half_extent * 2.0)
	return r.position + Vector2((world.x + half_extent) * s, (world.z + half_extent) * s)


func to_world(cursor: Vector2) -> Vector3:
	var rect := _map_rect()
	var p := (cursor - rect.get_center()) * (half_extent * 2.0 / rect.size.x)
	return Vector3(p.x, 0.0, p.y)


func _site_row(index: int) -> Rect2:
	var rect := _map_rect()
	return Rect2(rect.end.x + 15.0, rect.position.y + 79.0 + index * 34.0, 245.0, 31.0)


func _hover_site(index: int) -> void:
	if index != _hover:
		_hover = index
		queue_redraw()


func _gui_input(event: InputEvent) -> void:
	if not detailed or not event is InputEventMouse:
		return
	var p: Vector2 = event.position
	var on_map := _map_rect().has_point(p)
	var nearest := -1
	for i in sites.size():
		if _site_row(i).has_point(p) or to_map(sites[i].pos).distance_to(p) < 13.0:
			nearest = i
			break
	_hover_site(nearest)
	mouse_default_cursor_shape = Control.CURSOR_POINTING_HAND if on_map or nearest >= 0 else Control.CURSOR_ARROW
	if event is InputEventMouseButton and event.pressed and event.button_index in [MOUSE_BUTTON_LEFT, MOUSE_BUTTON_RIGHT]:
		accept_event()
		if nearest >= 0:
			var stop: Vector3 = sites[nearest].pos
			# The yard marker is the target itself. Stand on its plaza side
			# so the two silhouettes and their nameplates stay separate.
			if sites[nearest].service == "training":
				stop = stop.move_toward(Vector3.ZERO, 2.1)
			walk_requested.emit(stop)
		elif on_map:
			if not waypoint.is_empty() and to_map(waypoint.pos).distance_to(p) < 9.0:
				walk_requested.emit(waypoint.pos)
			else:
				walk_requested.emit(to_world(p))


func _map_rect() -> Rect2:
	var pad := 6.0
	var side := minf(size.x, size.y) - pad * 2.0
	if detailed:
		side = minf(size.x - 260.0, size.y - 40.0)
		return Rect2(Vector2(pad + 4.0, 34.0), Vector2(side, side))
	return Rect2(Vector2((size.x - side) * 0.5, pad), Vector2(side, side))


func _draw() -> void:
	draw_rect(Rect2(Vector2.ZERO, size), BACKGROUND)
	var r := _map_rect()
	var s := r.size.x / (half_extent * 2.0)
	draw_rect(r, GROUND)
	if chart != null:
		draw_texture_rect(chart, r, false)
	draw_rect(r, BORDER, false, 1.5)

	# The corner chart concentrates on actors. Keep precise collision footprints on M.
	if detailed or chart == null:
		for o in obstacles:
			_draw_obstacle(o, s)
	if not waypoint.is_empty():
		var wp := to_map(waypoint.get("pos", Vector3.ZERO))
		var k := maxf(4.0, 0.9 * s)
		draw_colored_polygon(PackedVector2Array([wp + Vector2(0, -k), wp + Vector2(k, 0), wp + Vector2(0, k), wp + Vector2(-k, 0)]), WAYPOINT)
	for a in altars:
		var ap := to_map(a.get("pos", Vector3.ZERO))
		draw_arc(ap, maxf(4.0, 0.8 * s), 0.0, TAU, 16, ALTAR, 2.0)

	if detailed:
		_draw_details(r, s)
	# Draw the party above terrain and labels, including when standing on a waypoint.
	for m in markers:
		if m.get("kind") != "hero":
			_draw_marker(m, s)
	for i in sites.size():
		_draw_site(to_map(sites[i].pos), i, detailed)
	for m in markers:
		if m.get("kind") == "hero":
			_draw_marker(m, s)


func _draw_obstacle(o: Dictionary, s: float) -> void:
	var p: Vector3 = o.get("pos", Vector3.ZERO)
	if str(o.get("shape", "circle")) == "rect":
		var hx := float(o.get("half_x", 0.5))
		var hz := float(o.get("half_z", 0.5))
		var a := float(o.get("rotation", 0.0))
		var c := cos(a)
		var sn := sin(a)
		var pts := PackedVector2Array()
		for corner in [Vector2(-hx, -hz), Vector2(hx, -hz), Vector2(hx, hz), Vector2(-hx, hz)]:
			var wx: float = p.x + corner.x * c + corner.y * sn
			var wz: float = p.z - corner.x * sn + corner.y * c
			pts.append(to_map(Vector3(wx, 0.0, wz)))
		draw_colored_polygon(pts, SCENERY)
	else:
		draw_circle(to_map(p), maxf(1.0, float(o.get("radius", 0.5)) * s), SCENERY)


func _draw_marker(m: Dictionary, s: float) -> void:
	var p := to_map(m.get("pos", Vector3.ZERO))
	var unit := clampf(s, 1.5, 5.0 if detailed else 2.7)
	match str(m.get("kind", "monster")):
		"hero":
			var f := float(m.get("facing", 0.0))
			var fwd := Vector2(sin(f), cos(f))
			var side := Vector2(fwd.y, -fwd.x)
			var k := maxf(5.0, unit * 2.4)
			draw_circle(p, k, Color(0.03, 0.025, 0.02, 0.66))
			draw_colored_polygon(PackedVector2Array([p + fwd * k, p - fwd * k * 0.6 + side * k * 0.7, p - fwd * k * 0.6 - side * k * 0.7]), HERO)
		"ally":
			draw_circle(p, unit * 1.3, ALLY)
		"dummy":
			draw_circle(p, unit * 1.0, DUMMY)
		"elite":
			draw_circle(p, maxf(unit * 1.65, 2.8), OUTLINE)
			draw_circle(p, maxf(unit * 1.4, 2.2), ELITE)
		"boss":
			draw_circle(p, unit * 2.2, BOSS)
			draw_arc(p, unit * 3.2, 0.0, TAU, 20, BOSS, 1.5)
		_:
			draw_circle(p, unit * 0.9, MONSTER)


func _map_label(font: Font, at: Vector2, label: String, color: Color, gap: float) -> void:
	var rect := _map_rect()
	var width := font.get_string_size(label, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x
	# Label outward from the centre so the entrance stays clear. Flip near an edge.
	var left := at.x < rect.get_center().x
	if at.x - width - gap < rect.position.x or at.x + width + gap > rect.end.x:
		left = at.x > rect.get_center().x
	var pos := at + Vector2(-width - gap if left else gap, 4)
	draw_string_outline(font, pos, label, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, 4, Color("201b19"))
	draw_string(font, pos, label, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, color)


func _draw_site(p: Vector2, index: int, numbered: bool) -> void:
	var hovered := _hover == index
	var radius := (11.5 if hovered else 9.0) if numbered else 3.3
	draw_circle(p, radius + 2, OUTLINE)
	draw_circle(p, radius, Color.WHITE if hovered else GOLD)
	if numbered:
		draw_string(get_theme_default_font(), p + Vector2(-10, 4.7), str(index + 1),
				HORIZONTAL_ALIGNMENT_CENTER, 20, 13, OUTLINE)


func _line(at: Vector2, label: String, color: Color, font_size := 14, width := 245.0) -> void:
	draw_string(get_theme_default_font(), at, label, HORIZONTAL_ALIGNMENT_LEFT, width, font_size, color)


func _draw_details(r: Rect2, s: float) -> void:
	var font := get_theme_default_font()
	_line(Vector2(r.position.x, 24), zone_title, GOLD, 18, 400)
	_line(Vector2(r.end.x - 110, 23), "%d × %d m" % [half_extent * 2, half_extent * 2], MUTED, 13)
	if not waypoint.is_empty():
		_map_label(font, to_map(waypoint.pos), "Waypoint (T)", WAYPOINT, maxf(9.0, s * 1.5))
	var enemies := 0
	for m in markers:
		if m.kind in ["monster", "elite", "boss"]:
			enemies += 1
		if m.kind == "boss":
			var name_text := str(m.get("name", "Boss"))
			var at := to_map(m.pos)
			var width := font.get_string_size(name_text, HORIZONTAL_ALIGNMENT_LEFT, -1, 13).x
			at.x = clampf(at.x - width / 2.0, r.position.x + 2, r.end.x - width - 2)
			at.y += 32.0 if at.y < r.position.y + 38.0 else -18.0
			draw_string_outline(font, at, name_text, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, 4, OUTLINE)
			draw_string(font, at, name_text, HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color("ff9da6"))
	for a in altars:
		_map_label(font, to_map(a.pos), "Altar (G)", ALTAR, maxf(9.0, s * 1.5))

	var x := r.end.x + 21.0
	_line(Vector2(x, 54), "Click the map to walk", GOLD, 17)
	_line(Vector2(x, 76), "M  Close map       S  Stop moving", MUTED, 13)
	var y := 108.0
	if not sites.is_empty():
		for i in sites.size():
			var row := _site_row(i)
			draw_rect(row, RAISED.lightened(0.13) if _hover == i else RAISED)
			_draw_site(row.position + Vector2(17, 15), i, true)
			_line(row.position + Vector2(36, 20), sites[i].display_name, PAPER)
			y = row.end.y + 24
		_line(Vector2(x, y), "Press F when you reach a stop.", GOLD, 13)
		y += 30
	else:
		var legend := [[HERO, "You"], [ALLY, "Party"], [MONSTER, "Monster"], [ELITE, "Elite"],
				[BOSS, "Boss"], [WAYPOINT, "Waypoint"], [SCENERY, "Scenery"]]
		if not altars.is_empty():
			legend.append([ALTAR, "Titan altar"])
		for i in legend.size():
			var at := Vector2(x + (i % 2) * 118, y + floori(i / 2.0) * 28)
			draw_circle(at + Vector2(6, -4), 4.5, legend[i][0])
			_line(at + Vector2(19, 0), legend[i][1], PAPER)
		y += 122
		_line(Vector2(x, y), "%d enemies alive" % enemies, PAPER)
		y += 34
	if not waypoint.is_empty():
		_line(Vector2(x, y), "Travel  [T]", WAYPOINT, 16)
		y += 22
		_line(Vector2(x, y), "Walk to the blue waypoint to leave.", MUTED, 13)
		for line in destination_lines(waypoint):
			y += 21
			_line(Vector2(x, y), line, PAPER, 12)
