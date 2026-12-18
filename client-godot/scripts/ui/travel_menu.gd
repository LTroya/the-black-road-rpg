class_name TravelMenu
extends Control
## Waypoint travel menu (T at a waypoint stone). Lists the destinations the server sent in
## `Welcome.waypoint` and emits the chosen zone; the server validates and moves the whole party.

signal travel_requested(zone_id: String)

var _list: VBoxContainer = null
var _hint: Label = null


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var win := UiKit.window("Waypoint", Vector2(440, 360))
	add_child(win.panel)
	win.close.pressed.connect(func() -> void: visible = false)
	_hint = UiKit.wrap_prose(UiKit.label("The whole party travels together.", 12, UiKit.MUTED))
	win.body.add_child(_hint)
	var scroll := UiKit.scroll_list(240)
	win.body.add_child(scroll.scroll)
	_list = scroll.list


## `destinations`: normalized `TravelOption`s (`Protocol.normalize_waypoint`).
func open(destinations: Array, hero_level: int) -> void:
	UiKit.clear(_list)
	if destinations.is_empty():
		_list.add_child(UiKit.label("No destinations discovered yet.", 13, UiKit.MUTED))
	for dest in destinations:
		_list.add_child(_destination_row(dest, hero_level))
	visible = true


func get_destination_ids() -> Array:
	var ids: Array = []
	for row in _list.get_children():
		if row.has_meta("zone_id"):
			ids.append(row.get_meta("zone_id"))
	return ids


func _destination_row(dest: Dictionary, hero_level: int) -> Control:
	var row := UiKit.row(10)
	row.set_meta("zone_id", dest.zone_id)
	var info := VBoxContainer.new()
	info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	info.add_child(UiKit.label(str(dest.display_name), 15, UiKit.TEXT))
	var lmin := int(dest.recommended_level_min)
	var lmax := int(dest.recommended_level_max)
	var route := "Road" if dest.route == "road" else "Waypoint"
	var color := UiKit.ERROR if hero_level < lmin else UiKit.MUTED
	info.add_child(UiKit.label("%s · levels %d–%d" % [route, lmin, lmax], 12, color))
	row.add_child(info)
	var go := UiKit.button("Travel", 90)
	go.pressed.connect(func() -> void:
		visible = false
		travel_requested.emit(str(dest.zone_id))
	)
	row.add_child(go)
	return row
