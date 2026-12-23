class_name CharacterRig
extends Node3D
## Presentation-only wrapper around a Blender-kit hero `.glb`
## (`res://assets/models/characters/<visual_rig_id>.glb`, built by `assets/characters/_kit`).
##
## Every kit rig ships the same base clips (Idle, Run, Attack_Slash, Hit, Death; casters also
## Attack_Cast) plus optional
## signature clips (e.g. Cast_FrostNova, Shield_Bash). This node only *chooses which clip to show*
## from state the server already decided (movement, damage events, hp); it never computes gameplay.

const RIG_DIR := "res://assets/models/characters/"
const ActionStride := preload("res://scripts/world/action_stride.gd")
const BladeTrail := preload("res://scripts/world/blade_trail.gd")
const LOOPING_CLIPS: Array[String] = ["Idle", "Run"]
const BASE_CLIPS: Array[String] = ["Idle", "Run", "Attack_Slash", "Hit", "Death"]
## Optional auto-attacks never participate in ability-name matching.
const OPTIONAL_BASE_CLIPS: Array[String] = ["Attack_Cast", "Attack_Thrust", "Attack_Rising", "Attack_Offhand"]
## Follow the equipped rig's strikes in order, skipping any it does not have.
const MELEE_SEQUENCE: Array[String] = ["Attack_Thrust", "Attack_Rising", "Attack_Offhand", "Attack_Slash"]
## Horizontal speed (m/s) at which the Run clip plays at 1.0x.
const RUN_REFERENCE_SPEED := 6.5
const RUN_SPEED_THRESHOLD := 0.6
const BLEND_SECS := 0.12

var rig_id: String = ""
var meshes: Array[MeshInstance3D] = []
var projectile_color := AbilityVfx.DEFAULT_BOLT_COLOR
var projectile_mesh: Mesh
## Rest-pose bounds of the model in rig space (feet at y = 0). Drives nameplate height,
## selection ring and click shape so a 3 m boss and a 1.5 m grovekin both read correctly.
var bounds: AABB = AABB(Vector3(-0.5, 0.0, -0.5), Vector3(1.0, 2.0, 1.0))

var _player: AnimationPlayer = null
var _skeleton: Skeleton3D
var _projectile_socket := -1
var _stride: ActionStride = null
var _blade_trail: BladeTrail
var _oneshot: String = ""
var _yields_to_melee := false
var _locomotion_after: Dictionary = {}
var _impact_seconds: Dictionary = {}
var _impact_feedback: Array[Callable] = []
var _locomotion_speed: float = 0.0
var _melee_clips: Array[String] = []
var _last_melee: String = ""
var _dead: bool = false
var _signature_cursor: int = 0


static func rig_path(id: String) -> String:
	return RIG_DIR + id + ".glb"


static func has_rig(id: String) -> bool:
	return not id.is_empty() and ResourceLoader.exists(rig_path(id))


## Returns a ready rig (playing Idle), or null when no `.glb` exists for `id`.
static func create(id: String) -> CharacterRig:
	if not has_rig(id):
		return null
	var scene := load(rig_path(id)) as PackedScene
	if scene == null:
		return null
	var model := scene.instantiate() as Node3D
	if model == null:
		return null
	var rig := CharacterRig.new()
	rig.name = "CharacterRig"
	rig.rig_id = id
	rig.add_child(model)
	rig._bind(model)
	return rig


