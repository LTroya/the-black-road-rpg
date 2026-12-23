class_name WorldEntity
extends Node3D
## Layer 3 thin visual actor representing a single `EntitySnapshot` from Layer 2.
##
## Features:
## - Smooth 60–144 FPS snapshot interpolation from 20–30 Hz server ticks (ring buffer with
##   configurable render delay + teleport snap threshold).
## - Rigged hero model from `res://assets/models/characters/<visual_rig_id>.glb` (see
##   `CharacterRig`) with Idle/Run/Attack/Hit/Death + signature clips; falls back to a stylized
##   low-poly silhouette (hero vs. training dummy vs. generic actor) when no rig exists.
## - Selection/hover ground ring, overhead HP/resource bars, hit-flash & attack-lunge feedback.

## Auto-attacks from at least this far are shown as cast + bolt instead of a weapon swing.
const RANGED_ATTACK_MIN_RANGE := 4.0
const INTERPOLATION_DELAY_SECS := 0.075
const TELEPORT_SNAP_DISTANCE := 8.0
const MAX_SNAPSHOT_BUFFER := 16
const DEFAULT_MODEL_HEIGHT := 2.1
const DEFAULT_FOOTPRINT := 0.8
const DUMMY_FACE_CENTER := Vector3(0.0, 1.21, 0.23)
const DUMMY_FACE_PITCH := 1.15
## Presentation only. The server owns melee reach, attack timing and area radii.
const BOSS_SCALE := 1.16
const BAR_WIDTH := 1.4
## Bar ratio per second when filling (heals, regen) and when the damage trail drains.
const BAR_FILL_RATE := 1.6
const TRAIL_DRAIN_RATE := 1.1
const TRAIL_HOLD_SECS := 0.35

enum VisualRole {
	LOCAL_PLAYER,
	ALLY,
	DUMMY,
	HOSTILE,
}

var entity_id: int = 0
var display_name: String = ""
var visual_role: VisualRole = VisualRole.HOSTILE
var visual_rig_id: String = ""
## Monster rank from the server descriptor ("normal" / "elite" / "boss"; empty for players).
var rank: String = ""
var show_status_effects := true:
	set(enabled):
		show_status_effects = enabled
		if _rig != null:
			_rig.show_weapon_effects(enabled)

var hp: float = 100.0
var max_hp: float = 100.0
var resource: float = 0.0
var max_resource: float = 100.0
## "rage" / "energy" / "mana" for heroes (from the descriptor), empty for monsters.
var resource_type: String = ""
## Auto-attack reach from the descriptor; picks melee vs. ranged presentation.
var attack_range: float = 2.4
var active_statuses: Array = []
## Server hotbar (`Protocol.normalize_hotbar`), slot -> remaining cooldown, and current cast.
var abilities: Array = []
var cooldowns: Dictionary = {}
## Potion belt (`Protocol.normalize_belt`) and its group cooldowns (`{"potion": secs}`).
var belt: Array = []
var consumable_cooldowns: Dictionary = {}
var casting: Dictionary = {}

var _snapshots: Array[Dictionary] = []
var _clock_secs: float = 0.0
## Online play: snapshots carry server time and this clock says what server time to draw.
## Without it (tests, tools) samples are stamped with `_clock_secs`.
var render_clock: SnapshotClock = null
var show_nameplate := true
var show_selection_ring := true:
	set(shown):
		show_selection_ring = shown
		_update_ring_visual()
var _is_selected: bool = false
var _is_hovered: bool = false
var _hit_flash_timer: float = 0.0
var _wobble_timer: float = 0.0
var _lunge_timer: float = 0.0
var _visual_built: bool = false
var _rig: CharacterRig = null
var _last_pos: Vector3 = Vector3.ZERO
var _move_speed: float = 0.0
## Model height (m) and footprint radius (m); from the rig bounds, or the placeholder defaults.
var _model_height: float = DEFAULT_MODEL_HEIGHT
var _footprint: float = DEFAULT_FOOTPRINT

var _model_root: Node3D = null
var _body_meshes: Array[MeshInstance3D] = []
var _selection_ring: MeshInstance3D = null
var _selection_ring_mat: StandardMaterial3D = null
var _overhead_root: Node3D = null
var _hp_fill_mesh: MeshInstance3D = null
var _hp_fill_mat: StandardMaterial3D = null
var _hp_trail_mesh: MeshInstance3D = null
var _res_fill_mesh: MeshInstance3D = null
var _res_fill_mat: StandardMaterial3D = null
var _res_bg_mesh: MeshInstance3D = null
var _bar_bg_mesh: MeshInstance3D = null
## Displayed bar ratios ease toward the server values; the trail shows recent damage.
var _hp_shown: float = -1.0
var _pending_damage := 0.0
var _hp_trail: float = -1.0
var _trail_hold: float = 0.0
var _res_shown: float = -1.0
var _name_label: Label3D = null
var _preview_name := ""
var _status_label: Label3D = null
var _hit_flash_mat: StandardMaterial3D = null
var _status_overlay: StandardMaterial3D = null
var _shield_bubble: MeshInstance3D = null
var _status_markers: Dictionary = {}


func _ready() -> void:
	_hit_flash_mat = StandardMaterial3D.new()
	# Preserve the target's markings and the edge of the weapon at contact.
	_hit_flash_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_hit_flash_mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	_hit_flash_mat.albedo_color = Color(1.0, 0.79, 0.53, 0.0)
	_ensure_nodes()


