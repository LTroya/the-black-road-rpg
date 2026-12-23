class_name CharacterWindow
extends Control
## Character window (I): Paper-Doll + backpack/bank, professions and crafting, direct trades,
## Craft Commissions, quests and the town merchant. Pure presentation over the Layer 1 API — the control plane validates and executes
## every move inside one ACID transaction and the window simply re-renders its answer.

## Sandbox heroes (no login): the room-only bag. The game server decides every equip.
signal sandbox_equip_requested(uid: int)
signal sandbox_unequip_requested(slot: String)
## Stat points spent on the live hero (sandbox, or a saved hero inside its match): the game server
## applies them and, for saved heroes, saves them through a checkpoint.
signal live_points_requested(points: Dictionary)

const PAPER_DOLL_SLOTS := ["weapon", "offhand", "helm", "chest", "boots", "amulet", "ring1", "ring2"]
const SANDBOX_BAG_SLOTS := 30
## Mirrors `rpg_core::crafting::ProfessionKind` (protocol enum, not catalog content).
const PROFESSIONS := ["blacksmith", "armorsmith", "alchemist", "jewelcrafter", "enchanter"]
const STAT_ROWS := [
	["max_hp", "Health", "%d"],
	["max_resource", "Resource", "%d"],
	["attack_power", "Attack power", "%d"],
	["spell_power", "Spell power", "%d"],
	["healing_power", "Healing power", "%d"],
	["armor", "Armor", "%d"],
	["magic_resist", "Magic resist", "%d"],
	["crit_chance", "Crit chance", "%.1f%%"],
	["block_chance", "Block chance", "%.1f%%"],
	["move_speed", "Move speed", "%.2f"],
]

var api: ControlPlaneApi = null
var character: Dictionary = {}
## Last `sandbox_bag_updated` event for the local sandbox hero (empty: no bag yet).
var sandbox_bag: Dictionary = {}
## True while playing a sandbox hero (no saved character in the world).
var sandbox_mode: bool = false
var _run_inventory := false
## Last `stat_points_updated` budget for the local hero (`stat_points`, `allocated`, `stats`).
var live_points: Dictionary = {}
## True while this client is inside the room its hero plays in (points go through the room).
var in_live_room: bool = false
## Newest derived stats the room sent for the sandbox hero (bag or point updates).
var _live_stats: Dictionary = {}
var lobby: Dictionary = {}

var _tabs: TabContainer = null
var _status: Label = null
var _busy: bool = false
var _inventory: Dictionary = {}
var _recipes: Array = []
var _stock: Array = []

var _inv_tab: HBoxContainer = null
var _prof_tab: VBoxContainer = null
var _trade_tab: VBoxContainer = null
var _craft_tab: VBoxContainer = null
var _quest_tab: VBoxContainer = null
var _shop_tab: VBoxContainer = null


func setup(control_plane: ControlPlaneApi) -> void:
	api = control_plane


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var win := UiKit.window("Character", Vector2(1040, 640))
	add_child(win.panel)
	win.close.pressed.connect(func() -> void: visible = false)

	_tabs = TabContainer.new()
	_tabs.size_flags_vertical = Control.SIZE_EXPAND_FILL
	win.body.add_child(_tabs)
	_inv_tab = HBoxContainer.new()
	_inv_tab.name = "Inventory"
	_inv_tab.add_theme_constant_override("separation", 14)
	_prof_tab = _tab_box("Professions")
	_trade_tab = _tab_box("Trades")
	_craft_tab = _tab_box("Crafting")
	_quest_tab = _tab_box("Quests")
	_shop_tab = _tab_box("Merchant")
	_tabs.add_child(_inv_tab)
	_tabs.add_child(_prof_tab)
	_tabs.add_child(_trade_tab)
	_tabs.add_child(_craft_tab)
	_tabs.add_child(_quest_tab)
	_tabs.add_child(_shop_tab)
	_tabs.tab_changed.connect(func(_i: int) -> void: refresh())

	var footer := UiKit.row()
	_status = UiKit.wrap_prose(UiKit.label("", 12, UiKit.MUTED))
	_status.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	footer.add_child(_status)
	var refresh_btn := UiKit.button("Refresh", 90)
	refresh_btn.pressed.connect(func() -> void: refresh())
	footer.add_child(refresh_btn)
	win.body.add_child(footer)
	_render_placeholder()


func set_character(c: Dictionary) -> void:
	character = c
	_inventory = {}
	if visible:
		refresh()


func set_lobby(l: Dictionary) -> void:
	lobby = l


func open() -> void:
	visible = true
	refresh()


func show_status(message: String, is_error: bool = false) -> void:
	if _status != null:
		_status.text = message
		_status.add_theme_color_override("font_color", UiKit.ERROR if is_error else UiKit.MUTED)


## Reloads the visible tab from the server.
func refresh() -> void:
	if _tabs == null:
		return
	if api == null or not api.is_authenticated() or character.is_empty():
		_render_placeholder()
		if sandbox_mode and _tabs.current_tab == 0:
			_render_sandbox_inventory()
		return
	match _tabs.current_tab:
		0:
			await _load_inventory()
			_render_inventory()
		1:
			await _render_professions()
		2:
			await _load_inventory()
			await _render_trades()
		3:
			await _load_inventory()
			await _render_commissions()
		4:
			await _render_quests()
		5:
			await _load_inventory()
			await _render_merchant()


func show_quests() -> void:
	open_service("quests")


## Reuse the same tabs and account-backed actions as the character menu.
func open_service(service: String) -> void:
	var pages := {"bank": _inv_tab, "professions": _prof_tab, "orders": _craft_tab,
			"quests": _quest_tab, "merchant": _shop_tab}
	var page: Control = pages.get(service)
	if page == null or _run_inventory:
		return
	visible = true
	if _tabs.get_current_tab_control() == page:
		refresh()
	else:
		_tabs.current_tab = page.get_index()


# --- Inventory / Paper-Doll ----------------------------------------------------------------------

func _load_inventory() -> void:
	var res := await api.inventory(str(character.get("id", "")))
	if res.ok and res.data is Dictionary:
		_inventory = res.data
	else:
		show_status(res.error, true)


