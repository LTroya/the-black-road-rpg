extends SceneTree
## End-to-end check of the whole Milestone 3 loop against a real deployment, driven through the
## same client classes the game uses (ControlPlaneApi + WebSocketTransport):
##   register 2 accounts → create heroes → lobby (join, ready, start) → signed join token →
##   kill a monster on the live game server → personal loot checkpointed into the inventory →
##   profession → direct ACID trade between the two heroes → close lobby → delete both heroes
##   (the trade ledger keeps its history without them).
##
## Run: BLACK_ROAD_E2E_API=https://blackroad.brokenbutfine.xyz \
##      godot --headless --path client-godot --script res://tests/e2e_online.gd
## Creates two throwaway `e2e…` accounts (accounts have no delete endpoint; heroes are removed).

const FIGHT_TIMEOUT_MS := 240000
const CHECKPOINT_TIMEOUT_MS := 60000

var _passed := 0
var _failed := 0


func _initialize() -> void:
	_run.call_deferred()


func _run() -> void:
	var base := OS.get_environment("BLACK_ROAD_E2E_API").strip_edges()
	if base.is_empty():
		print("Set BLACK_ROAD_E2E_API to the control-plane URL.")
		quit(2)
		return
	var stamp := str(Time.get_unix_time_from_system()).replace(".", "").right(9)
	var host := await _account(base, "e2eh%s" % stamp)
	var guest := await _account(base, "e2eg%s" % stamp)
	if host == null or guest == null:
		_finish()
		return

	var hero := await _character(host, "E2eHost%s" % stamp.right(6), "spartan_warlord")
	var buddy := await _character(guest, "E2eGuest%s" % stamp.right(6), "cleric")
	if hero.is_empty() or buddy.is_empty():
		_finish()
		return

	var quest_accept := await host.accept_quest(hero.id, "q_the_black_road")
	_check(quest_accept.ok and quest_accept.data.get("active", []).size() == 1, "Hero accepts the Black Road quest in town (%s)" % quest_accept.error)

	var lobby_res := await host.create_lobby("E2E %s" % stamp, hero.id, 2)
	_check(lobby_res.ok, "Host creates a lobby (%s)" % lobby_res.error)
	var lobby_id := str(lobby_res.data.get("id", "")) if lobby_res.ok else ""
	_check((await guest.join_lobby(lobby_id, buddy.id)).ok, "Guest joins the lobby")
	_check((await host.set_ready(lobby_id, hero.id, true)).ok, "Host is ready")
	_check((await guest.set_ready(lobby_id, buddy.id, true)).ok, "Guest is ready")
	var started := await host.start_lobby(lobby_id)
	_check(started.ok and started.data.get("join_token") is Dictionary, "Host starts the match and receives a join token (%s)" % started.error)
	if not started.ok:
		_finish()
		return
	var join: Dictionary = started.data.join_token
	var guest_join := await guest.join_token(lobby_id)
	_check(guest_join.ok and str(guest_join.data.get("token", "")) != "", "Guest receives its own join token")
	print("  game server: %s" % str(join.get("game_server_addr", "")))

	var fight := await _fight_for_loot(join, hero, host)
	_check(fight.welcome_name == hero.name, "Game server accepted the signed token and spawned %s (%s)" % [hero.name, fight.error])
	_check(fight.loot is Dictionary and bool(fight.loot.get("saved", false)) and not fight.loot.items.is_empty(), "Killing monsters rolls personal loot (items + gold) marked as saved")

	_check(fight.loot is Dictionary and int(fight.loot.xp_events) > 0 and int(fight.loot.xp) > 0, "Kills grant XP events to the hero")
	var inv := await _await_checkpoint(host, hero.id, fight.loot if fight.loot is Dictionary else {})
	_check(not inv.is_empty(), "Loot + XP checkpoint reached the control plane (inventory updated)")
	if not inv.is_empty():
		var progress: Dictionary = inv.get("xp_progress", {})
		print("  xp saved: level %d, %d total" % [int(progress.get("level", 1)), int(progress.get("total_xp", 0))])
		_check(int(progress.get("total_xp", 0)) >= int(fight.loot.xp), "Earned XP was persisted to the character")
	_check(fight.points_seen, "The room sends the hero its stat point budget")
	_check(not fight.spent.is_empty(), "A level-up's stat point is spent inside the match (+1 STR)")
	if not fight.spent.is_empty():
		var saved_points := {}
		for i in 20:
			var res := await host.inventory(hero.id)
			if res.ok and int(res.data.get("allocated", {}).get("strength", 0)) >= 1:
				saved_points = res.data
				break
			await create_timer(0.5).timeout
		_check(not saved_points.is_empty() and bool(saved_points.get("in_match", false)), "The point spent mid-match was saved to the hero while the lobby is still running")
		var http_spend := await host.allocate_stats(hero.id, 1, 0, 0)
		_check(not http_spend.ok and http_spend.status == 409, "Layer 1 still refuses its own Hero-window spend mid-match (the room owns it)")
	_check(fight.town_accept_ok, "Quests can be accepted from the Hero window mid-match (%s)" % fight.town_error)
	_check(fight.town_quests_ms >= 0, "The room picked up the mid-match quest and sent quests_updated (%d ms)" % fight.town_quests_ms)
	var roster := await host.characters()
	var waypoints: Array = []
	for c in (roster.data if roster.ok and roster.data is Array else []):
		if str(c.get("id", "")) == str(hero.id):
			waypoints = c.get("unlocked_waypoints", [])
	_check(waypoints.has("ashen_road"), "Discovering the Ashen Road waypoint was saved to the hero (%s)" % str(waypoints))
	if not inv.is_empty():
		print("  inventory: %d gold, backpack %s" % [int(inv.gold), ", ".join(inv.backpack.map(func(i: Dictionary) -> String: return "%s x%d" % [i.template_id, int(i.quantity)]))])

	var quest_log := await host.quests(hero.id)
	var black_road: Dictionary = {}
	for q in (quest_log.data.get("active", []) if quest_log.ok else []):
		if str(q.get("quest_id", "")) == "q_the_black_road":
			black_road = q
	_check(str(black_road.get("status", "")) == "completed", "Reaching the Ashen Road completed the quest on the server (%s)" % str(black_road.get("status", "")))
	var turned_in := await host.turn_in_quest(hero.id, "q_the_black_road")
	_check(turned_in.ok and int(turned_in.data.get("xp_granted", 0)) == 60, "Turning in pays the quest rewards (%s)" % turned_in.error)

	var post_inv := await host.inventory(hero.id)
	_check(post_inv.ok and post_inv.data.has("respec_cost_gold") and int(post_inv.data.respec_cost_gold) == 0, "Low-level heroes respec for free (cost %s)" % str(post_inv.data.get("respec_cost_gold", "?") if post_inv.ok else post_inv.error))

	var learn := await host.learn_profession(hero.id, "blacksmith")
	_check(learn.ok, "Host learns a profession (%s)" % learn.error)
	var second := await host.learn_profession(hero.id, "armorsmith")
	var third := await host.learn_profession(hero.id, "jewelcrafter")
	_check(second.ok and not third.ok and third.status in [409, 422], "Third profession is refused by the 2-profession cap (%s)" % third.error)

	var recipes := await host.recipes()
	# A recipe needing a material the hero does not carry at all (the hero owns starter bark/resin).
	var mats_inv := await host.inventory(hero.id)
	var recipe_id := ""
	if recipes.ok and recipes.data is Array and mats_inv.ok:
		for r in recipes.data:
			var missing := false
			for ing in r.get("ingredients", []):
				missing = missing or not _owns_template(mats_inv.data, str(ing.item_template_id))
			if missing:
				recipe_id = str(r.get("id", ""))
				break
	var no_mats := await host.create_craft_order(hero.id, "", recipe_id, 0)
	_check(not no_mats.ok and no_mats.status == 422, "Posting a board Work Order without the materials is refused (%s)" % no_mats.error)
	var board := await guest.work_orders(buddy.id)
	_check(board.ok and board.data is Array, "Guest can browse the Crafting Board (%s)" % board.error)

	var tradeable: Array = []
	for item in inv.get("backpack", []):
		# Potions and Titan stones stay on a hero until the match ends (the game server counts them).
		var kind := str(item.get("template", {}).get("kind", ""))
		if str(item.get("effective_bind_state", "")) != "soulbound" and not kind in ["consumable", "summoning_stone"]:
			tradeable.append(item)
	if tradeable.is_empty():
		print("  (no tradeable item dropped; trading gold only)")
	var offered_ids: Array = tradeable.slice(0, 1).map(func(i: Dictionary) -> String: return str(i.id))
	var gold_offer := mini(1, int(inv.get("gold", 0)))
	var proposal := await host.propose_trade(hero.id, buddy.id, offered_ids, gold_offer, 0)
	_check(proposal.ok, "Host proposes a direct trade to the guest (%s)" % proposal.error)
	if proposal.ok:
		var accepted := await guest.accept_trade(str(proposal.data.id))
		_check(accepted.ok and str(accepted.data.get("status", "")) == "completed", "Guest accepts and the trade completes atomically (%s)" % accepted.error)
		var buddy_inv := await guest.inventory(buddy.id)
		var got: bool = buddy_inv.ok and (offered_ids.is_empty() or buddy_inv.data.backpack.any(func(i: Dictionary) -> bool: return str(i.id) == offered_ids[0]))
		_check(got, "Traded item now belongs to the guest")

	var before_close := await host.inventory(hero.id)
	var sellable: Dictionary = {}
	if before_close.ok:
		for item in before_close.data.get("backpack", []):
			if item.get("sell_value_gold", null) != null:
				sellable = item
				break
	_check(not sellable.is_empty(), "Backpack items carry the merchant's sell value")
	if not sellable.is_empty():
		var gold_before := int(before_close.data.get("gold", 0))
		var sale := await host.sell_item(hero.id, str(sellable.id), 1)
		_check(sale.ok and bool(sale.data.get("in_match", false)) and int(sale.data.get("gold", 0)) == gold_before + int(sellable.sell_value_gold), "The merchant buys from a hero mid-match (%s)" % sale.error)
		var stock := await host.merchant_stock()
		var offer: Dictionary = {}
		if stock.ok and stock.data is Array and not stock.data.is_empty():
			offer = stock.data[0]
		_check(not offer.is_empty(), "The merchant lists its stock (%s)" % stock.error)
		if sale.ok and not offer.is_empty() and int(sale.data.gold) >= int(offer.price_gold):
			var bought := await host.buy_item(hero.id, str(offer.item_template_id), 1)
			_check(bought.ok and int(bought.data.get("gold", 0)) == int(sale.data.gold) - int(offer.price_gold) and _owns_template(bought.data, str(offer.item_template_id)), "Buying from the merchant mid-match spends gold and delivers the item (%s)" % bought.error)
		else:
			print("  (not enough gold to test a purchase)")

	# The match room is still alive (it ends a while after the last hero leaves), so the close is
	# pending until the game server winds it down and banks its last loot; keep asking, like the panel.
	var closed := await host.close_lobby(lobby_id)
	var was_closing: bool = closed.ok and bool(closed.data.get("closing", false))
	var close_deadline := Time.get_ticks_msec() + 30000
	while closed.ok and str(closed.data.get("status", "")) != "closed" and Time.get_ticks_msec() < close_deadline:
		await create_timer(1.0).timeout
		closed = await host.close_lobby(lobby_id)
	_check(closed.ok and str(closed.data.get("status", "")) == "closed", "Host closes the lobby (closing first: %s) (%s)" % [was_closing, closed.error])
	# The point spent mid-match can be refunded in town once the lobby is over (free at low level).
	var refund := await host.respec_stats(hero.id)
	_check(refund.ok and int(refund.data.get("alloc_strength", -1)) == 0, "After the match the mid-match point can be respecced (%s)" % refund.error)
	var no_points := await host.respec_stats(hero.id)
	_check(not no_points.ok and no_points.status == 409 and no_points.error.contains("no allocated"), "A respec with nothing allocated is refused (%s)" % no_points.error)
	var removal := await host.request(HTTPClient.METHOD_DELETE, "/characters/%s" % hero.id)
	_check(removal.status == 204, "A hero with trade history can be deleted (%s)" % removal.error)
	var buddy_removal := await guest.request(HTTPClient.METHOD_DELETE, "/characters/%s" % buddy.id)
	_check(buddy_removal.status == 204, "The trading partner can be deleted too (%s)" % buddy_removal.error)
	_finish()


