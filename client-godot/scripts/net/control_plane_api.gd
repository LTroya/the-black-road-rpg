class_name ControlPlaneApi
extends Node
## Thin HTTPS client for Layer 1 (`crates/control-plane` JSON API under `/api`).
##
## Every economy action (equip, trade, craft, professions) is decided by the control plane inside
## a Postgres transaction; this node only sends requests and hands back the server's answer.

signal session_changed(account: Dictionary)

const PRODUCTION_URL := "https://blackroad.brokenbutfine.xyz"
const SESSION_PATH := "user://control_plane_session.cfg"
const TIMEOUT_SECS := 15.0

var base_url: String = PRODUCTION_URL
var token: String = ""
var account: Dictionary = {}
## Tests and tools turn this off so they never overwrite the player's saved login.
var persist_session: bool = true


func is_authenticated() -> bool:
	return not token.is_empty()


func set_base_url(url: String) -> void:
	var trimmed := url.strip_edges().trim_suffix("/")
	if not trimmed.is_empty():
		base_url = trimmed


## Restores the last session (base URL + bearer token) and confirms it with `/auth/me`.
func restore_session() -> bool:
	var cfg := ConfigFile.new()
	if cfg.load(SESSION_PATH) != OK:
		return false
	set_base_url(str(cfg.get_value("session", "base_url", base_url)))
	token = str(cfg.get_value("session", "token", ""))
	if token.is_empty():
		return false
	return await refresh_account()


## Confirms the bearer token with `/auth/me`. Only a 401 ends the session (see `request`): a
## network error or a server restart keeps it for the next try.
func refresh_account() -> bool:
	if not is_authenticated():
		return false
	var res := await request(HTTPClient.METHOD_GET, "/auth/me")
	if not res.ok:
		return false
	account = res.data if res.data is Dictionary else {}
	session_changed.emit(account)
	return true


func login(email: String, password: String) -> Dictionary:
	var res := await request(HTTPClient.METHOD_POST, "/auth/login", {
		"email": email, "password": password, "device_name": _device_name(),
	})
	_adopt_session(res)
	return res


func register(email: String, username: String, password: String) -> Dictionary:
	var res := await request(HTTPClient.METHOD_POST, "/auth/register", {
		"email": email, "username": username, "password": password, "device_name": _device_name(),
	})
	_adopt_session(res)
	return res


func logout() -> void:
	if is_authenticated():
		await request(HTTPClient.METHOD_POST, "/auth/logout")
	_forget_session()


# --- Characters -------------------------------------------------------------------------------

func characters() -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/characters")