func _render_inventory() -> void:
	UiKit.clear(_inv_tab)
	if _inventory.is_empty():
		return
	var cid := str(character.get("id", ""))

	var doll := VBoxContainer.new()
	doll.custom_minimum_size = Vector2(300, 0)
	_inv_tab.add_child(doll)
	doll.add_child(UiKit.label("%s — %s" % [str(character.get("name", "")), UiKit.gold_text(_inventory.get("gold", 0))], 15, UiKit.GOLD))
	_render_progression(doll, cid)
	doll.add_child(UiKit.label("Equipped", 13, UiKit.MUTED))
	for entry in _inventory.get("equipment", []):
		var slot := str(entry.get("slot", ""))
		var r := UiKit.row(6)
		var slot_label := UiKit.label(UiKit.pretty_id(slot), 12, UiKit.MUTED)
		slot_label.custom_minimum_size = Vector2(70, 0)
		r.add_child(slot_label)
		var item: Variant = entry.get("item", null)
		if item is Dictionary:
			r.add_child(_item_label(item, 180))
			var off := UiKit.button("Unequip")
			off.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.unequip(cid, slot), "Unequipped."))
			r.add_child(off)
		else:
			r.add_child(UiKit.label("— empty —", 12, Color(0.45, 0.47, 0.52)))
		doll.add_child(r)
	doll.add_child(HSeparator.new())
	_render_bonuses(doll)

	var bags := VBoxContainer.new()
	bags.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_inv_tab.add_child(bags)
	var cap: Dictionary = _inventory.get("capacity", {})
	bags.add_child(UiKit.label("Backpack %d/%d" % [int(cap.get("backpack_used", 0)), int(cap.get("backpack", 30))], 13, UiKit.MUTED))
	var pack := UiKit.scroll_list(260)
	bags.add_child(pack.scroll)
	if _inventory.get("backpack", []).is_empty():
		pack.list.add_child(UiKit.label("Empty. Defeat monsters in a lobby match — your personal loot is saved here.", 12, UiKit.MUTED))
	for item in _inventory.get("backpack", []):
		pack.list.add_child(_backpack_row(cid, item))
	bags.add_child(UiKit.label("Bank %d/%d" % [int(cap.get("bank_used", 0)), int(cap.get("bank", 60))], 13, UiKit.MUTED))
	var bank := UiKit.scroll_list(120)
	bags.add_child(bank.scroll)
	for item in _inventory.get("bank", []):
		var r := UiKit.row(6)
		r.add_child(_item_label(item, 300))
		var item_id := str(item.get("id", ""))
		var take := UiKit.button("To backpack")
		take.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.move_item(cid, item_id, "backpack"), "Moved to backpack."))
		r.add_child(take)
		bank.list.add_child(r)
	var escrow: Array = _inventory.get("escrow", [])
	if not escrow.is_empty():
		bags.add_child(UiKit.label("In escrow for commissions: %s" % ", ".join(escrow.map(func(i: Dictionary) -> String: return _item_name(i))), 11, UiKit.MUTED))
	if bool(_inventory.get("in_match", false)):
		var note := UiKit.wrap_prose(UiKit.label("In a match: gear, bank, crafting, quests and the merchant still work — changes reach your hero in the world within a few seconds.", 11, UiKit.MUTED))
		doll.add_child(note)
		doll.move_child(note, 1)


func _backpack_row(cid: String, item: Dictionary) -> HBoxContainer:
	var r := UiKit.row(6)
	r.add_child(_item_label(item, 300))
	var item_id := str(item.get("id", ""))
	var template: Dictionary = item.get("template", {}) if item.get("template", null) is Dictionary else {}
	if template.get("equip_slot", null) != null:
		var wear := UiKit.button("Equip")
		wear.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.equip(cid, item_id), "Equipped %s." % _item_name(item)))
		r.add_child(wear)
	var stash := UiKit.button("Bank")
	stash.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.move_item(cid, item_id, "bank"), "Moved to bank."))
	r.add_child(stash)
	var drop := UiKit.confirm_button("Destroy", func() -> void: _act(func() -> Dictionary: return await api.destroy_item(cid, item_id), "Destroyed %s." % _item_name(item)))
	r.add_child(drop)
	return r


## Level, XP bar (server's `XpProgress`) and spending the stat points earned by leveling.
func _render_progression(parent: VBoxContainer, cid: String) -> void:
	var progress: Dictionary = Protocol.normalize_xp(_inventory.get("xp_progress", {}))
	var level := int(progress["level"])
	var to_next := int(progress["to_next"])
	var xp_line := "Level %d  ·  MAX" % level if to_next <= 0 else "Level %d  ·  %d / %d XP" % [level, int(progress["into_level"]), to_next]
	parent.add_child(UiKit.label(xp_line, 13, UiKit.TEXT))
	var bar := ProgressBar.new()
	bar.custom_minimum_size = Vector2(280, 8)
	bar.show_percentage = false
	bar.max_value = maxf(1.0, float(to_next))
	bar.value = float(to_next) if to_next <= 0 else float(int(progress["into_level"]))
	var fill := StyleBoxFlat.new()
	fill.bg_color = Color(0.62, 0.42, 0.95)
	bar.add_theme_stylebox_override("fill", fill)
	parent.add_child(bar)

	var in_match := bool(_inventory.get("in_match", false))
	# Inside its match the room is the authority on points (Layer 1 catches up at the next checkpoint).
	var live := in_match and in_live_room and not live_points.is_empty()
	var source: Dictionary = live_points if live else _inventory
	var points := int(source.get("stat_points" if live else "available_stat_points", 0))
	var allocated: Dictionary = source.get("allocated", {}) if source.get("allocated", null) is Dictionary else {}
	var spent := int(allocated.get("strength", 0)) + int(allocated.get("agility", 0)) + int(allocated.get("intelligence", 0))
	if points <= 0 and spent <= 0:
		return
	var r := _points_row(points, allocated, func(key: String) -> void:
		if live:
			_spend_live(key)
		else:
			_act(func() -> Dictionary: return await api.allocate_stats(cid, 1 if key == "strength" else 0, 1 if key == "agility" else 0, 1 if key == "intelligence" else 0), "+1 %s." % key.capitalize()))
	if in_match and not live:
		for btn in r.find_children("*", "Button", true, false):
			btn.disabled = true
			btn.tooltip_text = "Your hero is in a match: enter the world from the lobby (L) to spend points there."
	if spent > 0 and not in_match:
		r.add_child(respec_button(int(_inventory.get("respec_cost_gold", 0)), int(_inventory.get("gold", 0)),
			func() -> void: _act(func() -> Dictionary: return await api.respec_stats(cid), "Stat points refunded.")))
	parent.add_child(r)


