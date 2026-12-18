class_name AbilityVfx
extends Node3D
## Procedural, presentation-only ability & status effects.
##
## The server sends *where* and *on whom* an ability landed (`ability_resolved`: vfx_id, origin,
## pos, radius, targets); this script only decides how that looks. Styles are keyed by the
## `vfx_id` hook from `data/abilities.toml`, so new abilities reuse a style by naming it — no
## gameplay rule lives here. Unknown ids fall back to a neutral ring.

## vfx_id -> {style, color, [accent]}
const STYLES := {
	"vfx_frost_nova": {"style": "nova", "color": Color(0.55, 0.85, 1.0), "accent": Color(0.92, 0.98, 1.0)},
	"vfx_meteor_strike": {"style": "meteor", "color": Color(1.0, 0.45, 0.12), "accent": Color(1.0, 0.85, 0.35)},
	"vfx_shield_bash": {"style": "impact", "color": Color(1.0, 0.82, 0.38), "accent": Color(1.0, 1.0, 0.9)},
	"vfx_phalanx_strike": {"style": "cone", "color": Color(1.0, 0.62, 0.22), "accent": Color(1.0, 0.9, 0.6)},
	"vfx_war_cry": {"style": "shout", "color": Color(0.95, 0.25, 0.18), "accent": Color(1.0, 0.7, 0.3)},
	"vfx_aegis_wall": {"style": "barrier", "color": Color(1.0, 0.84, 0.35), "accent": Color(1.0, 0.95, 0.7)},
	"vfx_sanctuary_mark": {"style": "mark", "color": Color(1.0, 0.88, 0.45), "accent": Color(1.0, 1.0, 0.85)},
	"vfx_holy_mend": {"style": "heal", "color": Color(0.45, 1.0, 0.55), "accent": Color(1.0, 0.95, 0.6)},
	# Potion belt (picked from what the drink did: health, resource or an elixir buff).
	"vfx_drink_heal": {"style": "heal", "color": Color(0.85, 0.2, 0.25), "accent": Color(0.45, 1.0, 0.55)},
	"vfx_drink_restore": {"style": "heal", "color": Color(0.35, 0.6, 1.0), "accent": Color(0.8, 0.9, 1.0)},
	"vfx_drink_elixir": {"style": "heal", "color": Color(0.55, 0.9, 0.3), "accent": Color(1.0, 0.9, 0.45)},
	"vfx_purify": {"style": "cleanse", "color": Color(0.85, 0.95, 1.0), "accent": Color(1.0, 1.0, 1.0)},
	"vfx_rebirth": {"style": "pillar", "color": Color(1.0, 0.92, 0.6), "accent": Color(1.0, 1.0, 1.0)},
	"vfx_shadowstep": {"style": "blink", "color": Color(0.45, 0.2, 0.7), "accent": Color(0.12, 0.06, 0.18)},
	"vfx_eviscerate": {"style": "slash", "color": Color(0.95, 0.12, 0.2), "accent": Color(1.0, 0.6, 0.6)},
	"vfx_fan_of_blades": {"style": "cone", "color": Color(0.78, 0.82, 0.9), "accent": Color(0.95, 0.15, 0.22)},
	"vfx_shadow_dance": {"style": "shout", "color": Color(0.42, 0.16, 0.68), "accent": Color(0.1, 0.05, 0.16)},
	# Magician: a frost shard streaks to its target; Overload wraps the caster in arcane light.
	"vfx_ice_lance": {"style": "arrow", "color": Color(0.6, 0.9, 1.0), "accent": Color(0.95, 1.0, 1.0)},
	"vfx_arcane_overload": {"style": "pillar", "color": Color(0.55, 0.4, 1.0), "accent": Color(0.75, 0.95, 1.0)},
	"vfx_ground_slam": {"style": "nova", "color": Color(0.42, 0.95, 0.22), "accent": Color(0.55, 0.42, 0.26)},
	"vfx_boulder_toss": {"style": "meteor", "color": Color(0.5, 0.4, 0.3), "accent": Color(0.45, 0.95, 0.25)},
	"vfx_rootquake": {"style": "nova", "color": Color(0.3, 0.75, 0.15), "accent": Color(0.35, 0.22, 0.12)},
	"vfx_toll_strike": {"style": "nova", "color": Color(0.85, 0.6, 0.25), "accent": Color(0.3, 1.0, 0.85)},
	"vfx_resounding_toll": {"style": "shout", "color": Color(0.3, 1.0, 0.85), "accent": Color(0.9, 0.7, 0.35)},
	"vfx_echo_wave": {"style": "nova", "color": Color(0.35, 0.95, 1.0), "accent": Color(0.85, 1.0, 1.0)},
	"vfx_undertow": {"style": "nova", "color": Color(0.12, 0.45, 0.5), "accent": Color(0.75, 0.3, 0.9)},
	"vfx_cinder_dive": {"style": "meteor", "color": Color(1.0, 0.45, 0.08), "accent": Color(0.9, 0.2, 0.05)},
	"vfx_flame_rake": {"style": "nova", "color": Color(1.0, 0.4, 0.05), "accent": Color(1.0, 0.8, 0.3)},
	"vfx_ember_burst": {"style": "shout", "color": Color(1.0, 0.5, 0.1), "accent": Color(1.0, 0.85, 0.45)},
	"vfx_fire_rain": {"style": "meteor", "color": Color(1.0, 0.55, 0.12), "accent": Color(0.95, 0.25, 0.05)},
	"vfx_pyre_dive": {"style": "meteor", "color": Color(1.0, 0.7, 0.25), "accent": Color(1.0, 0.3, 0.05)},
	# Ranger: arrows streak through their line; the mark pins a red pillar on the quarry.
	"vfx_piercing_arrow": {"style": "arrow", "color": Color(0.7, 0.95, 0.45), "accent": Color(1.0, 1.0, 0.85)},
	"vfx_hunters_mark": {"style": "mark", "color": Color(1.0, 0.32, 0.2), "accent": Color(1.0, 0.8, 0.6)},
	"vfx_snare_volley": {"style": "nova", "color": Color(0.62, 0.78, 0.3), "accent": Color(0.5, 0.36, 0.2)},
	"vfx_heartseeker": {"style": "arrow", "color": Color(1.0, 0.22, 0.28), "accent": Color(1.0, 0.85, 0.85)},
	# Hexweaver: violet curses, green rot, shadow mending.
	"vfx_withering_hex": {"style": "curse", "color": Color(0.58, 0.22, 0.9), "accent": Color(0.4, 0.95, 0.45)},
	"vfx_blight_bloom": {"style": "nova", "color": Color(0.45, 0.85, 0.2), "accent": Color(0.4, 0.12, 0.5)},
	"vfx_dark_mending": {"style": "heal", "color": Color(0.62, 0.38, 0.98), "accent": Color(0.75, 1.0, 0.7)},
	"vfx_reap": {"style": "slash", "color": Color(0.65, 0.18, 0.95), "accent": Color(0.4, 0.95, 0.45)},
	"vfx_titan_stomp": {"style": "nova", "color": Color(1.0, 0.6, 0.2), "accent": Color(0.85, 0.8, 0.7)},
	"vfx_shard_volley": {"style": "meteor", "color": Color(0.9, 0.85, 0.75), "accent": Color(1.0, 0.6, 0.2)},
	"vfx_core_pulse": {"style": "shout", "color": Color(1.0, 0.55, 0.15), "accent": Color(1.0, 0.85, 0.5)},
	"vfx_shard_rain": {"style": "meteor", "color": Color(1.0, 0.7, 0.3), "accent": Color(0.9, 0.85, 0.75)},
	"vfx_gravity_collapse": {"style": "nova", "color": Color(0.85, 0.35, 0.1), "accent": Color(1.0, 0.75, 0.35)},
	"vfx_worldbreaker": {"style": "nova", "color": Color(1.0, 0.5, 0.15), "accent": Color(0.8, 0.75, 0.65)},
}
const FALLBACK_STYLE := {"style": "impact", "color": Color(0.9, 0.9, 0.95), "accent": Color(1, 1, 1)}

