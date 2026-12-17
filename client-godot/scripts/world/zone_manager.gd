class_name ZoneManager
extends Node3D
## Loads modular zone scenes by `zone_id` (`res://scenes/zones/<zone_id>.tscn`),
## matching `data/zones.toml`'s `client_scene_id` convention without hardcoding lore.

signal zone_loaded(zone_id: String)

const DEFAULT_ZONE_ID := "sanctuary_town"

var current_zone_id: String = ""
var _current_zone_node: Node3D = null


func ensure_zone_loaded(zone_id: String) -> void:
	var target_id := zone_id.strip_edges()
	if target_id.is_empty():
		target_id = DEFAULT_ZONE_ID
	if target_id == current_zone_id and _current_zone_node != null:
		return

	var scene_path := "res://scenes/zones/%s.tscn" % target_id
	if not ResourceLoader.exists(scene_path):
		push_warning("ZoneManager: scene '%s' not found, falling back to '%s'" % [scene_path, DEFAULT_ZONE_ID])
		scene_path = "res://scenes/zones/%s.tscn" % DEFAULT_ZONE_ID

	if _current_zone_node != null:
		_current_zone_node.queue_free()
		_current_zone_node = null

	var packed: PackedScene = load(scene_path)
	if packed == null:
		push_error("ZoneManager: failed to load zone scene '%s'" % scene_path)
		return

	_current_zone_node = packed.instantiate() as Node3D
	add_child(_current_zone_node)
	current_zone_id = target_id
	zone_loaded.emit(target_id)
