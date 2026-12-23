extends "../terrain_bake.gd"
## Run with godot --headless --path client-godot --script ../assets/terrain/sanctuary_town/bake.gd

const Buildings = preload("buildings.gd")
const Cart = preload("../cart.gd")
const Field = preload("field.gd")
const Garden = preload("garden.gd")
const Paving = preload("paving.gd")
const Ramparts = preload("ramparts.gd")
const Relics = preload("../ashen_road/relics.gd")
const Square = preload("square.gd")
const Trades = preload("trades.gd")
const DEST := "res://assets/terrain/sanctuary_town/"


func _initialize() -> void:
	var zone := read_zone("sanctuary_town")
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
		printerr("Could not bake Sanctuary: ", error_string(result))
	quit(result)


func landscape(field: Field) -> Error:
	var parent := Node3D.new()
	parent.name = "GeneratedProps"
	parent.set_meta("half_extent", field.half_extent)
	add_mesh(parent, "LanternCourt", Paving.new(111).sunburst())
	add_mesh(parent, "TrainingRing", Paving.new(149).training(), Vector3(field.yard.x, 0, field.yard.y))
	add_mesh(parent, "Causeway", Paving.new(108).gate_road(field.half_extent))
	for ix in 4:
		for iz in 4:
			var garden := Garden.new(634 + ix * 4 + iz)
			var corner := Vector2(ix - 2, iz - 2) * 12.0
			add_mesh(parent, "Flowers%d%d" % [ix, iz], garden.scatter(field, corner))
	var shore := Ramparts.new(501).shore()
	var gates := [Ramparts.new(510).gate(false), Ramparts.new(511).gate(true)]
	var walls := [Ramparts.new(512).stretch(false), Ramparts.new(513).stretch(true)]
	var keeps := [Ramparts.new(514).keep(false), Ramparts.new(515).keep(true)]
	var edge := field.half_extent + 1.09
	for side in 4:
		var angle := side * PI * 0.5
		var low := int(side == 2)
		add_mesh(parent, "Gate%d" % side, gates[low], Vector3(0, 0, -edge).rotated(Vector3.UP, angle), true)
		parent.get_child(-1).rotation.y = angle
		for i in [-2, -1, 1, 2]:
			var p := Vector3(i * (edge - 5) * 0.5, 0, -edge).rotated(Vector3.UP, angle)
			add_mesh(parent, "Rampart%d_%d" % [side, i], walls[low], p, true)
			parent.get_child(-1).rotation.y = angle
		var corner := Vector3(edge, 0, -edge).rotated(Vector3.UP, angle)
		add_mesh(parent, "Keep%d" % side, keeps[int(corner.z > 0)], corner, true)
		for i in range(-3, 4):
			var p := Vector3(i * 12.17, 0, -edge - 15.7).rotated(Vector3.UP, angle)
			add_mesh(parent, "Bank%d_%d" % [side, i], shore, p)
			parent.get_child(-1).rotation.y = angle + PI * (i % 2)
	return write_scene(parent, DEST)


func props() -> Error:
	var lib := MeshLibrary.new()
	add_prop(lib, "dais", Vector2(3.5, 3.5), Relics.new(41).dais())
	add_prop(lib, "crystal", Vector2.ONE, Relics.new(14).crystal())
	add_prop(lib, "brazier", Vector2(1.2, 1.2), Relics.new(120).fire())
	add_prop(lib, "cart", Vector2(3.8, 1.9), Cart.new(214).cart(false))
	add_prop(lib, "hall", Vector2(7.72, 6), Buildings.new(215).house("hall", 3.86, 3, 4.62, Buildings.TEAL))
	add_prop(lib, "vault", Vector2(6.9, 5.6), Buildings.new(216).house("vault", 3.45, 2.8, 4.18, Buildings.SLATE))
	add_prop(lib, "inn", Vector2(8.7, 5), Buildings.new(217).house("inn", 4.35, 2.5, 4.77, Buildings.COPPER))
	for i in 3:
		var tile: Color = [Buildings.COPPER, Buildings.PINE, Buildings.SLATE][i]
		add_prop(lib, "house", Vector2(6.4, 5), Buildings.new(218 + i).house("house", 3.2, 2.5, 3.95, tile))
		add_prop(lib, "flowers", Vector2(2, 2), Garden.new(926 + i).patch())
		add_prop(lib, "cypress", Vector2(0.92, 0.92), Square.new(986 + i).cypress())
	for shade in [Trades.VERMILION, Trades.TEAL, Trades.COPPER]:
		add_prop(lib, "market", Vector2(5.1, 2.5), Trades.new(541).market(shade))
	add_prop(lib, "forge", Vector2(6.3, 4.6), Trades.new(231).workshop(true))
	add_prop(lib, "workshop", Vector2(5.8, 2.7), Trades.new(232).workshop(false))
	add_prop(lib, "noticeboard", Vector2(4, 1.1), Trades.new(233).board())
	add_prop(lib, "lantern", Vector2(0.62, 0.62), Square.new(236).lantern())
	add_prop(lib, "planter", Vector2(1.72, 1.72), Garden.new(902).planter())
	add_prop(lib, "fountain", Vector2(4.2, 4.2), Square.new(237).fountain())
	add_prop(lib, "wall", Vector2(1.2, 17.6), Square.new(238).wall())
	add_prop(lib, "pillar", Vector2(1.7, 1.7), Square.new(239).pillar())
	add_prop(lib, "weapon_rack", Vector2(3.3, 1.1), Square.new(240).rack())
	add_prop(lib, "crate", Vector2(1.3, 1.25), Square.new(241).crate())
	add_prop(lib, "maple", Vector2(1.4, 1.4), Square.new(242).maple(["e08420", "d3611a", "bc4a20", "cf4724"]))
	add_prop(lib, "maple", Vector2(1.4, 1.4), Square.new(243).maple(["d1321c", "ce3929", "f46518", "ed6d2c"]))
	add_prop(lib, "maple", Vector2(1.4, 1.4), Square.new(244).maple(["b77717", "d58a1c", "c99728", "d78321"]))
	return ResourceSaver.save(lib, DEST + "outpost.res", ResourceSaver.FLAG_COMPRESS)