## "N stat points  +STR +AGI +INT": `on_spend(stat)` runs for each click.
func _points_row(points: int, allocated: Dictionary, on_spend: Callable) -> HBoxContainer:
	var r := UiKit.row(6)
	r.add_child(UiKit.label("%d stat point%s" % [points, "" if points == 1 else "s"], 12, UiKit.GOOD if points > 0 else UiKit.MUTED))
	for stat in [["strength", "+STR"], ["agility", "+AGI"], ["intelligence", "+INT"]]:
		var key: String = stat[0]
		var btn := UiKit.button(stat[1])
		btn.disabled = points <= 0
		btn.tooltip_text = "Spend 1 point on %s (%d allocated)" % [key.capitalize(), int(allocated.get(key, 0))]
		btn.pressed.connect(func() -> void: on_spend.call(key))
		r.add_child(btn)
	return r


func _spend_live(key: String) -> void:
	live_points_requested.emit({key: 1})
	show_status("+1 %s." % key.capitalize())


## Free respecs reset at once; paid ones (a gold sink priced by the server) ask for a second
## click and are disabled when the purse is short.
static func respec_button(cost: int, gold: int, on_confirm: Callable) -> Button:
	var reset := UiKit.button("Reset" if cost <= 0 else "Reset (%s)" % UiKit.gold_text(cost))
	reset.tooltip_text = "Refund every allocated point" + ("" if cost <= 0 else " for %s. Each paid respec raises the next price." % UiKit.gold_text(cost))
	reset.disabled = cost > gold
	if reset.disabled:
		reset.tooltip_text = "A respec costs %s; you have %s." % [UiKit.gold_text(cost), UiKit.gold_text(gold)]
	var armed := [cost <= 0]
	reset.pressed.connect(func() -> void:
		if armed[0]:
			on_confirm.call()
			return
		armed[0] = true
		reset.text = "Pay %s?" % UiKit.gold_text(cost))
	return reset


func _render_bonuses(parent: VBoxContainer) -> void:
	var base: Dictionary = _inventory.get("base_stats", {}) if _inventory.get("base_stats", null) is Dictionary else {}
	var total: Dictionary = _inventory.get("derived_stats", {}) if _inventory.get("derived_stats", null) is Dictionary else {}
	parent.add_child(UiKit.label("Stats (gear bonus in green)", 13, UiKit.MUTED))
	var grid := GridContainer.new()
	grid.columns = 2
	grid.add_theme_constant_override("h_separation", 16)
	parent.add_child(grid)
	for row in STAT_ROWS:
		var key: String = row[0]
		var factor := 100.0 if key.ends_with("_chance") else 1.0
		var value := float(total.get(key, 0.0)) * factor
		var delta := value - float(base.get(key, 0.0)) * factor
		grid.add_child(UiKit.label(row[1], 12, UiKit.MUTED))
		var txt: String = row[2] % value
		if absf(delta) > 0.001:
			txt += ("  (+" + row[2] + ")") % delta
		grid.add_child(UiKit.label(txt, 12, UiKit.GOOD if delta > 0.001 else UiKit.TEXT))
	var bonuses: Dictionary = _inventory.get("bonuses", {})
	for set_bonus in bonuses.get("sets", []):
		var tiers: Array = set_bonus.get("active_tiers", [])
		var next: Variant = set_bonus.get("next_tier", null)
		var line := "%s: %d pieces" % [str(set_bonus.get("display_name", "")), int(set_bonus.get("pieces_equipped", 0))]
		if not tiers.is_empty():
			line += " · active %s" % ", ".join(tiers.map(func(t: Variant) -> String: return "%dpc" % int(t)))
		if next != null:
			line += " · next at %dpc" % int(next)
		parent.add_child(UiKit.label(line, 12, Color(1.0, 0.75, 0.35)))


# --- Professions ---------------------------------------------------------------------------------

func _render_professions() -> void:
	var cid := str(character.get("id", ""))
	var res := await api.professions(cid)
	if not res.ok:
		show_status(res.error, true)
		return
	if _recipes.is_empty():
		var rec := await api.recipes()
		_recipes = rec.data if rec.ok and rec.data is Array else []
	UiKit.clear(_prof_tab)
	var sheet: Dictionary = res.data
	var learned: Array = sheet.get("professions", [])
	var max_professions := int(sheet.get("max_professions", 2))
	_prof_tab.add_child(UiKit.label("Professions %d/%d — a hero can master at most %d. Forgetting one erases its progress." % [learned.size(), max_professions, max_professions], 13, UiKit.MUTED))
	var known := []
	for p in learned:
		var kind := str(p.get("profession", ""))
		known.append(kind)
		var r := UiKit.row()
		var xp := int(p.get("xp", 0))
		r.add_child(UiKit.label("%s — level %d" % [UiKit.pretty_id(kind), int(p.get("level", 1))], 14, UiKit.GOLD))
		var bar := ProgressBar.new()
		bar.custom_minimum_size = Vector2(200, 16)
		bar.max_value = 1000
		bar.value = xp % 1000
		bar.show_percentage = false
		r.add_child(bar)
		r.add_child(UiKit.label("%d xp" % xp, 12, UiKit.MUTED))
		var forget := UiKit.button("Forget")
		forget.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.forget_profession(cid, kind), "Forgot %s." % UiKit.pretty_id(kind)))
		r.add_child(forget)
		_prof_tab.add_child(r)

	if learned.size() < max_professions:
		var learn_row := UiKit.row()
		var pick := OptionButton.new()
		var choices := PROFESSIONS.filter(func(k: String) -> bool: return not known.has(k))
		for k in choices:
			pick.add_item(UiKit.pretty_id(k))
		learn_row.add_child(pick)
		var learn := UiKit.button("Learn", 90)
		learn.pressed.connect(func() -> void:
			if choices.is_empty():
				return
			var kind: String = choices[maxi(0, pick.selected)]
			_act(func() -> Dictionary: return await api.learn_profession(cid, kind), "Learned %s." % UiKit.pretty_id(kind))
		)
		learn_row.add_child(learn)
		_prof_tab.add_child(learn_row)

	_prof_tab.add_child(HSeparator.new())
	_prof_tab.add_child(UiKit.label("Recipes — Craft uses your own backpack/bank materials, even mid-match; other heroes' recipes go through Commissions or Work Orders", 13, UiKit.MUTED))
	var lst := UiKit.scroll_list(300)
	_prof_tab.add_child(lst.scroll)
	var levels := {}
	for p in learned:
		levels[str(p.get("profession", ""))] = int(p.get("level", 1))
	for recipe in _recipes:
		lst.list.add_child(_recipe_row(cid, recipe, levels))


