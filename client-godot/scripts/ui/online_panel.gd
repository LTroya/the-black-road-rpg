class_name OnlinePanel
extends Control
## Account flow against Layer 1: login/register → pick or create a character → browse/create a
## lobby → ready up → host starts → signed join token → `enter_world_requested`.
## The control plane owns every rule (party size, locks, ready checks); this only renders answers.

signal enter_world_requested(join: Dictionary, character: Dictionary)
signal character_changed(character: Dictionary)
signal lobby_changed(lobby: Dictionary)

enum Screen { LOGIN, CHARACTERS, LOBBIES, LOBBY_ROOM }

const LOBBY_POLL_SECS := 2.0

var api: ControlPlaneApi = null
var class_choices: Array = []

var screen: Screen = Screen.LOGIN
var characters: Array = []
var character: Dictionary = {}
var lobby: Dictionary = {}
var _open_lobbies: Array = []
var _entered_lobby_id: String = ""
## The host pressed "Close lobby" while the match ran; the panel waits for the server to finish it.
var _close_requested: bool = false

var _body: VBoxContainer = null
var _status: Label = null
var _busy: bool = false
var _poll_timer: float = 0.0


func setup(control_plane: ControlPlaneApi, classes: Array) -> void:
	api = control_plane
	class_choices = classes


func _ready() -> void:
	set_anchors_and_offsets_preset(Control.PRESET_FULL_RECT)
	mouse_filter = Control.MOUSE_FILTER_IGNORE
	var win := UiKit.window("Black Road Online", Vector2(560, 600))
	add_child(win.panel)
	win.close.pressed.connect(func() -> void: visible = false)
	_body = VBoxContainer.new()
	_body.size_flags_vertical = Control.SIZE_EXPAND_FILL
	_body.add_theme_constant_override("separation", 8)
	win.body.add_child(_body)
	_status = UiKit.wrap_prose(UiKit.label("", 12, UiKit.MUTED))
	win.body.add_child(_status)
	_render()


func open() -> void:
	visible = true
	if api != null and api.is_authenticated() and api.account.is_empty():
		# The saved session survived a network hiccup at launch; confirm it now.
		await api.refresh_account()
	if api != null and api.is_authenticated() and screen == Screen.LOGIN:
		await _load_characters()
	_render()


## The game server let the hero go (`code` is its goodbye): show the lobby again, refreshed. The
## player re-enters by hand, so a refused ticket never loops.
func room_left(code: String) -> void:
	if code == "lobby_closed":
		_entered_lobby_id = ""
	visible = true
	if screen == Screen.LOBBY_ROOM and not lobby.is_empty():
		_poll_timer = 0.0
		show_status("Back in the lobby.")
	_render()


func _process(delta: float) -> void:
	if not visible or screen != Screen.LOBBY_ROOM or lobby.is_empty() or _busy:
		return
	_poll_timer -= delta
	if _poll_timer <= 0.0:
		_poll_timer = LOBBY_POLL_SECS
		_refresh_lobby()


func show_status(message: String, is_error: bool = false) -> void:
	if _status == null:
		return
	_status.text = message
	_status.add_theme_color_override("font_color", UiKit.ERROR if is_error else UiKit.MUTED)


# --- Rendering ---------------------------------------------------------------------------------

func _render() -> void:
	if _body == null:
		return
	UiKit.clear(_body)
	if api == null or not api.is_authenticated():
		screen = Screen.LOGIN
	match screen:
		Screen.LOGIN:
			_render_login()
		Screen.CHARACTERS:
			_render_characters()
		Screen.LOBBIES:
			_render_lobbies()
		Screen.LOBBY_ROOM:
			_render_lobby_room()


func _render_login() -> void:
	_body.add_child(UiKit.label("Log in to play with your saved hero: gear, loot, professions, trades and commissions are stored on the server.", 12, UiKit.MUTED))
	var server := UiKit.line_edit("https://blackroad.brokenbutfine.xyz", false, 360)
	server.text = api.base_url if api != null else ControlPlaneApi.PRODUCTION_URL
	var email := UiKit.line_edit("email", false, 360)
	var username := UiKit.line_edit("username (register only)", false, 360)
	var password := UiKit.line_edit("password", true, 360)
	for pair in [["Server", server], ["Email", email], ["Username", username], ["Password", password]]:
		var r := UiKit.row()
		var l := UiKit.label(pair[0], 13)
		l.custom_minimum_size = Vector2(90, 0)
		r.add_child(l)
		r.add_child(pair[1])
		_body.add_child(r)

	var actions := UiKit.row()
	var login_btn := UiKit.button("Log in", 120)
	var register_btn := UiKit.button("Create account", 140)
	actions.add_child(login_btn)
	actions.add_child(register_btn)
	_body.add_child(actions)

	login_btn.pressed.connect(func() -> void:
		api.set_base_url(server.text)
		_run(func() -> Dictionary: return await api.login(email.text.strip_edges(), password.text), _after_auth)
	)
	password.text_submitted.connect(func(_t: String) -> void: login_btn.pressed.emit())
	register_btn.pressed.connect(func() -> void:
		api.set_base_url(server.text)
		_run(func() -> Dictionary: return await api.register(email.text.strip_edges(), username.text.strip_edges(), password.text), _after_auth)
	)