## status_id -> how a WorldEntity shows it (tint = material overlay, marker = icon over the head).
const STATUS_STYLES := {
	"chilled": {"tint": Color(0.45, 0.8, 1.0, 0.45)},
	"sundered": {"marker": Color(1.0, 0.55, 0.2)},
	"exposed": {"marker": Color(1.0, 0.15, 0.2)},
	"bleeding": {"tint": Color(0.85, 0.08, 0.12, 0.35)},
	"shadow_dance": {"tint": Color(0.3, 0.12, 0.5, 0.45), "halo": Color(0.42, 0.16, 0.68)},
	"arcane_overload": {"halo": Color(0.55, 0.4, 1.0)},
	# Boss punish window: guard broken, standing still.
	"staggered": {"tint": Color(1.0, 0.86, 0.3, 0.38), "marker": Color(1.0, 0.86, 0.3)},
	"sanctuary_mark": {"halo": Color(1.0, 0.88, 0.45)},
	"hunters_mark": {"marker": Color(1.0, 0.32, 0.2)},
	"ensnared": {"tint": Color(0.55, 0.7, 0.25, 0.4)},
	"withering_hex": {"tint": Color(0.58, 0.22, 0.9, 0.4), "marker": Color(0.58, 0.22, 0.9)},
	"blight": {"tint": Color(0.45, 0.85, 0.2, 0.35)},
	"dark_mending": {"halo": Color(0.62, 0.38, 0.98)},
}

