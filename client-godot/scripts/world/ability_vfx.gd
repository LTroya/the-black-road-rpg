class_name AbilityVfx
extends Node3D
## Procedural, presentation-only ability & status effects.
##
## The server sends *where* and *on whom* an ability landed (`ability_resolved`: vfx_id, origin,
## pos, radius, targets); this script only decides how that looks. Styles are keyed by the
## `vfx_id` hook from `data/abilities.toml`, so new abilities reuse a style by naming it — no
## gameplay rule lives here. Unknown ids fall back to a neutral ring.

const HeroEffects := preload("res://scripts/world/hero_effects.gd")

## Boss and consumable effects, plus the cut-aware Shadow Dance burst.
static var STYLES := {
	# Potion belt (picked from what the drink did: health, resource or an elixir buff).
	"vfx_drink_heal": {"style": "heal", "color": Color(0.85, 0.2, 0.25), "accent": Color(0.45, 1.0, 0.55)},
	"vfx_drink_restore": {"style": "heal", "color": Color(0.35, 0.6, 1.0), "accent": Color(0.8, 0.9, 1.0)},
	"vfx_drink_elixir": {"style": "heal", "color": Color(0.55, 0.9, 0.3), "accent": Color(1.0, 0.9, 0.45)},
	"vfx_shadow_dance": {"style": "shout", "cosmetic_rings": true, "overlap_melee": true, "clear_grip": &"Socket_Hand_L",
		"cut_opacity": 0.4, "color": Color(0.42, 0.16, 0.68), "accent": Color(0.1, 0.05, 0.16)},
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
	"shadow_dance": {"tint": Color(0.3, 0.12, 0.5, 0.45)},
	"arcane_overload": {"tint": Color(0.44, 0.38, 0.95, 0.26)},
	# Boss punish window: guard broken, standing still.
	"staggered": {"tint": Color(1.0, 0.86, 0.3, 0.38), "marker": Color(1.0, 0.86, 0.3)},
	"sanctuary_mark": {"marker": Color("ffbf43")},
	"hunters_mark": {"marker": Color(1.0, 0.32, 0.2)},
	"ensnared": {"tint": Color(0.55, 0.7, 0.25, 0.4)},
	"withering_hex": {"tint": Color(0.58, 0.22, 0.9, 0.4), "marker": Color(0.58, 0.22, 0.9)},
	"blight": {"tint": Color(0.45, 0.85, 0.2, 0.35)},
	"dark_mending": {"tint": Color(0.48, 0.25, 0.85, 0.18)},
}

const LIFETIME_PAD := 0.2
const DEFAULT_BOLT_COLOR := Color(0.62, 0.8, 1.0)
const ARROW_HOLD := 0.62

var _burst_opacity := 1.0
var _cosmetic_rings: Array[MeshInstance3D] = []


static func _static_init() -> void:
	for id in HeroEffects.catalog.effects:
		if not STYLES.has(id):
			STYLES[id] = {"style": "hero"}
		STYLES[id]["art"] = id


static func style_for(vfx_id: String) -> Dictionary:
	return STYLES.get(vfx_id, FALLBACK_STYLE)


## Instant buff effects play on resolution even when a weapon occupies the arms.
static func overlaps_melee(ability: Dictionary) -> bool:
	return bool(style_for(str(ability.get("vfx_id", ""))).get("overlap_melee", false))


static func spawn_clash(parent: Node, point: Vector3, color: Color) -> void:
	var fx := AbilityVfx.new()
	fx.name = "VfxClash"
	parent.add_child(fx)
	fx._sparks(point, color)
	fx._free_after(0.3)