func _render_characters() -> void:
	var header := UiKit.row()
	header.add_child(UiKit.label("Account: %s" % str(api.account.get("username", "?")), 14, UiKit.GOLD))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	var logout := UiKit.button("Log out")
	logout.pressed.connect(func() -> void:
		await api.logout()
		characters.clear()
		_select_character({})
		_render()
	)
	header.add_child(logout)
	_body.add_child(header)

	_body.add_child(UiKit.label("Choose your hero", 15))
	var lst := UiKit.scroll_list(220)
	_body.add_child(lst.scroll)
	if characters.is_empty():
		lst.list.add_child(UiKit.label("No characters yet — create one below.", 12, UiKit.MUTED))
	for c in characters:
		var r := UiKit.row()
		var picked: Dictionary = c
		var info := UiKit.label("%s — %s · Lv %d · %s" % [str(c.get("name", "")), _class_name(str(c.get("class_id", ""))), int(c.get("level", 1)), UiKit.gold_text(c.get("gold", 0))], 13)
		info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		r.add_child(info)
		if c.get("active_lobby_id") != null:
			r.add_child(UiKit.label("in lobby", 11, UiKit.GOLD))
		var play := UiKit.button("Select", 80)
		play.pressed.connect(func() -> void: _choose_character(picked))
		r.add_child(play)
		lst.list.add_child(r)

	_body.add_child(UiKit.label("New character", 15))
	var create_row := UiKit.row()
	var name_edit := UiKit.line_edit("Name (3-24, letters/-/_)", false, 200)
	var class_pick := OptionButton.new()
	for entry in class_choices:
		class_pick.add_item(str(entry.get("display_name", entry.get("id", ""))))
	create_row.add_child(name_edit)
	create_row.add_child(class_pick)
	var create_btn := UiKit.button("Create", 90)
	create_btn.pressed.connect(func() -> void:
		if class_choices.is_empty():
			return
		var class_id := str(class_choices[maxi(0, class_pick.selected)].get("id", ""))
		_run(func() -> Dictionary: return await api.create_character(name_edit.text.strip_edges(), class_id), func(res: Dictionary) -> void:
			show_status("Created %s." % str(res.data.get("name", "")))
			await _load_characters()
			_render()
		)
	)
	create_row.add_child(create_btn)
	_body.add_child(create_row)


func _render_lobbies() -> void:
	var header := UiKit.row()
	header.add_child(UiKit.label("Hero: %s (%s, Lv %d)" % [str(character.get("name", "")), _class_name(str(character.get("class_id", ""))), int(character.get("level", 1))], 14, UiKit.GOLD))
	var spacer := Control.new()
	spacer.size_flags_horizontal = Control.SIZE_EXPAND_FILL
	header.add_child(spacer)
	var back := UiKit.button("Change hero")
	back.pressed.connect(func() -> void:
		screen = Screen.CHARACTERS
		_render()
	)
	header.add_child(back)
	_body.add_child(header)

	var top := UiKit.row()
	top.add_child(UiKit.label("Open lobbies", 15))
	var refresh := UiKit.button("Refresh")
	refresh.pressed.connect(func() -> void: _load_lobbies())
	top.add_child(refresh)
	_body.add_child(top)

	var lst := UiKit.scroll_list(260)
	_body.add_child(lst.scroll)
	if _open_lobbies.is_empty():
		lst.list.add_child(UiKit.label("No open lobbies. Host one below.", 12, UiKit.MUTED))
	for l in _open_lobbies:
		var r := UiKit.row()
		var lobby_id := str(l.get("id", ""))
		var info := UiKit.label("%s — host %s · %d/%d" % [str(l.get("name", "")), str(l.get("host_username", "")), int(l.get("member_count", 0)), int(l.get("max_players", 8))], 13)
		info.size_flags_horizontal = Control.SIZE_EXPAND_FILL
		r.add_child(info)
		var join := UiKit.button("Join", 70)
		join.pressed.connect(func() -> void:
			_run(func() -> Dictionary: return await api.join_lobby(lobby_id, str(character.get("id", ""))), _enter_lobby_room)
		)
		r.add_child(join)
		lst.list.add_child(r)

	_body.add_child(UiKit.label("Host a lobby", 15))
	var host_row := UiKit.row()
	var lobby_name := UiKit.line_edit("Lobby name", false, 220)
	lobby_name.text = "%s's party" % str(character.get("name", "Hero"))
	var size_pick := UiKit.spin(1, 8, 4, 80)
	host_row.add_child(lobby_name)
	host_row.add_child(UiKit.label("Players", 12))
	host_row.add_child(size_pick)
	var host := UiKit.button("Create", 90)
	host.pressed.connect(func() -> void:
		_run(func() -> Dictionary: return await api.create_lobby(lobby_name.text.strip_edges(), str(character.get("id", "")), int(size_pick.value)), _enter_lobby_room)
	)
	host_row.add_child(host)
	_body.add_child(host_row)