const LIFETIME_PAD := 0.2


static func style_for(vfx_id: String) -> Dictionary:
	return STYLES.get(vfx_id, FALLBACK_STYLE)


## Effect for a resolved ability. `target_positions` are the hit entities' world positions.
static func spawn_resolved(parent: Node, vfx_id: String, origin: Vector3, pos: Vector3, radius: float, target_positions: Array) -> AbilityVfx:
	var fx := AbilityVfx.new()
	fx.name = "Vfx_%s" % vfx_id
	parent.add_child(fx)
	fx._play_resolved(style_for(vfx_id), origin, pos, radius, target_positions)
	return fx


## Wind-up shown for the whole cast time of cast-time abilities (e.g. a meteor falling).
static func spawn_cast(parent: Node, vfx_id: String, pos: Vector3, radius: float, duration: float) -> AbilityVfx:
	var fx := AbilityVfx.new()
	fx.name = "VfxCast_%s" % vfx_id
	parent.add_child(fx)
	fx._play_cast(style_for(vfx_id), pos, maxf(radius, 1.2), maxf(duration, 0.1))
	return fx


## Ranged auto-attack: a small glowing bolt that streaks from the caster to the target.
static func spawn_bolt(parent: Node, from: Vector3, to: Vector3, color: Color) -> AbilityVfx:
	var fx := AbilityVfx.new()
	fx.name = "VfxBolt"
	parent.add_child(fx)
	fx._play_bolt(from, to, color)
	return fx


func _play_bolt(from: Vector3, to: Vector3, color: Color) -> void:
	var travel := clampf(from.distance_to(to) / 40.0, 0.08, 0.3)
	var core := _sphere(from, 0.13, color.lightened(0.5), 0.95)
	var glow := _sphere(from, 0.24, color, 0.45)
	var trail := _particles(from, color, 18, 0.25, Vector3.ZERO, 0.4, 0.09, 180.0)
	trail.one_shot = false
	trail.explosiveness = 0.0
	add_child(trail)
	for node in [core, glow, trail]:
		create_tween().tween_property(node, "position", to, travel)
	get_tree().create_timer(travel).timeout.connect(func() -> void:
		if is_instance_valid(self):
			core.visible = false
			glow.visible = false
			_flash(to, 0.45, color, 0.3)
	)
	_free_after(travel + 0.4)