func configure(id: int, role: VisualRole, label: String, rig_id: String = "", entity_rank: String = "") -> void:
	entity_id = id
	var role_changed := (visual_role != role) or (visual_rig_id != rig_id) or (rank != entity_rank)
	visual_role = role
	visual_rig_id = rig_id
	rank = entity_rank
	display_name = label if not label.is_empty() else _default_label(id, role)
	_ensure_nodes()
	if role_changed or not _visual_built:
		_preview_name = ""
		_rebuild_low_poly_mesh()
	_update_overhead_ui()
	_update_ring_visual()


## Cosmetic playground preview. The descriptor, collision capsule, selection
## ring, vitals and network identity always stay with the original character.
func preview_evolution(evolved: bool) -> bool:
	if visual_role != VisualRole.LOCAL_PLAYER or _rig == null:
		return false
	var id := visual_rig_id + ("_evolution" if evolved else "")
	if id == _rig.rig_id:
		return true
	var next := CharacterRig.create(id)
	if next == null:
		return false
	var previous := _rig
	previous.hide()
	previous.queue_free()
	_rig = next
	_model_root.add_child(_rig)
	_rig.show_weapon_effects(show_status_effects)
	_body_meshes.assign(_rig.meshes)
	for mesh in _body_meshes:
		mesh.material_overlay = _hit_flash_mat if _hit_flash_timer > 0.0 else _status_overlay
	_rig.inherit_playback(previous)
	return true


## Keep gallery titles out of the network identity and combat log. Leave
## room at the top of the silhouette for a raised staff or a floating focus.
func set_preview_name(title: String) -> void:
	_preview_name = title
	var clearance := 0.78 if is_ranged_attacker() else 0.38
	_overhead_root.position.y = maxf(_model_height, _rig.height() if _rig != null else 0.0) + clearance
	_update_overhead_ui()


## `server_secs`: the snapshot's server time (see `SnapshotClock`); otherwise it is stamped
## with the local clock.
func push_snapshot(snap: Dictionary, now_secs: float = -1.0, server_secs: float = -1.0) -> void:
	if now_secs >= 0.0:
		_clock_secs = now_secs
	var sample_time := server_secs if server_secs >= 0.0 else _clock_secs
	var next_pos: Vector3 = snap.get("pos", Vector3.ZERO)
	var next_facing: float = float(snap.get("facing_radians", 0.0))

	var was_alive := hp > 0.0
	hp = float(snap.get("hp", hp))
	# Let clicks reach the ground or a living enemy behind a finishing blow.
	# Fallen allies still need their click body for resurrection.
	if was_alive != (hp > 0.0) and is_hostile():
		var body := get_node_or_null("ClickBody") as StaticBody3D
		if body != null:
			body.collision_layer = InputController.ENTITY_COLLISION_MASK if hp > 0.0 else 0
	max_hp = maxf(1.0, float(snap.get("max_hp", max_hp)))
	resource = float(snap.get("resource", resource))
	max_resource = maxf(1.0, float(snap.get("max_resource", max_resource)))
	var maybe_resource := str(snap.get("resource_type", ""))
	if not maybe_resource.is_empty():
		resource_type = maybe_resource
	attack_range = float(snap.get("attack_range", attack_range))
	active_statuses = snap.get("active_statuses", [])
	var hotbar: Array = snap.get("abilities", [])
	if not hotbar.is_empty():
		abilities = hotbar
	cooldowns = snap.get("cooldowns", {})
	# Descriptors carry the belt, snapshots the belt's cooldowns.
	if snap.has("consumables"):
		belt = snap["consumables"]
	if snap.has("consumable_cooldowns"):
		consumable_cooldowns = snap["consumable_cooldowns"]
	casting = snap.get("casting", {})

	var maybe_name := str(snap.get("display_name", ""))
	if not maybe_name.is_empty():
		display_name = maybe_name

	if _snapshots.is_empty():
		position = next_pos
		_last_pos = next_pos
		rotation.y = next_facing
		_snapshots.append({
			"time": sample_time,
			"pos": next_pos,
			"facing": next_facing,
		})
	else:
		var last_pos: Vector3 = _snapshots[_snapshots.size() - 1]["pos"]
		if last_pos.distance_to(next_pos) >= TELEPORT_SNAP_DISTANCE:
			# Dash or waypoint teleport: clear stale samples and snap cleanly.
			_snapshots.clear()
			position = next_pos
			_last_pos = next_pos
			_move_speed = 0.0
			rotation.y = next_facing
		var newest: Dictionary = _snapshots[_snapshots.size() - 1] if not _snapshots.is_empty() else {}
		if not newest.is_empty() and sample_time <= float(newest["time"]):
			# Same tick again (a descriptor beside its snapshot): newer data, same moment.
			newest["pos"] = next_pos
			newest["facing"] = next_facing
		else:
			_snapshots.append({
				"time": sample_time,
				"pos": next_pos,
				"facing": next_facing,
			})
		while _snapshots.size() > MAX_SNAPSHOT_BUFFER:
			_snapshots.pop_front()

	_update_overhead_ui()
	_update_status_visuals()


func ability_for_slot(slot: String) -> Dictionary:
	for a in abilities:
		if str(a.get("slot", "")) == slot:
			return a
	return {}


func ability_by_id(ability_id: String) -> Dictionary:
	for a in abilities:
		if str(a.get("ability_id", "")) == ability_id:
			return a
	return {}


func set_selected(selected: bool) -> void:
	_is_selected = selected
	_update_ring_visual()


func set_hovered(hovered: bool) -> void:
	_is_hovered = hovered
	_update_ring_visual()


func is_hostile() -> bool:
	return visual_role in [VisualRole.HOSTILE, VisualRole.DUMMY]