## One recipe line; the hero's own professions at a high enough level get a Craft button.
func _recipe_row(cid: String, recipe: Dictionary, levels: Dictionary) -> HBoxContainer:
	var r := UiKit.row(6)
	var kind := str(recipe.get("profession", ""))
	var needed := int(recipe.get("required_profession_level", 1))
	var output := str(recipe.get("output_name", recipe.get("display_name", "")))
	var qty := int(recipe.get("output_quantity", 1))
	var line := UiKit.label("%s%s  ·  %s %d  ·  %s" % [output, "" if qty <= 1 else " ×%d" % qty, UiKit.pretty_id(kind), needed, _ingredients_text(recipe)], 12, UiKit.TEXT if levels.has(kind) else UiKit.MUTED)
	line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r.add_child(line)
	if levels.has(kind):
		var craft := UiKit.button("Craft")
		var recipe_id := str(recipe.get("id", ""))
		craft.disabled = int(levels[kind]) < needed
		craft.tooltip_text = ("Needs %s level %d." % [UiKit.pretty_id(kind), needed]) if craft.disabled else "Uses the materials from your backpack first, then the bank."
		craft.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.craft(cid, recipe_id), "Crafted %s." % output))
		r.add_child(craft)
	return r


# --- Merchant ------------------------------------------------------------------------------------

func _render_merchant() -> void:
	if _stock.is_empty():
		var res := await api.merchant_stock()
		_stock = res.data if res.ok and res.data is Array else []
	_render_merchant_rows(str(character.get("id", "")))


## The merchant's stock (Buy 1 / Buy 5) and every backpack stack it would buy (Sell 1 / Sell all).
## Prices come from the server (`/catalog/merchant`, `sell_value_gold`); it re-checks every deal.
func _render_merchant_rows(cid: String) -> void:
	UiKit.clear(_shop_tab)
	var gold := int(_inventory.get("gold", 0))
	_shop_tab.add_child(UiKit.label("Town Merchant — you have %s" % UiKit.gold_text(gold), 15, UiKit.GOLD))
	_shop_tab.add_child(UiKit.label("Buy and sell any time — potions bought mid-match land on your belt within a few seconds.", 12, UiKit.MUTED))
	_shop_tab.add_child(UiKit.label("For sale", 13, UiKit.MUTED))
	var buy_list := UiKit.scroll_list(170)
	_shop_tab.add_child(buy_list.scroll)
	for offer in _stock:
		var r := UiKit.row(6)
		var template_id := str(offer.get("item_template_id", ""))
		r.add_child(_item_label({"template_id": template_id, "quantity": 1, "template": offer.get("template", {})}, 300))
		var price := int(offer.get("price_gold", 0))
		r.add_child(UiKit.label(UiKit.gold_text(price), 12, UiKit.GOLD))
		for n in [1, 5]:
			var count: int = n
			var buy := UiKit.button("Buy %d" % count)
			buy.disabled = price * count > gold
			buy.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.buy_item(cid, template_id, count), "Bought %d× %s." % [count, str(offer.get("template", {}).get("display_name", template_id))]))
			r.add_child(buy)
		buy_list.list.add_child(r)

	_shop_tab.add_child(UiKit.label("Sell from your backpack", 13, UiKit.MUTED))
	var sell_list := UiKit.scroll_list(200)
	_shop_tab.add_child(sell_list.scroll)
	var any := false
	for item in _inventory.get("backpack", []):
		if item.get("sell_value_gold", null) == null:
			continue
		any = true
		var r := UiKit.row(6)
		r.add_child(_item_label(item, 300))
		var value := int(item.get("sell_value_gold", 0))
		var qty := int(item.get("quantity", 1))
		var item_id := str(item.get("id", ""))
		var sell_one := UiKit.confirm_button("Sell 1 (%s)" % UiKit.gold_text(value), func() -> void: _act(func() -> Dictionary: return await api.sell_item(cid, item_id, 1), "Sold 1× %s." % _item_name({"template": item.get("template", {}), "quantity": 1})))
		r.add_child(sell_one)
		if qty > 1:
			var sell_all := UiKit.confirm_button("Sell all (%s)" % UiKit.gold_text(value * qty), func() -> void: _act(func() -> Dictionary: return await api.sell_item(cid, item_id, qty), "Sold %s." % _item_name(item)))
			r.add_child(sell_all)
		sell_list.list.add_child(r)
	if not any:
		sell_list.list.add_child(UiKit.label("Nothing the merchant buys. Quest items and gear you wear or bank stay with you.", 12, UiKit.MUTED))


# --- Quests --------------------------------------------------------------------------------------

func _render_quests() -> void:
	var cid := str(character.get("id", ""))
	var res := await api.quests(cid)
	if not res.ok:
		show_status(res.error, true)
		return
	UiKit.clear(_quest_tab)
	var log: Dictionary = res.data
	var active: Array = log.get("active", [])
	_quest_tab.add_child(UiKit.label("Accept, abandon or turn in quests any time — even mid-match, your hero picks them up within a few seconds. Progress is counted while you play and saved with your loot.", 12, UiKit.MUTED))
	var lst := UiKit.scroll_list(440)
	_quest_tab.add_child(lst.scroll)

	lst.list.add_child(UiKit.label("Active %d/%d" % [active.size(), int(log.get("max_active", 10))], 14, UiKit.GOLD))
	if active.is_empty():
		lst.list.add_child(UiKit.label("No quests yet — pick one below.", 12, UiKit.MUTED))
	for q in active:
		lst.list.add_child(_quest_card(cid, q, "active"))

	var available: Array = log.get("available", [])
	if not available.is_empty():
		lst.list.add_child(HSeparator.new())
		lst.list.add_child(UiKit.label("Available", 14, UiKit.GOLD))
	for q in available:
		lst.list.add_child(_quest_card(cid, q, "available"))

	var finished: Array = log.get("finished", [])
	if not finished.is_empty():
		lst.list.add_child(HSeparator.new())
		lst.list.add_child(UiKit.label("Completed: %s" % ", ".join(finished.map(func(q: Dictionary) -> String: return str(q.get("display_name", "")))), 12, UiKit.MUTED))