func cancel() -> void:
	var t := create_tween()
	t.tween_property(self, "scale", Vector3.ONE * 0.01, 0.15)
	t.tween_callback(queue_free)


func _play_cast(style: Dictionary, pos: Vector3, radius: float, duration: float) -> void:
	var col: Color = style["color"]
	var ring := _ring(pos, radius, col, 0.08)
	_fade(ring, 0.25, 0.85, duration * 0.3)
	var pulse := create_tween().set_loops()
	pulse.tween_property(ring, "scale", Vector3(1.04, 1, 1.04), 0.25)
	pulse.tween_property(ring, "scale", Vector3.ONE, 0.25)
	if style["style"] == "meteor":
		var rock := _sphere(pos + Vector3(-3.0, 14.0, -2.0), 0.55, style["accent"])
		rock.add_child(_particles(Vector3.ZERO, col, 40, 0.5, Vector3.UP, 1.5, 0.16))
		var fall := create_tween()
		fall.tween_property(rock, "position", pos + Vector3(0, 0.4, 0), duration).set_ease(Tween.EASE_IN).set_trans(Tween.TRANS_QUAD)
	else:
		add_child(_particles(pos + Vector3.UP * 0.2, col, 24, duration, Vector3.UP, 1.4, 0.08))
	_free_after(duration + 0.6)


func _play_resolved(style: Dictionary, origin: Vector3, pos: Vector3, radius: float, targets: Array) -> void:
	var col: Color = style["color"]
	var acc: Color = style["accent"]
	match str(style["style"]):
		"nova":
			_expanding_ring(pos, maxf(radius, 1.0), col, 0.45)
			_ground_flash(pos, maxf(radius, 1.0), col, 0.5)
			add_child(_particles(pos + Vector3.UP * 0.3, col, 40, 0.8, Vector3.UP, 5.0, 0.12, 180.0))
			for t in targets:
				_shards(Vector3(t), col)
		"meteor":
			_flash(pos + Vector3.UP * 0.6, maxf(radius, 1.0) * 0.7, acc, 0.35)
			_expanding_ring(pos, maxf(radius, 1.0), col, 0.55)
			_ground_flash(pos, maxf(radius, 1.0), col, 0.9)
			add_child(_particles(pos + Vector3.UP * 0.4, col, 90, 1.1, Vector3.UP, 7.0, 0.14, 160.0))
		"cone":
			_fan(origin, pos, maxf(radius, 2.5), col, 0.35)
			for t in targets:
				_flash(Vector3(t) + Vector3.UP, 0.5, acc, 0.2)
		"shout":
			_expanding_ring(origin, maxf(radius, 2.0), col, 0.6)
			_expanding_ring(origin, maxf(radius, 2.0) * 0.6, acc, 0.45)
			add_child(_particles(origin + Vector3.UP * 1.2, col, 30, 0.6, Vector3.UP, 3.0, 0.1, 180.0))
		"barrier":
			var shell := _sphere(origin + Vector3.UP, 0.6, col, 0.45)
			var t := create_tween()
			t.tween_property(shell, "scale", Vector3.ONE * 2.2, 0.35).set_ease(Tween.EASE_OUT)
			_fade(shell, 0.45, 0.0, 0.5)
			_expanding_ring(origin, 1.6, acc, 0.4)
		"mark":
			for t in _or_pos(targets, pos):
				_pillar(Vector3(t), 0.45, 3.5, col, 0.8)
		"heal":
			for t in _or_pos(targets, pos):
				_beam(origin + Vector3.UP * 1.5, Vector3(t) + Vector3.UP, acc, 0.35)
				_expanding_ring(Vector3(t), 1.1, col, 0.5)
				add_child(_particles(Vector3(t) + Vector3.UP * 0.3, col, 36, 1.0, Vector3.UP, 2.4, 0.09, 25.0))
		"cleanse":
			for t in _or_pos(targets, pos):
				var ring := _ring(Vector3(t) + Vector3.UP * 0.1, 0.9, col, 0.06)
				create_tween().tween_property(ring, "position:y", Vector3(t).y + 2.3, 0.7)
				_fade(ring, 0.9, 0.0, 0.7)
		"pillar":
			for t in _or_pos(targets, pos):
				_pillar(Vector3(t), 0.9, 9.0, col, 1.4)
				add_child(_particles(Vector3(t) + Vector3.UP * 0.2, acc, 60, 1.4, Vector3.UP, 4.0, 0.1, 35.0))
		"blink":
			_smoke(origin, col, acc)
			# `pos` is the dash target; the caster lands right behind it.
			_beam(origin + Vector3.UP, pos + Vector3.UP, col, 0.25)
			_smoke(pos, col, acc)
		"slash":
			for t in _or_pos(targets, pos):
				_slash_x(Vector3(t) + Vector3.UP * 1.1, col)
		"arrow":
			# The shot streaks to its aim point (past the last target for a piercing line).
			var tip := pos
			for t in targets:
				if origin.distance_to(Vector3(t)) > origin.distance_to(tip):
					tip = Vector3(t)
			_beam(origin + Vector3.UP * 1.3, tip + Vector3.UP * 1.1, acc, 0.22)
			_beam(origin + Vector3.UP * 1.3, tip + Vector3.UP * 1.1, col, 0.32)
			for t in targets:
				_flash(Vector3(t) + Vector3.UP * 1.1, 0.5, col, 0.22)
		"curse":
			for t in _or_pos(targets, pos):
				var at := Vector3(t)
				var ring := _ring(at + Vector3.UP * 0.08, 0.95, col, 0.07)
				_fade(ring, 0.9, 0.0, 0.8)
				_flash(at + Vector3.UP * 1.1, 0.5, acc, 0.25)
				add_child(_particles(at + Vector3.UP * 2.4, col, 34, 0.9, Vector3.DOWN, 1.6, 0.09, 35.0))
		_:
			for t in _or_pos(targets, pos):
				_flash(Vector3(t) + Vector3.UP, 0.55, acc, 0.22)
				_expanding_ring(Vector3(t), 1.3, col, 0.3)
	_free_after(1.8)