## The latest snapshot already includes every confirmed hit. Mask only the
## amounts still in flight, so a DoT tick can't reveal another attack early.
## Targeting, player vitals and combat continue to use the original snapshot.
func wait_for_impact(amount: float) -> void:
	if is_hostile():
		_pending_damage += amount
		# The lethal snapshot arrived before this event. Keep the bar visible
		# through the final swing, including the first frame of its wind-up.
		if hp <= 0.0:
			_update_overhead_ui()


func displayed_hp() -> float:
	return minf(hp + _pending_damage, max_hp)


func at_impact(feedback: Callable) -> void:
	if _rig != null:
		_rig.at_impact(feedback)
	else:
		feedback.call()


## `flinch = false` (damage-over-time ticks) only flashes, so a cursed target keeps moving.
func trigger_hit_feedback(is_crit: bool = false, flinch: bool = true, arriving: float = 0.0) -> void:
	_pending_damage = maxf(0.0, _pending_damage - arriving)
	if is_zero_approx(_pending_damage):
		_pending_damage = 0.0
		if hp <= 0.0:
			_update_overhead_ui()
	_hit_flash_timer = 0.14 if is_crit else 0.09
	_hit_flash_mat.albedo_color.a = _hit_flash_timer * 4.0
	for mesh in _body_meshes:
		mesh.material_overlay = _hit_flash_mat
	if not flinch:
		return
	if _rig != null:
		_rig.play_hit()
	else:
		_wobble_timer = 0.24 if is_crit else 0.16


func is_ranged_attacker() -> bool:
	return attack_range >= RANGED_ATTACK_MIN_RANGE


## Resolve the current rig on every sample so a form swap carries the cut.
func blade_cut_weight(grip: StringName) -> float:
	return _rig.blade_cut_weight(grip) if _rig != null else 0.0


## Read the bow rest or the focus over the caster's hand at the release pose.
func get_cast_origin() -> Vector3:
	var forward := Vector3(sin(rotation.y), 0.0, cos(rotation.y))
	var fallback := global_position + Vector3.UP * (_model_height * 0.62) + forward * 0.55
	return _rig.projectile_origin(fallback) if _rig != null else fallback


## Called at the authored contact pose, once per confirmed basic hit.
func present_attack(parent: Node, target: WorldEntity, on_hit: Callable, effects_enabled: bool) -> void:
	if not is_ranged_attacker():
		if effects_enabled and _rig != null:
			var edge := _rig.blade_color()
			if edge.a > 0.0:
				var point := target.melee_contact(global_position, _rig.blade_tip_at_contact())
				AbilityVfx.spawn_clash(parent, point, edge)
		on_hit.call()
		return
	# An in-flight arrow keeps its painted mesh even if the player switches forms.
	var origin := get_cast_origin()
	var mesh := _rig.projectile_mesh if _rig != null else null
	var end := target.weapon_contact(origin) if mesh else target.get_head_world_position() - Vector3.UP * 0.5
	if not effects_enabled:
		get_tree().create_timer(AbilityVfx.bolt_duration(origin, end, mesh != null), false).timeout.connect(on_hit)
		return
	var color := _rig.projectile_color if _rig != null else AbilityVfx.DEFAULT_BOLT_COLOR
	AbilityVfx.spawn_bolt(parent, origin, end, color, on_hit, mesh, target._model_root if mesh else target)


## Project the active blade onto the visible paint. From the side the tip
## often passes behind the tilted board, especially on a downward cut.
func melee_contact(origin: Vector3, tip: Vector3) -> Vector3:
	if visual_role != VisualRole.DUMMY or not tip.is_finite():
		return weapon_contact(origin)
	var camera := get_viewport().get_camera_3d()
	if camera == null or camera.is_position_behind(tip):
		return weapon_contact(origin)
	var normal := Vector3.UP.rotated(Vector3.RIGHT, DUMMY_FACE_PITCH)
	var face := _model_root.to_global(DUMMY_FACE_CENTER + normal * 0.218)
	normal = (_model_root.global_basis * normal).normalized()
	var pixel := camera.unproject_position(tip)
	var ray := camera.project_ray_normal(pixel)
	if ray.dot(normal) >= -0.05:
		return weapon_contact(origin)
	var point: Variant = Plane(normal, face).intersects_ray(camera.project_ray_origin(pixel), ray)
	if point == null or face.distance_to(point) > 0.85:
		return weapon_contact(origin)
	return face + (Vector3(point) - face).limit_length(0.54)


## Aim for the board or the near side of the torso. Leave enough shaft
## outside a large target to see the fletching after the hit.
func weapon_contact(origin: Vector3) -> Vector3:
	if visual_role == VisualRole.DUMMY:
		var local := _model_root.to_local(origin)
		var side := Vector2(local.x, local.z).normalized()
		var normal := Vector3.UP.rotated(Vector3.RIGHT, DUMMY_FACE_PITCH)
		# Aim near the rim from the side and at the bullseye from the front.
		# The stacked paint layers sit farther forward near the centre.
		var depth := lerpf(0.218, 0.158, absf(side.x)) if side.y > -0.3 else -0.078
		return _model_root.to_global(DUMMY_FACE_CENTER + Vector3.RIGHT * (side.x * 0.48) + normal * depth)
	var side := origin - global_position
	side.y = 0.0
	return global_position + Vector3.UP * (_model_height * 0.6) + side.normalized() * (_footprint * 0.38)


## Direct spell artwork is centred one metre above its local origin.
## Keep the charge and its strike on the same visible surface.
func spell_focus(origin: Vector3) -> Vector3:
	return weapon_contact(origin) - Vector3.UP if is_hostile() else global_position