func _quest_card(cid: String, q: Dictionary, section: String) -> Control:
	var quest_id := str(q.get("quest_id", ""))
	var title := str(q.get("display_name", quest_id))
	var card := VBoxContainer.new()
	card.add_theme_constant_override("separation", 2)
	var head := UiKit.row()
	var done := bool(q.get("completed", false))
	var name_label := UiKit.label(title + ("  ✔" if section == "active" and done else ""), 15, UiKit.GOOD if done and section == "active" else UiKit.TEXT)
	name_label.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	head.add_child(name_label)
	if section == "available":
		var blocked: Variant = q.get("blocked", null)
		if blocked != null:
			head.add_child(UiKit.label(str(blocked), 12, UiKit.ERROR))
		else:
			var accept := UiKit.button("Accept", 90)
			accept.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.accept_quest(cid, quest_id), "Accepted %s." % title))
			head.add_child(accept)
	else:
		if done:
			var turn_in := UiKit.button("Turn in", 90)
			turn_in.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.turn_in_quest(cid, quest_id), "Turned in %s — rewards added to your hero." % title))
			head.add_child(turn_in)
		var drop := UiKit.button("Abandon")
		drop.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.abandon_quest(cid, quest_id), "Abandoned %s." % title))
		head.add_child(drop)
	card.add_child(head)
	card.add_child(UiKit.wrap_prose(UiKit.label(str(q.get("summary", "")), 12, UiKit.MUTED)))
	for obj in q.get("objectives", []):
		var line := "• %s" % str(obj.get("label", ""))
		if section == "active":
			line += "  %d/%d" % [int(obj.get("current", 0)), int(obj.get("target", 1))]
		elif int(obj.get("target", 1)) > 1:
			line += "  ×%d" % int(obj.get("target", 1))
		card.add_child(UiKit.label(line, 12, UiKit.TEXT))
	card.add_child(UiKit.label("Reward: %s" % quest_reward_text(q.get("rewards", {})), 12, UiKit.GOLD))
	return card


static func quest_reward_text(rewards: Dictionary) -> String:
	var parts: PackedStringArray = []
	if int(rewards.get("xp", 0)) > 0:
		parts.append("%d XP" % int(rewards.get("xp", 0)))
	if int(rewards.get("gold", 0)) > 0:
		parts.append(UiKit.gold_text(rewards.get("gold", 0)))
	for item in rewards.get("items", []):
		var qty := int(item.get("quantity", 1))
		var item_name := str(item.get("display_name", item.get("item_template_id", "")))
		parts.append(item_name if qty <= 1 else "%s x%d" % [item_name, qty])
	return ", ".join(parts) if not parts.is_empty() else "—"


# --- Trades --------------------------------------------------------------------------------------

func _render_trades() -> void:
	var res := await api.trades()
	UiKit.clear(_trade_tab)
	var me := str(character.get("id", ""))
	var partners := _lobby_partners()

	_trade_tab.add_child(UiKit.label("Direct trade — both heroes must share a lobby. Items and gold swap atomically when the other side accepts.", 12, UiKit.MUTED))
	if partners.is_empty():
		_trade_tab.add_child(UiKit.label("Join a lobby with another hero to propose a trade.", 13, UiKit.GOLD))
	else:
		var form := UiKit.row()
		var partner_pick := OptionButton.new()
		for p in partners:
			partner_pick.add_item(str(p.get("name", "")))
		form.add_child(UiKit.label("With", 12))
		form.add_child(partner_pick)
		var give_gold := UiKit.spin(0, 1_000_000, 0)
		var want_gold := UiKit.spin(0, 1_000_000, 0)
		form.add_child(UiKit.label("Give gold", 12))
		form.add_child(give_gold)
		form.add_child(UiKit.label("Ask gold", 12))
		form.add_child(want_gold)
		_trade_tab.add_child(form)

		_trade_tab.add_child(UiKit.label("Offer items from your backpack:", 12, UiKit.MUTED))
		var picks := UiKit.scroll_list(130)
		_trade_tab.add_child(picks.scroll)
		var boxes: Array = []
		for item in _inventory.get("backpack", []):
			var box := CheckBox.new()
			box.text = "%s  [%s]" % [_item_name(item), str(item.get("effective_bind_state", "")).replace("_", " ")]
			box.disabled = str(item.get("effective_bind_state", "")) == "soulbound"
			box.set_meta("item_id", str(item.get("id", "")))
			picks.list.add_child(box)
			boxes.append(box)
		var propose := UiKit.button("Propose trade", 140)
		propose.pressed.connect(func() -> void:
			var partner: Dictionary = partners[maxi(0, partner_pick.selected)]
			var ids: Array = []
			for b in boxes:
				if b.button_pressed:
					ids.append(b.get_meta("item_id"))
			_act(func() -> Dictionary: return await api.propose_trade(me, str(partner.get("character_id", "")), ids, int(give_gold.value), int(want_gold.value)), "Trade proposed — waiting for %s." % str(partner.get("name", "")))
		)
		_trade_tab.add_child(propose)

	_trade_tab.add_child(HSeparator.new())
	_trade_tab.add_child(UiKit.label("Your trades", 13, UiKit.MUTED))
	var lst := UiKit.scroll_list(200)
	_trade_tab.add_child(lst.scroll)
	if not res.ok:
		show_status(res.error, true)
		return
	for t in res.data:
		var trade_id := str(t.get("id", ""))
		var status := str(t.get("status", ""))
		var incoming := str(t.get("recipient_id", "")) == me
		var outgoing := str(t.get("initiator_id", "")) == me
		if not incoming and not outgoing:
			continue
		var offered: Array = t.get("offered_items", []).map(func(i: Dictionary) -> String: return _item_name(i))
		var r := UiKit.row()
		var summary := "%s · %s · gives [%s] + %s · asks %s" % [
			"INCOMING" if incoming else "SENT", status.to_upper(),
			", ".join(offered) if not offered.is_empty() else "no items",
			UiKit.gold_text(t.get("offered_gold", 0)), UiKit.gold_text(t.get("requested_gold", 0)),
		]
		var line := UiKit.label(summary, 12, UiKit.GOLD if status == "pending" else UiKit.MUTED)
		line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		r.add_child(line)
		if status == "pending":
			if incoming:
				var accept := UiKit.button("Accept")
				accept.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.accept_trade(trade_id), "Trade completed."))
				r.add_child(accept)
			var cancel := UiKit.button("Decline" if incoming else "Cancel")
			cancel.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.cancel_trade(trade_id), "Trade cancelled."))
			r.add_child(cancel)
		lst.list.add_child(r)