## Hero artwork gets enemy contact points and ally feet separately. Legacy
## monster and consumable effects use target positions in world space.
static func spawn_resolved(parent: Node, vfx_id: String, origin: Vector3, pos: Vector3, radius: float,
		target_positions: Array, release: Vector3 = Vector3.INF, blade_weight: Callable = Callable(),
		allies: Array = []) -> AbilityVfx:
	var fx := AbilityVfx.new()
	fx.name = "Vfx_%s" % vfx_id
	parent.add_child(fx)
	var style := style_for(vfx_id)
	if style.has("art"):
		if style.style == "shout":
			fx._shout(origin, maxf(radius, 2.0), style, blade_weight)
		var length := HeroEffects.play(fx, vfx_id, origin, pos, radius, target_positions, allies,
				release, 0.0, fx._opacity if style.has("clear_grip") else Callable())
		fx._free_after(maxf(length, 0.9 if style.style == "shout" else 0.0))
	else:
		fx._play_resolved(style, origin, pos, radius, target_positions, release, blade_weight)
	return fx


## Wind-up shown for the whole cast time of cast-time abilities (e.g. a meteor falling).
static func spawn_cast(parent: Node, vfx_id: String, pos: Vector3, radius: float, duration: float,
		focus := Callable()) -> AbilityVfx:
	var fx := AbilityVfx.new()
	fx.name = "VfxCast_%s" % vfx_id
	parent.add_child(fx)
	if HeroEffects.catalog.effects.has(vfx_id) and not HeroEffects.catalog.effects[vfx_id].windup.is_empty():
		HeroEffects.play(fx, vfx_id, pos, pos, radius, [], [], Vector3.INF,
				maxf(duration, 0.01), Callable(), focus)
		fx._free_after(duration)
	else:
		fx._play_cast(style_for(vfx_id), pos, maxf(radius, 1.2), maxf(duration, 0.1))
	return fx


## A ranged basic attack can carry a painted projectile from the rig.
static func spawn_bolt(parent: Node, from: Vector3, to: Vector3, color: Color,
		on_hit: Callable = Callable(), projectile: Mesh = null, target: Node3D = null) -> AbilityVfx:
	var fx := AbilityVfx.new()
	fx.name = "VfxBolt"
	parent.add_child(fx)
	fx._play_bolt(from, to, color, on_hit, projectile, target)
	return fx


static func bolt_duration(from: Vector3, to: Vector3, arrow: bool = false) -> float:
	if arrow:
		return clampf(from.distance_to(to) / 20.0, 0.15, 0.35)
	return clampf(from.distance_to(to) / 40.0, 0.08, 0.3)


func _play_bolt(from: Vector3, to: Vector3, color: Color, on_hit: Callable, projectile: Mesh, target: Node3D) -> void:
	var travel := bolt_duration(from, to, projectile != null)
	var core := _sphere(from, 0.019 if projectile else 0.13, color.lightened(0.5), 0.95)
	var glow := _sphere(from, 0.046 if projectile else 0.24, color, 0.45)
	var lift := minf(from.distance_to(to) * 0.045, 0.32) if projectile else 0.0
	var shaft: MeshInstance3D
	if projectile != null:
		shaft = MeshInstance3D.new()
		shaft.name = "Arrow"
		shaft.mesh = projectile
		# Bind meshes point along +Z in Godot. Put the tip at the leading light.
		var box := projectile.get_aabb()
		shaft.scale = Vector3(1.35, 1.35, 1.0)
		shaft.position = -box.get_center() * shaft.scale - Vector3.BACK * (box.size.z * 0.5)
		shaft.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		var paint := projectile.surface_get_material(0) as StandardMaterial3D
		if paint != null:
			# Keep the imported wood, metal and feathers. The flight highlight
			# belongs to this shot alone, never the shared skinned material.
			paint = paint.duplicate()
			paint.emission_enabled = true
			paint.emission = color
			paint.emission_energy_multiplier = 0.45
			shaft.material_override = paint
		core.add_child(shaft)
	var trail := _particles(from, color, 18, 0.25, Vector3.ZERO, 0.4, 0.09, 180.0)
	trail.one_shot = false
	trail.explosiveness = 0.0
	add_child(trail)
	# Follow a moving enemy without extending the confirmed hit's travel time.
	var offset := target.to_local(to) if target != null else Vector3.ZERO
	var place := func(progress: float) -> void:
		var end := target.to_global(offset) if is_instance_valid(target) else to
		var at := from.lerp(end, progress) + Vector3.UP * (4.0 * lift * progress * (1.0 - progress))
		core.position = at
		glow.position = at
		trail.position = at
		if projectile != null and not end.is_equal_approx(from):
			var tangent := end - from + Vector3.UP * (4.0 * lift * (1.0 - 2.0 * progress))
			core.basis = Basis(Quaternion(Vector3.BACK, tangent.normalized()))
	place.call(0.0)
	var flight := create_tween()
	flight.tween_method(place, 0.0, 1.0, travel)
	flight.tween_callback(func() -> void:
		if shaft != null and is_instance_valid(target):
			_lodge_arrow(shaft, target)
		core.visible = false
		glow.visible = false
		trail.emitting = false
		_flash(core.position, 0.17 if projectile else 0.45, color, 0.14 if projectile else 0.3)
		if on_hit.is_valid():
			on_hit.call()
	)
	_free_after(travel + (ARROW_HOLD if projectile else 0.4))


