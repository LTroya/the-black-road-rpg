class_name ZoneMap
extends Control
## Top-down map of the current zone: the corner minimap and the full map (M).
##
## Draws only what the server already sent: `Welcome.obstacles` (the exact scenery the server
## collides against), the waypoint stone and its destinations, Titan altars, and live entities
## from snapshots. Screen right is world +X and screen down is world +Z, matching the camera.

const HALF_EXTENT := 40.0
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
var obstacles: Array = []
var waypoint: Dictionary = {}
var altars: Array = []
## `{pos: Vector3, kind: String, facing: float, name: String}` per entity
## (kind: hero / ally / monster / elite / boss / dummy).
var markers: Array = []


func _ready() -> void:
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	resized.connect(queue_redraw)


func set_zone(title: String, obstacle_list: Array, waypoint_view: Dictionary, altar_list: Array) -> void:
	zone_title = title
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
	var s := r.size.x / (HALF_EXTENT * 2.0)
	return r.position + Vector2((world.x + HALF_EXTENT) * s, (world.z + HALF_EXTENT) * s)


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
	var s := r.size.x / (HALF_EXTENT * 2.0)
	draw_rect(r, GROUND)
	draw_rect(r, BORDER, false, 1.5)

	for o in obstacles:
		_draw_obstacle(o, s)
	if not waypoint.is_empty():
		var wp := to_map(waypoint.get("pos", Vector3.ZERO))
		var k := maxf(4.0, 0.9 * s)
		draw_colored_polygon(PackedVector2Array([wp + Vector2(0, -k), wp + Vector2(k, 0), wp + Vector2(0, k), wp + Vector2(-k, 0)]), WAYPOINT)
	for a in altars:
		var ap := to_map(a.get("pos", Vector3.ZERO))
		draw_arc(ap, maxf(4.0, 0.8 * s), 0.0, TAU, 16, ALTAR, 2.0)

	for m in markers:
		_draw_marker(m, s)

	if detailed:
		_draw_details(r, s)


func _draw_obstacle(o: Dictionary, s: float) -> void:
	var p: Vector3 = o.get("pos", Vector3.ZERO)
	if str(o.get("shape", "circle")) == "rect":
		var hx := float(o.get("half_x", 0.5))
		var hz := float(o.get("half_z", 0.5))
		var a := deg_to_rad(float(o.get("rotation_deg", 0.0)))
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
	var unit := clampf(s, 1.5, 6.0)
	match str(m.get("kind", "monster")):
		"hero":
			var f := float(m.get("facing", 0.0))
			var fwd := Vector2(sin(f), cos(f))
			var side := Vector2(fwd.y, -fwd.x)
			var k := unit * 2.4
			draw_colored_polygon(PackedVector2Array([p + fwd * k, p - fwd * k * 0.6 + side * k * 0.7, p - fwd * k * 0.6 - side * k * 0.7]), HERO)
		"ally":
			draw_circle(p, unit * 1.3, ALLY)
		"dummy":
			draw_circle(p, unit * 1.0, DUMMY)
		"elite":
			draw_circle(p, unit * 1.4, ELITE)
		"boss":
			draw_circle(p, unit * 2.2, BOSS)
			draw_arc(p, unit * 3.2, 0.0, TAU, 20, BOSS, 1.5)
		_:
			draw_circle(p, unit * 0.9, MONSTER)


func _draw_details(r: Rect2, s: float) -> void:
	var font := get_theme_default_font()
	draw_string(font, Vector2(r.position.x, 24.0), zone_title, HORIZONTAL_ALIGNMENT_LEFT, -1, 18, Color(1.0, 0.86, 0.55))
	# Name the waypoint and the bosses on the map itself.
	if not waypoint.is_empty():
		var wp := to_map(waypoint.get("pos", Vector3.ZERO))
		draw_string(font, wp + Vector2(8, 4), "Waypoint (T)", HORIZONTAL_ALIGNMENT_LEFT, -1, 12, WAYPOINT)
	for m in markers:
		if str(m.get("kind", "")) == "boss":
			draw_string(font, to_map(m.get("pos", Vector3.ZERO)) + Vector2(10, -8), str(m.get("name", "Boss")), HORIZONTAL_ALIGNMENT_LEFT, -1, 12, BOSS)
	for a in altars:
		draw_string(font, to_map(a.get("pos", Vector3.ZERO)) + Vector2(8, 4), "Altar (G)", HORIZONTAL_ALIGNMENT_LEFT, -1, 12, ALTAR)

	var x := r.end.x + 16.0
	var y := r.position.y + 6.0
	var legend := [
		[HERO, "You"], [ALLY, "Party"], [MONSTER, "Monster"], [ELITE, "Elite"],
		[BOSS, "Boss"], [WAYPOINT, "Waypoint stone"], [ALTAR, "Titan altar"], [SCENERY, "Scenery"],
	]
	for row in legend:
		draw_circle(Vector2(x + 6.0, y + 6.0), 5.0, row[0])
		draw_string(font, Vector2(x + 18.0, y + 11.0), row[1], HORIZONTAL_ALIGNMENT_LEFT, -1, 13, Color(0.9, 0.88, 0.82))
		y += 20.0

	y += 14.0
	draw_string(font, Vector2(x, y), "Other zones", HORIZONTAL_ALIGNMENT_LEFT, -1, 15, Color(1.0, 0.86, 0.55))
	y += 18.0
	if waypoint.is_empty():
		draw_string(font, Vector2(x, y), "No waypoint stone here.", HORIZONTAL_ALIGNMENT_LEFT, 230, 12, Color(0.8, 0.78, 0.72))
		return
	for line in ["Walk to the waypoint stone", "and press T to travel to:"]:
		draw_string(font, Vector2(x, y), line, HORIZONTAL_ALIGNMENT_LEFT, 230, 12, Color(0.8, 0.78, 0.72))
		y += 16.0
	for line in destination_lines(waypoint):
		y += 2.0
		draw_string(font, Vector2(x, y), "- " + line, HORIZONTAL_ALIGNMENT_LEFT, 240, 12, WAYPOINT)
		y += 16.0
	var monsters := 0
	for m in markers:
		if str(m.get("kind", "")) in ["monster", "elite", "boss"]:
			monsters += 1
	y += 12.0
	draw_string(font, Vector2(x, y), "%d monsters alive here" % monsters, HORIZONTAL_ALIGNMENT_LEFT, 240, 12, MONSTER)
	y += 22.0
	draw_string(font, Vector2(x, y), "M close  -  A + click: attack-move", HORIZONTAL_ALIGNMENT_LEFT, 240, 11, Color(0.7, 0.68, 0.62))
