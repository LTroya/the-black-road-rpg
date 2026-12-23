class_name WebSocketTransport
extends GameTransport
## Pure-GDScript WebSocket client matching `crates/game-server` (`/ws`) verbatim.
##
## Handshake & Framing:
## - Immediately sends `ClientMessage::Hello` on socket open using `wire_format`
##   (Text frame = JSON, Binary frame = named MessagePack).
## - Layer 2 negotiates its reply framing from the `Hello` frame, and this client
##   auto-detects incoming Text (JSON) vs Binary (MessagePack) frames.
## - Periodically sends `ClientMessage::Ping` to measure real RTT (ms).

const PING_INTERVAL_SECS := 2.0
## A full valley sends about 250 KiB/s before combat. Leave room for slow WebGL
## frames and scene loads, including the Welcome that follows waypoint travel.
const INBOUND_BYTES := 4 * 1024 * 1024
## Keep at least the entire 300 ms interpolation window at 30 Hz.
const RENDER_PACKETS := 10

var _peer: WebSocketPeer = null
var _endpoint: String = ""
var _wire_format: WireFormat = WireFormat.JSON
var _hello_options: Dictionary = {}
var _was_open: bool = false
var _last_state: int = WebSocketPeer.STATE_CLOSED
var _ping_timer: float = 0.0


func connect_to_endpoint(
	endpoint: String,
	wire_format: WireFormat = WireFormat.JSON,
	hello_options: Dictionary = {}
) -> void:
	disconnect_transport("Reconnecting")
	_endpoint = endpoint.strip_edges()
	_wire_format = wire_format
	_hello_options = hello_options.duplicate()
	_was_open = false
	_ping_timer = 0.0

	if _endpoint.is_empty():
		connection_error.emit("WebSocket URL is empty")
		return

	_peer = WebSocketPeer.new()
	_peer.inbound_buffer_size = INBOUND_BYTES
	_peer.outbound_buffer_size = 128 * 1024

	var err := _peer.connect_to_url(_endpoint)
	if err != OK:
		_peer = null
		connection_error.emit("Failed to open WebSocket (%s): error %d" % [_endpoint, err])
		return

	_last_state = _peer.get_ready_state()


func disconnect_transport(reason: String = "Client disconnected") -> void:
	if _peer != null:
		var state := _peer.get_ready_state()
		if state == WebSocketPeer.STATE_OPEN or state == WebSocketPeer.STATE_CONNECTING:
			_peer.close(1000, reason)
		_peer = null
	if _was_open:
		_was_open = false
		disconnected.emit(reason)
	_last_state = WebSocketPeer.STATE_CLOSED


func send_intent(intent: Dictionary) -> bool:
	return _send_message(Protocol.msg_intent(intent))


func send_ping() -> bool:
	return _send_message(Protocol.msg_ping(Time.get_ticks_msec()))


func _send_message(message: Dictionary) -> bool:
	if not is_transport_connected():
		return false
	if _wire_format == WireFormat.MSGPACK:
		var bytes := MsgPack.encode(message)
		return _peer.send(bytes, WebSocketPeer.WRITE_MODE_BINARY) == OK
	var text := JSON.stringify(message)
	return _peer.send_text(text) == OK


func is_transport_connected() -> bool:
	return _peer != null and _peer.get_ready_state() == WebSocketPeer.STATE_OPEN


func get_transport_label() -> String:
	var fmt := "MsgPack" if _wire_format == WireFormat.MSGPACK else "JSON"
	return "WebSocket (%s)" % fmt


func _process(delta: float) -> void:
	if _peer == null:
		return

	_peer.poll()
	var state := _peer.get_ready_state()

	if state == WebSocketPeer.STATE_OPEN:
		if not _was_open:
			_was_open = true
			_send_hello_handshake()
			connected.emit(_endpoint)
		_ping_timer += delta
		if _ping_timer >= PING_INTERVAL_SECS:
			_ping_timer = 0.0
			send_ping()
		var socket := _peer
		while _peer == socket and socket.get_available_packet_count() > 0:
			var packet := socket.get_packet()
			_handle_packet(packet, socket.was_string_packet(), socket.get_available_packet_count())
	elif state == WebSocketPeer.STATE_CLOSED and _last_state != WebSocketPeer.STATE_CLOSED:
		var code := _peer.get_close_code()
		var close_reason := _peer.get_close_reason()
		_peer = null
		if _was_open:
			_was_open = false
			var msg := "Closed (%d)" % code if close_reason.is_empty() else "Closed (%d): %s" % [code, close_reason]
			disconnected.emit(msg)
		else:
			connection_error.emit("Could not connect to %s (code %d)" % [_endpoint, code])

	_last_state = state


func _send_hello_handshake() -> void:
	var display_name := str(_hello_options.get("display_name", "Vanguard")).strip_edges()
	if display_name.is_empty():
		display_name = "Vanguard"
	var class_id := str(_hello_options.get("class_id", "spartan_warlord")).strip_edges()
	if class_id.is_empty():
		class_id = "spartan_warlord"
	var level := maxi(1, int(_hello_options.get("level", 1)))
	var room_id := str(_hello_options.get("room_id", ""))
	var join_token := str(_hello_options.get("join_token", ""))
	_send_message(Protocol.msg_hello(display_name, class_id, level, room_id, join_token))


func _handle_packet(packet: PackedByteArray, is_text: bool, pending: int) -> void:
	var payload: Variant = null
	if is_text:
		var text := packet.get_string_from_utf8()
		var parsed: Variant = JSON.parse_string(text)
		if parsed == null:
			push_warning("WebSocketTransport: invalid JSON frame received")
			return
		payload = parsed
	else:
		var res := MsgPack.decode(packet)
		if not res.ok:
			var fallback: Variant = JSON.parse_string(packet.get_string_from_utf8())
			if fallback == null:
				push_warning("WebSocketTransport: invalid binary frame (%s)" % res.error)
				return
			payload = fallback
		else:
			payload = res.value

	# Every snapshot is a complete state. During a backlog, skip stale motion
	# samples only. Events, lifecycle messages and zone changes stay in order.
	if pending >= RENDER_PACKETS and payload is Dictionary and payload.get("msg") == "snapshot":
		var events: Variant = payload.get("events")
		if events is Array and events.is_empty():
			return
	var msg := Protocol.parse_server_payload(payload)
	match msg.kind:
		Protocol.ParsedServerMessage.Kind.WELCOME:
			welcome_received.emit(msg.data)
		Protocol.ParsedServerMessage.Kind.ENTITY_SPAWNED:
			entity_spawned.emit(msg.data)
		Protocol.ParsedServerMessage.Kind.ENTITY_DESPAWNED:
			entity_despawned.emit(int(msg.data.get("entity_id", 0)))
		Protocol.ParsedServerMessage.Kind.SNAPSHOT:
			snapshot_received.emit(msg.data)
		Protocol.ParsedServerMessage.Kind.PONG:
			var sent_ms := int(msg.data.get("client_time_ms", 0))
			var rtt := maxi(0, Time.get_ticks_msec() - sent_ms)
			pong_received.emit(rtt, int(msg.data.get("server_tick", 0)))
		Protocol.ParsedServerMessage.Kind.ERROR:
			server_error_received.emit(str(msg.data.get("code", "error")), str(msg.data.get("message", "")))
		_:
			push_warning("WebSocketTransport: %s" % msg.error)