func create_character(char_name: String, class_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/characters", {"name": char_name, "class_id": class_id})


func inventory(character_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/characters/%s/inventory" % character_id)


func equip(character_id: String, item_id: String, slot: String = "") -> Dictionary:
	var body := {"item_id": item_id}
	if not slot.is_empty():
		body["slot"] = slot
	return await request(HTTPClient.METHOD_POST, "/characters/%s/equipment" % character_id, body)


func unequip(character_id: String, slot: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/characters/%s/equipment/%s" % [character_id, slot])


func move_item(character_id: String, item_id: String, container: String) -> Dictionary:
	return await request(HTTPClient.METHOD_PATCH, "/characters/%s/items/%s" % [character_id, item_id], {"container": container})


func destroy_item(character_id: String, item_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/characters/%s/items/%s" % [character_id, item_id])


## Spends unspent stat points (earned by leveling) on primary stats.
func allocate_stats(character_id: String, strength: int, agility: int, intelligence: int) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/characters/%s/stats" % character_id, {"strength": strength, "agility": agility, "intelligence": intelligence})


func respec_stats(character_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/characters/%s/stats" % character_id)


func professions(character_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/characters/%s/professions" % character_id)


func learn_profession(character_id: String, profession: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/characters/%s/professions" % character_id, {"profession": profession})


func forget_profession(character_id: String, profession: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/characters/%s/professions/%s" % [character_id, profession])


func quests(character_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/characters/%s/quests" % character_id)


func accept_quest(character_id: String, quest_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/characters/%s/quests" % character_id, {"quest_id": quest_id})


func abandon_quest(character_id: String, quest_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/characters/%s/quests/%s" % [character_id, quest_id])


func turn_in_quest(character_id: String, quest_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/characters/%s/quests/%s/turn-in" % [character_id, quest_id])


# --- Trades & Craft Commissions ------------------------------------------------------------------

func trades() -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/trades")


func propose_trade(initiator_id: String, recipient_id: String, offered_item_ids: Array, offered_gold: int, requested_gold: int) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/trades", {
		"initiator_id": initiator_id,
		"recipient_id": recipient_id,
		"offered_item_ids": offered_item_ids,
		"offered_gold": maxi(0, offered_gold),
		"requested_gold": maxi(0, requested_gold),
	})


func accept_trade(trade_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/trades/%s/acceptance" % trade_id)


func cancel_trade(trade_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/trades/%s" % trade_id)


func recipes() -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/catalog/recipes")


## Crafts a recipe from the hero's own backpack/bank materials (profession and level checked by the server).
func craft(character_id: String, recipe_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/characters/%s/crafts" % character_id, {"recipe_id": recipe_id})


func merchant_stock() -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/catalog/merchant")


func sell_item(character_id: String, item_id: String, quantity: int) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/characters/%s/merchant-sales" % character_id, {"item_id": item_id, "quantity": maxi(1, quantity)})


func buy_item(character_id: String, item_template_id: String, quantity: int) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/characters/%s/merchant-purchases" % character_id, {"item_template_id": item_template_id, "quantity": maxi(1, quantity)})


func craft_orders() -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/craft-orders")


## An empty `crafter_id` posts a public Work Order to the Crafting Board.
func create_craft_order(requester_id: String, crafter_id: String, recipe_id: String, tip_gold: int) -> Dictionary:
	var body := {
		"requester_id": requester_id,
		"recipe_id": recipe_id,
		"tip_gold": maxi(0, tip_gold),
	}
	if not crafter_id.is_empty():
		body["crafter_id"] = crafter_id
	return await request(HTTPClient.METHOD_POST, "/craft-orders", body)


## `crafter_id` claims a board Work Order for that character; live commissions ignore it.
func fulfill_craft_order(order_id: String, crafter_id: String = "") -> Dictionary:
	var body := {} if crafter_id.is_empty() else {"crafter_id": crafter_id}
	return await request(HTTPClient.METHOD_POST, "/craft-orders/%s/fulfillment" % order_id, body)


## Open Work Orders from other players; each says whether `crafter_id` can craft it.
func work_orders(crafter_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/work-orders?crafter_id=%s" % crafter_id)


func cancel_craft_order(order_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/craft-orders/%s" % order_id)


# --- Lobbies -------------------------------------------------------------------------------------

func lobbies() -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/lobbies")


func lobby(lobby_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_GET, "/lobbies/%s" % lobby_id)


func create_lobby(lobby_name: String, character_id: String, max_players: int = 4) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/lobbies", {
		"name": lobby_name, "character_id": character_id, "max_players": clampi(max_players, 1, 8),
	})


func join_lobby(lobby_id: String, character_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/lobbies/%s/members" % lobby_id, {"character_id": character_id})


func set_ready(lobby_id: String, character_id: String, is_ready: bool) -> Dictionary:
	return await request(HTTPClient.METHOD_PATCH, "/lobbies/%s/members/%s" % [lobby_id, character_id], {"is_ready": is_ready})


func leave_lobby(lobby_id: String, character_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/lobbies/%s/members/%s" % [lobby_id, character_id])


func start_lobby(lobby_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/lobbies/%s/start" % lobby_id)


func close_lobby(lobby_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_DELETE, "/lobbies/%s" % lobby_id)


func join_token(lobby_id: String) -> Dictionary:
	return await request(HTTPClient.METHOD_POST, "/lobbies/%s/join-tokens" % lobby_id)


# --- Transport -----------------------------------------------------------------------------------

## Returns `{ok, status, data, error}`; never throws. `data` is the decoded JSON body.
func request(method: int, path: String, body: Variant = null) -> Dictionary:
	var http := HTTPRequest.new()
	http.timeout = TIMEOUT_SECS
	add_child(http)
	var headers := PackedStringArray(["Accept: application/json"])
	if not token.is_empty():
		headers.append("Authorization: Bearer %s" % token)
	var payload := ""
	if body != null:
		headers.append("Content-Type: application/json")
		payload = JSON.stringify(body)
	var err := http.request(base_url + "/api" + path, headers, method, payload)
	if err != OK:
		http.queue_free()
		return {"ok": false, "status": 0, "data": null, "error": "Could not send request (%s)" % error_string(err)}
	var res: Array = await http.request_completed
	http.queue_free()
	var parsed := parse_response(int(res[0]), int(res[1]), res[3])
	if parsed.status == 401 and is_authenticated() and path != "/auth/login":
		_forget_session()
	return parsed


static func parse_response(result: int, status: int, body: PackedByteArray) -> Dictionary:
	if result != HTTPRequest.RESULT_SUCCESS:
		return {"ok": false, "status": 0, "data": null, "error": "Network error (%d) — is the server reachable?" % result}
	var text := body.get_string_from_utf8()
	var data: Variant = null
	if not text.strip_edges().is_empty():
		data = JSON.parse_string(text)
	var ok := status >= 200 and status < 300
	return {"ok": ok, "status": status, "data": data, "error": "" if ok else error_message(status, data)}


## First validation message, else the server's `message`, else a generic line for the status.
static func error_message(status: int, data: Variant) -> String:
	if data is Dictionary:
		var errors: Variant = data.get("errors", null)
		if errors is Dictionary:
			for field in errors.keys():
				var messages: Variant = errors[field]
				if messages is Array and not messages.is_empty():
					return str(messages[0])
				return str(messages)
		var message := str(data.get("message", "")).strip_edges()
		if not message.is_empty():
			return message
	match status:
		401:
			return "Not logged in (session expired?)"
		403:
			return "Not allowed"
		404:
			return "Not found"
		409:
			return "Conflict — state changed, refresh and retry"
		422:
			return "Invalid input"
		429:
			return "Too many attempts, wait a moment"
	return "Server error (HTTP %d)" % status


func _adopt_session(res: Dictionary) -> void:
	if not res.ok or not (res.data is Dictionary):
		return
	token = str(res.data.get("token", ""))
	account = res.data.get("account", {}) if res.data.get("account", {}) is Dictionary else {}
	session_changed.emit(account)
	if not persist_session:
		return
	var cfg := ConfigFile.new()
	cfg.set_value("session", "base_url", base_url)
	cfg.set_value("session", "token", token)
	cfg.save(SESSION_PATH)


func _forget_session() -> void:
	token = ""
	account = {}
	session_changed.emit(account)
	if not persist_session:
		return
	var cfg := ConfigFile.new()
	cfg.set_value("session", "base_url", base_url)
	cfg.save(SESSION_PATH)


static func _device_name() -> String:
	return ("Godot %s" % OS.get_name()).substr(0, 64)
