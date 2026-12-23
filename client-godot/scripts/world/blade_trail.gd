extends MeshInstance3D
## A short, tapered strip between the last few actual poses of a blade.
## Sample the final skeleton so that stride blending, the current hand and
## changes to playback speed all carry through to the cutting edge.

const DEFAULT_LIFETIME := 0.115
var _surface := ImmediateMesh.new()
var _clips := {}
var _clip := ""
var _times: Array[float] = []
var _tips: Array[Vector3] = []
var _grips: Array[Vector3] = []


func bind(skeleton: Skeleton3D, player: AnimationPlayer, trails: Dictionary) -> void:
	for clip in trails:
		var cue: Dictionary = trails[clip]
		var tip := skeleton.find_bone(cue.tip)
		if tip >= 0:
			_clips[clip] = {"tip": tip, "grip": skeleton.get_bone_parent(tip), "charge": float(cue.get("charge", cue.start)),
				"start": float(cue.start), "end": float(cue.end), "color": Color(cue.color),
				"lifetime": clampf(float(cue.get("lifetime", DEFAULT_LIFETIME)), 0.04, 0.25)}
	name = "BladeTrail"
	cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	mesh = _surface
	var mat := StandardMaterial3D.new()
	mat.shading_mode = BaseMaterial3D.SHADING_MODE_UNSHADED
	mat.transparency = BaseMaterial3D.TRANSPARENCY_ALPHA
	mat.blend_mode = BaseMaterial3D.BLEND_MODE_ADD
	mat.cull_mode = BaseMaterial3D.CULL_DISABLED
	mat.vertex_color_use_as_albedo = true
	mat.vertex_color_is_srgb = true
	material_override = mat
	skeleton.skeleton_updated.connect(_sample.bind(skeleton, player))


func color_for(clip: String) -> Color:
	return _clips[clip].color if _clips.has(clip) else Color.TRANSPARENT


## Ease a competing effect out of the way as this edge is drawn. The tip's
## parent identifies the hand even if an action is renamed or reordered.
func cut_weight(clip: String, now: float, grip: StringName) -> float:
	if not visible or not _clips.has(clip):
		return 0.0
	var cue: Dictionary = _clips[clip]
	var skeleton := get_parent() as Skeleton3D
	if skeleton == null or cue.grip < 0 or skeleton.get_bone_name(cue.grip) != grip:
		return 0.0
	var rise := smoothstep(cue.start - cue.lifetime, cue.start, now)
	return rise * (1.0 - smoothstep(cue.end, cue.end + cue.lifetime, now))


## Contact can occur before this frame's trail has been drawn.
func tip_position(clip: String) -> Vector3:
	var skeleton := get_parent() as Skeleton3D
	if skeleton == null or not _clips.has(clip):
		return Vector3.INF
	return skeleton.to_global(skeleton.get_bone_global_pose(_clips[clip].tip).origin)


func inherit_history(previous) -> void:
	# Coordinates are relative to the shared skeleton, so a cosmetic swap
	# can keep the curve already drawn by the outgoing hand.
	_clip = previous._clip
	_times.assign(previous._times)
	_tips.assign(previous._tips)
	_grips.assign(previous._grips)


func _clear() -> void:
	_times.clear()
	_tips.clear()
	_grips.clear()
	_surface.clear_surfaces()


func _sample(skeleton: Skeleton3D, player: AnimationPlayer) -> void:
	var clip := player.current_animation
	if _clip != clip or not visible:
		_clip = clip
		if not _times.is_empty() or _surface.get_surface_count() > 0:
			_clear()
	if not visible or not _clips.has(clip):
		return
	var cue: Dictionary = _clips[clip]
	var now := player.current_animation_position
	var lifetime: float = cue.lifetime
	if now < cue.charge or now > cue.end + lifetime:
		if not _times.is_empty() or _surface.get_surface_count() > 0:
			_clear()
		return
	if not _times.is_empty() and now < _times.back():
		_clear()
	var tip := skeleton.get_bone_global_pose(cue.tip).origin
	var grip := skeleton.get_bone_global_pose(cue.grip).origin
	_surface.clear_surfaces()
	if cue.charge < cue.start and now < cue.start + 0.14:
		_charge(grip, tip, cue, now)
	if now < cue.start:
		return
	# Keep a point just outside the fade window so the tail never pops.
	while _times.size() > 1 and _times[1] < now - lifetime:
		_times.pop_front()
		_tips.pop_front()
		_grips.pop_front()
	if now <= cue.end and (_times.is_empty() or now - _times.back() >= 1.0 / 180.0):
		_times.append(now)
		_tips.append(tip)
		_grips.append(grip)
	if _tips.size() >= 2:
		_ribbon(cue.color, now, lifetime)


