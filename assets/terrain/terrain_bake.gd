extends SceneTree
## Shared offline authoring utilities. Boundaries, architecture and lanes are all
## sourced from the game catalog. Only packed resources ship with the client.

const CATALOG := """import json, sys, tomllib
with open(sys.argv[1], 'rb') as source:
    print(json.dumps(next(z for z in tomllib.load(source)['zones'] if z['id'] == sys.argv[2])))
"""


func read_zone(zone_id: String) -> Dictionary:
	# A relative --script path is a res:// URI. Python needs the filesystem path.
	var script_path := ProjectSettings.globalize_path(get_script().resource_path)
	var catalog := script_path.get_base_dir().path_join("../../../data/zones.toml").simplify_path()
	var output := []
	if OS.execute("python3", ["-c", CATALOG, catalog, zone_id], output, true) != 0:
		printerr("Could not read the zone catalog: ", output)
		return {}
	return JSON.parse_string(output[0])


func add_mesh(parent: Node3D, label: String, mesh: Mesh, offset := Vector3.ZERO, shadows := false) -> void:
	var node := MeshInstance3D.new()
	node.name = label
	node.position = offset
	node.mesh = mesh
	if not shadows:
		node.cast_shadow = GeometryInstance3D.SHADOW_CASTING_SETTING_OFF
	parent.add_child(node)
	node.owner = parent


func add_prop(library: MeshLibrary, kind: String, footprint: Vector2, mesh: ArrayMesh) -> void:
	var id := library.get_last_unused_item_id()
	library.create_item(id)
	library.set_item_name(id, kind)
	mesh.set_meta("footprint", footprint)
	library.set_item_mesh(id, mesh)


func write_scene(parent: Node3D, destination: String) -> Error:
	var packed := PackedScene.new()
	var result := packed.pack(parent)
	parent.free()
	if result != OK:
		return result
	return ResourceSaver.save(packed, destination + "landscape.scn", ResourceSaver.FLAG_COMPRESS)
