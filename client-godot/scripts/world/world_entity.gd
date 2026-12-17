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

const INTERPOLATION_DELAY_SECS := 0.075
const TELEPORT_SNAP_DISTANCE := 8.0
const MAX_SNAPSHOT_BUFFER := 16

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

var hp: float = 100.0
var max_hp: float = 100.0
var resource: float = 0.0
var max_resource: float = 100.0
var active_statuses: Array = []

var _snapshots: Array[Dictionary] = []
var _clock_secs: float = 0.0
var _is_selected: bool = false
var _is_hovered: bool = false
var _hit_flash_timer: float = 0.0
var _wobble_timer: float = 0.0
var _lunge_timer: float = 0.0
var _visual_built: bool = false
var _rig: CharacterRig = null
var _last_pos: Vector3 = Vector3.ZERO
var _move_speed: float = 0.0

var _model_root: Node3D = null
var _body_meshes: Array[MeshInstance3D] = []
var _selection_ring: MeshInstance3D = null
var _selection_ring_mat: StandardMaterial3D = null
var _overhead_root: Node3D = null
var _hp_fill_mesh: MeshInstance3D = null
var _hp_fill_mat: StandardMaterial3D = null
var _res_fill_mesh: MeshInstance3D = null
var _name_label: Label3D = null
var _status_label: Label3D = null
var _hit_flash_mat: StandardMaterial3D = null


func _ready() -> void:
	_hit_flash_mat = StandardMaterial3D.new()
	_hit_flash_mat.albedo_color = Color(1.0, 0.92, 0.82)
	_hit_flash_mat.emission_enabled = true
	_hit_flash_mat.emission = Color(1.0, 0.6, 0.4)
	_hit_flash_mat.emission_energy_multiplier = 2.0
	_ensure_nodes()


func configure(id: int, role: VisualRole, label: String, rig_id: String = "") -> void:
	entity_id = id
	var role_changed := (visual_role != role) or (visual_rig_id != rig_id)
	visual_role = role
	visual_rig_id = rig_id
	display_name = label if not label.is_empty() else _default_label(id, role)
	_ensure_nodes()
	if role_changed or not _visual_built:
		_rebuild_low_poly_mesh()
	_update_overhead_ui()
	_update_ring_visual()


func push_snapshot(snap: Dictionary, now_secs: float = -1.0) -> void:
	if now_secs >= 0.0:
		_clock_secs = now_secs
	var sample_time := _clock_secs
	var next_pos: Vector3 = snap.get("pos", Vector3.ZERO)
	var next_facing: float = float(snap.get("facing_radians", 0.0))

	hp = float(snap.get("hp", hp))
	max_hp = maxf(1.0, float(snap.get("max_hp", max_hp)))
	resource = float(snap.get("resource", resource))
	max_resource = maxf(1.0, float(snap.get("max_resource", max_resource)))
	active_statuses = snap.get("active_statuses", [])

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
			rotation.y = next_facing
		_snapshots.append({
			"time": sample_time,
			"pos": next_pos,
			"facing": next_facing,
		})
		while _snapshots.size() > MAX_SNAPSHOT_BUFFER:
			_snapshots.pop_front()

	_update_overhead_ui()


func set_selected(selected: bool) -> void:
	_is_selected = selected
	_update_ring_visual()


func set_hovered(hovered: bool) -> void:
	_is_hovered = hovered
	_update_ring_visual()


func trigger_hit_feedback(is_crit: bool = false) -> void:
	_hit_flash_timer = 0.14 if is_crit else 0.09
	if _rig != null:
		_rig.play_hit()
	else:
		_wobble_timer = 0.24 if is_crit else 0.16


func trigger_attack_feedback() -> void:
	if _rig != null:
		_rig.play_attack()
	else:
		_lunge_timer = 0.16


func trigger_cast_feedback(ability_id: String) -> void:
	if _rig != null:
		_rig.play_cast(ability_id)
	else:
		_lunge_timer = 0.16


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
	return global_position + Vector3(0.0, 2.35, 0.0)