func _account(base: String, username: String) -> ControlPlaneApi:
	var api := ControlPlaneApi.new()
	api.persist_session = false
	root.add_child(api)
	api.set_base_url(base)
	var res := await api.register("%s@blackroad.test" % username, username, "Road-%s-Pass!9" % username)
	_check(res.ok and api.is_authenticated(), "Registers account %s (%s)" % [username, res.error])
	return api if res.ok else null


func _character(api: ControlPlaneApi, char_name: String, class_id: String) -> Dictionary:
	var res := await api.create_character(char_name, class_id)
	_check(res.ok, "Creates hero %s (%s)" % [char_name, res.error])
	return res.data if res.ok else {}


## Connects with the join token and attacks the nearest normal monster until our loot event shows up.
func _fight_for_loot(join: Dictionary, hero: Dictionary, api: ControlPlaneApi) -> Dictionary:
	var out := {"welcome_name": "", "loot": null, "error": "", "points_seen": false, "spent": {},
		"town_accept_ok": false, "town_error": "", "town_sent_ms": -1, "town_quests_ms": -1}
	var ws := WebSocketTransport.new()
	root.add_child(ws)
	var me := {"id": 0}
	var monsters := {} # id -> {pos, hp, rank}
	ws.welcome_received.connect(func(w: Dictionary) -> void:
		me.id = int(w.get("your_entity_id", 0))
		for ent in w.get("entities", []):
			if int(ent.get("id", 0)) == me.id:
				out.welcome_name = str(ent.get("display_name", ""))
			elif str(ent.get("kind", "")) == "enemy":
				monsters[int(ent.id)] = {"rank": str(ent.get("rank", "")), "pos": Protocol.vec2_from_dict(ent.get("pos", {})), "hp": float(ent.get("hp", 1.0))}
	)
	ws.entity_spawned.connect(func(ent: Dictionary) -> void:
		if str(ent.get("kind", "")) == "enemy":
			monsters[int(ent.id)] = {"rank": str(ent.get("rank", "")), "pos": Protocol.vec2_from_dict(ent.get("pos", {})), "hp": float(ent.get("hp", 1.0))}
	)
	var my_pos := {"v": Vector3.ZERO}
	var kills := {"n": 0}
	var total := {"type": "loot_dropped", "gold": 0, "items": [], "saved": true, "xp": 0, "xp_events": 0}
	ws.snapshot_received.connect(func(s: Dictionary) -> void:
		for e in s.get("entities", []):
			var eid := int(e.get("id", 0))
			if eid == me.id:
				my_pos.v = Protocol.vec2_from_dict(e.get("pos", {}))
			elif monsters.has(eid):
				monsters[eid].pos = Protocol.vec2_from_dict(e.get("pos", {}))
				monsters[eid].hp = float(e.get("hp", 0.0))
		for ev in s.get("events", []):
			if str(ev.get("type", "")) == "quests_updated" and int(ev.get("entity", 0)) == me.id and int(out.town_sent_ms) >= 0 \
					and ev.get("quests", []).any(func(q: Dictionary) -> bool: return str(q.get("quest_id", "")) == "q_thin_the_grove"):
				out.town_quests_ms = Time.get_ticks_msec() - int(out.town_sent_ms)
				print("  quests_updated from town after %d ms" % int(out.town_quests_ms))
			if str(ev.get("type", "")) == "stat_points_updated" and int(ev.get("entity", 0)) == me.id:
				out.points_seen = true
				var allocated: Dictionary = ev.get("allocated", {})
				if int(allocated.get("strength", 0)) > 0:
					out.spent = ev
					print("  stat points spent mid-match: %s" % JSON.stringify(ev.get("allocated", {})))
			if str(ev.get("type", "")) == "level_up" and int(ev.get("entity", 0)) == me.id and out.spent.is_empty():
				print("  level up mid-match: %s" % JSON.stringify(ev))
				ws.send_intent(Protocol.intent_allocate_stats({"strength": 1}))
			if str(ev.get("type", "")) == "xp_gained" and int(ev.get("recipient", 0)) == me.id:
				total.xp += int(ev.get("amount", 0))
				total.xp_events += 1
				print("  xp event: +%d -> %s" % [int(ev.get("amount", 0)), JSON.stringify(ev.get("progress", {}))])
			if str(ev.get("type", "")) == "loot_dropped" and int(ev.get("recipient", 0)) == me.id:
				print("  loot event: %s" % JSON.stringify(ev))
				kills.n += 1
				total.gold += int(ev.get("gold", 0))
				total.items.append_array(ev.get("items", []))
				total.saved = total.saved and bool(ev.get("saved", false))
				# ~10% of grovekin rolls are gold-only; keep fighting so the item path is covered too.
				if not total.items.is_empty() or kills.n >= 5:
					out.loot = total
	)
	ws.server_error_received.connect(func(code: String, msg: String) -> void:
		if not code in ["on_cooldown", "not_enough_resource", "no_valid_target", "already_casting"]:
			out.error = "%s: %s" % [code, msg]
	)
	ws.connection_error.connect(func(msg: String) -> void: out.error = msg)
	ws.connect_to_endpoint(str(join.get("game_server_addr", "")), GameTransport.WireFormat.JSON, {
		"display_name": hero.name, "class_id": hero.class_id, "level": 1, "join_token": str(join.token),
	})

	var started := Time.get_ticks_msec()
	var next_order := 0
	# Keep fighting past the loot until a level-up's point has been spent inside the match, then
	# accept a quest from "town" (Layer 1 HTTP) and wait for the room to pick it up by heartbeat.
	var town_deadline := 0
	while out.error.is_empty() and Time.get_ticks_msec() - started < FIGHT_TIMEOUT_MS:
		await process_frame
		if out.loot != null and not out.spent.is_empty():
			if int(out.town_sent_ms) < 0:
				out.town_sent_ms = Time.get_ticks_msec()
				town_deadline = Time.get_ticks_msec() + 15000
				var accepted := await api.accept_quest(str(hero.id), "q_thin_the_grove")
				out.town_accept_ok = accepted.ok
				out.town_error = accepted.error
				if not accepted.ok:
					break
			elif int(out.town_quests_ms) >= 0 or Time.get_ticks_msec() > town_deadline:
				break
		if me.id == 0 or Time.get_ticks_msec() < next_order:
			continue
		next_order = Time.get_ticks_msec() + 700
		var target := 0
		var best := INF
		for mid in monsters.keys():
			var m: Dictionary = monsters[mid]
			if m.hp <= 0.0 or m.rank == "boss":
				continue
			var d: float = my_pos.v.distance_to(m.pos) + (40.0 if m.rank == "elite" else 0.0)
			if d < best:
				best = d
				target = mid
		if target != 0:
			ws.send_intent(Protocol.intent_attack_entity(target))
			for slot in ["q", "w"]:
				ws.send_intent(Protocol.intent_cast_ability(slot, Protocol.cast_target_entity(target)))
	ws.disconnect_transport("e2e done")
	return out


