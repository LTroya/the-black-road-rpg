@tool
extends "sculpted_zone.gd"

const RELICS: MeshLibrary = preload("res://assets/terrain/ashen_road/relics.res")


func _ready() -> void:
	_prepare(RELICS)
	$Spores.position.z = $GeneratedProps/ChoirFloor.position.z


func _dress_base(pivot: Node3D, obstacle: Dictionary, kind: String,
		rng: RandomNumberGenerator, height: float) -> void:
	if kind == "watchfire":
		_glow(pivot, Vector3.UP * 2.06 * height, Color("ff9435"), 2.42, 5.2)
	elif kind == "kiln":
		_glow(pivot, Vector3(0, 0.8, 1.72), Color("ff6122"), 2.1, 4.8)
	elif kind == "crown":
		_glow(pivot, Vector3.UP * 2.1, Color("c8ee35"), 1.45, 5.1)
	var fungal := kind in ["inkcap", "standing_stone", "bell", "crown", "ribs"]
	var collars: Array = _variants["blight" if fungal else "meadow"]
	var plants := MeshInstance3D.new()
	plants.mesh = collars[rng.randi_range(0, collars.size() - 1)]
	var radius := ObstacleProps.footprint(obstacle) * 0.5
	plants.scale = Vector3(maxf(0.61, radius.x), rng.randf_range(0.83, 1.2), maxf(0.66, radius.y))
	plants.material_override = verge_material
	plants.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	pivot.add_child(plants)
