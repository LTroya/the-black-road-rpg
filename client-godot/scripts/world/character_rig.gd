class_name CharacterRig
extends Node3D
## Presentation-only wrapper around a Blender-kit hero `.glb`
## (`res://assets/models/characters/<visual_rig_id>.glb`, built by `assets/characters/_kit`).
##
## Every kit rig ships the same base clips (Idle, Run, Attack_Slash, Hit, Death) plus optional
## signature clips (e.g. Cast_FrostNova, Shield_Bash). This node only *chooses which clip to show*
## from state the server already decided (movement, damage events, hp); it never computes gameplay.

const RIG_DIR := "res://assets/models/characters/"
const LOOPING_CLIPS: Array[String] = ["Idle", "Run"]
const BASE_CLIPS: Array[String] = ["Idle", "Run", "Attack_Slash", "Hit", "Death"]
## Horizontal speed (m/s) at which the Run clip plays at 1.0x.
const RUN_REFERENCE_SPEED := 6.5
const RUN_SPEED_THRESHOLD := 0.6
const BLEND_SECS := 0.12

var rig_id: String = ""
var meshes: Array[MeshInstance3D] = []

var _player: AnimationPlayer = null
var _oneshot: String = ""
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
	for node in model.find_children("*", "MeshInstance3D", true, false):
		meshes.append(node as MeshInstance3D)
	var players := model.find_children("*", "AnimationPlayer", true, false)
	if players.is_empty():
		return
	_player = players[0] as AnimationPlayer
	for clip in _player.get_animation_list():
		var anim := _player.get_animation(clip)
		anim.loop_mode = Animation.LOOP_LINEAR if LOOPING_CLIPS.has(clip) else Animation.LOOP_NONE
	_player.animation_finished.connect(_on_animation_finished)
	if _player.has_animation("Idle"):
		_player.play("Idle")


func clips() -> PackedStringArray:
	return _player.get_animation_list() if _player != null else PackedStringArray()


func signature_clips() -> PackedStringArray:
	var out := PackedStringArray()
	for clip in clips():
		if not BASE_CLIPS.has(clip):
			out.append(clip)
	return out


func current_clip() -> String:
	return _player.current_animation if _player != null else ""


func clip_length(clip: String) -> float:
	if _player == null or not _player.has_animation(clip):
		return 0.0
	return _player.get_animation(clip).length


## Idle/Run from the entity's interpolated horizontal speed. One-shots and Death take priority.
func update_locomotion(speed: float) -> void:
	if _player == null or _dead or not _oneshot.is_empty():
		return
	if speed > RUN_SPEED_THRESHOLD and _player.has_animation("Run"):
		if _player.current_animation != "Run":
			_player.play("Run", BLEND_SECS)
		_player.speed_scale = clampf(speed / RUN_REFERENCE_SPEED, 0.6, 1.6)
	else:
		if _player.current_animation != "Idle":
			_player.play("Idle", BLEND_SECS)
		_player.speed_scale = 1.0


## Plays a non-looping clip, then returns to locomotion. Without `interrupt` it will not cut
## an already-running one-shot (so a hit reaction never swallows an attack swing).
func play_oneshot(clip: String, interrupt: bool = false) -> bool:
	if _player == null or _dead or not _player.has_animation(clip):
		return false
	if not _oneshot.is_empty() and not interrupt:
		return false
	_oneshot = clip
	_player.speed_scale = 1.0
	_player.play(clip, BLEND_SECS)
	_player.seek(0.0, true)
	return true


func play_attack() -> bool:
	return play_oneshot("Attack_Slash")


func play_hit() -> bool:
	return play_oneshot("Hit")


## Picks the signature clip whose name shares the most words with `ability_id`
## (`magician_frost_nova` -> `Cast_FrostNova`); otherwise rotates through signature clips.
func play_cast(ability_id: String) -> bool:
	var sigs := signature_clips()
	if sigs.is_empty():
		return play_oneshot("Attack_Slash", true)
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
	return play_oneshot(best, true)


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
