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

### The Ashen Road

Open the [map guide](https://blackroad.brokenbutfine.xyz/maps/ashen-road) and choose **Play solo**. Select a hero and a starting level from 1 to 12. Each run starts beside the waypoint in a fresh room. Press **I** for inventory and stat points. Travel keeps the same hero, gear and discoveries. Leaving the run or changing heroes discards them. Saved characters can accept the five quests through the desktop client.

The default Layer 2 guest session on `/ws` starts at the [Ashen Road crossroads](../assets/terrain/ashen_road/README.md). **M** opens the map. Click a spot to walk there, or use **S** to stop. Follow the central paving down the 160 × 160 m valley for the Mossback Golem. Fourteen camps occupy the side trails. Try the two western camps nearest the waypoint first. Six of the outlying and eastern camps include an elite.

### Sanctuary Outpost

[Start in town](https://blackroad.brokenbutfine.xyz/maps/sanctuary-outpost/play) or press **T** on the road to walk to the waypoint and choose Sanctuary. **Local Mock** also starts in town. Open **M** and click a numbered stop or its name to walk there. Press **F** beside the training yard to start attacking the dummy. Use the same key at a counter to open that service for a saved hero or read about it as a guest. **T** brings you back to the blue crystal by Lantern Market.

### Hero animation previews

In [Heroes](https://blackroad.brokenbutfine.xyz/heroes), choose **Animations** on a hero or evolution, or play the selected skill from its card. The [clip index](../assets/characters/ANIMATIONS.md) has a direct link for every movement, weapon action, skill and reaction. Choose **Playground · 44°** to inspect a move from above, pause at its marked cue and switch forms with **V**. See the [viewer controls and build steps](../assets/characters/README.md#hero-animation-previews).

Toggle **VFX** in the gallery to compare the source motion with [shared skill art](../assets/vfx/README.md), trails and projectile flight. The [Archer’s shot](https://blackroad.brokenbutfine.xyz/heroes?class=archer&animation=Attack_Cast) shows her release and next arrow. Use the playground for the actual flight distance, moving target and damage. [Shadow Dance](https://blackroad.brokenbutfine.xyz/heroes?class=assassin&animation=Shadow_Dance) shows the complete gesture in the viewer. In combat the purple burst can activate while an already confirmed dagger attack finishes.

### Combat playground

Open the [playground](https://blackroad.brokenbutfine.xyz/playground) in a desktop browser with WebGL 2, or select **Try in playground** on a hero in the [gallery](https://blackroad.brokenbutfine.xyz/heroes). The **Heroes** button takes you back to the current class. The desktop client has a **Playground** button in the sandbox bar. Each session uses a temporary hero and the real game server. Leaving discards the session. Your account, inventory and campaigns stay untouched.

- **Targets** gives you three dummies for single-target, line and area attacks. **Allies** puts a target dummy beside two wounded, debuffed allies and one fallen ally. The [Cleric](https://blackroad.brokenbutfine.xyz/playground?class=cleric) starts here.
- **Boss fight** starts the Mossback Golem at solo strength. Select a phase to repeat its mechanics. Normal costs and cooldowns apply by default. **Death guard** keeps the hero at a minimum of 1 HP. Select **Reset** after defeat or victory.
- Choose any class and level from 1 through 100. Click a skill to use the selection, or aim with the cursor and cast with **Q W E R**. Right-click to move or attack, left-click to select, **S** to stop and scroll to zoom.
- Choose **Hero** or **Evolution** in the upper left, or press **V** to swap appearance mid-action. The choice carries over to other classes and restarts in this session. It leaves skills, health, progression and hitboxes unchanged. Press **C** and scroll closer to compare models with the HUD hidden. **V** still works in this view.
- **Rings** next to **VFX**, or **Shift+C**, toggles the circles under heroes and targets, including hover highlights and both Shadow Dance ground rings. The purple tint and particles stay visible with **VFX** on. Health bars, targeting and boss warnings stay active. The choice lasts through resets, form swaps and hero changes in this session.
- **F** restarts the current setup. **H** restores health and resources and clears cooldowns. **Free casts** removes resource costs and cooldowns while keeping cast times, aiming and movement. **VFX** toggles spell effects while preserving boss warning circles. **C** hides or restores the HUD and overhead markers for a clean view. **Escape** also restores the HUD with your previous ring setting.
- In the [Spartan playground](https://blackroad.brokenbutfine.xyz/playground?class=spartan), scroll closer and press **C** to inspect the [rigged bronze warrior](../assets/concepts/spartan_warlord/README.md#playable-rig). Press **A** and click a dummy to watch three consecutive hits. He drives forward, pivots into a rising cut and finishes overhead. Press **V** during the combo to carry the next attack into the other form. Click the ground with **A** armed to attack-move. Press **W** to draw back, step through and cleave the cone with Phalanx Strike. Try **Q** for a shield strike or **E** while running to see how the legs keep their stride through War Cry.
- In the [Assassin playground](https://blackroad.brokenbutfine.xyz/playground?class=assassin), the Jackal and Prince follow the [approved reference](../assets/concepts/assassin/README.md#approved-basic-attack-reference) with a right lunge, a short left diagonal and a right overhead. **W** is Eviscerate. Press **R** during a wind-up to see the buff activate while the current dagger lands. Both Spartans have a shorter sword recovery available for testing.
- The [Archer](https://blackroad.brokenbutfine.xyz/playground?class=archer) brings up her next arrow as the first one sticks in the target. **V** preserves the attack sequence, the active weapon trail and any shot already in flight.
- Damage and healing numbers, hit reactions and the practice meter follow the contact pose. Ranged basic attacks launch at the release pose and show damage on arrival, even with **VFX** off. Damage-over-time ticks appear immediately.
- Clicks pass through defeated enemies to a living target or the ground. This works even while the finishing blow is playing. Fallen allies remain selectable for **Rebirth**.
- The visible boss scale and click capsule are increased by 16%. The simulation keeps its usual reach and damage rules.

For a [Cleric drill](../assets/concepts/cleric/README.md#playable-forms), select **Allies** and turn off **Free casts** to check mana and cooldowns. Aim **Q · Dawn Sanctuary** between the wounded heroes, the dummy and yourself. The 5 m radius pulses once. Watch for gold hits and mint healing at the same instant. Cast **E · Purifying Light** on the marked dummy to get the mana back. Use **W · Holy Mend** on one living ally to heal and cleanse, then **R · Rebirth** on the fallen ally. Switch forms with **V** while casting. For a [level 1 solo run](https://blackroad.brokenbutfine.xyz/maps/ashen-road/play?class=cleric&level=1), keep basic attacks going between **Q** and **E**. **W** can heal you when you have no friendly target.

For a [combo review](../assets/characters/README.md#basic-attacks-at-different-speeds), start at level 10 on **Target I**. Watch the first hit, press **S** during recovery and move away. Reset with **F** and repeat through hit two, then through the next opener. Compare the [Spartan's rising cut](../assets/concepts/spartan_warlord/README.md#sword-combo-review) with **VFX** off and on. For Jackal, compare the rhythm before, during and after **R** (Shadow Dance). Keep the HUD visible for the first pass to match damage to contact. Use **C** for the second pass to judge the silhouette.

For a local game server, prepare the baked UI data and start a practice session. Pass a gallery slug or a class ID after `--class=`.

```bash
python3 scripts/bake-client-data.py
godot --headless --path client-godot --import
godot --path client-godot -- --playground --class=mage --ws=ws://127.0.0.1:8100/ws
```

### Standalone (Offline Local 30 Hz Mock)
Launching `godot --path client-godot scenes/main.tscn` without `--ws=` or `BLACK_ROAD_WS_URL` starts in **Local Mock** mode (isolated behind `GameTransport`) so click-to-move, interpolation, target dummies, and floating damage numbers work immediately even without a running server.

### Character Showcase (rigged heroes)
Hero models live in `assets/models/characters/rig_<class_id>.glb` with a paired `rig_<class_id>_evolution.glb` for each class (built by the [Blender kit](../assets/characters/README.md)). `WorldEntity` loads the entity's `visual_rig_id` through `CharacterRig` and plays movement, attacks, hits, skills and death from server state. A missing model uses the primitive silhouette. Rigs can include `Attack_Thrust`, `Attack_Rising` and `Attack_Offhand` alongside `Attack_Slash`. The armature's `blade_trails` metadata selects a blade per clip and `run_under_actions` keeps the stride moving under an action.

```bash
# V switches forms, Space pauses, ←/→ steps clips, 1–9 and 0 jump, minus shows the offhand attack, R rotates.
godot --path client-godot res://scenes/tools/character_showcase.tscn
# Capture all six evolutions at each step. Omit --evolution for the base forms.
godot --path client-godot res://scenes/tools/character_showcase.tscn -- --evolution --shots=/abs/out/dir
```
After rebuilding a `.glb`, run `godot --headless --path client-godot --import` (or open the editor) so Godot reimports it.

### Downloadable Builds (served at `https://blackroad.brokenbutfine.xyz/downloads/`)
```bash
scripts/export-playground.sh # -> dist/playground/arena.html and game assets
scripts/export-windows.sh   # -> dist/BlackRoadRPG-windows-x86_64.zip
scripts/export-linux.sh     # -> dist/BlackRoadRPG-linux-x86_64.tar.gz
```
- `dist/` is mounted read-only into the `app` container, so a re-export is live immediately (no rebuild). `/downloads` is sent with `Cache-Control: no-cache` so Cloudflare never serves a stale build; still bump `CLIENT_BUILD` in `crates/control-plane/resources/js/pages/Welcome.tsx` when you want to bust old browser/edge copies.
- Exported builds (`OS.has_feature("template")`) connect to `wss://blackroad.brokenbutfine.xyz/ws` by default; pass `-- --mock` for the offline sandbox or `-- --ws=<url>` for another server.
- Needs Godot 4.7.2 export templates for the intended platforms (single-threaded Web, Windows x86_64 or Linux x86_64) in `~/.local/share/godot/export_templates/4.7.2.stable/`.

### Run Headless Verification Suite
```bash
# Offline unit + scene integration tests
godot --headless --path client-godot --script res://tests/run_tests.gd

# End-to-end live integration test against a running `crates/game-server` (tests BOTH JSON & MsgPack!)
BLACK_ROAD_LIVE_WS=ws://127.0.0.1:8100/ws godot --headless --path client-godot --script res://tests/run_tests.gd
```

For a complete exercise of the practice HUD, use the baked assets and a running game server. The test runs each hero’s four skills, switches VFX, tries the boss phase buttons and verifies resets. The runner defaults to JSON. Append `--format=msgpack` for a second run. The test selects the requested format in the HUD before joining, then verifies the active transport. The server’s `Client joined room` log should report `wire_format=Json` and `wire_format=MessagePack` respectively.

```bash
godot --headless --path client-godot --script res://tests/e2e_playground.gd -- --playground --ws=ws://127.0.0.1:8100/ws
```

The [map run test](tests/e2e_map_run.gd) checks the selected hero and hotbar, the camps, the town map, market and training yard, the trip to the Cinderwood and back, the boss warning and an attack. Bake the catalog first and run it against a test server. Append `--format=msgpack` for binary transport.

```bash
python3 scripts/bake-client-data.py
godot --headless --path client-godot --script res://tests/e2e_map_run.gd -- --map=ashen-road --class=archer --level=9 --ws=ws://127.0.0.1:8100/ws
```

## Controls

| Input | Action |
| :--- | :--- |
| **Right-Click Ground** (or hold) | Emit `ClientIntent::MoveTo` |
| **Right-click an enemy or dummy** | Select it and issue `ClientIntent::AttackEntity` |
| **A + left-click** | Attack the enemy under the cursor or attack-move to the ground point |
| **`M`** | Toggle the map. Click a destination or service to walk there |
| **`F`** | Use the nearby town counter or practice dummy |
| **`T`** | Walk to the waypoint and choose a destination |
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
  - `welcome` supplies `zone_name`, `half_extent` (metres from the centre to an edge), `obstacles` and `sites`. On a burst of packets, the client skips only older movement snapshots without events, keeping the latest interpolation window.
- **Coordinate Convention:** `rpg_core::protocol::Vec2 { x, z }` maps directly to Godot `Vector3(x, 0.0, z)` with `facing_radians = atan2(dx, dz)` (`0.0 = +Z`, `+PI/2 = +X`).