func _bind(model: Node) -> void:
	var merged := AABB()
	var has_bounds := false
	for node in model.find_children("*", "MeshInstance3D", true, false):
		var mi := node as MeshInstance3D
		meshes.append(mi)
		var box := _transform_to_rig(mi) * mi.get_aabb()
		merged = box if not has_bounds else merged.merge(box)
		has_bounds = true
	if has_bounds and merged.size.y > 0.1:
		bounds = merged
	var players := model.find_children("*", "AnimationPlayer", true, false)
	if players.is_empty():
		return
	_player = players[0] as AnimationPlayer
	_melee_clips = MELEE_SEQUENCE.filter(_player.has_animation)
	var skeletons := model.find_children("*", "Skeleton3D", true, false)
	if not skeletons.is_empty():
		_skeleton = skeletons[0] as Skeleton3D
	# Motion options travel with the glTF armature, independent of class.
	for child in model.get_children():
		var extras: Variant = child.get_meta(&"extras", {})
		if not extras is Dictionary:
			continue
		if extras.get("locomotion_after_seconds") is Dictionary:
			_locomotion_after = extras["locomotion_after_seconds"]
		if extras.get("impact_seconds") is Dictionary:
			_impact_seconds = extras["impact_seconds"]
		if _skeleton == null:
			continue
		if extras.get("blade_trails") is Dictionary:
			_blade_trail = BladeTrail.new()
			_skeleton.add_child(_blade_trail)
			_blade_trail.bind(_skeleton, _player, extras.blade_trails)
		if extras.get("projectile") is Dictionary:
			var shot: Dictionary = extras.projectile
			_projectile_socket = _skeleton.find_bone(shot.socket)
			projectile_color = Color.from_string(shot.get("color", ""), projectile_color)
			if shot.has("mesh"):
				for part in meshes:
					if part.name == shot.mesh:
						projectile_mesh = part.mesh
						break
		if extras.get("run_under_actions") is Dictionary and _player.has_animation("Run"):
			var layer := ActionStride.new()
			if layer.bind(_skeleton, _player.get_animation("Run"), extras["run_under_actions"]):
				_stride = layer
				_skeleton.add_child(layer)
			else:
				layer.free()
			break
	for clip in _player.get_animation_list():
		var anim := _player.get_animation(clip)
		anim.loop_mode = Animation.LOOP_LINEAR if LOOPING_CLIPS.has(clip) else Animation.LOOP_NONE
	_player.animation_finished.connect(_on_animation_finished)
	if not _impact_seconds.is_empty():
		_player.mixer_applied.connect(_on_pose_applied)
	if _player.has_animation("Idle"):
		_player.play("Idle")


## Model height in metres (top of the rest-pose bounds).
func height() -> float:
	return bounds.end.y


## Horizontal footprint radius in metres.
func footprint_radius() -> float:
	return maxf(bounds.size.x, bounds.size.z) * 0.5


func _transform_to_rig(node: Node3D) -> Transform3D:
	var xf := Transform3D.IDENTITY
	var current: Node = node
	while current != null and current != self:
		if current is Node3D:
			xf = (current as Node3D).transform * xf
		current = current.get_parent()
	return xf


func clips() -> PackedStringArray:
	return _player.get_animation_list() if _player != null else PackedStringArray()


func signature_clips() -> PackedStringArray:
	var out := PackedStringArray()
	for clip in clips():
		if not BASE_CLIPS.has(clip) and not OPTIONAL_BASE_CLIPS.has(clip):
			out.append(clip)
	return out


func current_clip() -> String:
	return _player.current_animation if _player != null else ""


func clip_length(clip: String) -> float:
	if _player == null or not _player.has_animation(clip):
		return 0.0
	return _player.get_animation(clip).length


func projectile_origin(fallback: Vector3) -> Vector3:
	if _projectile_socket < 0 or not _skeleton.is_inside_tree():
		return fallback
	return _skeleton.to_global(_skeleton.get_bone_global_pose(_projectile_socket).origin)


func show_weapon_effects(enabled: bool) -> void:
	if _blade_trail != null:
		_blade_trail.visible = enabled


func blade_color() -> Color:
	return _blade_trail.color_for(current_clip()) if _blade_trail != null else Color.TRANSPARENT


func blade_cut_weight(grip: StringName) -> float:
	if _blade_trail == null or not _melee_clips.has(_oneshot) or current_clip() != _oneshot:
		return 0.0
	return _blade_trail.cut_weight(_oneshot, _player.current_animation_position, grip)


func blade_tip_at_contact() -> Vector3:
	if _blade_trail == null or not _melee_clips.has(_oneshot) or current_clip() != _oneshot:
		return Vector3.INF
	if absf(_player.current_animation_position - float(_impact_seconds.get(_oneshot, -1.0))) > 0.00001:
		return Vector3.INF
	return _blade_trail.tip_position(_oneshot)


## Paired forms have the same action timeline. Transfer the playhead and move
## any pending hits so a change during wind-up cannot cancel or double a strike.
func inherit_playback(previous: CharacterRig) -> void:
	var clip := previous.current_clip()
	_dead = previous._dead
	_last_melee = previous._last_melee
	_signature_cursor = previous._signature_cursor
	_locomotion_speed = previous._locomotion_speed
	if _blade_trail != null and previous._blade_trail != null:
		_blade_trail.inherit_history(previous._blade_trail)
	if _stride != null and previous._stride != null:
		_stride.inherit_motion(previous._stride)
	if clip.is_empty() and _dead:
		_player.play("Death")
		_player.seek(clip_length("Death"), true)
		_player.pause()
		return
	if clip.is_empty() or not _player.has_animation(clip):
		previous._release_feedback()
		return
	_oneshot = previous._oneshot
	_yields_to_melee = previous._yields_to_melee
	_impact_feedback = previous._impact_feedback
	previous._impact_feedback = []
	_player.speed_scale = previous._player.speed_scale
	_player.play(clip, 0.0)
	_player.seek(previous._player.current_animation_position, true)
	if not previous._player.is_playing():
		_player.pause()