func _lodge_arrow(shaft: MeshInstance3D, target: Node3D) -> void:
	# Keep ownership under the effect for VFX toggles, resets and cleanup.
	# Follow the target's local frame, including the training board's wobble.
	shaft.reparent(self)
	var embedded := target.global_transform.affine_inverse() * shaft.global_transform
	var paint := shaft.material_override as StandardMaterial3D
	if paint != null:
		paint.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	var settle := func(time: float) -> void:
		if not is_instance_valid(target) or not target.is_inside_tree():
			shaft.hide()
			return
		shaft.global_transform = target.global_transform * embedded
		if paint != null:
			paint.emission_energy_multiplier = lerpf(0.45, 0.22, smoothstep(0.0, 0.15, time))
			paint.albedo_color.a = 1.0 - smoothstep(ARROW_HOLD - 0.13, ARROW_HOLD, time)
	var hold := create_tween()
	hold.tween_method(settle, 0.0, ARROW_HOLD, ARROW_HOLD)
	hold.tween_callback(shaft.hide)


## Let the original fades run while hidden. Cast indicators and area effects stay visible.
func show_cosmetic_rings(shown: bool) -> void:
	for ring in _cosmetic_rings:
		ring.visible = shown


func _opacity() -> float:
	return _burst_opacity


func cancel() -> void:
	# Vertices are placed in world space. Scaling the parent would pull a
	# cancelled meteor across the map towards (0, 0, 0).
	hide()
	queue_free()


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


func _play_resolved(style: Dictionary, origin: Vector3, pos: Vector3, radius: float,
		targets: Array, release: Vector3, blade_weight: Callable) -> void:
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
		"shout":
			_shout(origin, maxf(radius, 2.0), style, blade_weight)
		"heal":
			var light := release if release.is_finite() else origin + Vector3.UP * 1.5
			for t in _or_pos(targets, pos):
				_beam(light, Vector3(t) + Vector3.UP, acc, 0.35)
				_expanding_ring(Vector3(t), 1.1, col, 0.5)
				add_child(_particles(Vector3(t) + Vector3.UP * 0.3, col, 36, 1.0, Vector3.UP, 2.4, 0.09, 25.0))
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


func _shout(at: Vector3, radius: float, style: Dictionary, blade_weight: Callable) -> void:
	var fade := Callable()
	if style.has("clear_grip") and blade_weight.is_valid():
		# A cut can start after the buff resolves. Keep the lower multiplier
		# for this burst's remaining fade so recovery never flashes a second time.
		fade = func(alpha: float, mat: StandardMaterial3D) -> void:
			if _burst_opacity > style.cut_opacity and blade_weight.is_valid():
				var weight := float(blade_weight.call(style.clear_grip))
				_burst_opacity = minf(_burst_opacity, lerpf(1.0, style.cut_opacity, weight))
			mat.albedo_color.a = alpha * _burst_opacity
	var outer := _expanding_ring(at, radius, style.color, 0.6, fade)
	var inner := _expanding_ring(at, radius * 0.6, style.accent, 0.45, fade)
	if style.get("cosmetic_rings", false):
		_cosmetic_rings = [outer, inner]
	var motes := _particles(at + Vector3.UP * 1.2, style.color, 30, 0.6, Vector3.UP, 3.0, 0.1, 180.0)
	add_child(motes)
	if fade.is_valid():
		# Each mote already has its own age gradient on the vertex color.
		create_tween().tween_method(fade.bind(motes.mesh.material), 1.0, 1.0, motes.lifetime)