func trigger_attack_feedback() -> void:
	if _rig != null:
		_rig.play_attack(is_ranged_attacker())
	else:
		_lunge_timer = 0.16


func trigger_cast_feedback(ability_id: String, yields_to_melee: bool = false) -> void:
	if _rig != null:
		_rig.play_cast(ability_id, yields_to_melee)
	else:
		_lunge_timer = 0.16


## Level-up flourish: a golden pillar of light that rises and fades (presentation only).
func trigger_level_up() -> void:
	var pillar := MeshInstance3D.new()
	var mesh := CylinderMesh.new()
	mesh.top_radius = _footprint * 0.9
	mesh.bottom_radius = _footprint * 1.1
	mesh.height = _model_height * 1.6
	mesh.cap_top = false
	mesh.cap_bottom = false
	pillar.mesh = mesh
	var mat := StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.cull_mode = BaseMaterial3D.CULL_DISABLED
	mat.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	mat.albedo_color = Color(1.0, 0.82, 0.35, 0.55)
	pillar.material_override = mat
	pillar.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	pillar.position = Vector3(0.0, mesh.height * 0.5, 0.0)
	add_child(pillar)
	var tween := create_tween().set_parallel(true)
	tween.tween_property(pillar, "scale", Vector3(1.6, 1.25, 1.6), 1.1).from(Vector3(0.4, 0.2, 0.4)).set_ease(Tween.EASE_OUT).set_trans(Tween.TRANS_CUBIC)
	tween.tween_property(mat, "albedo_color:a", 0.0, 1.1).set_ease(Tween.EASE_IN)
	tween.chain().tween_callback(pillar.queue_free)


## Boss telegraph: play the matching signature clip timed so its impact lands on detonation.
func trigger_telegraph_windup(skill_id: String, impact_in_secs: float) -> void:
	if _rig != null:
		_rig.play_cast_timed(skill_id, impact_in_secs)


func trigger_cast_interrupted() -> void:
	if _rig != null:
		_rig.cancel_oneshot()


func has_rig() -> bool:
	return _rig != null


func sample_interpolated_pose(render_time: float) -> Dictionary:
	if _snapshots.is_empty():
		return {"pos": position, "facing": rotation.y}
	if _snapshots.size() == 1:
		return {"pos": _snapshots[0]["pos"], "facing": _snapshots[0]["facing"]}

	# Prune snapshots older than what we need for bracketing `render_time`.
	while _snapshots.size() >= 2 and float(_snapshots[1]["time"]) <= render_time:
		_snapshots.pop_front()

	if _snapshots.size() == 1 or render_time <= float(_snapshots[0]["time"]):
		return {"pos": _snapshots[0]["pos"], "facing": _snapshots[0]["facing"]}

	var a := _snapshots[0]
	var b := _snapshots[1]
	var span := float(b["time"]) - float(a["time"])
	var t := 1.0 if span <= 0.0001 else clampf((render_time - float(a["time"])) / span, 0.0, 1.0)
	return {
		"pos": Vector3(a["pos"]).lerp(Vector3(b["pos"]), t),
		"facing": lerp_angle(float(a["facing"]), float(b["facing"]), t),
	}


func get_head_world_position() -> Vector3:
	return global_position + Vector3(0.0, _model_height + 0.15, 0.0)


func get_model_height() -> float:
	return _model_height


## Nameplate tint by monster rank; players and plain monsters keep the default white.
static func rank_color(entity_rank: String) -> Color:
	match entity_rank:
		"elite":
			return Color(1.0, 0.72, 0.28)
		"boss":
			return Color(1.0, 0.36, 0.42)
	return Color(1, 1, 1)


func _process(delta: float) -> void:
	_clock_secs += delta
	var turn := 0.0
	if not _snapshots.is_empty():
		var render_time := _clock_secs - INTERPOLATION_DELAY_SECS
		if render_clock != null and render_clock.is_synced():
			render_time = render_clock.render_time(SnapshotClock.local_now())
		var pose := sample_interpolated_pose(render_time)
		var target_pos: Vector3 = pose["pos"]
		var target_facing: float = float(pose["facing"])
		position = position.lerp(target_pos, clampf(delta * 26.0, 0.0, 1.0))
		turn = angle_difference(rotation.y, target_facing)
		rotation.y = lerp_angle(rotation.y, target_facing, clampf(delta * 22.0, 0.0, 1.0))

	if _rig != null:
		var step := position - _last_pos
		step.y = 0.0
		var instant_speed := minf(step.length() / maxf(delta, 0.0001), 20.0)
		# The rendered position is already smoothed. Follow it closely enough
		# to plant the boots on arrival, even at different display frame rates.
		var response := 30.0 if instant_speed < _move_speed else 22.0
		_move_speed = lerpf(_move_speed, instant_speed, 1.0 - exp(-response * delta))
		_rig.set_dead(displayed_hp() <= 0.0)
		_rig.update_locomotion(_move_speed, delta, turn)
	_last_pos = position

	_animate_feedback(delta)
	_animate_bars(delta)


