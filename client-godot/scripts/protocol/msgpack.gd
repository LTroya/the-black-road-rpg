class_name MsgPack
extends RefCounted
## Pure-GDScript MessagePack encoder and decoder (zero native plugins).
## Allows WebSocketTransport to speak binary MessagePack seamlessly with
## Rust `rmp-serde` (named/map format) alongside JSON text frames.


class DecodeResult:
	var ok: bool = false
	var value: Variant = null
	var error: String = ""
	var bytes_read: int = 0

	static func success(val: Variant, count: int) -> DecodeResult:
		var r := DecodeResult.new()
		r.ok = true
		r.value = val
		r.bytes_read = count
		return r

	static func failure(msg: String) -> DecodeResult:
		var r := DecodeResult.new()
		r.ok = false
		r.error = msg
		return r


static func encode(value: Variant) -> PackedByteArray:
	var buf := StreamPeerBuffer.new()
	buf.big_endian = true
	_encode_value(buf, value)
	return buf.data_array


static func decode(bytes: PackedByteArray) -> DecodeResult:
	if bytes.is_empty():
		return DecodeResult.failure("Empty MessagePack buffer")
	var buf := StreamPeerBuffer.new()
	buf.big_endian = true
	buf.data_array = bytes
	var res := _decode_value(buf)
	if not res.ok:
		return res
	res.bytes_read = buf.get_position()
	return res


static func _encode_value(buf: StreamPeerBuffer, value: Variant) -> void:
	match typeof(value):
		TYPE_NIL:
			buf.put_u8(0xc0)
		TYPE_BOOL:
			buf.put_u8(0xc3 if value else 0xc2)
		TYPE_INT:
			_encode_int(buf, int(value))
		TYPE_FLOAT:
			buf.put_u8(0xcb)
			buf.put_double(float(value))
		TYPE_STRING:
			_encode_string(buf, String(value))
		TYPE_PACKED_BYTE_ARRAY:
			_encode_bin(buf, value as PackedByteArray)
		TYPE_ARRAY:
			var arr: Array = value
			_encode_array_header(buf, arr.size())
			for item in arr:
				_encode_value(buf, item)
		TYPE_DICTIONARY:
			var dict: Dictionary = value
			_encode_map_header(buf, dict.size())
			for key in dict.keys():
				_encode_value(buf, key)
				_encode_value(buf, dict[key])
		_:
			_encode_string(buf, str(value))


static func _encode_int(buf: StreamPeerBuffer, v: int) -> void:
	if v >= 0:
		if v <= 0x7f:
			buf.put_u8(v)
		elif v <= 0xff:
			buf.put_u8(0xcc)
			buf.put_u8(v)
		elif v <= 0xffff:
			buf.put_u8(0xcd)
			buf.put_u16(v)
		elif v <= 0xffffffff:
			buf.put_u8(0xce)
			buf.put_u32(v)
		else:
			buf.put_u8(0xcf)
			buf.put_u64(v)
	else:
		if v >= -32:
			buf.put_u8(v & 0xff)
		elif v >= -128:
			buf.put_u8(0xd0)
			buf.put_8(v)
		elif v >= -32768:
			buf.put_u8(0xd1)
			buf.put_16(v)
		elif v >= -2147483648:
			buf.put_u8(0xd2)
			buf.put_32(v)
		else:
			buf.put_u8(0xd3)
			buf.put_64(v)


static func _encode_string(buf: StreamPeerBuffer, s: String) -> void:
	var utf8 := s.to_utf8_buffer()
	var n := utf8.size()
	if n <= 31:
		buf.put_u8(0xa0 | n)
	elif n <= 0xff:
		buf.put_u8(0xd9)
		buf.put_u8(n)
	elif n <= 0xffff:
		buf.put_u8(0xda)
		buf.put_u16(n)
	else:
		buf.put_u8(0xdb)
		buf.put_u32(n)
	if n > 0:
		buf.put_data(utf8)


static func _encode_bin(buf: StreamPeerBuffer, data: PackedByteArray) -> void:
	var n := data.size()
	if n <= 0xff:
		buf.put_u8(0xc4)
		buf.put_u8(n)
	elif n <= 0xffff:
		buf.put_u8(0xc5)
		buf.put_u16(n)
	else:
		buf.put_u8(0xc6)
		buf.put_u32(n)
	if n > 0:
		buf.put_data(data)


static func _encode_array_header(buf: StreamPeerBuffer, n: int) -> void:
	if n <= 15:
		buf.put_u8(0x90 | n)
	elif n <= 0xffff:
		buf.put_u8(0xdc)
		buf.put_u16(n)
	else:
		buf.put_u8(0xdd)
		buf.put_u32(n)


static func _encode_map_header(buf: StreamPeerBuffer, n: int) -> void:
	if n <= 15:
		buf.put_u8(0x80 | n)
	elif n <= 0xffff:
		buf.put_u8(0xde)
		buf.put_u16(n)
	else:
		buf.put_u8(0xdf)
		buf.put_u32(n)


static func _remaining(buf: StreamPeerBuffer) -> int:
	return buf.get_size() - buf.get_position()