# --- building blocks ---------------------------------------------------------------------------

static func _mat(color: Color, alpha: float = 0.85) -> StandardMaterial3D:
	var m := StandardMaterial3D.new()
	m.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	m.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	m.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	m.cull_mode = BaseMaterial3D.CULL_DISABLED
	m.albedo_color = Color(color.r, color.g, color.b, alpha)
	return m


func _mesh(mesh: Mesh, at: Vector3, color: Color, alpha: float = 0.85) -> MeshInstance3D:
	var mi := MeshInstance3D.new()
	mi.mesh = mesh
	mi.material_override = _mat(color, alpha)
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	mi.position = at
	add_child(mi)
	return mi


func _ring(at: Vector3, radius: float, color: Color, thickness: float = 0.12) -> MeshInstance3D:
	var torus := TorusMesh.new()
	torus.inner_radius = maxf(0.05, radius - thickness)
	torus.outer_radius = radius
	torus.rings = 48
	torus.ring_segments = 6
	var mi := _mesh(torus, at + Vector3.UP * 0.06, color)
	mi.scale = Vector3(1, 0.25, 1)
	return mi


func _expanding_ring(at: Vector3, radius: float, color: Color, duration: float) -> void:
	var ring := _ring(at, radius, color, maxf(0.12, radius * 0.06))
	ring.scale = Vector3(0.15, 0.25, 0.15)
	create_tween().tween_property(ring, "scale", Vector3(1, 0.25, 1), duration).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_CUBIC)
	_fade(ring, 0.9, 0.0, duration + 0.25)


