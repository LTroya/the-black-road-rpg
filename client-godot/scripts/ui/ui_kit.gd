class_name UiKit
extends RefCounted
## Small code-built widget helpers shared by the online / character windows (same look as the HUD).

const GOLD := Color(0.92, 0.74, 0.36)
const TEXT := Color(0.90, 0.88, 0.82)
const MUTED := Color(0.62, 0.66, 0.74)
const ERROR := Color(1.0, 0.45, 0.40)
const GOOD := Color(0.40, 0.90, 0.55)

const RARITY_COLORS := {
	"common": Color(0.86, 0.86, 0.86),
	"uncommon": Color(0.35, 0.90, 0.40),
	"rare": Color(0.35, 0.62, 1.0),
	"epic": Color(0.72, 0.42, 1.0),
	"titan_set": Color(1.0, 0.62, 0.22),
	"mythic": Color(1.0, 0.30, 0.30),
}


static func rarity_color(rarity: Variant) -> Color:
	return RARITY_COLORS.get(str(rarity), TEXT)


static func window(title_text: String, size: Vector2) -> Dictionary:
	var panel := PanelContainer.new()
	panel.anchor_left = 0.5
	panel.anchor_right = 0.5
	panel.anchor_top = 0.5
	panel.anchor_bottom = 0.5
	panel.offset_left = -size.x * 0.5
	panel.offset_right = size.x * 0.5
	panel.offset_top = -size.y * 0.5
	panel.offset_bottom = size.y * 0.5
	panel.add_theme_stylebox_override("panel", GameHUD._panel_style(Color(0.07, 0.08, 0.11, 0.96), Color(0.72, 0.56, 0.26, 0.9)))
	var vbox := VBoxContainer.new()
	vbox.add_theme_constant_override("separation", 8)
	panel.add_child(vbox)
	var header := HBoxContainer.new()
	vbox.add_child(header)
	var title := label(title_text, 18, GOLD)
	title.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(title)
	var close := button("✕")
	close.custom_minimum_size = Vector2(32, 28)
	header.add_child(close)
	return {"panel": panel, "body": vbox, "close": close}


static func label(text_value: String, font_size: int = 13, color: Color = TEXT) -> Label:
	var l := Label.new()
	l.text = text_value
	l.add_theme_font_size_override("font_size", font_size)
	l.add_theme_color_override("font_color", color)
	# Only prose wraps: a wrapping label inside a row has no width and would stack letter by letter.
	if text_value.length() > 60:
		wrap_prose(l)
	return l


static func wrap_prose(l: Label) -> Label:
	l.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.custom_minimum_size.x = maxf(l.custom_minimum_size.x, 200.0)
	return l


static func button(text_value: String, min_width: float = 0.0) -> Button:
	var b := Button.new()
	b.text = text_value
	b.focus_mode = Control.FOCUS_NONE
	b.custom_minimum_size = Vector2(min_width, 28)
	return b


## A button for something that can't be undone (destroy, sell): the first press only arms it
## ("Confirm?" in red for `CONFIRM_SECS`), the second press within that window runs `on_confirm`.
const CONFIRM_SECS := 3.0


static func confirm_button(text_value: String, on_confirm: Callable, min_width: float = 0.0) -> Button:
	var b := button(text_value, min_width)
	b.set_meta("armed", false)
	b.pressed.connect(func() -> void:
		if bool(b.get_meta("armed")):
			b.set_meta("armed", false)
			b.text = text_value
			b.remove_theme_color_override("font_color")
			on_confirm.call()
			return
		b.set_meta("armed", true)
		b.text = "Confirm: %s?" % text_value
		b.add_theme_color_override("font_color", ERROR)
		b.get_tree().create_timer(CONFIRM_SECS).timeout.connect(func() -> void:
			if is_instance_valid(b) and bool(b.get_meta("armed")):
				b.set_meta("armed", false)
				b.text = text_value
				b.remove_theme_color_override("font_color")
		)
	)
	return b


static func line_edit(placeholder: String, secret: bool = false, width: float = 220.0) -> LineEdit:
	var e := LineEdit.new()
	e.placeholder_text = placeholder
	e.secret = secret
	e.custom_minimum_size = Vector2(width, 30)
	return e


static func spin(min_value: float, max_value: float, value: float, width: float = 110.0) -> SpinBox:
	var s := SpinBox.new()
	s.min_value = min_value
	s.max_value = max_value
	s.value = value
	s.step = 1
	s.custom_minimum_size = Vector2(width, 28)
	return s


static func row(separation: int = 8) -> HBoxContainer:
	var h := HBoxContainer.new()
	h.add_theme_constant_override("separation", separation)
	return h


static func scroll_list(min_height: float) -> Dictionary:
	var scroll := ScrollContainer.new()
	scroll.custom_minimum_size = Vector2(0, min_height)
	scroll.size_flags_vertical = Control.SIZE_EXPAND_FILL
	scroll.horizontal_scroll_mode = ScrollContainer.SCROLL_MODE_DISABLED
	var list := VBoxContainer.new()
	list.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	list.add_theme_constant_override("separation", 4)
	scroll.add_child(list)
	return {"scroll": scroll, "list": list}


static func clear(node: Node) -> void:
	for child in node.get_children():
		node.remove_child(child)
		child.queue_free()


## "mat_living_bark" style ids only appear when the server sent no display name.
static func pretty_id(id: String) -> String:
	return id.replace("_", " ").capitalize()


static func gold_text(amount: Variant) -> String:
	return "%d g" % int(amount)
