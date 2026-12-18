class_name ZoneManager
extends Node3D
## Loads modular zone scenes by `zone_id` (`res://scenes/zones/<zone_id>.tscn`),
## matching `data/zones.toml`'s `client_scene_id` convention without hardcoding lore,
## and dresses them with the server's solid scenery (`Welcome.obstacles`).

signal zone_loaded(zone_id: String)

const DEFAULT_ZONE_ID := "sanctuary_town"

var current_zone_id: String = ""
var _current_zone_node: Node3D = null
## The current zone's obstacles (normalized `Welcome.obstacles`).
var obstacles: Array = []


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
	# A new zone's scenery arrives with its `Welcome`.
	obstacles = []
	zone_loaded.emit(target_id)


## Draws the server's obstacles in the current zone: the zone script's own art per `kind` when it
## has `build_obstacles`, plain blocks otherwise.
func set_obstacles(list: Array) -> void:
	obstacles = list
	if _current_zone_node == null:
		return
	if _current_zone_node.has_method("build_obstacles"):
		_current_zone_node.call("build_obstacles", obstacles)
		return
	var root := ObstacleProps.reset_root(_current_zone_node)
	var mat := ObstacleProps.default_material()
	for o in obstacles:
		ObstacleProps.add_fallback(root, o, mat)


## Root of the current zone's obstacle props (`null` before any were built).
func obstacle_root() -> Node3D:
	if _current_zone_node == null:
		return null
	return _current_zone_node.get_node_or_null(ObstacleProps.ROOT_NAME) as Node3D
