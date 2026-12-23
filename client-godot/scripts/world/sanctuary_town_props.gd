@tool
extends "sculpted_zone.gd"
## Service locations and solids arrive together in Welcome. The mesh library
## contains only art, so moving a service does not require changing any client rules.

const BUILDINGS: MeshLibrary = preload("res://assets/terrain/sanctuary_town/outpost.res")
var _signs: Node3D


func _ready() -> void:
	_prepare(BUILDINGS)
	$River.material_override.set_shader_parameter("half_extent", $GeneratedProps.get_meta("half_extent"))


func _dress_base(pivot: Node3D, _obstacle: Dictionary, kind: String,
		rng: RandomNumberGenerator, height: float) -> void:
	match kind:
		"brazier":
			_glow(pivot, Vector3.UP * 2.06 * height, Color("ff9428"), 1.8, 4.8)
		"lantern":
			_glow(pivot, Vector3.UP * 2.82 * height, Color("ffaf4e"), 1.36, 3.81)
		"fountain":
			_glow(pivot, Vector3.UP * 2.26, Color("43ecfe"), 1.65, 4.14)
		"forge":
			_glow(pivot, Vector3(-1.35, 1.33, 1.91), Color("ff7121"), 3.18, 6.4)
		"maple", "cypress", "pillar":
			var bed := MeshInstance3D.new()
			bed.mesh = _variants.flowers[rng.randi_range(0, _variants.flowers.size() - 1)]
			bed.material_override = verge_material
			bed.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
			pivot.add_child(bed)


func set_sites(sites: Array) -> void:
	if _signs != null:
		_signs.free()
	_signs = Node3D.new()
	_signs.name = "ServiceSigns"
	add_child(_signs)
	for site in sites:
		if site.service == "training":
			continue # The practice target has its own nameplate.
		var sign := Label3D.new()
		sign.name = site.service
		sign.text = site.display_name
		sign.position = site.pos + Vector3.UP * 1.62
		sign.font_size = 40
		sign.pixel_size = 0.008
		sign.outline_size = 10
		sign.modulate = Color("ffe1a2")
		sign.outline_modulate = Color("201825")
		sign.billboard = BaseMaterial3D.BILLBOARD_ENABLED
		sign.double_sided = false
		sign.visibility_range_end = 29.0
		sign.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		_signs.add_child(sign)


func reveal_hero(hero: Node3D) -> void:
	super.reveal_hero(hero)
	if _signs == null:
		return
	# On arrival the HUD takes over so the nameplate cannot cross the hero.
	for sign: Label3D in _signs.get_children():
		var at := Vector2(sign.position.x, sign.position.z)
		sign.visible = not is_instance_valid(hero) or at.distance_to(Vector2(hero.position.x, hero.position.z)) > 2.35