func _render_lobby_room() -> void:
	var is_host := str(lobby.get("host_account_id", "")) == str(api.account.get("id", ""))
	var status := str(lobby.get("status", "open"))
	var closing := bool(lobby.get("closing", false))
	var status_text := "CLOSING" if closing else status.replace("_", " ").to_upper()
	_body.add_child(UiKit.label("%s  ·  %s" % [str(lobby.get("name", "Lobby")), status_text], 16, UiKit.GOLD))
	_body.add_child(UiKit.label("Host: %s · %d/%d players" % [str(lobby.get("host_username", "")), int(lobby.get("member_count", 0)), int(lobby.get("max_players", 8))], 12, UiKit.MUTED))

	var lst := UiKit.scroll_list(220)
	_body.add_child(lst.scroll)
	var me_ready := false
	for m in lobby.get("members", []):
		var mine := str(m.get("character_id", "")) == str(character.get("id", ""))
		if mine:
			me_ready = bool(m.get("is_ready", false))
		var ready_txt := "READY" if bool(m.get("is_ready", false)) else "not ready"
		var line := UiKit.label("%s%s — %s Lv %d   [%s]" % ["▶ " if mine else "", str(m.get("name", "")), _class_name(str(m.get("class_id", ""))), int(m.get("level", 1)), ready_txt], 13, UiKit.GOOD if bool(m.get("is_ready", false)) else UiKit.TEXT)
		lst.list.add_child(line)

	var actions := UiKit.row()
	_body.add_child(actions)
	if status == "open":
		var ready_btn := UiKit.button("Not ready" if me_ready else "Ready", 110)
		ready_btn.pressed.connect(func() -> void:
			_run(func() -> Dictionary: return await api.set_ready(str(lobby.id), str(character.id), not me_ready), _apply_lobby)
		)
		actions.add_child(ready_btn)
		if is_host:
			var start := UiKit.button("Start match", 120)
			start.pressed.connect(func() -> void:
				_run(func() -> Dictionary: return await api.start_lobby(str(lobby.id)), _after_start)
			)
			actions.add_child(start)
		else:
			var leave := UiKit.button("Leave", 90)
			leave.pressed.connect(func() -> void:
				_run(func() -> Dictionary: return await api.leave_lobby(str(lobby.id), str(character.id)), func(_res: Dictionary) -> void:
					_leave_room("Left the lobby.")
				)
			)
			actions.add_child(leave)
	elif status == "in_progress" and not closing:
		var enter := UiKit.button("Enter world", 130)
		enter.pressed.connect(func() -> void: _request_join_token())
		actions.add_child(enter)
	if closing:
		_body.add_child(UiKit.label("The match is ending: the game server is sending everyone home and saving their last loot. Heroes unlock in a few seconds.", 12, UiKit.GOLD))
	elif is_host and status != "closed":
		var close := UiKit.button("Close lobby", 110)
		close.pressed.connect(func() -> void:
			_run(func() -> Dictionary: return await api.close_lobby(str(lobby.id)), _after_close)
		)
		actions.add_child(close)
	if status == "closed":
		var back := UiKit.button("Back to lobbies", 140)
		back.pressed.connect(func() -> void: _leave_room(""))
		actions.add_child(back)

	_body.add_child(UiKit.label("Everyone readies up, the host starts the match and each client receives a signed join token for the game server. Trades and commissions need a shared lobby.", 11, UiKit.MUTED))