func _expanding_ring(at: Vector3, radius: float, color: Color, duration: float, fade: Callable = Callable()) -> MeshInstance3D:
	var ring := _ring(at, radius, color, maxf(0.12, radius * 0.06))
	ring.scale = Vector3(0.15, 0.25, 0.15)
	create_tween().tween_property(ring, "scale", Vector3(1, 0.25, 1), duration).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_CUBIC)
	if fade.is_valid():
		create_tween().tween_method(fade.bind(ring.material_override), 0.9, 0.0, duration + 0.25)
	else:
		_fade(ring, 0.9, 0.0, duration + 0.25)
	return ring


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


func _sparks(at: Vector3, color: Color) -> void:
	_flash(at, 0.105, color.lightened(0.6), 0.11)
	# A few tapered streaks give the impact a sharp edge at gameplay zoom.
	var rays := ImmediateMesh.new()
	rays.surface_begin(Mesh.PRIMITIVE_TRIANGLES)
	var count := 6
	for i in count:
		var axis := Vector3.RIGHT.rotated(Vector3.BACK, TAU * i / count + 0.38 + 0.16 * sin(i * 2.1))
		var side := axis.cross(Vector3.BACK) * 0.036
		var length := 0.86 + 0.24 * sin(i * 4.3)
		rays.surface_set_color(Color(color.lightened(0.55), 0.9))
		rays.surface_add_vertex(axis * 0.17 - side)
		rays.surface_add_vertex(axis * 0.17 + side)
		rays.surface_set_color(Color(color, 0.0))
		rays.surface_add_vertex(axis * length)
	rays.surface_end()
	var flare := _mesh(rays, at, Color.WHITE, 1.0)
	var mat := flare.material_override as StandardMaterial3D
	mat.vertex_color_use_as_albedo = true
	mat.vertex_color_is_srgb = true
	mat.billboard_mode = BaseMaterial3D.BILLBOARD_ENABLED
	mat.billboard_keep_scale = true
	var size := 0.43
	var duration := 0.12
	flare.scale = Vector3.ONE * size * 0.36
	create_tween().tween_property(flare, "scale", Vector3.ONE * size, duration).set_trans(Tween.TRANS_CUBIC).set_ease(Tween.EASE_OUT)
	_fade(flare, 1.0, 0.0, duration)
	var spray := _particles(at, color.lightened(0.35), 8, 0.18, Vector3.UP, 3.6, 0.068, 125.0)
	spray.gravity = Vector3.DOWN * 7.0
	add_child(spray)


func _shards(at: Vector3, color: Color) -> void:
	for i in 6:
		var prism := PrismMesh.new()
		prism.size = Vector3(0.18, 0.7, 0.18)
		var a := TAU * i / 6.0
		var mi := _mesh(prism, at + Vector3(sin(a) * 0.55, 0.3, cos(a) * 0.55), color, 0.8)
		mi.rotation = Vector3(0.35 * cos(a), 0, -0.35 * sin(a))
		_fade(mi, 0.8, 0.0, 1.0)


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
	# Some compatibility renderers discard per-particle scale on billboards.
	# Give the quad its real dimensions so a spark can't obscure the shot.
	p.scale_amount_min = 0.6
	p.scale_amount_max = 1.0
	var quad := QuadMesh.new()
	quad.size = Vector2.ONE * size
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
	# Lifetime follows the same pause state as the motion it owns.
	var lifetime := create_tween()
	lifetime.tween_interval(secs + LIFETIME_PAD)
	lifetime.tween_callback(queue_free)


static func _or_pos(targets: Array, pos: Vector3) -> Array:
	return targets if not targets.is_empty() else [pos]
