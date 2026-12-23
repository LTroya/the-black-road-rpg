extends SceneTree
## Offline photographs for the interface study. Never instantiates the main client or a transport.
## Run with the client project, a render-capable display and --fixed-fps 10.

var folder := ProjectSettings.globalize_path("res://").path_join("../assets/concepts/inventory").simplify_path()
var study: Dictionary
var world: Node3D
var camera: IsometricCamera
var hero: WorldEntity
var zone: Node3D
var props: Array
var dest: String


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var file := FileAccess.get_file_as_string(folder.path_join("catalog.js"))
	study = JSON.parse_string(file.substr(file.find("{")).strip_edges().trim_suffix(";"))
	dest = folder.path_join("field")
	DirAccess.make_dir_recursive_absolute(dest)
	world = Node3D.new()
	root.add_child(world)
	zone = load(study.zone.scene).instantiate()
	world.add_child(zone)
	props = MockServerTransport.baked_zone_obstacles(study.scene.zone)
	zone.build_obstacles(props)
	camera = IsometricCamera.new()
	world.add_child(camera)
	camera.get_camera().current = true
	var people: Array = study.heroes.keys()
	people.erase(study.scene["class"])
	people.push_front(study.scene["class"])
	if "--rest" in OS.get_cmdline_user_args():
		people.pop_front()
	for id in people:
		var player: Dictionary = study.heroes[id]
		var sheet: Dictionary = player.sheets["0,0,0"]
		var stats := _numbers(sheet.values[0])
		var origin := Vector3(study.zone.boss.x, 0, study.zone.boss.z)
		for warning in [false, true]:
			if warning and "--baseline" in OS.get_cmdline_user_args():
				break
			var pos := origin + (Vector3(1.83, 0, 3.4) if warning else Vector3(0.3, 0, 0.9))
			hero = _actor(1, study.scene.hero, player.rig, pos, -2.39 if warning else 0.72)
			hero.push_snapshot({"pos":pos, "facing_radians":hero.rotation.y, "resource_type":player.resource,
				"hp":stats.max_hp * study.scene.vitals[0], "max_hp":stats.max_hp,
				"resource":stats.max_resource * study.scene.vitals[1], "max_resource":stats.max_resource})
			camera.set_follow_target(hero)
			zone.reveal_hero(hero)
			var boss: WorldEntity
			var ring: TelegraphRing
			if warning:
				var skill: Dictionary = study.zone.warning
				var aim := (pos - origin).normalized()
				boss = _actor(2, study.drop.name, study.zone.rig, origin, atan2(aim.x, aim.z))
				boss.trigger_telegraph_windup(skill.id, skill.windup_secs)
				ring = TelegraphRing.new()
				world.add_child(ring)
				ring.setup(origin + aim * float(skill.forward_offset), skill.radius, skill.windup_secs)
			await _capture(("%s-slam" if warning else "%s-clear") % id, 8 if warning else 4)
			if not warning and id == study.scene["class"]:
				await _baseline(sheet, stats)
			if warning:
				boss.free()
				ring.free()
			hero.free()
		if "--one" in OS.get_cmdline_user_args() or "--baseline" in OS.get_cmdline_user_args():
			break
	quit()


func _actor(id: int, title: String, rig: String, location: Vector3, angle: float) -> WorldEntity:
	var actor := MainClient.ENTITY_SCENE.instantiate() as WorldEntity
	world.add_child(actor)
	actor.configure(id, WorldEntity.VisualRole.LOCAL_PLAYER if id == 1 else WorldEntity.VisualRole.HOSTILE,
		title, rig, "" if id == 1 else "boss")
	actor.push_snapshot({"pos":location, "facing_radians":angle, "max_hp":100, "hp":100})
	return actor


func _capture(filename: String, frames: int) -> void:
	for i in frames:
		await RenderingServer.frame_post_draw
	var img := root.get_texture().get_image()
	assert(img.get_size() == Vector2i(1440, 900))
	var result := img.save_webp(dest.path_join(filename + ".webp"), true, 0.91)
	if result != OK:
		push_error("Failed to save " + filename)
		quit(1)
	print("Captured ", filename)


func _numbers(values: Array) -> Dictionary:
	var stats := {}
	for index in study.fields.size():
		stats[study.fields[index]] = values[index]
	return stats


func _instance(id: String, quantity: int = 1) -> Dictionary:
	return {"template_id":id, "id":"preview-" + id, "quantity":quantity, "template":study.items[id]}


func _baseline(sheet: Dictionary, stats: Dictionary) -> void:
	# Feed the unmodified Godot windows the same fixture. All actions stay unconnected.
	var hud := GameHUD.new()
	root.add_child(hud)
	hud.set_connection_state(false, "Offline study")
	hud.set_account_label("Local preview")
	hero.abilities = study.heroes[study.scene["class"]].abilities
	for item_id in study.belt:
		var item: Dictionary = study.items[item_id]
		var info: Dictionary = item.consumable.duplicate()
		for pair in study.scene.backpack:
			if pair[0] == item_id:
				info.merge({"display_name":item.display_name, "quantity":int(pair[1]),
					"description":item.description, "rarity":item.rarity})
				hero.belt.append(info)
	hud.update_hotbar(hero)
	hud.set_zone_name(study.zone.name)
	hud.set_map_zone(study.zone.name, props, {}, [], load("res://assets/terrain/%s/chart.png" % study.scene.zone), study.zone.extent)
	hud.set_xp_progress(study.xp)
	hud.update_player_vitals(hero)
	var window := CharacterWindow.new()
	hud.add_child(window)
	window.character = {"id":"preview", "name":study.scene.hero}
	var capacity: Dictionary = study.capacity.duplicate()
	var inventory := {"capacity":capacity, "equipment":[], "gold":study.scene.gold, "in_match":true,
		"base_stats":_numbers(sheet.base), "derived_stats":stats, "bonuses":{"sets":study.builds[0].sets},
		"xp_progress":study.xp, "allocated":study.scene.allocated, "available_stat_points":sheet.points}
	for group in ["backpack", "bank"]:
		inventory[group] = []
		capacity[group + "_used"] = study.scene[group].size()
		for pair in study.scene[group]:
			inventory[group].append(_instance(pair[0], int(pair[1])))
	for i in study.slots.size():
		inventory.equipment.append({"slot":study.slots[i], "item":_instance(study.scene.worn[i])})
	window.in_live_room = true
	window.live_points = {"allocated":study.scene.allocated, "stat_points":sheet.points}
	window._inventory = inventory
	window._render_inventory()
	await _capture("current-hero", 5)
	window.hide()
	var event := {"items":[], "gold":study.drop.gold}
	for pair in study.drop.items:
		var item: Dictionary = study.items[pair[0]]
		event.items.append({"display_name":item.display_name, "quantity":pair[1],
			"item_template_id":pair[0], "rarity":item.rarity})
	hud.show_loot_toast("Loot from " + study.drop.name, MainClient.loot_lines(event),
		"Saved to your hero — appears in your bags shortly (I)")
	await _capture("current-loot", 5)
	hud.free()