# --- Flow --------------------------------------------------------------------------------------

func _after_auth(_res: Dictionary) -> void:
	show_status("Welcome, %s." % str(api.account.get("username", "")))
	await _load_characters()
	_render()


func _load_characters() -> void:
	var res := await api.characters()
	if not res.ok:
		show_status(res.error, true)
		return
	characters = res.data if res.data is Array else []
	screen = Screen.CHARACTERS
	if not character.is_empty():
		for c in characters:
			if str(c.get("id", "")) == str(character.get("id", "")):
				_select_character(c)


func _choose_character(c: Dictionary) -> void:
	_select_character(c)
	var active: Variant = c.get("active_lobby_id", null)
	if active != null and not str(active).is_empty():
		_run(func() -> Dictionary: return await api.lobby(str(active)), _enter_lobby_room)
		return
	screen = Screen.LOBBIES
	await _load_lobbies()


func _select_character(c: Dictionary) -> void:
	character = c
	character_changed.emit(character)


func _load_lobbies() -> void:
	var res := await api.lobbies()
	if not res.ok:
		show_status(res.error, true)
		return
	_open_lobbies = res.data if res.data is Array else []
	if screen == Screen.LOBBIES:
		_render()


func _enter_lobby_room(res: Dictionary) -> void:
	screen = Screen.LOBBY_ROOM
	_poll_timer = LOBBY_POLL_SECS
	_apply_lobby(res)


func _apply_lobby(res: Dictionary) -> void:
	lobby = res.data if res.data is Dictionary else {}
	lobby_changed.emit(lobby)
	if _close_requested and str(lobby.get("status", "")) == "closed":
		_close_requested = false
		_leave_room("Lobby closed. Loot earned there is saved.")
		return
	if screen == Screen.LOBBY_ROOM:
		_render()
	# Non-host members follow the host in automatically once the match starts.
	if str(lobby.get("status", "")) == "in_progress" and not bool(lobby.get("closing", false)) and _entered_lobby_id != str(lobby.get("id", "")):
		_request_join_token()


func _after_start(res: Dictionary) -> void:
	var join: Variant = res.data.get("join_token", null)
	if join is Dictionary:
		# Mark the match as entered first, or applying the started lobby would fetch a second
		# ticket and enter the world twice.
		_entered_lobby_id = str(join.get("lobby_id", lobby.get("id", "")))
	_apply_lobby({"data": res.data.get("lobby", {})})
	if join is Dictionary:
		_enter_world(join)


func _after_close(res: Dictionary) -> void:
	_close_requested = true
	if bool(res.data.get("closing", false)):
		show_status("Closing: waiting for the match to end...")
	_apply_lobby(res)


func _refresh_lobby() -> void:
	# While its close is pending the host keeps asking to close: that finishes it as soon as the
	# room has ended, or has gone silent (game server down).
	var lobby_id := str(lobby.get("id", ""))
	var res: Dictionary
	if _close_requested:
		res = await api.close_lobby(lobby_id)
	else:
		res = await api.lobby(lobby_id)
	if res.ok and screen == Screen.LOBBY_ROOM:
		var before := JSON.stringify(lobby)
		if JSON.stringify(res.data) != before:
			_apply_lobby(res)


func _request_join_token() -> void:
	_run(func() -> Dictionary: return await api.join_token(str(lobby.get("id", ""))), func(res: Dictionary) -> void:
		_enter_world(res.data)
	)


func _enter_world(join: Dictionary) -> void:
	_entered_lobby_id = str(join.get("lobby_id", lobby.get("id", "")))
	show_status("Entering the world...")
	enter_world_requested.emit(join, character)
	visible = false


func _leave_room(message: String) -> void:
	lobby = {}
	_entered_lobby_id = ""
	_close_requested = false
	lobby_changed.emit(lobby)
	if not message.is_empty():
		show_status(message)
	await _load_characters()
	screen = Screen.LOBBIES
	await _load_lobbies()
	_render()


## Runs one API call with a busy guard; `on_ok` receives the response, errors land in the status line.
func _run(call: Callable, on_ok: Callable) -> void:
	if _busy:
		return
	_busy = true
	show_status("Working...")
	var res: Dictionary = await call.call()
	_busy = false
	if not res.ok:
		show_status(res.error, true)
		return
	show_status("")
	await on_ok.call(res)


func _class_name(class_id: String) -> String:
	for entry in class_choices:
		if str(entry.get("id", "")) == class_id:
			return str(entry.get("display_name", class_id))
	return UiKit.pretty_id(class_id)
