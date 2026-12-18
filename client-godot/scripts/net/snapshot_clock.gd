class_name SnapshotClock
extends RefCounted
## Maps server ticks onto the local clock so entities interpolate on the server's timeline.
##
## Stamping snapshots with their *arrival* time turns network jitter into motion: two snapshots
## landing in one frame play back as a jump, a late one as a freeze. Instead every snapshot is
## stamped with `tick / tick_rate`, and the render time trails the estimated current server time
## by one tick plus a margin that grows with the jitter actually observed.
##
## The offset (server time minus local time) follows the earliest arrivals at once and sinks
## slowly otherwise, so a route that gets slower, or a local clock that runs a little fast,
## is absorbed within seconds.

## Offset jumps larger than this are a new room or a reconnect, not jitter: start over.
const RESYNC_SECS := 1.0
## How fast (s per s) the offset sinks when no early snapshot props it up.
const OFFSET_SINK_PER_SEC := 0.002
const MIN_DELAY_SECS := 0.05
const MAX_DELAY_SECS := 0.3

var tick_secs: float = 1.0 / 30.0

var _offset: float = 0.0
var _jitter: float = 0.0
var _last_local: float = -1.0
var _synced: bool = false


func reset() -> void:
	_offset = 0.0
	_jitter = 0.0
	_last_local = -1.0
	_synced = false


func set_tick_rate(hz: float) -> void:
	if hz > 0.0:
		tick_secs = 1.0 / hz


func is_synced() -> bool:
	return _synced


## Server time (s) of `tick`.
func server_time_of(tick: int) -> float:
	return float(tick) * tick_secs


## Records that `tick` arrived at `local_now` (s) and returns its server time.
func observe(tick: int, local_now: float) -> float:
	var server_t := server_time_of(tick)
	var sample := server_t - local_now
	if not _synced or absf(sample - _offset) > RESYNC_SECS:
		_offset = sample
		_jitter = 0.0
		_synced = true
	else:
		if _last_local >= 0.0:
			_offset -= OFFSET_SINK_PER_SEC * maxf(0.0, local_now - _last_local)
		if sample > _offset:
			_offset = sample
		else:
			# Late arrivals raise the margin quickly and let it fall back slowly.
			var lag := _offset - sample
			_jitter = lerpf(_jitter, lag, 0.25 if lag > _jitter else 0.02)
	_last_local = local_now
	return server_t


## How far behind the newest server time entities are drawn (s).
func delay() -> float:
	return clampf(tick_secs * 1.5 + _jitter * 2.0, MIN_DELAY_SECS, MAX_DELAY_SECS)


## The server time to draw at `local_now` (s).
func render_time(local_now: float) -> float:
	return local_now + _offset - delay()


static func local_now() -> float:
	return Time.get_ticks_usec() * 0.000001