## Present a confirmed hit when playback reaches contact or projectile release.
## Multiple targets share that pose.
func at_impact(feedback: Callable) -> void:
	if _before_impact():
		_impact_feedback.append(feedback)
	else:
		feedback.call()


func _before_impact() -> bool:
	return _impact_seconds.has(_oneshot) and _player.current_animation == _oneshot \
		and _player.current_animation_position + 0.00001 < float(_impact_seconds[_oneshot])


func _on_pose_applied() -> void:
	if not _impact_feedback.is_empty() and not _before_impact():
		_release_feedback()


func _release_feedback() -> void:
	if _impact_feedback.is_empty():
		return
	var pending := _impact_feedback
	_impact_feedback = []
	# Another cast can replace a swing after the server confirmed its damage.
	# Preserve the time left on that swing, independent of the new clip.
	if _before_impact() and is_inside_tree():
		var left := float(_impact_seconds[_oneshot]) - _player.current_animation_position
		var timer := get_tree().create_timer(left / maxf(absf(_player.get_playing_speed()), 0.01), false)
		timer.timeout.connect(_present.bind(pending))
	else:
		# A fast cut can pass entirely through the target between two draws.
		# Sample contact once before showing damage. The queue is already
		# empty when seek emits mixer_applied again.
		if _melee_clips.has(_oneshot) and _player.current_animation == _oneshot:
			var contact := float(_impact_seconds[_oneshot])
			if _player.current_animation_position > contact + 0.00001:
				_player.seek(contact, true, true)
		_present(pending)


static func _present(pending: Array[Callable]) -> void:
	for feedback in pending:
		if feedback.is_valid():
			feedback.call()


## One-shots finish unless their authored recovery can blend into a new run.
func update_locomotion(speed: float, delta: float = 0.0, turn: float = 0.0) -> void:
	if _player == null or _dead:
		return
	# A cast can finish between movement updates. Keep the latest gait while
	# the clip has priority so we can blend straight back into that gait.
	_locomotion_speed = speed
	var running := speed > RUN_SPEED_THRESHOLD and _player.has_animation("Run")
	var rate := clampf(speed / RUN_REFERENCE_SPEED, 0.6, 1.6) if running else 0.0
	if _stride != null:
		_stride.step(delta, rate, not _oneshot.is_empty(), turn)
	if not _oneshot.is_empty():
		if not running or not _locomotion_after.has(_oneshot):
			return
		if _player.current_animation_position < float(_locomotion_after[_oneshot]):
			return
		_release_feedback()
		_oneshot = ""
	if running:
		if _player.current_animation != "Run":
			_player.play("Run", BLEND_SECS)
			if _stride != null and _stride.weight > 0.0:
				_player.seek(_stride.phase, true)
		_player.speed_scale = rate
	else:
		if _player.current_animation != "Idle" and _player.has_animation("Idle"):
			_player.play("Idle", BLEND_SECS)
		_player.speed_scale = 1.0


## Plays a non-looping clip, then returns to locomotion. Without `interrupt` it will not cut
## an already-running one-shot (so a hit reaction never swallows an attack swing).
func play_oneshot(clip: String, interrupt: bool = false, speed: float = 1.0) -> bool:
	if _player == null or _dead or not _player.has_animation(clip):
		return false
	if not _oneshot.is_empty() and not interrupt:
		return false
	_release_feedback()
	if _stride != null and _player.current_animation == "Run":
		_stride.carry_run(_player.current_animation_position)
	_oneshot = clip
	_yields_to_melee = false
	_player.speed_scale = speed
	# A short reaction or wind-up needs to be visible before peak extension.
	var blend := minf(BLEND_SECS, clip_length(clip) * 0.12)
	_player.play(clip, blend)
	_player.seek(0.0, true)
	return true