static func _decode_value(buf: StreamPeerBuffer) -> DecodeResult:
	if _remaining(buf) < 1:
		return DecodeResult.failure("Unexpected EOF reading tag")
	var tag := buf.get_u8()

	# Positive fixint (0x00..0x7f)
	if tag <= 0x7f:
		return DecodeResult.success(tag, 0)
	# Fixmap (0x80..0x8f)
	if tag >= 0x80 and tag <= 0x8f:
		return _decode_map(buf, tag & 0x0f)
	# Fixarray (0x90..0x9f)
	if tag >= 0x90 and tag <= 0x9f:
		return _decode_array(buf, tag & 0x0f)
	# Fixstr (0xa0..0xbf)
	if tag >= 0xa0 and tag <= 0xbf:
		return _decode_string(buf, tag & 0x1f)
	# Negative fixint (0xe0..0xff)
	if tag >= 0xe0:
		return DecodeResult.success(tag - 256, 0)

	match tag:
		0xc0:
			return DecodeResult.success(null, 0)
		0xc2:
			return DecodeResult.success(false, 0)
		0xc3:
			return DecodeResult.success(true, 0)
		0xc4:
			if _remaining(buf) < 1:
				return DecodeResult.failure("Unexpected EOF in bin8")
			return _decode_bin(buf, buf.get_u8())
		0xc5:
			if _remaining(buf) < 2:
				return DecodeResult.failure("Unexpected EOF in bin16")
			return _decode_bin(buf, buf.get_u16())
		0xc6:
			if _remaining(buf) < 4:
				return DecodeResult.failure("Unexpected EOF in bin32")
			return _decode_bin(buf, buf.get_u32())
		0xca:
			if _remaining(buf) < 4:
				return DecodeResult.failure("Unexpected EOF in float32")
			return DecodeResult.success(buf.get_float(), 0)
		0xcb:
			if _remaining(buf) < 8:
				return DecodeResult.failure("Unexpected EOF in float64")
			return DecodeResult.success(buf.get_double(), 0)
		0xcc:
			if _remaining(buf) < 1:
				return DecodeResult.failure("Unexpected EOF in uint8")
			return DecodeResult.success(buf.get_u8(), 0)
		0xcd:
			if _remaining(buf) < 2:
				return DecodeResult.failure("Unexpected EOF in uint16")
			return DecodeResult.success(buf.get_u16(), 0)
		0xce:
			if _remaining(buf) < 4:
				return DecodeResult.failure("Unexpected EOF in uint32")
			return DecodeResult.success(buf.get_u32(), 0)
		0xcf:
			if _remaining(buf) < 8:
				return DecodeResult.failure("Unexpected EOF in uint64")
			return DecodeResult.success(buf.get_u64(), 0)
		0xd0:
			if _remaining(buf) < 1:
				return DecodeResult.failure("Unexpected EOF in int8")
			return DecodeResult.success(buf.get_8(), 0)
		0xd1:
			if _remaining(buf) < 2:
				return DecodeResult.failure("Unexpected EOF in int16")
			return DecodeResult.success(buf.get_16(), 0)
		0xd2:
			if _remaining(buf) < 4:
				return DecodeResult.failure("Unexpected EOF in int32")
			return DecodeResult.success(buf.get_32(), 0)
		0xd3:
			if _remaining(buf) < 8:
				return DecodeResult.failure("Unexpected EOF in int64")
			return DecodeResult.success(buf.get_64(), 0)
		0xd9:
			if _remaining(buf) < 1:
				return DecodeResult.failure("Unexpected EOF in str8")
			return _decode_string(buf, buf.get_u8())
		0xda:
			if _remaining(buf) < 2:
				return DecodeResult.failure("Unexpected EOF in str16")
			return _decode_string(buf, buf.get_u16())
		0xdb:
			if _remaining(buf) < 4:
				return DecodeResult.failure("Unexpected EOF in str32")
			return _decode_string(buf, buf.get_u32())
		0xdc:
			if _remaining(buf) < 2:
				return DecodeResult.failure("Unexpected EOF in array16")
			return _decode_array(buf, buf.get_u16())
		0xdd:
			if _remaining(buf) < 4:
				return DecodeResult.failure("Unexpected EOF in array32")
			return _decode_array(buf, buf.get_u32())
		0xde:
			if _remaining(buf) < 2:
				return DecodeResult.failure("Unexpected EOF in map16")
			return _decode_map(buf, buf.get_u16())
		0xdf:
			if _remaining(buf) < 4:
				return DecodeResult.failure("Unexpected EOF in map32")
			return _decode_map(buf, buf.get_u32())
		_:
			return DecodeResult.failure("Unsupported MessagePack tag: 0x%02x" % tag)


static func _decode_string(buf: StreamPeerBuffer, length: int) -> DecodeResult:
	if _remaining(buf) < length:
		return DecodeResult.failure("Unexpected EOF reading string of length %d" % length)
	if length == 0:
		return DecodeResult.success("", 0)
	var data := buf.get_data(length)
	if data[0] != OK:
		return DecodeResult.failure("Failed to read string bytes")
	var raw: PackedByteArray = data[1]
	return DecodeResult.success(raw.get_string_from_utf8(), 0)


static func _decode_bin(buf: StreamPeerBuffer, length: int) -> DecodeResult:
	if _remaining(buf) < length:
		return DecodeResult.failure("Unexpected EOF reading bin of length %d" % length)
	if length == 0:
		return DecodeResult.success(PackedByteArray(), 0)
	var data := buf.get_data(length)
	if data[0] != OK:
		return DecodeResult.failure("Failed to read bin bytes")
	return DecodeResult.success(data[1], 0)


static func _decode_array(buf: StreamPeerBuffer, count: int) -> DecodeResult:
	var arr: Array = []
	arr.resize(count)
	for i in range(count):
		var item := _decode_value(buf)
		if not item.ok:
			return item
		arr[i] = item.value
	return DecodeResult.success(arr, 0)


static func _decode_map(buf: StreamPeerBuffer, count: int) -> DecodeResult:
	var dict := {}
	for _i in range(count):
		var key_res := _decode_value(buf)
		if not key_res.ok:
			return key_res
		var val_res := _decode_value(buf)
		if not val_res.ok:
			return val_res
		dict[key_res.value] = val_res.value
	return DecodeResult.success(dict, 0)