# --- Craft Commissions ---------------------------------------------------------------------------

func _render_commissions() -> void:
	if _recipes.is_empty():
		var rec := await api.recipes()
		_recipes = rec.data if rec.ok and rec.data is Array else []
	var me := str(character.get("id", ""))
	var res := await api.craft_orders()
	var board := await api.work_orders(me)
	UiKit.clear(_craft_tab)
	_craft_tab.add_child(UiKit.label("Your materials go into escrow; a crafter who knows the profession turns them into the item for you. Pick a lobby partner for a live Commission, or post a Work Order to the Crafting Board for anyone to craft while you are away. Cancel before it is crafted to get everything back.", 12, UiKit.MUTED))

	var crafters := _lobby_partners()
	crafters.push_front({"character_id": "", "name": "Crafting Board (anyone)"})
	var form := UiKit.row()
	var recipe_pick := OptionButton.new()
	for recipe in _recipes:
		recipe_pick.add_item("%s (%s)" % [str(recipe.get("output_name", "")), UiKit.pretty_id(str(recipe.get("profession", "")))])
	var crafter_pick := OptionButton.new()
	for c in crafters:
		crafter_pick.add_item(str(c.get("name", "")))
	var tip := UiKit.spin(0, 1_000_000, 0, 100)
	form.add_child(recipe_pick)
	form.add_child(UiKit.label("Crafter", 12))
	form.add_child(crafter_pick)
	form.add_child(UiKit.label("Tip", 12))
	form.add_child(tip)
	var order := UiKit.button("Place order", 120)
	order.pressed.connect(func() -> void:
		if _recipes.is_empty():
			return
		var recipe: Dictionary = _recipes[maxi(0, recipe_pick.selected)]
		var crafter: Dictionary = crafters[maxi(0, crafter_pick.selected)]
		var crafter_id := str(crafter.get("character_id", ""))
		var done := "Work Order posted to the Crafting Board; materials are in escrow." if crafter_id.is_empty() else "Commission placed; materials are in escrow."
		_act(func() -> Dictionary: return await api.create_craft_order(me, crafter_id, str(recipe.get("id", "")), int(tip.value)), done)
	)
	form.add_child(order)
	_craft_tab.add_child(form)
	if not _recipes.is_empty():
		var needs := UiKit.label("", 11, UiKit.MUTED)
		var show_needs := func(i: int) -> void: needs.text = "Needs: %s" % _ingredients_text(_recipes[i])
		show_needs.call(0)
		recipe_pick.item_selected.connect(show_needs)
		_craft_tab.add_child(needs)

	_craft_tab.add_child(HSeparator.new())
	_craft_tab.add_child(UiKit.label("Crafting Board — Work Orders from other players", 13, UiKit.MUTED))
	var board_list := UiKit.scroll_list(150)
	_craft_tab.add_child(board_list.scroll)
	if board.ok and board.data is Array:
		if board.data.is_empty():
			board_list.list.add_child(UiKit.label("No open Work Orders right now.", 12, UiKit.MUTED))
		for o in board.data:
			board_list.list.add_child(_work_order_row(o, me))

	_craft_tab.add_child(UiKit.label("My orders", 13, UiKit.MUTED))
	var lst := UiKit.scroll_list(150)
	_craft_tab.add_child(lst.scroll)
	if not res.ok:
		show_status(res.error, true)
		return
	for o in res.data:
		var order_id := str(o.get("id", ""))
		var status := str(o.get("status", ""))
		var as_requester := str(o.get("requester_id", "")) == me
		var as_crafter := str(o.get("crafter_id", "")) == me
		if not as_requester and not as_crafter:
			continue
		var recipe: Dictionary = o.get("recipe", {}) if o.get("recipe", null) is Dictionary else {}
		var r := UiKit.row()
		var who := "I craft" if as_crafter else ("on the board" if o.get("crafter_id") == null else "for me")
		var line := UiKit.label("%s · %s · %s · tip %s" % [str(recipe.get("display_name", o.get("recipe_id", ""))), who, status.to_upper(), UiKit.gold_text(o.get("tip_gold", 0))], 12, UiKit.GOLD if status == "open" else UiKit.MUTED)
		line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		r.add_child(line)
		if status == "open":
			if as_crafter:
				var craft := UiKit.button("Craft")
				craft.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.fulfill_craft_order(order_id), "Crafted and delivered."))
				r.add_child(craft)
			if as_requester:
				var cancel := UiKit.button("Cancel")
				cancel.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.cancel_craft_order(order_id), "Commission cancelled; materials returned."))
				r.add_child(cancel)
		lst.list.add_child(r)


func _work_order_row(o: Dictionary, me: String) -> HBoxContainer:
	var order_id := str(o.get("id", ""))
	var recipe: Dictionary = o.get("recipe", {}) if o.get("recipe", null) is Dictionary else {}
	var blocked = o.get("blocked", null)
	var r := UiKit.row()
	var line := UiKit.label("%s · from %s · tip %s" % [str(recipe.get("display_name", o.get("recipe_id", ""))), str(o.get("requester_name", "?")), UiKit.gold_text(o.get("tip_gold", 0))], 12, UiKit.GOLD if blocked == null else UiKit.MUTED)
	line.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	r.add_child(line)
	if blocked == null:
		var craft := UiKit.button("Craft")
		craft.pressed.connect(func() -> void: _act(func() -> Dictionary: return await api.fulfill_craft_order(order_id, me), "Crafted and delivered; the tip is yours."))
		r.add_child(craft)
	else:
		var why := UiKit.label(str(blocked), 11, UiKit.MUTED)
		why.autowrap_mode = TextServer.AUTOWRAP_WORD_SMART
		why.custom_minimum_size.x = 240
		r.add_child(why)
	return r