func _animate_feedback(delta: float) -> void:
	if _model_root == null:
		return

	if _hit_flash_timer > 0.0:
		_hit_flash_timer = maxf(0.0, _hit_flash_timer - delta)
		_hit_flash_mat.albedo_color.a = _hit_flash_timer * 4.0
		if _hit_flash_timer <= 0.0:
			for mi in _body_meshes:
				mi.material_overlay = _status_overlay

	var offset := Vector3.ZERO
	var tilt := Vector3.ZERO

	if _wobble_timer > 0.0:
		_wobble_timer = maxf(0.0, _wobble_timer - delta)
		var intensity := _wobble_timer / 0.24
		tilt.z = sin(_wobble_timer * 55.0) * 0.22 * intensity
		tilt.x = -0.14 * intensity

	if _lunge_timer > 0.0:
		_lunge_timer = maxf(0.0, _lunge_timer - delta)
		var p := sin((_lunge_timer / 0.16) * PI)
		offset.z += 0.36 * p
		tilt.x += 0.16 * p

	_model_root.position = offset
	_model_root.rotation = tilt


func _ensure_nodes() -> void:
	if _model_root == null:
		_model_root = get_node_or_null("ModelRoot") as Node3D
		if _model_root == null:
			_model_root = Node3D.new()
			_model_root.name = "ModelRoot"
			add_child(_model_root)

	if _selection_ring == null:
		_selection_ring = get_node_or_null("SelectionRing") as MeshInstance3D
		if _selection_ring == null:
			_selection_ring = MeshInstance3D.new()
			_selection_ring.name = "SelectionRing"
			var torus := TorusMesh.new()
			torus.inner_radius = 0.80
			torus.outer_radius = 0.89
			torus.rings = 24
			torus.ring_segments = 8
			_selection_ring.mesh = torus
			_selection_ring.position = Vector3(0.0, 0.05, 0.0)
			_selection_ring.scale = Vector3(1.0, 0.2, 1.0)
			add_child(_selection_ring)
		_selection_ring_mat = StandardMaterial3D.new()
		_selection_ring_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		_selection_ring_mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		_selection_ring.material_override = _selection_ring_mat

	if _overhead_root == null:
		_overhead_root = get_node_or_null("OverheadUI") as Node3D
		if _overhead_root == null:
			_overhead_root = Node3D.new()
			_overhead_root.name = "OverheadUI"
			_overhead_root.position = Vector3(0.0, 2.38, 0.0)
			add_child(_overhead_root)
		_build_overhead_bars()

	# Bind this entity's metadata onto the clickable body for InputController raycasts.
	var click_body := get_node_or_null("ClickBody") as StaticBody3D
	if click_body != null:
		click_body.set_meta("entity_id", entity_id)


func _build_overhead_bars() -> void:
	for child in _overhead_root.get_children():
		child.queue_free()
	_bar_bg_mesh = _bar_quad(Vector2(BAR_WIDTH + 0.08, 0.17), Vector3(0.0, 0.03, 0.0), Color(0.05, 0.06, 0.08, 0.9), 1)
	_hp_trail_mesh = _bar_quad(Vector2(BAR_WIDTH, 0.12), Vector3(0.0, 0.03, 0.0), Color(1.0, 0.86, 0.55), 2)
	_hp_fill_mesh = _bar_quad(Vector2(BAR_WIDTH, 0.12), Vector3(0.0, 0.03, 0.0), Color(0.24, 0.82, 0.42), 3)
	_hp_fill_mat = _hp_fill_mesh.material_override
	_res_bg_mesh = _bar_quad(Vector2(BAR_WIDTH + 0.08, 0.08), Vector3(0.0, -0.085, 0.0), Color(0.05, 0.06, 0.08, 0.9), 1)
	_res_fill_mesh = _bar_quad(Vector2(BAR_WIDTH, 0.05), Vector3(0.0, -0.085, 0.0), resource_color(resource_type), 3)
	_res_fill_mat = _res_fill_mesh.material_override

	# Name label above bar
	_name_label = Label3D.new()
	_name_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_name_label.no_depth_test = true
	_name_label.font_size = 34
	_name_label.pixel_size = 0.0055
	_name_label.outline_size = 8
	_name_label.position = Vector3(0.0, 0.28, 0.0)
	_name_label.render_priority = 4
	_overhead_root.add_child(_name_label)

	# Active status badge line
	_status_label = Label3D.new()
	_status_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_status_label.no_depth_test = true
	_status_label.font_size = 26
	_status_label.pixel_size = 0.0048
	_status_label.outline_size = 6
	_status_label.modulate = Color(1.0, 0.84, 0.42)
	_status_label.position = Vector3(0.0, 0.50, 0.0)
	_status_label.render_priority = 4
	_overhead_root.add_child(_status_label)