func _process(delta: float) -> void:
	_clock_secs += delta
	if not _snapshots.is_empty():
		var pose := sample_interpolated_pose(_clock_secs - INTERPOLATION_DELAY_SECS)
		var target_pos: Vector3 = pose["pos"]
		var target_facing: float = float(pose["facing"])
		position = position.lerp(target_pos, clampf(delta * 26.0, 0.0, 1.0))
		rotation.y = lerp_angle(rotation.y, target_facing, clampf(delta * 22.0, 0.0, 1.0))

	if _rig != null:
		var step := position - _last_pos
		step.y = 0.0
		var instant_speed := minf(step.length() / maxf(delta, 0.0001), 20.0)
		_move_speed = lerpf(_move_speed, instant_speed, clampf(delta * 10.0, 0.0, 1.0))
		_rig.set_dead(hp <= 0.0)
		_rig.update_locomotion(_move_speed)
	_last_pos = position

	_animate_feedback(delta)


func _animate_feedback(delta: float) -> void:
	if _model_root == null:
		return

	if _hit_flash_timer > 0.0:
		_hit_flash_timer = maxf(0.0, _hit_flash_timer - delta)
		for mi in _body_meshes:
			mi.material_overlay = _hit_flash_mat if _hit_flash_timer > 0.0 else null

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
			torus.inner_radius = 0.72
			torus.outer_radius = 0.9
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

	# Backdrop strip
	var bg_mat := StandardMaterial3D.new()
	bg_mat.albedo_color = Color(0.07, 0.08, 0.11, 0.88)
	bg_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	bg_mat.billboard_mode = BaseMaterial3D.BILLBOARD_ENABLED
	bg_mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	bg_mat.no_depth_test = true
	var bg := MeshInstance3D.new()
	var bg_quad := QuadMesh.new()
	bg_quad.size = Vector2(1.48, 0.24)
	bg.mesh = bg_quad
	bg.material_override = bg_mat
	_overhead_root.add_child(bg)

	# HP Fill
	_hp_fill_mat = StandardMaterial3D.new()
	_hp_fill_mat.albedo_color = Color(0.24, 0.82, 0.42)
	_hp_fill_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	_hp_fill_mat.billboard_mode = BaseMaterial3D.BILLBOARD_ENABLED
	_hp_fill_mat.no_depth_test = true
	_hp_fill_mat.render_priority = 1
	_hp_fill_mesh = MeshInstance3D.new()
	var hp_quad := QuadMesh.new()
	hp_quad.size = Vector2(1.4, 0.12)
	_hp_fill_mesh.mesh = hp_quad
	_hp_fill_mesh.material_override = _hp_fill_mat
	_hp_fill_mesh.position = Vector3(0.0, 0.03, 0.0)
	_overhead_root.add_child(_hp_fill_mesh)

	# Resource Fill
	var res_mat := StandardMaterial3D.new()
	res_mat.albedo_color = Color(0.92, 0.62, 0.18)
	res_mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	res_mat.billboard_mode = BaseMaterial3D.BILLBOARD_ENABLED
	res_mat.no_depth_test = true
	res_mat.render_priority = 1
	_res_fill_mesh = MeshInstance3D.new()
	var res_quad := QuadMesh.new()
	res_quad.size = Vector2(1.4, 0.055)
	_res_fill_mesh.mesh = res_quad
	_res_fill_mesh.material_override = res_mat
	_res_fill_mesh.position = Vector3(0.0, -0.07, 0.0)
	_overhead_root.add_child(_res_fill_mesh)

	# Name label above bar
	_name_label = Label3D.new()
	_name_label.billboard = BaseMaterial3D.BILLBOARD_ENABLED
	_name_label.no_depth_test = true
	_name_label.font_size = 34
	_name_label.pixel_size = 0.0055
	_name_label.outline_size = 8
	_name_label.position = Vector3(0.0, 0.28, 0.0)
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
	_overhead_root.add_child(_status_label)