# --- Helpers -------------------------------------------------------------------------------------

func _act(call: Callable, success: String) -> void:
	if _busy:
		return
	_busy = true
	show_status("Working...")
	var res: Dictionary = await call.call()
	_busy = false
	if res.ok:
		show_status(success)
		await refresh()
	else:
		show_status(res.error, true)


func _lobby_partners() -> Array:
	var me := str(character.get("id", ""))
	var out: Array = []
	for m in lobby.get("members", []):
		if str(m.get("character_id", "")) != me:
			out.append(m)
	return out


func _item_label(item: Dictionary, width: float) -> Label:
	var template: Dictionary = item.get("template", {}) if item.get("template", null) is Dictionary else {}
	var l := UiKit.label(_item_name(item), 13, UiKit.rarity_color(template.get("rarity", "common")))
	l.custom_minimum_size = Vector2(width, 0)
	l.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	l.mouse_filter = Control.MOUSE_FILTER_PASS
	l.tooltip_text = _item_tooltip(item)
	return l


static func _item_name(item: Dictionary) -> String:
	var template: Dictionary = item.get("template", {}) if item.get("template", null) is Dictionary else {}
	var display := str(template.get("display_name", UiKit.pretty_id(str(item.get("template_id", "")))))
	var qty := int(item.get("quantity", 1))
	return display if qty <= 1 else "%s x%d" % [display, qty]


## What a potion or elixir does (`ConsumableDef` from the catalog), one line each.
static func consumable_effect_lines(drink: Dictionary) -> PackedStringArray:
	var lines: PackedStringArray = []
	if float(drink.get("heal_max_hp_pct", 0.0)) > 0.0:
		lines.append("Use: restores %.0f%% health" % (float(drink["heal_max_hp_pct"]) * 100.0))
	if float(drink.get("restore_resource_pct", 0.0)) > 0.0:
		lines.append("Use: restores %.0f%% rage / energy / mana" % (float(drink["restore_resource_pct"]) * 100.0))
	if drink.get("status_id", null) != null:
		lines.append("Use: grants %s" % UiKit.pretty_id(str(drink["status_id"])))
	lines.append("Cooldown %.0fs (shared with every %s)" % [float(drink.get("cooldown_secs", 0.0)), str(drink.get("cooldown_group", ""))])
	if int(drink.get("required_level", 1)) > 1:
		lines.append("Requires level %d" % int(drink["required_level"]))
	lines.append("Drink from the potion belt (keys 1-4) while it is in your backpack")
	return lines


static func _item_tooltip(item: Dictionary) -> String:
	var template: Dictionary = item.get("template", {}) if item.get("template", null) is Dictionary else {}
	var lines: PackedStringArray = [str(template.get("display_name", item.get("template_id", "")))]
	lines.append("%s %s · %s" % [UiKit.pretty_id(str(template.get("rarity", ""))), UiKit.pretty_id(str(template.get("kind", ""))), UiKit.pretty_id(str(item.get("effective_bind_state", "")))])
	for m in template.get("stat_modifiers", []):
		var value := float(m.get("value", 0.0))
		var pct := str(m.get("op", "")) == "percent_add" or str(m.get("stat", "")).ends_with("_chance")
		lines.append(("+%.0f%% %s" % [value * 100.0, UiKit.pretty_id(str(m.get("stat", "")))]) if pct else ("+%d %s" % [roundi(value), UiKit.pretty_id(str(m.get("stat", "")))]))
	var req: Dictionary = template.get("requirements", {}) if template.get("requirements", null) is Dictionary else {}
	if int(req.get("min_level", 0)) > 1:
		lines.append("Requires level %d" % int(req.get("min_level", 0)))
	if template.get("set_id", null) != null:
		lines.append("Part of a set")
	var drink: Dictionary = template.get("consumable", {}) if template.get("consumable", null) is Dictionary else {}
	if not drink.is_empty():
		lines.append_array(consumable_effect_lines(drink))
	var desc := str(template.get("description", ""))
	if not desc.is_empty():
		lines.append(desc)
	return "\n".join(lines)


static func _ingredients_text(recipe: Dictionary) -> String:
	var names: Array = recipe.get("ingredient_names", [])
	var parts: PackedStringArray = []
	var ingredients: Array = recipe.get("ingredients", [])
	for i in ingredients.size():
		var n := str(names[i]) if i < names.size() else UiKit.pretty_id(str(ingredients[i].get("item_template_id", "")))
		parts.append("%d× %s" % [int(ingredients[i].get("quantity", 1)), n])
	return ", ".join(parts)


func _tab_box(tab_name: String) -> VBoxContainer:
	var box := VBoxContainer.new()
	box.name = tab_name
	box.add_theme_constant_override("separation", 8)
	return box


func set_sandbox_bag(bag: Dictionary) -> void:
	sandbox_bag = bag
	if bag.get("stats", null) is Dictionary:
		_live_stats = bag["stats"]
	if visible:
		refresh()


## The room's point budget for the local hero (`stat_points_updated`).
func set_live_points(ev: Dictionary) -> void:
	live_points = ev
	if ev.get("stats", null) is Dictionary:
		_live_stats = ev["stats"]
	_rerender_points()


## A level-up mid-match: the room's new unspent total.
func set_live_point_total(points: int) -> void:
	if live_points.is_empty():
		return
	live_points["stat_points"] = points
	_rerender_points()


func _rerender_points() -> void:
	if not visible or _tabs == null or _tabs.current_tab != 0:
		return
	if sandbox_mode and (api == null or not api.is_authenticated() or character.is_empty()):
		_render_sandbox_inventory()
	elif not _inventory.is_empty():
		_render_inventory()
		# Layer 1's sheet (derived stats) follows once the checkpoint lands.
		get_tree().create_timer(1.5).timeout.connect(func() -> void:
			if visible and _tabs.current_tab == 0:
				refresh())


func show_run_inventory() -> void:
	_run_inventory = true
	_tabs.current_tab = 0
	for i in range(1, _tabs.get_tab_count()):
		_tabs.set_tab_hidden(i, true)