func _rebuild_low_poly_mesh() -> void:
	for child in _model_root.get_children():
		child.queue_free()
	_body_meshes.clear()
	_rig = null
	_model_height = DEFAULT_MODEL_HEIGHT
	_footprint = DEFAULT_FOOTPRINT

	if visual_role != VisualRole.DUMMY:
		_rig = CharacterRig.create(visual_rig_id)
		if _rig != null:
			_model_root.add_child(_rig)
			_rig.show_weapon_effects(show_status_effects)
			_body_meshes.append_array(_rig.meshes)
			_model_height = clampf(_rig.height(), 0.8, 8.0)
			_footprint = clampf(_rig.footprint_radius(), 0.4, 4.0)
			_visual_built = true
			_fit_to_model()
			return

	match visual_role:
		VisualRole.LOCAL_PLAYER, VisualRole.ALLY:
			var primary := Color(0.20, 0.52, 0.78) if visual_role == VisualRole.LOCAL_PLAYER else Color(0.28, 0.68, 0.52)
			var accent := Color(0.86, 0.68, 0.28)
			var steel := Color(0.68, 0.72, 0.78)
			var dark := Color(0.16, 0.18, 0.24)
			# Boots / legs
			_add_part(BoxMesh.new(), Vector3(0.26, 0.6, 0.28), Vector3(-0.18, 0.3, 0.0), dark)
			_add_part(BoxMesh.new(), Vector3(0.26, 0.6, 0.28), Vector3(0.18, 0.3, 0.0), dark)
			# Cuirass torso
			_add_part(BoxMesh.new(), Vector3(0.72, 0.82, 0.44), Vector3(0.0, 0.98, 0.0), primary)
			# Pauldrons
			_add_part(BoxMesh.new(), Vector3(0.32, 0.30, 0.38), Vector3(-0.48, 1.24, 0.0), accent)
			_add_part(BoxMesh.new(), Vector3(0.32, 0.30, 0.38), Vector3(0.48, 1.24, 0.0), accent)
			# Helm + crest
			_add_part(BoxMesh.new(), Vector3(0.44, 0.44, 0.44), Vector3(0.0, 1.62, 0.0), steel)
			_add_part(BoxMesh.new(), Vector3(0.12, 0.24, 0.48), Vector3(0.0, 1.90, -0.04), Color(0.78, 0.22, 0.18))
			# Shield (left) & Greatsword pointing +Z (forward) so facing is unmistakable
			_add_part(BoxMesh.new(), Vector3(0.12, 0.72, 0.56), Vector3(-0.56, 0.96, 0.18), accent)
			_add_part(BoxMesh.new(), Vector3(0.10, 0.12, 1.15), Vector3(0.50, 0.98, 0.58), steel)
		VisualRole.DUMMY:
			_build_dummy()
		VisualRole.HOSTILE:
			var crimson := Color(0.68, 0.18, 0.20)
			var obsidian := Color(0.16, 0.14, 0.18)
			var ember := Color(0.95, 0.45, 0.16)
			_add_part(BoxMesh.new(), Vector3(0.78, 1.05, 0.52), Vector3(0.0, 0.92, 0.0), obsidian)
			_add_part(BoxMesh.new(), Vector3(0.92, 0.34, 0.46), Vector3(0.0, 1.35, 0.0), crimson)
			_add_part(BoxMesh.new(), Vector3(0.46, 0.46, 0.46), Vector3(0.0, 1.74, 0.0), crimson)
			_add_part(BoxMesh.new(), Vector3(0.32, 0.12, 0.12), Vector3(0.0, 1.76, 0.24), ember)

	_visual_built = true
	_fit_to_model()


## Places the overhead UI just above the model and sizes the selection ring and click capsule
## to its footprint, so a 3 m boss is as easy to read and click as a 1.5 m grovekin.
func _fit_to_model() -> void:
	var factor := BOSS_SCALE if rank == "boss" else 1.0
	_model_root.scale = Vector3.ONE * factor
	_model_height *= factor
	_footprint *= factor
	if _overhead_root != null:
		_overhead_root.position = Vector3(0.0, _model_height + 0.3, 0.0)
		var plate := 1.35 if rank == "boss" else 1.0
		_overhead_root.scale = Vector3.ONE * plate
	if _selection_ring != null:
		var ring := maxf(1.0, _footprint / 0.8)
		_selection_ring.scale = Vector3(ring, 0.2, ring)
	var click_shape := get_node_or_null("ClickBody/ClickShape") as CollisionShape3D
	if click_shape != null and click_shape.shape is CapsuleShape3D:
		var capsule := (click_shape.shape as CapsuleShape3D).duplicate() as CapsuleShape3D
		capsule.radius = clampf(_footprint * 0.75, 0.5, 2.5)
		capsule.height = maxf(capsule.radius * 2.0, _model_height)
		click_shape.shape = capsule
		click_shape.position = Vector3(0.0, _model_height * 0.5, 0.0)


func _build_dummy() -> void:
	var oak := Color("70412d")
	var iron := Color("35353b")
	var brass := Color("b47d42")
	var red := Color("772122")
	var linen := Color("a38e66")
	_add_part(CylinderMesh.new(), Vector3(0.83, 0.16, 0.94), Vector3.UP * 0.08, iron)
	_add_part(CylinderMesh.new(), Vector3(0.49, 0.16, 0.74), Vector3.UP * 0.24, oak)
	_add_part(CylinderMesh.new(), Vector3(0.27, 1.54, 0.30), Vector3.UP * 1.05, oak)
	for y in [0.33, 0.62, 1.70]:
		_add_part(CylinderMesh.new(), Vector3(0.36, 0.08, 0.36), Vector3.UP * y, brass)
	_add_part(BoxMesh.new(), Vector3(1.68, 0.18, 0.20), Vector3.UP * 1.32, oak)
	for side in [-1, 1]:
		_add_part(BoxMesh.new(), Vector3(0.14, 0.23, 0.24), Vector3(0.76 * side, 1.32, 0), iron)
		_add_part(BoxMesh.new(), Vector3(0.13, 0.38, 0.06), Vector3(0.63 * side, 1.18, 0.13), red)
	_add_part(CylinderMesh.new(), Vector3(0.31, 0.25, 0.45), Vector3.UP * 1.89, iron)
	_add_part(CylinderMesh.new(), Vector3(0.47, 0.05, 0.51), Vector3.UP * 1.83, brass)
	# Cant the face upward so the target is legible from the isometric camera.
	var normal := Vector3.UP.rotated(Vector3.RIGHT, DUMMY_FACE_PITCH)
	var center := DUMMY_FACE_CENTER
	for layer in [[1.13, 0.16, oak], [1.11, 0.10, brass], [1.02, 0.05, red],
			[0.82, 0.04, linen], [0.61, 0.03, red], [0.38, 0.02, linen], [0.21, 0.015, red]]:
		var disk := CylinderMesh.new()
		var size := Vector3(layer[0], layer[1], layer[0])
		var part := _add_part(disk, size, center, layer[2])
		part.rotation.x = DUMMY_FACE_PITCH
		disk.radial_segments = 20
		center += normal * (float(layer[1]) * 0.5 + 0.002)


