extends SkeletonModifier3D
## Opt-in lower-body layer for kit rigs. Read the existing Run tracks, so a
## moving action uses the same boot contacts and cadence as normal running.

const STRIDE_BONES := [
	"Pelvis", "Thigh_L", "Shin_L", "Foot_L", "Thigh_R", "Shin_R", "Foot_R",
	"Cape_01", "Cape_02", "Cape_03", "Spine", "Chest",
]

var phase := 0.0
var weight := 0.0
var _run: Animation
var _rotation_tracks: Dictionary[int, int] = {}
var _hem_positions: Dictionary[int, int] = {}
var _pelvis_position := -1
var _pelvis := -1
var _spine := -1
var _chest := -1
var _cape := -1
var _cape_lift := 0.0
var _grips: Array[Dictionary] = []
var _trail: Dictionary[int, Quaternion] = {}
var _scale := 1.0
var _carry := 0.0
var _turn := 0.0


func bind(skeleton: Skeleton3D, run: Animation, profile: Dictionary) -> bool:
	_run = run
	_pelvis = skeleton.find_bone("Pelvis")
	_spine = skeleton.find_bone("Spine")
	_chest = skeleton.find_bone("Chest")
	_cape = skeleton.find_bone("Cape_01")
	_scale = float(profile.get("scale", 1.0))
	_cape_lift = deg_to_rad(float(profile.get("cape_lift_degrees", 0.0)))
	for side in profile.get("grips", {}):
		var arm := skeleton.find_bone("UpperArm_" + str(side))
		var grip := skeleton.find_bone("Socket_Hand_" + str(side))
		if arm >= 0 and grip >= 0:
			_grips.append({"arm": arm, "socket": grip, "limits": profile.grips[side]})
	for bone_name in profile.get("trail_degrees", {}):
		var index := skeleton.find_bone(bone_name)
		if index >= 0:
			var axis := skeleton.get_bone_global_rest(index).basis.inverse() * Vector3.RIGHT
			_trail[index] = Quaternion(axis.normalized(), deg_to_rad(profile.trail_degrees[bone_name]))
	var required := 0
	for track in run.get_track_count():
		var path := run.track_get_path(track)
		if path.get_subname_count() != 1:
			continue
		var bone := String(path.get_subname(0))
		if bone == "Pelvis" and run.track_get_type(track) == Animation.TYPE_POSITION_3D:
			_pelvis_position = track
		elif bone in STRIDE_BONES or bone.begins_with("Hem_"):
			var index := skeleton.find_bone(bone)
			if index < 0:
				continue
			if run.track_get_type(track) == Animation.TYPE_ROTATION_3D:
				_rotation_tracks[index] = track
				if bone in STRIDE_BONES:
					required += 1
			elif bone.begins_with("Hem_") and run.track_get_type(track) == Animation.TYPE_POSITION_3D:
				_hem_positions[index] = track
	active = false
	return _pelvis_position >= 0 and required == STRIDE_BONES.size()


func inherit_motion(other: SkeletonModifier3D) -> void:
	phase = other.phase
	weight = other.weight
	_carry = other._carry
	_turn = other._turn
	active = other.active


func reset() -> void:
	active = false
	weight = 0.0
	phase = 0.0
	_carry = 0.0
	_turn = 0.0


func carry_run(time: float) -> void:
	phase = time
	weight = 1.0
	active = true


func step(delta: float, rate: float, in_action: bool, turn: float) -> void:
	var moving := rate > 0.0
	weight = move_toward(weight, 1.0 if in_action and moving else 0.0, delta * 8.0)
	_carry = move_toward(_carry, weight, delta * 8.0)
	if weight > 0.0:
		phase = fposmod(phase + delta * rate, _run.length)
	# Bank the upper body into a turn. Keep planted soles, the entity heading
	# and the weapon direction during a strike independent of the visual lean.
	var lean := clampf(turn * 0.32, -0.15, 0.15) if moving and not in_action else 0.0
	_turn = lerpf(_turn, lean, 1.0 - exp(-17.0 * delta))
	active = weight > 0.0 or absf(_turn) > 0.001