func _rebuild_low_poly_mesh() -> void:
	for child in _model_root.get_children():
		child.queue_free()
	_body_meshes.clear()
	_rig = null

	if visual_role != VisualRole.DUMMY:
		_rig = CharacterRig.create(visual_rig_id)
		if _rig != null:
			_model_root.add_child(_rig)
			_body_meshes.append_array(_rig.meshes)
			_visual_built = true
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
			var wood := Color(0.44, 0.30, 0.18)
			var straw := Color(0.78, 0.65, 0.36)
			var iron := Color(0.36, 0.38, 0.44)
			var target_red := Color(0.82, 0.24, 0.22)
			# Wooden post + base
			_add_part(CylinderMesh.new(), Vector3(0.55, 0.22, 0.55), Vector3(0.0, 0.11, 0.0), iron)
			_add_part(CylinderMesh.new(), Vector3(0.18, 1.75, 0.18), Vector3(0.0, 0.92, 0.0), wood)
			# Crossbar arms
			_add_part(BoxMesh.new(), Vector3(1.55, 0.16, 0.16), Vector3(0.0, 1.32, 0.0), wood)
			# Stuffed torso + iron bands + bullseye target
			_add_part(CylinderMesh.new(), Vector3(0.66, 0.85, 0.66), Vector3(0.0, 1.18, 0.0), straw)
			_add_part(BoxMesh.new(), Vector3(0.42, 0.42, 0.06), Vector3(0.0, 1.20, 0.35), target_red)
			# Bucket helm head
			_add_part(CylinderMesh.new(), Vector3(0.42, 0.44, 0.42), Vector3(0.0, 1.78, 0.0), iron)
		VisualRole.HOSTILE:
			var crimson := Color(0.68, 0.18, 0.20)
			var obsidian := Color(0.16, 0.14, 0.18)
			var ember := Color(0.95, 0.45, 0.16)
			_add_part(BoxMesh.new(), Vector3(0.78, 1.05, 0.52), Vector3(0.0, 0.92, 0.0), obsidian)
			_add_part(BoxMesh.new(), Vector3(0.92, 0.34, 0.46), Vector3(0.0, 1.35, 0.0), crimson)
			_add_part(BoxMesh.new(), Vector3(0.46, 0.46, 0.46), Vector3(0.0, 1.74, 0.0), crimson)
			_add_part(BoxMesh.new(), Vector3(0.32, 0.12, 0.12), Vector3(0.0, 1.76, 0.24), ember)

	_visual_built = true


func _add_part(mesh: PrimitiveMesh, dims: Vector3, pos: Vector3, color: Color) -> void:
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


func _update_overhead_ui() -> void:
	if _hp_fill_mesh == null:
		return
	var hp_ratio := clampf(hp / maxf(1.0, max_hp), 0.0, 1.0)
	_hp_fill_mesh.scale.x = maxf(0.001, hp_ratio)

	if visual_role == VisualRole.LOCAL_PLAYER or visual_role == VisualRole.ALLY:
		_hp_fill_mat.albedo_color = Color(0.22, 0.84, 0.44)
	else:
		_hp_fill_mat.albedo_color = Color(0.88, 0.24, 0.22)

	var show_res := (visual_role == VisualRole.LOCAL_PLAYER or visual_role == VisualRole.ALLY)
	_res_fill_mesh.visible = show_res
	if show_res:
		var res_ratio := clampf(resource / maxf(1.0, max_resource), 0.0, 1.0)
		_res_fill_mesh.scale.x = maxf(0.001, res_ratio)

	_name_label.text = display_name
	if active_statuses.is_empty():
		_status_label.text = ""
	else:
		var parts: PackedStringArray = []
		for st in active_statuses:
			if typeof(st) == TYPE_DICTIONARY:
				var sid := str(st.get("status_id", ""))
				var stacks := int(st.get("stacks", 1))
				var rem := float(st.get("remaining_secs", 0.0))
				parts.append("%s x%d (%.1fs)" % [sid, stacks, rem])
		_status_label.text = " | ".join(parts)


func _update_ring_visual() -> void:
	if _selection_ring == null or _selection_ring_mat == null:
		return

	if _is_selected:
		_selection_ring.visible = true
		var col := Color(0.24, 0.92, 0.56, 0.9) if visual_role == VisualRole.LOCAL_PLAYER else Color(0.96, 0.30, 0.24, 0.95)
		_selection_ring_mat.albedo_color = col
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