func set_sandbox_mode(on: bool) -> void:
	if sandbox_mode == on:
		return
	sandbox_mode = on
	if not on:
		sandbox_bag = {}
		_live_stats = {}
	if visible:
		refresh()


## A sandbox bag entry (`BagItemView`) in the shape the item labels and tooltips expect.
static func sandbox_item(view: Dictionary) -> Dictionary:
	return {
		"template_id": str(view.get("item_template_id", "")),
		"quantity": int(view.get("quantity", 1)),
		"effective_bind_state": "sandbox_not_saved",
		"template": {
			"display_name": str(view.get("display_name", "")),
			"description": str(view.get("description", "")),
			"rarity": str(view.get("rarity", "common")),
			"kind": str(view.get("kind", "")),
			"equip_slot": view.get("equip_slot", null),
			"requirements": view.get("requirements", {}),
			"stat_modifiers": view.get("stat_modifiers", []),
			"set_id": view.get("set_id", null),
		},
	}


## "Requires level 16, 40 Strength" from an item's `EquipRequirements`.
static func requirements_text(req: Variant) -> String:
	var r: Dictionary = req if req is Dictionary else {}
	var parts: Array[String] = []
	if int(r.get("min_level", 0)) > 1:
		parts.append("level %d" % int(r["min_level"]))
	for pair in [["min_strength", "Strength"], ["min_agility", "Agility"], ["min_intelligence", "Intelligence"]]:
		if int(r.get(pair[0], 0)) > 0:
			parts.append("%d %s" % [int(r[pair[0]]), pair[1]])
	return "Requires " + ", ".join(parts) if not parts.is_empty() else "Can't wear this yet"


func _render_sandbox_inventory() -> void:
	UiKit.clear(_inv_tab)
	var doll := VBoxContainer.new()
	doll.custom_minimum_size = Vector2(320, 0)
	_inv_tab.add_child(doll)
	doll.add_child(UiKit.label("Solo hero" if _run_inventory else "Sandbox hero", 15, UiKit.GOLD))
	var note := "Equipment and stat points last until you leave this run."
	if not _run_inventory:
		note += " Log in (L) to play a saved hero."
	doll.add_child(UiKit.wrap_prose(UiKit.label(note, 12, UiKit.MUTED)))
	if not live_points.is_empty():
		var allocated: Dictionary = live_points.get("allocated", {}) if live_points.get("allocated", null) is Dictionary else {}
		doll.add_child(_points_row(int(live_points.get("stat_points", 0)), allocated, _spend_live))
	doll.add_child(UiKit.label("Equipped", 13, UiKit.MUTED))
	var worn := {}
	for entry in sandbox_bag.get("equipped", []):
		worn[str(entry.get("slot", ""))] = entry.get("item", {})
	for slot in PAPER_DOLL_SLOTS:
		var r := UiKit.row(6)
		var slot_label := UiKit.label(UiKit.pretty_id(slot), 12, UiKit.MUTED)
		slot_label.custom_minimum_size = Vector2(70, 0)
		r.add_child(slot_label)
		if worn.has(slot):
			r.add_child(_item_label(sandbox_item(worn[slot]), 180))
			var off := UiKit.button("Unequip")
			var captured: String = slot
			off.pressed.connect(func() -> void: sandbox_unequip_requested.emit(captured))
			r.add_child(off)
		else:
			r.add_child(UiKit.label("— empty —", 12, Color(0.45, 0.47, 0.52)))
		doll.add_child(r)
	doll.add_child(HSeparator.new())
	var stats: Dictionary = _live_stats
	if not stats.is_empty():
		doll.add_child(UiKit.label("Stats with this build", 13, UiKit.MUTED))
		var grid := GridContainer.new()
		grid.columns = 2
		grid.add_theme_constant_override("h_separation", 16)
		doll.add_child(grid)
		for row in STAT_ROWS:
			var key: String = row[0]
			var factor := 100.0 if key.ends_with("_chance") else 1.0
			grid.add_child(UiKit.label(row[1], 12, UiKit.MUTED))
			grid.add_child(UiKit.label(row[2] % (float(stats.get(key, 0.0)) * factor), 12, UiKit.TEXT))
	for set_bonus in sandbox_bag.get("sets", []):
		var tiers: Array = set_bonus.get("active_tiers", [])
		var line := "%s: %d pieces" % [str(set_bonus.get("display_name", "")), int(set_bonus.get("pieces_equipped", 0))]
		if not tiers.is_empty():
			line += " · active %s" % ", ".join(tiers.map(func(t: Variant) -> String: return "%dpc" % int(t)))
		doll.add_child(UiKit.label(line, 12, Color(1.0, 0.75, 0.35)))

	var bags := VBoxContainer.new()
	bags.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	_inv_tab.add_child(bags)
	var backpack: Array = sandbox_bag.get("backpack", [])
	var bag_name := "Backpack" if _run_inventory else "Sandbox bag"
	bags.add_child(UiKit.label("%s %d/%d  (not saved)" % [bag_name, backpack.size(), SANDBOX_BAG_SLOTS], 13, UiKit.MUTED))
	var pack := UiKit.scroll_list(420)
	bags.add_child(pack.scroll)
	if backpack.is_empty():
		pack.list.add_child(UiKit.wrap_prose(UiKit.label("Empty. Defeat monsters: their loot lands here for this session.", 12, UiKit.MUTED)))
	for view in backpack:
		var r := UiKit.row(6)
		r.add_child(_item_label(sandbox_item(view), 320))
		if view.get("equip_slot", null) != null:
			var wear := UiKit.button("Equip")
			var uid := int(view.get("uid", 0))
			wear.disabled = not bool(view.get("can_equip", false))
			if wear.disabled:
				wear.tooltip_text = requirements_text(view.get("requirements", {}))
			wear.pressed.connect(func() -> void: sandbox_equip_requested.emit(uid))
			r.add_child(wear)
		pack.list.add_child(r)


func _render_placeholder() -> void:
	for tab in [_inv_tab, _prof_tab, _trade_tab, _craft_tab, _quest_tab, _shop_tab]:
		if tab == null:
			continue
		UiKit.clear(tab)
		tab.add_child(UiKit.label("Log in and select a hero in the Online window (L) to see your saved inventory, professions, trades and commissions.", 13, UiKit.MUTED))