## Personal loot is flushed by the game server on a timer; poll until the drop lands.
func _await_checkpoint(api: ControlPlaneApi, character_id: String, loot: Dictionary) -> Dictionary:
	var want_gold := int(loot.get("gold", 0))
	var want_items: Array = loot.get("items", [])
	var want_xp := int(loot.get("xp", 0))
	var started := Time.get_ticks_msec()
	while Time.get_ticks_msec() - started < CHECKPOINT_TIMEOUT_MS:
		var res := await api.inventory(character_id)
		if res.ok:
			var inv: Dictionary = res.data
			var has_items := true
			for w in want_items:
				has_items = has_items and _owns_template(inv, str(w.item_template_id))
			var saved_xp := int(inv.get("xp_progress", {}).get("total_xp", 0))
			if int(inv.gold) >= want_gold and has_items and saved_xp >= want_xp and (want_gold > 0 or not want_items.is_empty()):
				return inv
		await create_timer(3.0).timeout
	return {}


static func _owns_template(inv: Dictionary, template_id: String) -> bool:
	for i in inv.get("backpack", []):
		if str(i.template_id) == template_id:
			return true
	for slot in inv.get("equipment", []):
		if slot.item is Dictionary and str(slot.item.template_id) == template_id:
			return true
	return false


func _check(cond: bool, msg: String) -> void:
	if cond:
		_passed += 1
		print("  [PASS] %s" % msg)
	else:
		_failed += 1
		printerr("  [FAIL] %s" % msg)


func _finish() -> void:
	print("=== E2E: %d passed, %d failed ===" % [_passed, _failed])
	quit(0 if _failed == 0 else 1)