## Only advance the variant on an accepted attack. Asking for the next clip
## or taking a hit during a swing must never consume a turn.
func play_attack(ranged: bool = false) -> bool:
	var clip := attack_clip(ranged)
	# The server can resume auto-attacks during skill recovery. Give that
	# hit its own swing as soon as the previous action has landed.
	var recovering := _impact_seconds.has(_oneshot) and not _before_impact()
	if not play_oneshot(clip, recovering or _oneshot == "Hit" or (_yields_to_melee and not ranged)):
		return false
	if not ranged:
		_last_melee = clip
	return true


func attack_clip(ranged: bool) -> String:
	if _player == null:
		return "Attack_Slash"
	if ranged:
		return "Attack_Cast" if _player.has_animation("Attack_Cast") else "Attack_Slash"
	if _melee_clips.is_empty():
		return "Attack_Slash"
	return _melee_clips[(_melee_clips.find(_last_melee) + 1) % _melee_clips.size()]


func play_hit() -> bool:
	return play_oneshot("Hit")


## Picks the signature clip whose name shares the most words with `ability_id`
## (`magician_frost_nova` -> `Cast_FrostNova`); otherwise rotates through signature clips.
func play_cast(ability_id: String, yields_to_melee: bool = false) -> bool:
	# An instant buff can arrive before, alongside or after a confirmed hit.
	# Its gesture is optional until the weapon has reached the target.
	if yields_to_melee and _melee_clips.has(_oneshot) and _before_impact():
		return false
	if not play_oneshot(cast_clip_for(ability_id), true):
		return false
	_yields_to_melee = yields_to_melee
	return true


## Align the authored impact or the default midpoint with a server telegraph.
func play_cast_timed(ability_id: String, impact_in_secs: float) -> bool:
	var clip := cast_clip_for(ability_id)
	var speed := 1.0
	if impact_in_secs > 0.05:
		var cue := float(_impact_seconds.get(clip, clip_length(clip) * 0.5))
		speed = clampf(cue / impact_in_secs, 0.4, 1.6)
	return play_oneshot(clip, true, speed)


func cast_clip_for(ability_id: String) -> String:
	var sigs := signature_clips()
	if sigs.is_empty():
		return "Attack_Slash"
	var wanted := _words(ability_id)
	var best := ""
	var best_score := 0
	for clip in sigs:
		var score := 0
		for w in _words(clip):
			if wanted.has(w):
				score += 1
		if score > best_score:
			best_score = score
			best = clip
	if best.is_empty():
		best = sigs[_signature_cursor % sigs.size()]
		_signature_cursor += 1
	return best


## Drops the current one-shot (e.g. an interrupted cast) and resumes movement.
func cancel_oneshot() -> void:
	if _player == null or _oneshot.is_empty() or _dead:
		return
	_release_feedback()
	_oneshot = ""
	update_locomotion(_locomotion_speed)


func set_dead(dead: bool) -> void:
	if _player == null or dead == _dead:
		return
	_dead = dead
	_release_feedback()
	_oneshot = ""
	_last_melee = ""
	_locomotion_speed = 0.0
	if _stride != null:
		_stride.reset()
	_player.speed_scale = 1.0
	if dead and _player.has_animation("Death"):
		_player.play("Death", BLEND_SECS)
	elif _player.has_animation("Idle"):
		_player.play("Idle", BLEND_SECS)


## Showcase/debug helper: play any clip directly (loops only if it is a looping clip).
func preview_clip(clip: String) -> void:
	if _player == null or not _player.has_animation(clip):
		return
	_dead = false
	_release_feedback()
	_oneshot = "" if LOOPING_CLIPS.has(clip) else clip
	_yields_to_melee = false
	_locomotion_speed = 0.0
	if _stride != null:
		_stride.reset()
	_player.speed_scale = 1.0
	_player.play(clip, BLEND_SECS)
	_player.seek(0.0, true)


func _on_animation_finished(clip: StringName) -> void:
	if String(clip) != _oneshot:
		return
	_release_feedback()
	_oneshot = ""
	update_locomotion(_locomotion_speed)


static func _words(text: String) -> PackedStringArray:
	# Split snake_case and PascalCase into lowercase words.
	var spaced := ""
	for i in text.length():
		var ch := text[i]
		if ch == "_" or ch == "-" or ch == " ":
			spaced += " "
		elif i > 0 and ch == ch.to_upper() and ch != ch.to_lower() and text[i - 1] != "_":
			spaced += " " + ch.to_lower()
		else:
			spaced += ch.to_lower()
	return spaced.split(" ", false)