func _add_part(mesh: PrimitiveMesh, dims: Vector3, pos: Vector3, color: Color) -> MeshInstance3D:
	if mesh is BoxMesh:
		(mesh as BoxMesh).size = dims
	elif mesh is CylinderMesh:
		var cyl := mesh as CylinderMesh
		cyl.top_radius = dims.x * 0.5
		cyl.bottom_radius = dims.z * 0.5
		cyl.height = dims.y
		cyl.radial_segments = 8

	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.roughness = 0.72
	mat.metallic = 0.18

	var mi := MeshInstance3D.new()
	mi.mesh = mesh
	mi.material_override = mat
	mi.position = pos
	_model_root.add_child(mi)
	_body_meshes.append(mi)
	return mi


func _update_overhead_ui() -> void:
	if _hp_fill_mesh == null:
		return
	var friendly := visual_role == VisualRole.LOCAL_PLAYER or visual_role == VisualRole.ALLY
	_hp_fill_mat.albedo_color = Color(0.22, 0.84, 0.44) if friendly else Color(0.88, 0.24, 0.22)
	# Corpses keep their name for a moment but lose the bars.
	var alive := displayed_hp() > 0.0
	for mesh in [_bar_bg_mesh, _hp_trail_mesh, _hp_fill_mesh]:
		mesh.visible = alive and show_nameplate
	_name_label.visible = show_nameplate
	var show_res := show_nameplate and alive and friendly and max_resource > 1.0
	_res_bg_mesh.visible = show_res
	_res_fill_mesh.visible = show_res
	_res_fill_mat.albedo_color = resource_color(resource_type)
	if _hp_shown < 0.0:
		_hp_shown = hp_ratio()
		_hp_trail = _hp_shown
		_res_shown = resource_ratio()
		_apply_bar_ratios()

	_name_label.text = display_name if _preview_name.is_empty() else _preview_name
	_name_label.modulate = rank_color(rank)
	if active_statuses.is_empty():
		_status_label.text = ""
	else:
		var parts: PackedStringArray = []
		for st in active_statuses:
			if typeof(st) == TYPE_DICTIONARY:
				var sid := str(st.get("status_id", ""))
				var stacks := int(st.get("stacks", 1))
				var rem := float(st.get("remaining_secs", 0.0))
				var badge := sid.replace("_", " ").capitalize()
				if stacks > 1:
					badge += " ×%d" % stacks
				if rem < 60.0:
					badge += " %.1fs" % rem
				parts.append(badge)
		_status_label.text = " | ".join(parts)


func hp_ratio() -> float:
	return clampf(hp / maxf(1.0, max_hp), 0.0, 1.0)


func resource_ratio() -> float:
	return clampf(resource / maxf(1.0, max_resource), 0.0, 1.0)


func get_shown_hp_ratio() -> float:
	return _hp_shown


## Bars ease toward the latest server values (never past them): drops show at once with a
## fading trail, heals and regen fill smoothly.
func _animate_bars(delta: float) -> void:
	if _hp_fill_mesh == null or _hp_shown < 0.0:
		return
	var cam := get_viewport().get_camera_3d() if is_inside_tree() else null
	if cam != null:
		_overhead_root.global_basis = cam.global_basis
	var hp_target := clampf(displayed_hp() / maxf(1.0, max_hp), 0.0, 1.0)
	if hp_target < _hp_shown:
		_hp_shown = hp_target
		_trail_hold = TRAIL_HOLD_SECS
	else:
		_hp_shown = move_toward(_hp_shown, hp_target, delta * BAR_FILL_RATE)
	if _trail_hold > 0.0:
		_trail_hold -= delta
	else:
		_hp_trail = move_toward(_hp_trail, _hp_shown, delta * TRAIL_DRAIN_RATE)
	_hp_trail = maxf(_hp_trail, _hp_shown)
	_res_shown = move_toward(_res_shown, resource_ratio(), delta * BAR_FILL_RATE * 1.5)
	_apply_bar_ratios()


func _apply_bar_ratios() -> void:
	_set_bar_ratio(_hp_fill_mesh, _hp_shown)
	_set_bar_ratio(_hp_trail_mesh, _hp_trail)
	_set_bar_ratio(_res_fill_mesh, _res_shown)


## Left-anchored fill: scale the quad and slide it so its left edge stays put.
static func _set_bar_ratio(mesh: MeshInstance3D, ratio: float) -> void:
	var r := clampf(ratio, 0.0, 1.0)
	mesh.scale.x = maxf(0.001, r)
	mesh.position.x = -BAR_WIDTH * (1.0 - r) * 0.5


func _bar_quad(size: Vector2, pos: Vector3, color: Color, priority: int) -> MeshInstance3D:
	var mat := StandardMaterial3D.new()
	mat.albedo_color = color
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	# Transparent so render_priority orders background < trail < fill without depth testing.
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.no_depth_test = true
	mat.render_priority = priority
	var mi := MeshInstance3D.new()
	var quad := QuadMesh.new()
	quad.size = size
	mi.mesh = quad
	mi.material_override = mat
	mi.position = pos
	_overhead_root.add_child(mi)
	return mi


static func resource_color(kind: String) -> Color:
	match kind:
		"rage":
			return Color(0.9, 0.26, 0.2)
		"energy":
			return Color(0.98, 0.84, 0.26)
		"mana":
			return Color(0.26, 0.52, 1.0)
	return Color(0.92, 0.62, 0.18)