func _process_modification_with_delta(_delta: float) -> void:
	var skeleton := get_skeleton()
	if weight > 0.0:
		var hips := skeleton.get_bone_pose_rotation(_pelvis)
		var stride := _run.position_track_interpolate(_pelvis_position, phase)
		var origin := skeleton.get_bone_pose_position(_pelvis)
		skeleton.set_bone_pose_position(_pelvis, origin.lerp(stride, weight))
		# Robe panels follow the moving boots during casts, including their
		# independent lift and travel. Arm, sleeve and weapon tracks stay authored.
		for bone in _hem_positions:
			var offset := _run.position_track_interpolate(_hem_positions[bone], phase)
			var current := skeleton.get_bone_pose_position(bone)
			skeleton.set_bone_pose_position(bone, current.lerp(offset, weight))
		for bone in _rotation_tracks:
			if bone == _spine or bone == _chest or bone == _cape:
				continue
			var from := skeleton.get_bone_pose_rotation(bone)
			var to := _run.rotation_track_interpolate(_rotation_tracks[bone], phase)
			skeleton.set_bone_pose_rotation(bone, from.slerp(to, weight))
		# Cancel the change in hip orientation at the spine. The authored
		# shoulder turn and the direction of the blade survive underneath.
		var correction := skeleton.get_bone_pose_rotation(_pelvis).inverse() * hips
		skeleton.set_bone_pose_rotation(_spine, correction * skeleton.get_bone_pose_rotation(_spine))
		_trail_cape(skeleton)
		for grip in _grips:
			_clear_knees(skeleton, grip.arm, grip.socket, grip.limits)
		for bone in _trail:
			var lift := Quaternion.IDENTITY.slerp(_trail[bone], _carry)
			skeleton.set_bone_pose_rotation(bone, skeleton.get_bone_pose_rotation(bone) * lift)
	if absf(_turn) > 0.001:
		var torso := skeleton.get_bone_global_pose(_spine)
		torso.basis = Basis(Vector3.BACK, -_turn) * torso.basis
		skeleton.set_bone_global_pose(_spine, torso)


func _clear_knees(skeleton: Skeleton3D, arm: int, socket: int, limits: Dictionary) -> void:
	# Inside the knee's path, raise the whole arm about its shoulder. Outside
	# the guard (e.g. at full extension) leave the weapon's angle alone.
	var shoulder := skeleton.get_bone_global_pose(arm)
	var grip := skeleton.get_bone_global_pose(socket).origin
	var spine := skeleton.get_bone_global_pose(_spine).origin
	var offset := (grip - spine) / _scale
	var amount := 1.0 - smoothstep(limits.width - limits.fade, limits.width, absf(offset.x))
	amount *= 1.0 - smoothstep(limits.depth - 0.15, limits.depth, offset.z)
	if amount <= 0.0 or offset.y >= limits.height:
		return
	var reach := grip - shoulder.origin
	var axis := reach.cross(Vector3.UP)
	if axis.is_zero_approx():
		return
	var target := (spine.y + float(limits.height) * _scale - shoulder.origin.y) / reach.length()
	var angle := asin(clampf(target, -0.95, 0.95)) - asin(clampf(reach.normalized().y, -1.0, 1.0))
	shoulder.basis = Basis(axis.normalized(), maxf(0.0, angle) * amount * _carry) * shoulder.basis
	skeleton.set_bone_global_pose(arm, shoulder)


func _trail_cape(skeleton: Skeleton3D) -> void:
	# Keep the run's wind direction in model space. Follow part of the chest
	# turn, with a closer coupling on wide sweeps to clear the trailing arm.
	var current := skeleton.get_bone_global_pose(_chest).basis
	var running := skeleton.get_bone_global_pose(_pelvis).basis
	for bone in [_spine, _chest]:
		running *= Basis(_run.rotation_track_interpolate(_rotation_tracks[bone], phase))
	var delta := current * running.inverse() * Vector3.BACK
	var facing := current * skeleton.get_bone_global_rest(_chest).basis.inverse() * Vector3.BACK
	var twist := absf(atan2(facing.x, facing.z))
	var follow := lerpf(0.76, 0.87, smoothstep(deg_to_rad(23.0), deg_to_rad(36.0), twist))
	var wind := Basis(Vector3.UP, atan2(delta.x, delta.z) * follow) * Basis(Vector3.RIGHT, _cape_lift * _carry)
	var local := current.inverse() * wind * running
	var target := local.get_rotation_quaternion() * _run.rotation_track_interpolate(_rotation_tracks[_cape], phase)
	skeleton.set_bone_pose_rotation(_cape, skeleton.get_bone_pose_rotation(_cape).slerp(target, weight))
