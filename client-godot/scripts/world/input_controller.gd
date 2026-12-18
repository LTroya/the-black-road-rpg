class_name InputController
extends Node
## Translates mouse/keyboard actions into high-level Layer 3 intent requests:
## - Right-click ground (or hold): MoveTo
## - Right-click entity: Select + AttackEntity
## - Left-click entity: Select target
## - Q / W / E / R / D: CastAbility (passes selected entity and cursor ground point)
##
## Uses `_unhandled_input` so interacting with HUD controls never triggers world clicks.

signal move_to_requested(world_pos: Vector3)
signal attack_entity_requested(entity_id: int)
signal stop_requested()
signal select_entity_requested(entity_id: int)
signal hover_entity_changed(entity_id: int)
signal cast_ability_requested(slot: String, hovered_entity_id: int, ground_pos: Vector3)
## Potion belt keys 1-4 (`index` 0-3).
signal consumable_requested(index: int)

const BELT_SLOTS := 4

const GROUND_COLLISION_MASK := 1
const ENTITY_COLLISION_MASK := 2
const HOLD_MOVE_INTERVAL_SECS := 0.11

var camera: Camera3D = null
var _hovered_entity_id: int = 0
var _holding_rmb_move: bool = false
var _hold_move_timer: float = 0.0


func _process(delta: float) -> void:
	if camera == null or not is_inside_tree():
		return

	var viewport := get_viewport()
	if viewport == null:
		return
	var mouse_pos := viewport.get_mouse_position()
	var hit_entity := _raycast_entity(mouse_pos)
	if hit_entity != _hovered_entity_id:
		_hovered_entity_id = hit_entity
		hover_entity_changed.emit(_hovered_entity_id)

	if _holding_rmb_move:
		_hold_move_timer -= delta
		if _hold_move_timer <= 0.0:
			_hold_move_timer = HOLD_MOVE_INTERVAL_SECS
			var ground := _raycast_ground(mouse_pos)
			if ground.has("position"):
				move_to_requested.emit(ground["position"])


func _unhandled_input(event: InputEvent) -> void:
	if camera == null:
		return

	if event is InputEventMouseButton:
		var mb := event as InputEventMouseButton
		if mb.button_index == MOUSE_BUTTON_RIGHT:
			if mb.pressed:
				var entity_id := _raycast_entity(mb.position)
				if entity_id > 0:
					_holding_rmb_move = false
					select_entity_requested.emit(entity_id)
					attack_entity_requested.emit(entity_id)
				else:
					var ground := _raycast_ground(mb.position)
					if ground.has("position"):
						move_to_requested.emit(ground["position"])
						_holding_rmb_move = true
						_hold_move_timer = HOLD_MOVE_INTERVAL_SECS
			else:
				_holding_rmb_move = false
		elif mb.button_index == MOUSE_BUTTON_LEFT and mb.pressed:
			var entity_id := _raycast_entity(mb.position)
			select_entity_requested.emit(entity_id)
	elif event is InputEventKey and event.pressed and not event.echo:
		if event.is_action_pressed("action_stop"):
			_holding_rmb_move = false
			stop_requested.emit()
			get_viewport().set_input_as_handled()
			return
		for slot in Protocol.HOTKEY_SLOTS:
			if event.is_action_pressed("ability_%s" % slot):
				_emit_ability(slot)
				get_viewport().set_input_as_handled()
				return
		for i in BELT_SLOTS:
			if event.is_action_pressed("consumable_%d" % (i + 1)):
				consumable_requested.emit(i)
				get_viewport().set_input_as_handled()
				return


func trigger_ability_slot(slot: String) -> void:
	_emit_ability(slot.to_lower())


func _emit_ability(slot: String) -> void:
	var mouse_pos := get_viewport().get_mouse_position() if get_viewport() != null else Vector2.ZERO
	var ground := _raycast_ground(mouse_pos)
	var ground_pos: Vector3 = ground.get("position", Vector3.ZERO)
	cast_ability_requested.emit(slot, _hovered_entity_id, ground_pos)


func _raycast_entity(screen_pos: Vector2) -> int:
	var hit := _raycast(screen_pos, ENTITY_COLLISION_MASK)
	if hit.is_empty():
		return 0
	var collider: Object = hit.get("collider", null)
	if collider != null and collider.has_meta("entity_id"):
		return int(collider.get_meta("entity_id"))
	return 0


func _raycast_ground(screen_pos: Vector2) -> Dictionary:
	var hit := _raycast(screen_pos, GROUND_COLLISION_MASK)
	if not hit.is_empty():
		var p: Vector3 = hit["position"]
		return {"position": Vector3(p.x, 0.0, p.z)}
	# Fallback analytical plane intersection with y = 0 so clicking beyond ground mesh still works.
	var origin := camera.project_ray_origin(screen_pos)
	var dir := camera.project_ray_normal(screen_pos)
	var plane := Plane(Vector3.UP, 0.0)
	var intersection: Variant = plane.intersects_ray(origin, dir)
	if intersection != null:
		var p3: Vector3 = intersection
		return {"position": Vector3(p3.x, 0.0, p3.z)}
	return {}


func _raycast(screen_pos: Vector2, mask: int) -> Dictionary:
	if camera == null or camera.get_world_3d() == null:
		return {}
	var space := camera.get_world_3d().direct_space_state
	if space == null:
		return {}
	var origin := camera.project_ray_origin(screen_pos)
	var end := origin + camera.project_ray_normal(screen_pos) * 140.0
	var query := PhysicsRayQueryParameters3D.create(origin, end, mask)
	query.collide_with_areas = false
	query.collide_with_bodies = true
	return space.intersect_ray(query)