## A glint travels from guard to point as the sword draws back. This stays
## on the weapon and never lights the target before the strike connects.
func _charge(grip: Vector3, tip: Vector3, cue: Dictionary, now: float) -> void:
	var camera := get_viewport().get_camera_3d()
	if camera == null:
		return
	var view := global_basis.inverse() * camera.global_basis
	var t := smoothstep(cue.charge, cue.start, now)
	var bright := t * (1.0 - smoothstep(cue.start, cue.start + 0.14, now))
	var point := grip.lerp(tip, lerpf(0.2, 1.0, t))
	var side := (tip - grip).cross(view.z).normalized() * 0.13
	var tint: Color = cue.color
	_surface.surface_begin(Mesh.PRIMITIVE_TRIANGLE_STRIP)
	for i in [-1, 0, 1]:
		_surface.surface_set_color(Color(tint, bright if i == 0 else 0.0))
		_surface.surface_add_vertex(grip.lerp(tip, 0.16) + side * i)
		_surface.surface_add_vertex(point + side * i)
	_surface.surface_end()
	_surface.surface_begin(Mesh.PRIMITIVE_TRIANGLES)
	for i in 8:
		_surface.surface_set_color(Color(tint.lightened(0.8), bright))
		_surface.surface_add_vertex(point)
		for j in [i, i + 1]:
			var axis := view.x.rotated(view.z.normalized(), j * PI / 4.0 + 0.25)
			_surface.surface_set_color(Color(tint, 0.0))
			_surface.surface_add_vertex(point + axis * (0.31 if j % 2 == 0 else 0.052))
	_surface.surface_end()


func _ribbon(tint: Color, now: float, lifetime: float) -> void:
	# Subdivide fast sections between measured poses. Low frame rates would
	# otherwise make an overhead cut appear to turn a sharp corner.
	var tips := PackedVector3Array([_tips[0]])
	var grips := PackedVector3Array([_grips[0]])
	var fades := PackedFloat32Array([maxf(0.0, 1.0 - (now - _times[0]) / lifetime)])
	for i in range(1, _tips.size()):
		var count := clampi(ceili(_tips[i].distance_to(_tips[i - 1]) / 0.18), 1, 6)
		var before := maxi(0, i - 2)
		var after := mini(_tips.size() - 1, i + 1)
		for j in range(1, count + 1):
			var t := float(j) / count
			tips.append(_tips[i - 1].cubic_interpolate(_tips[i], _tips[before], _tips[after], t))
			grips.append(_grips[i - 1].lerp(_grips[i], t))
			fades.append(maxf(0.0, 1.0 - (now - lerpf(_times[i - 1], _times[i], t)) / lifetime))
	# A translucent fan along the flat and a much narrower, hot outer edge.
	var edge := tint.lightened(0.55)
	_surface.surface_begin(Mesh.PRIMITIVE_TRIANGLE_STRIP)
	for i in tips.size():
		var fade := fades[i]
		_surface.surface_set_color(Color(tint, 0.0))
		_surface.surface_add_vertex(tips[i].lerp(grips[i], 0.68 * fade))
		_surface.surface_set_color(Color(tint, 0.68 * fade))
		_surface.surface_add_vertex(tips[i])
	_surface.surface_end()
	_surface.surface_begin(Mesh.PRIMITIVE_TRIANGLE_STRIP)
	for i in tips.size():
		var fade := fades[i]
		var path := tips[mini(i + 1, tips.size() - 1)] - tips[maxi(0, i - 1)]
		# Give a point-first thrust a visible cross section even when the
		# two ends of the sword trace almost the same line.
		var across := (grips[i] - tips[i]).slide(path.normalized()) if path.length_squared() > 0.00001 else Vector3.UP
		if across.length_squared() < 0.025:
			across = Vector3.UP
		var half_width := across.normalized() * (0.022 * fade)
		_surface.surface_set_color(Color(edge, 0.92 * fade))
		_surface.surface_add_vertex(tips[i] - half_width)
		_surface.surface_add_vertex(tips[i] + half_width)
	_surface.surface_end()