func _ground_flash(at: Vector3, radius: float, color: Color, duration: float) -> void:
	var disc := CylinderMesh.new()
	disc.top_radius = radius
	disc.bottom_radius = radius
	disc.height = 0.02
	disc.radial_segments = 40
	var mi := _mesh(disc, at + Vector3.UP * 0.04, color, 0.5)
	_fade(mi, 0.5, 0.0, duration)


func _sphere(at: Vector3, radius: float, color: Color, alpha: float = 0.9) -> MeshInstance3D:
	var sphere := SphereMesh.new()
	sphere.radius = radius
	sphere.height = radius * 2.0
	sphere.radial_segments = 16
	sphere.rings = 8
	return _mesh(sphere, at, color, alpha)


func _flash(at: Vector3, radius: float, color: Color, duration: float) -> void:
	var s := _sphere(at, radius, color)
	s.scale = Vector3.ONE * 0.3
	create_tween().tween_property(s, "scale", Vector3.ONE, duration * 0.5).set_ease(Tween.EASE_OUT)
	_fade(s, 0.9, 0.0, duration)


func _pillar(at: Vector3, radius: float, height: float, color: Color, duration: float) -> void:
	var cyl := CylinderMesh.new()
	cyl.top_radius = radius * 0.6
	cyl.bottom_radius = radius
	cyl.height = height
	cyl.radial_segments = 20
	var mi := _mesh(cyl, at + Vector3.UP * height * 0.5, color, 0.55)
	mi.scale = Vector3(0.2, 1, 0.2)
	create_tween().tween_property(mi, "scale", Vector3.ONE, duration * 0.25).set_ease(Tween.EASE_OUT)
	_fade(mi, 0.55, 0.0, duration)


func _beam(from: Vector3, to: Vector3, color: Color, duration: float) -> void:
	var length := from.distance_to(to)
	if length < 0.05:
		return
	var cyl := CylinderMesh.new()
	cyl.top_radius = 0.07
	cyl.bottom_radius = 0.07
	cyl.height = length
	cyl.radial_segments = 8
	var mi := _mesh(cyl, (from + to) * 0.5, color, 0.8)
	var dir := (to - from).normalized()
	var axis := Vector3.UP.cross(dir)
	if axis.length() > 1e-4:
		mi.basis = Basis(axis.normalized(), Vector3.UP.angle_to(dir))
	_fade(mi, 0.8, 0.0, duration)


func _fan(origin: Vector3, toward: Vector3, reach: float, color: Color, duration: float) -> void:
	var dir := toward - origin
	dir.y = 0.0
	var yaw := atan2(dir.x, dir.z) if dir.length() > 0.05 else 0.0
	var arr := PackedVector3Array()
	var steps := 14
	for i in steps:
		var a0 := lerpf(-PI / 4.0, PI / 4.0, float(i) / steps)
		var a1 := lerpf(-PI / 4.0, PI / 4.0, float(i + 1) / steps)
		arr.append(Vector3.ZERO)
		arr.append(Vector3(sin(a0), 0, cos(a0)) * reach)
		arr.append(Vector3(sin(a1), 0, cos(a1)) * reach)
	var mesh := ArrayMesh.new()
	var arrays := []
	arrays.resize(Mesh.ARRAY_MAX)
	arrays[Mesh.ARRAY_VERTEX] = arr
	mesh.add_surface_from_arrays(Mesh.PRIMITIVE_TRIANGLES, arrays)
	var mi := _mesh(mesh, origin + Vector3.UP * 0.9, color, 0.6)
	mi.rotation.y = yaw
	mi.scale = Vector3(0.3, 1, 0.3)
	create_tween().tween_property(mi, "scale", Vector3.ONE, duration * 0.6).set_ease(Tween.EASE_OUT)
	_fade(mi, 0.6, 0.0, duration + 0.15)


