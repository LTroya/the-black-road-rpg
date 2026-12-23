extends "../terrain_bake.gd"
## Authoring tool. Run from the repository root with
## godot --headless --path client-godot --script ../assets/terrain/ashen_road/bake.gd
## The game ships the resulting resources. No authoring code runs on a zone change.

const Cart = preload("../cart.gd")
const Landmarks = preload("landmarks.gd")
const Grove = preload("grove.gd")
const Rim = preload("rim.gd")
const Verge = preload("verge.gd")
const Sprouts = preload("undergrowth.gd")
const Relics = preload("relics.gd")
const Paving = preload("paving.gd")
const Field = preload("field.gd")
const DEST := "res://assets/terrain/ashen_road/"


func _initialize() -> void:
	var zone := read_zone("ashen_road")
	if zone.is_empty():
		quit(1)
		return
	var field := Field.new(zone)
	var result := field.paint(DEST)
	if result == OK:
		result = landscape(field)
	if result == OK:
		result = props()
	if result != OK:
		printerr("Cannot bake terrain: ", error_string(result))
	quit(result)


func landscape(field: Field) -> Error:
	var parent := Node3D.new()
	parent.name = "GeneratedProps"
	var limit := field.boss.y - 9.04
	var start := -field.half_extent - 0.25
	var i := 0
	while start < limit:
		var end := minf(limit, start + 12.5)
		add_mesh(parent, "Causeway%d" % i, Paving.new(312 + i).road(start, end))
		start = end
		i += 1
	var altar := Vector3(field.boss.x, 0.0, field.boss.y)
	add_mesh(parent, "ChoirFloor", Paving.new(42).choir(), altar)
	add_mesh(parent, "Mycelium", Paving.new(96).mycelium(field.choir_stones), altar)
	Verge.new(field).bake(parent)
	rim(parent, field.half_extent)
	parent.set_meta("half_extent", field.half_extent)
	return write_scene(parent, DEST)


func props() -> Error:
	var library := MeshLibrary.new()
	add_prop(library, "dais", Vector2(3.5, 3.5), Relics.new(41).dais())
	add_prop(library, "crystal", Vector2(1, 1), Relics.new(14).crystal())
	add_prop(library, "watchfire", Vector2(1.2, 1.2), Relics.new(120).fire())
	add_prop(library, "road_banner", Vector2(0.85, 0.85), Relics.new(121).banner())
	add_prop(library, "bell", Vector2(2.8, 2.8), Relics.new(122).bell())
	add_prop(library, "waystone", Vector2(0.6, 0.44), Relics.new(123).waystone())
	add_prop(library, "cart", Vector2(3.8, 1.9), Cart.new(260).cart(true))
	add_prop(library, "kiln", Vector2(3.7, 3.7), Landmarks.new(261).kiln())
	add_prop(library, "crown", Vector2(3.5, 3.5), Landmarks.new(262).crown())
	add_prop(library, "ribs", Vector2(7.4, 2.1), Landmarks.new(263).ribs())
	add_prop(library, "spire", Vector2(3.5, 3.5), Landmarks.new(264).spire())
	for i in 3:
		add_prop(library, "meadow", Vector2(2, 2), Sprouts.new(175 + i).collar(false))
		add_prop(library, "blight", Vector2(2, 2), Sprouts.new(115 + i).collar(true))
		add_prop(library, "ruined_wall", Vector2(4.0, 0.92), Relics.new(841 + i).wall())
		add_prop(library, "inkcap", Vector2(2, 2), Grove.new(612 + i).colony())
		add_prop(library, "dead_tree", Vector2(1, 1), Grove.new(325 + i).tree())
		add_prop(library, "boulder", Vector2(2, 2), Grove.new(115 + i).boulder())
		add_prop(library, "standing_stone", Vector2(0.9, 0.7), Grove.new(915 + i).ward())
	return ResourceSaver.save(library, DEST + "relics.res", ResourceSaver.FLAG_COMPRESS)


func rim(parent: Node3D, half_extent: float) -> void:
	var cliffs := []
	var lips := []
	for i in 3:
		cliffs.append(Rim.new(614 + i).bank(false, false))
		lips.append(Rim.new(311 + i).bank(true, false))
	var opening := Rim.new(87).bank(false, true)
	for side in 4:
		var angle := side * PI / 2
		var n := ceili((half_extent - 6.0) / 12.0)
		for i in range(-n, n + 1):
			var location := Vector3(i * 12.0, 0, half_extent + 0.17).rotated(Vector3.UP, angle)
			var mesh: Mesh = (lips if side == 0 else cliffs)[posmod(i + side, 3)]
			if side == 2 and i == 0:
				mesh = opening
			add_mesh(parent, "Ridge_%d_%d" % [side, i], mesh, location, true)
			(parent.get_child(-1) as Node3D).rotation.y = angle
	add_mesh(parent, "BrokenGate", Rim.new(93).gate(), Vector3(0, 0, -half_extent - 2.28), true)