static func resource_name(kind: String) -> String:
	match kind:
		"rage":
			return "Rage"
		"energy":
			return "Energy"
		"mana":
			return "Mana"
	return "Resource"


## Status look comes from `AbilityVfx.STATUS_STYLES`; shields show as a bubble while they hold.
func _update_status_visuals() -> void:
	if _model_root == null:
		return
	var tint := Color(0, 0, 0, 0)
	var shield := 0.0
	var present := {}
	for st in active_statuses:
		if not show_status_effects:
			break
		if typeof(st) != TYPE_DICTIONARY:
			continue
		var sid := str(st.get("status_id", ""))
		shield += float(st.get("shield", 0.0))
		var style: Dictionary = AbilityVfx.STATUS_STYLES.get(sid, {})
		if style.has("tint") and tint.a == 0.0:
			tint = style["tint"]
		if style.has("marker") or style.has("halo"):
			present[sid] = style

	var current_tint := _status_overlay.albedo_color if _status_overlay != null else Color(0, 0, 0, 0)
	if tint != current_tint:
		_status_overlay = null
		if tint.a > 0.0:
			_status_overlay = StandardMaterial3D.new()
			_status_overlay.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
			_status_overlay.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
			_status_overlay.albedo_color = tint
		if _hit_flash_timer <= 0.0:
			for mi in _body_meshes:
				if is_instance_valid(mi):
					mi.material_overlay = _status_overlay

	_set_shield_bubble(shield > 0.0)

	for sid in _status_markers.keys():
		if not present.has(sid):
			(_status_markers[sid] as Node3D).queue_free()
			_status_markers.erase(sid)
	var i := 0
	for sid in present.keys():
		if not _status_markers.has(sid):
			_status_markers[sid] = _make_status_marker(present[sid])
			add_child(_status_markers[sid])
		var marker: Node3D = _status_markers[sid]
		if not present[sid].has("halo"):
			marker.position = Vector3(-0.3 + 0.3 * i, _model_height, 0.0)
			i += 1


func _set_shield_bubble(visible_now: bool) -> void:
	if visible_now and _shield_bubble == null:
		_shield_bubble = MeshInstance3D.new()
		var sphere := SphereMesh.new()
		sphere.radius = 1.05
		sphere.height = 2.3
		_shield_bubble.mesh = sphere
		var mat := StandardMaterial3D.new()
		mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
		mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
		mat.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
		mat.cull_mode = BaseMaterial3D.CULL_DISABLED
		mat.albedo_color = Color(1.0, 0.82, 0.35, 0.22)
		_shield_bubble.material_override = mat
		_shield_bubble.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
		_shield_bubble.position = Vector3(0, 1.05, 0)
		add_child(_shield_bubble)
	elif not visible_now and _shield_bubble != null:
		_shield_bubble.queue_free()
		_shield_bubble = null


static func _make_status_marker(style: Dictionary) -> Node3D:
	var mi := MeshInstance3D.new()
	var mat := StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.no_depth_test = true
	if style.has("halo"):
		var torus := TorusMesh.new()
		torus.inner_radius = 0.26
		torus.outer_radius = 0.33
		mi.mesh = torus
		mat.albedo_color = style["halo"]
		mi.position = Vector3(0, 2.02, 0)
	else:
		var prism := PrismMesh.new()
		prism.size = Vector3(0.2, 0.24, 0.06)
		mi.mesh = prism
		mi.rotation = Vector3(0, 0, PI)
		mat.albedo_color = style["marker"]
	mi.material_override = mat
	mi.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	return mi


func show_markers(shown: bool) -> void:
	_overhead_root.visible = shown
	_update_ring_visual()


func _update_ring_visual() -> void:
	if _selection_ring == null or _selection_ring_mat == null:
		return

	if not show_selection_ring or not _overhead_root.visible:
		_selection_ring.hide()
	elif _is_selected:
		_selection_ring.visible = true
		var friendly := visual_role in [VisualRole.LOCAL_PLAYER, VisualRole.ALLY]
		_selection_ring_mat.albedo_color = Color(0.24, 0.92, 0.56, 0.85) if friendly else Color(1.0, 0.68, 0.26, 0.85)
	elif _is_hovered:
		_selection_ring.visible = true
		_selection_ring_mat.albedo_color = Color(0.98, 0.82, 0.32, 0.72)
	elif visual_role == VisualRole.LOCAL_PLAYER:
		_selection_ring.visible = true
		_selection_ring_mat.albedo_color = Color(0.22, 0.78, 0.95, 0.45)
	else:
		_selection_ring.visible = false


static func _default_label(id: int, role: VisualRole) -> String:
	match role:
		VisualRole.LOCAL_PLAYER:
			return "Hero #%d" % id
		VisualRole.ALLY:
			return "Ally #%d" % id
		VisualRole.DUMMY:
			return "Dummy #%d" % id
		_:
			return "Entity #%d" % id


## Belt entry `index` (0-based, keys 1-4), or `{}`.
func belt_slot(index: int) -> Dictionary:
	return belt[index] if index >= 0 and index < belt.size() else {}


## After a `consumable_used` event: what the hero still carries (-1 = unlimited).
func set_belt_quantity(item_template_id: String, remaining: int) -> void:
	for slot in belt:
		if str(slot.get("item_template_id", "")) == item_template_id:
			slot["quantity"] = remaining


func consumable_cooldown(slot: Dictionary) -> float:
	return float(consumable_cooldowns.get(str(slot.get("cooldown_group", "")), 0.0))