func _slash_x(at: Vector3, color: Color) -> void:
	for angle in [PI / 4.0, -PI / 4.0]:
		var box := BoxMesh.new()
		box.size = Vector3(0.08, 1.6, 0.08)
		var mi := _mesh(box, at, color, 0.95)
		mi.rotation = Vector3(0, 0, angle)
		mi.scale = Vector3(1, 0.05, 1)
		create_tween().tween_property(mi, "scale", Vector3.ONE, 0.09)
		_fade(mi, 0.95, 0.0, 0.45)
	_flash(at, 0.4, color, 0.2)


func _shards(at: Vector3, color: Color) -> void:
	for i in 6:
		var prism := PrismMesh.new()
		prism.size = Vector3(0.18, 0.7, 0.18)
		var a := TAU * i / 6.0
		var mi := _mesh(prism, at + Vector3(sin(a) * 0.55, 0.3, cos(a) * 0.55), color, 0.8)
		mi.rotation = Vector3(0.35 * cos(a), 0, -0.35 * sin(a))
		_fade(mi, 0.8, 0.0, 1.0)


func _smoke(at: Vector3, color: Color, dark: Color) -> void:
	add_child(_particles(at + Vector3.UP * 0.8, color, 40, 0.6, Vector3.UP, 1.6, 0.22, 180.0))
	_flash(at + Vector3.UP * 0.9, 0.7, dark.lerp(color, 0.4), 0.35)


func _particles(at: Vector3, color: Color, amount: int, lifetime: float, direction: Vector3, speed: float, size: float, spread: float = 45.0) -> CPUParticles3D:
	var p := CPUParticles3D.new()
	p.position = at
	p.amount = amount
	p.lifetime = lifetime
	p.one_shot = true
	p.explosiveness = 0.9
	p.direction = direction
	p.spread = spread
	p.initial_velocity_min = speed * 0.5
	p.initial_velocity_max = speed
	p.gravity = Vector3(0, -2.0, 0)
	p.scale_amount_min = size * 0.6
	p.scale_amount_max = size
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE
	var mat := _mat(Color.WHITE, 1.0)
	# BILLBOARD_PARTICLES (not ENABLED) so each particle keeps its own scale.
	mat.billboard_mode = BaseMaterial3D.BILLBOARD_PARTICLES
	mat.vertex_color_use_as_albedo = true
	mat.albedo_texture = _soft_dot()
	quad.material = mat
	p.mesh = quad
	var fade := Gradient.new()
	fade.set_color(0, Color(color.r, color.g, color.b, 0.95))
	fade.set_color(1, Color(color.r, color.g, color.b, 0.0))
	p.color_ramp = fade
	p.emitting = true
	return p


static var _dot_texture: GradientTexture2D = null


## Shared radial "soft dot" so particles read as glowing motes instead of squares.
static func _soft_dot() -> GradientTexture2D:
	if _dot_texture == null:
		var g := Gradient.new()
		g.set_color(0, Color(1, 1, 1, 1))
		g.set_color(1, Color(1, 1, 1, 0))
		_dot_texture = GradientTexture2D.new()
		_dot_texture.gradient = g
		_dot_texture.fill = GradientTexture2D.FILL_RADIAL
		_dot_texture.fill_from = Vector2(0.5, 0.5)
		_dot_texture.fill_to = Vector2(0.5, 0.0)
		_dot_texture.width = 64
		_dot_texture.height = 64
	return _dot_texture


func _fade(mi: MeshInstance3D, from_alpha: float, to_alpha: float, duration: float) -> void:
	var mat := mi.material_override as StandardMaterial3D
	if mat == null:
		return
	var c := mat.albedo_color
	mat.albedo_color = Color(c.r, c.g, c.b, from_alpha)
	create_tween().tween_property(mat, "albedo_color:a", to_alpha, duration)


func _free_after(secs: float) -> void:
	get_tree().create_timer(secs + LIFETIME_PAD).timeout.connect(func() -> void:
		if is_instance_valid(self):
			queue_free()
	)


static func _or_pos(targets: Array, pos: Vector3) -> Array:
	return targets if not targets.is_empty() else [pos]
