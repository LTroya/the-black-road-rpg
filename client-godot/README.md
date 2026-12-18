# Black Road RPG — Layer 3 Thin Client (`client-godot`)

Stylized low-poly 3D Godot 4 thin client for **Black Road RPG** (Milestone 1: *"Walking & Hitting a Dummy"*).

## Architectural Contract (Layer 3)

- **Zero authoritative RPG rules on the client:** All gameplay/UI scripts emit `ClientMessage` (`Hello`, `Intent`, `Ping`) and render interpolated `ServerMessage`s (`Welcome`, `EntitySpawned`, `EntityDespawned`, `Snapshot`, `Pong`, `Error`) from Layer 2 (`crates/game-server`).
- **Pure GDScript + Built-in Shaders & WebSockets:** No GDExtension or native client plugins, keeping Linux, Windows, and macOS cross-exports frictionless.
- **Dual Wire Format Support:** Negotiates JSON (WebSocket Text frames) or named MessagePack (WebSocket Binary frames via `scripts/protocol/msgpack.gd`) on `Hello`, matching `crates/game-server/src/codec.rs` verbatim.

## Running the Client

### With Layer 2 (`crates/game-server`)
1. Start the 30 Hz Rust game server (defaults to `127.0.0.1:8100`):
   ```bash
   mise exec -- cargo run -p game-server
   ```
2. Launch `client-godot`:
   ```bash
   # Auto-connect over JSON (or pass --format=msgpack for binary MessagePack):
   godot --path client-godot scenes/main.tscn -- --ws=ws://127.0.0.1:8100/ws
   # or via environment variable:
   BLACK_ROAD_WS_URL=ws://127.0.0.1:8100/ws godot --path client-godot scenes/main.tscn
   ```
   Or open in the Godot 4 Editor (`godot --path client-godot`), press Play, pick your Hero Name / Class / Format (`JSON` or `MsgPack`) in the top bar, and click **Connect WS**.

### Standalone (Offline Local 30 Hz Mock)
Launching `godot --path client-godot scenes/main.tscn` without `--ws=` or `BLACK_ROAD_WS_URL` starts in **Local Mock** mode (isolated behind `GameTransport`) so click-to-move, interpolation, target dummies, and floating damage numbers work immediately even without a running server.

### Character Showcase (rigged heroes)
Hero models live in `assets/models/characters/rig_<class_id>.glb` (built by `assets/characters/_kit`, see `assets/characters/README.md`). `WorldEntity` loads the rig named by the entity's `visual_rig_id` through `CharacterRig` and picks Idle/Run/Attack_Slash/Hit/Death/signature clips from server state; without a `.glb` it falls back to the primitive silhouette.

```bash
# All heroes side by side cycling every clip (Space pause, ←/→ clip, 1-9 jump, R turntable)
godot --path client-godot res://scenes/tools/character_showcase.tscn
# Save one PNG per clip and quit
godot --path client-godot res://scenes/tools/character_showcase.tscn -- --shots=/abs/out/dir
```
After rebuilding a `.glb`, run `godot --headless --path client-godot --import` (or open the editor) so Godot reimports it.

### Downloadable Builds (served at `https://blackroad.brokenbutfine.xyz/downloads/`)
```bash
scripts/export-windows.sh   # -> dist/BlackRoadRPG-windows-x86_64.zip
scripts/export-linux.sh     # -> dist/BlackRoadRPG-linux-x86_64.tar.gz
```
- `dist/` is mounted read-only into the `app` container, so a re-export is live immediately (no rebuild). `/downloads` is sent with `Cache-Control: no-cache` so Cloudflare never serves a stale build; still bump `CLIENT_BUILD` in `crates/control-plane/resources/js/pages/Welcome.tsx` when you want to bust old browser/edge copies.
- Exported builds (`OS.has_feature("template")`) connect to `wss://blackroad.brokenbutfine.xyz/ws` by default; pass `-- --mock` for the offline sandbox or `-- --ws=<url>` for another server.
- Needs Godot 4.7.2 export templates for Windows and Linux x86_64 in `~/.local/share/godot/export_templates/4.7.2.stable/`.

### Run Headless Verification Suite
```bash
# Offline unit + scene integration tests
godot --headless --path client-godot --script res://tests/run_tests.gd

# End-to-end live integration test against a running `crates/game-server` (tests BOTH JSON & MsgPack!)
BLACK_ROAD_LIVE_WS=ws://127.0.0.1:8100/ws godot --headless --path client-godot --script res://tests/run_tests.gd
```

## Controls

| Input | Action |
| :--- | :--- |
| **Right-Click Ground** (or hold) | Emit `ClientIntent::MoveTo` |
| **Right-Click Entity** | Select target & emit `ClientIntent::AttackEntity` |
| **`S`** | Emit `ClientIntent::Stop` |
| **Left-Click Entity** | Select target & inspect Target Frame |
| **`Q` `W` `E` `R` `D`** | Emit `ClientIntent::CastAbility` (`HotkeySlot`) |
| **`Space`** | Center camera on local hero |
| **`Y`** | Toggle isometric camera follow lock |
| **Middle-Mouse Drag** | Pan camera freely (unlocks follow) |
| **Mouse Wheel** | Zoom isometric camera in / out |

## Wire Protocol (`crates/rpg-core/src/protocol.rs`)

- **Client → Server (`ClientMessage`, `#[serde(tag = "msg", rename_all = "snake_case")]`):**
  - `{"msg": "hello", "display_name": "Vanguard", "class_id": "spartan_warlord", "level": 1}`
  - `{"msg": "intent", "intent": {"type": "move_to", "pos": {"x": 4.2, "z": -1.5}}}`
  - `{"msg": "intent", "intent": {"type": "attack_entity", "target": 1}}`
  - `{"msg": "intent", "intent": {"type": "stop"}}`
  - `{"msg": "ping", "client_time_ms": 12345}`
- **Server → Client (`ServerMessage`, `#[serde(tag = "msg", rename_all = "snake_case")]`):**
  - `welcome`, `entity_spawned`, `entity_despawned`, `snapshot` (flattened `ServerSnapshot`), `pong`, `error`.
- **Coordinate Convention:** `rpg_core::protocol::Vec2 { x, z }` maps directly to Godot `Vector3(x, 0.0, z)` with `facing_radians = atan2(dx, dz)` (`0.0 = +Z`, `+PI/2 = +X`).
