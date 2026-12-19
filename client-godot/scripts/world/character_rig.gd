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
const LOOPING_CLIPS: Array[String] = ["Idle", "Run"]
const BASE_CLIPS: Array[String] = ["Idle", "Run", "Attack_Slash", "Hit", "Death"]
## Kit clips only some rigs ship (casters' ranged auto-attack); never picked as signature clips.
const OPTIONAL_BASE_CLIPS: Array[String] = ["Attack_Cast"]
## Horizontal speed (m/s) at which the Run clip plays at 1.0x.
const RUN_REFERENCE_SPEED := 6.5
const RUN_SPEED_THRESHOLD := 0.6
const BLEND_SECS := 0.12

var rig_id: String = ""
var meshes: Array[MeshInstance3D] = []
## Rest-pose bounds of the model in rig space (feet at y = 0). Drives nameplate height,
## selection ring and click shape so a 3 m boss and a 1.5 m grovekin both read correctly.
var bounds: AABB = AABB(Vector3(-0.5, 0.0, -0.5), Vector3(1.0, 2.0, 1.0))

var _player: AnimationPlayer = null
var _oneshot: String = ""
var _locomotion_after: Dictionary = {}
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
	# The Blender kit writes recovery times on the glTF armature node.
	for child in model.get_children():
		var extras: Variant = child.get_meta(&"extras", {})
		if extras is Dictionary and extras.get("locomotion_after_seconds") is Dictionary:
			_locomotion_after = extras["locomotion_after_seconds"]
			break
	for clip in _player.get_animation_list():
		var anim := _player.get_animation(clip)
		anim.loop_mode = Animation.LOOP_LINEAR if LOOPING_CLIPS.has(clip) else Animation.LOOP_NONE
	_player.animation_finished.connect(_on_animation_finished)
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


## One-shots finish unless their authored recovery can blend into a new run.
func update_locomotion(speed: float) -> void:
	if _player == null or _dead:
		return
	var running := speed > RUN_SPEED_THRESHOLD and _player.has_animation("Run")
	if not _oneshot.is_empty():
		if not running or not _locomotion_after.has(_oneshot):
			return
		if _player.current_animation_position < float(_locomotion_after[_oneshot]):
			return
		_oneshot = ""
	if running:
		if _player.current_animation != "Run":
			_player.play("Run", BLEND_SECS)
		_player.speed_scale = clampf(speed / RUN_REFERENCE_SPEED, 0.6, 1.6)
	else:
		if _player.current_animation != "Idle":
			_player.play("Idle", BLEND_SECS)
		_player.speed_scale = 1.0


## Plays a non-looping clip, then returns to locomotion. Without `interrupt` it will not cut
## an already-running one-shot (so a hit reaction never swallows an attack swing).
func play_oneshot(clip: String, interrupt: bool = false, speed: float = 1.0) -> bool:
	if _player == null or _dead or not _player.has_animation(clip):
		return false
	if not _oneshot.is_empty() and not interrupt:
		return false
	_oneshot = clip
	_player.speed_scale = speed
	_player.play(clip, BLEND_SECS)
	_player.seek(0.0, true)
	return true


## Ranged attackers (casters) use the kit's `Attack_Cast` when their rig ships it.
func play_attack(ranged: bool = false) -> bool:
	return play_oneshot(attack_clip(ranged))


func attack_clip(ranged: bool) -> String:
	if ranged and _player != null and _player.has_animation("Attack_Cast"):
		return "Attack_Cast"
	return "Attack_Slash"


func play_hit() -> bool:
	return play_oneshot("Hit")


## Picks the signature clip whose name shares the most words with `ability_id`
## (`magician_frost_nova` -> `Cast_FrostNova`); otherwise rotates through signature clips.
func play_cast(ability_id: String) -> bool:
	return play_oneshot(cast_clip_for(ability_id), true)


## Plays the cast clip slowed or sped up so its midpoint (the kit's impact pose) lands when
## the server detonates a telegraphed skill `impact_in_secs` from now.
func play_cast_timed(ability_id: String, impact_in_secs: float) -> bool:
	var clip := cast_clip_for(ability_id)
	var speed := 1.0
	if impact_in_secs > 0.05:
		speed = clampf(clip_length(clip) * 0.5 / impact_in_secs, 0.4, 1.6)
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


## Drops the current one-shot (e.g. an interrupted cast) and returns to Idle.
func cancel_oneshot() -> void:
	if _player == null or _oneshot.is_empty() or _dead:
		return
	_oneshot = ""
	_player.speed_scale = 1.0
	if _player.has_animation("Idle"):
		_player.play("Idle", BLEND_SECS)


func set_dead(dead: bool) -> void:
	if _player == null or dead == _dead:
		return
	_dead = dead
	_oneshot = ""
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
	_oneshot = "" if LOOPING_CLIPS.has(clip) else clip
	_player.speed_scale = 1.0
	_player.play(clip, BLEND_SECS)
	_player.seek(0.0, true)


func _on_animation_finished(clip: StringName) -> void:
	if String(clip) != _oneshot:
		return
	_oneshot = ""
	_player.speed_scale = 1.0
	if not _dead and _player.has_animation("Idle"):
		_player.play("Idle", BLEND_SECS)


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
