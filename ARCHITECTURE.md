# Black Road RPG — System Architecture

> Living architecture document. Keep this file updated as layers, crates, schemas, and milestones evolve.

## 1. Vision & Core Pillars

A standalone, server-authoritative co-op RPG inspired by *Warcraft III: The Black Road (TBR)*:
- **Locked 1–8 Player Sessions:** Classic WC3 Battle.net lobby flow—create lobby, join, ready up, start, and lock (no late joiners, reconnect allowed for existing session players).
- **Server-Authoritative Persistence:** PostgreSQL is the single source of truth. No client-editable `-save`/`-load` codes, zero item duping.
- **Data-Driven Hybrid IP:** Classes, abilities, statuses, items, sets, recipes, zones, and bosses live in `data/*.toml`. Prototype privately with TBR mechanics/reference names, with zero code changes needed to re-skin into original mythological IP later.
- **Modern MOBA / WC3 Controls & Stylized Low-Poly 3D:** Click-to-move, `Q W E R` + `D` skills with internal class synergies, isometric 3D client cross-exported to Linux, Windows, and macOS.

---

## 2. Repository & Crate Layout

```text
/home/ltroya/Servers/black-road-rpg/
├── Cargo.toml                 # Shared Rust workspace
├── Dockerfile                 # Multi-stage build (Vite + Laravel Rust control-plane)
├── docker-compose.yml         # Traefik-routed control-plane + PostgreSQL 17 (internal)
├── AGENTS.md                  # Workspace rules for delegated agent threads
├── ARCHITECTURE.md            # This document
├── data/                      # Data-driven RPG catalogs (TOML)
│   ├── classes.toml           # 4-Class Holy Trinity Core
│   ├── abilities.toml         # Skills, status effects, combo synergies
│   ├── items.toml             # Materials, summoning stones, stat-gated gear
│   ├── sets.toml              # Multi-piece Set Bonuses (2pc/4pc/6pc)
│   ├── recipes.toml           # Profession recipes (e.g., 6-mat weapons)
│   ├── monsters.toml          # Monster stat blocks, ranks (normal/elite/boss), boss skills
│   └── zones.toml             # Interconnected Zones + Waypoints + Titans + monster spawn camps
├── db/                        # Initial SQL blueprint (migrated into control-plane)
│   └── 001_initial_schema.sql
├── crates/
│   ├── rpg-core/              # [DONE] Shared schemas, formulas, protocol, TOML registry
│   ├── control-plane/         # [LIVE] Layer 1 — Laravel Rust (https://blackroad.brokenbutfine.xyz)
│   └── game-server/           # [M1 DONE] Layer 2 — Pure Rust 30 Hz authoritative sim + WS
└── client-godot/              # [M1 DONE] Layer 3 — Thin Godot 4 client (swappable)
```

---

## 3. The 3-Layer Architecture

```text
┌─────────────────────────────────────────────────────────────────────────┐
│ Layer 1: crates/control-plane (Laravel Rust: Tokio + Axum + Postgres)   │
│ Request-driven | Durable ACID state | Lobby & Economy Authority         │
└───────────────────────────────┬─────────────────────────────────────────┘
                                │ lifecycle boundaries only:
                                │ • Start match -> load 8 chars, issue join token
                                │ • Checkpoints / boss kills / exit -> save state
                                │ • Trades / Craft Commissions -> ACID Postgres tx
                                ▼
┌─────────────────────────────────────────────────────────────────────────┐
│ Layer 2: crates/game-server (Pure Rust + rpg-core)                      │
│ Tick-driven (20–30 Hz / 33ms loop) | In-RAM simulation | Zero DB I/O    │
└───────────────────────────────┬─────────────────────────────────────────┘
                                │ WebSockets + MessagePack (swappable to UDP/QUIC)
                                │ • Client -> Server: ClientIntent
                                │ • Server -> Client: ServerSnapshot (30 Hz)
                                ▼
┌─────────────────────────────────────────────────────────────────────────┐
│ Layer 3: client-godot (Thin 3D Client — swappable for Unity/Bevy)       │
│ 60–144 FPS interpolation | VFX, Animations, Audio, HUD | Zero RPG rules │
└─────────────────────────────────────────────────────────────────────────┘
```

### Shared Foundation: `crates/rpg-core`
Pure Rust library imported by **both** `control-plane` and `game-server` so there is never drift between API validation and live combat:
- Typed IDs (`ClassId`, `CharacterId`, `ItemInstanceId`, `CraftOrderId`, etc.)
- Deterministic stat pipeline (`compute_derived_stats`) and combat damage/mitigation resolution (`combat::resolve_damage`, `auto_attack_raw_damage`, `auto_attack_interval_secs`)
- Ability casting & status rules (`casting::ability_for_slot`, `class_hotbar`, `validate_cast_readiness`, range/cone/line geometry, `apply_status` stacking, shields via `absorb_damage`, `dispel_debuffs`, `synergy_condition_met`)
- Equipment requirement checks (`can_equip`), Personal Loot trade rules (`can_trade_to`), 2-profession cap (`validate_learn_profession`), and Craft Order validation (`validate_fulfill_craft_order`)
- Boss/Titan scaling curves (`BossEncounterDef::scaled_hp`)
- Monster rules (`monsters`): `MonsterDef` stat blocks → stat modifiers on the shared stat pipeline, threat from damage/heals, taunt threat, 110% target-switch rule (`pick_threat_target`), leash check, and spawn-camp layout
- Client-agnostic network protocol (`ClientMessage` / `ClientIntent`, `ServerMessage` / `ServerSnapshot`, `EntityDescriptor`)
- Boot-time `GameRegistry` TOML loader with cross-reference validation

---

## 4. Deep Dive: What `crates/control-plane` Owns (Layer 1 — Laravel Rust)

`crates/control-plane` is the **account, database, lobby, and economy backend** built with **Laravel Rust** (Tokio + Axum + PostgreSQL + Laravel Rust migrations in `database/migrations/`). It handles everything that must be **durable, secure, and ACID-transactional**, and **never** runs 30 Hz combat ticks:

1. **Accounts & Authentication**
   - Registration, login (throttled per email+IP), bcrypt password hashing, stateless SHA-256-hashed bearer tokens (`api_tokens` via `ApiTokenGuard`), web sessions, and short-lived HMAC-SHA256 signed **game-room join tokens** (`rpg_core::protocol::JoinTokenClaims`) for Layer 2.
   - Routes: `POST /api/auth/register`, `POST /api/auth/login`, `GET /api/auth/me`, `POST /api/auth/logout`.
2. **Database Migrations & Persistence**
   - Owns all PostgreSQL migrations via Laravel Rust (`laravel make:migration` / `laravel migrate`), compiled directly into the binary.
   - Manages `accounts`, `api_tokens`, `characters`, `character_professions`, `item_instances`, `lobbies`, `lobby_members`, `trade_ledger`, and `craft_orders`.
3. **Character & Inventory Management (Out-of-Combat)**
   - Create/list/view/delete characters (`GET/POST /api/characters`, `GET/DELETE /api/characters/{character}`), allocate STR/AGI/INT points (`POST /api/characters/{character}/stats`), town stat respecs (`DELETE /api/characters/{character}/stats`), validated via `rpg-core` inside `FOR UPDATE` transactions with cross-account 404 isolation (`CharacterPolicy`).
   - Paper-Doll equip/unequip validation (via `rpg-core`), Backpack ↔ Bank transfers, and learning professions (enforcing the **max 2 professions per character** rule in Rust inside a `SELECT ... FOR UPDATE` transaction—no hidden SQL triggers).
4. **Locked 8-Player Lobby Browser & Match Orchestration**
   - Create/list/view/join/ready-up/leave/close lobbies (`GET/POST /api/lobbies`, `GET/DELETE /api/lobbies/{lobby}`, `POST /api/lobbies/{lobby}/members`, `PATCH/DELETE /api/lobbies/{lobby}/members/{character}`) with configurable `max_players` (1–8), `classic_raid_mode`, `allow_duplicate_classes`, and `dynamic_scaling`.
   - On host **Start** (`POST /api/lobbies/{lobby}/start`): locks the lobby (`status = 'in_progress'`) and participating character rows in deterministic UUID order, validates readiness via `rpg-core`, sets `active_lobby_id` on every party character, assigns `game_server_addr`, and returns party snapshots + host join token.
   - Existing locked-session members can obtain or refresh signed join tokens for initial connect or reconnect via `POST /api/lobbies/{lobby}/join-tokens` (outsiders receive `403`; late joiners receive `409`).
   - Tracks `active_lobby_id` on characters so out-of-game API calls cannot race with live in-game inventory state.
5. **Atomic Economy: Direct Trades & Scam-Proof Craft Commissions**
   - **Direct Trade Commit:** Receives confirmed 2-player swap from Layer 2, locks item rows in deterministic UUID order (`FOR UPDATE`), checks `can_trade_to`, swaps ownership + gold in one Postgres transaction, and writes `trade_ledger`.
   - **Live Craft Commissions & Async Crafting Board (Work Orders):**
     - Moves requester's materials (e.g., all 6 mats—even Soulbound Titan Core Shards!) + optional gold tip into `container = 'escrow'`.
     - When a qualified crafter (e.g., Blacksmith ≥ Lvl 45) fulfills the order, one ACID transaction consumes the escrowed materials, pays the crafter + grants profession XP, and mints the finished weapon directly into the requester's inventory (`crafted_by_character_id = crafter`).
6. **Optional Web Portal (Future)**
   - Since Laravel Rust ships with Inertia support, `control-plane` can also serve a web Character Armory, Boss Kill Leaderboards, or Public Crafting Board with zero extra backend stack.

---

## 5. Deep Dive: What `crates/game-server` Owns (Layer 2 — Pure Rust)

- Fixed **30 Hz simulation loop** (`RoomSim` + per-room Tokio actor in `RoomManager`) per active 1–8 player lobby room, entirely in RAM with zero DB I/O.
- Axum HTTP + WebSocket server (`GET /health`, `GET /rooms`, `GET /ws`) with automatic dual-format framing: **JSON over WebSocket Text frames** (easy Godot prototyping / CLI debugging) and **MessagePack over WebSocket Binary frames** (compact 30 Hz production traffic).
- Verifies Layer 1 HMAC-SHA256 `JoinTokenClaims` on `ClientMessage::Hello` (`RPG_JOIN_TOKEN_SECRET`, optional `GAME_SERVER_REQUIRE_JOIN_TOKEN=true`), routing authenticated clients into their signed `lobby_id` room while keeping local sandbox prototyping frictionless.
- Milestone 1 sandbox room spawns a self-resetting `TrainingDummy`, enforces `LobbyConfig` player cap & class rules from `GameRegistry`, runs click-to-move (`MoveTo` / `Stop`), chase-and-auto-attack (`AttackEntity`) with `rpg-core` damage/crit/block mitigation and TBR level-scaled auto-attack resource return.
- *(Next)* Loads exported zone navmeshes (`data/zones.toml` → `.nav` files) for authoritative movement, collision, and pathfinding.
- Executes data-driven abilities (`sim/abilities.rs`): server-side target resolution (clicked entity → point → current target → nearest enemy), walk-into-range queuing, cast times interrupted (and refunded) by movement, cooldowns, damage/heal/chain-heal/shield/status/dispel/resurrect/dash/resource effects, and status synergies (Sundered, Chilled → Meteor shatter, Exposed → guaranteed crit, Sanctuary Mark → chain heal). Emits `AbilityCastStarted` / `AbilityResolved` (with `vfx_id`, origin, pos, radius, targets) / `CastInterrupted`, and per-player hotbar, cooldowns and cast progress in descriptors/snapshots.
- Monster AI (`sim/ai.rs`): spawns zone camps and the boss from `data/zones.toml` + `data/monsters.toml`, per-monster threat tables (damage × ability `threat_multiplier`, heals at 50%, War Cry taunt), proximity and social aggro, leash/evade back home at full HP, telegraphed boss skills (`BossTelegraph` → windup → radius damage + `AbilityResolved`), corpses + slot respawn timers, player death/respawn and out-of-combat regen. Boss HP rescales with player count while idle. `EntitySpawned` / `EntityDespawned` are broadcast before the snapshot that first contains them. The sandbox default zone is `ashen_road` (`GAME_SERVER_DEFAULT_ZONE`).
- *(Next)* Multi-phase Titan AI and Personal Loot rolls.
- *(Next)* Flushes character XP, gold, waypoints, and loot snapshots back to `control-plane` at checkpoints, boss kills, and disconnect/match end.
- Consumes uniform `ClientIntent` events so **optional AI Party Bots** can be plugged in later as a server-side controller with zero client or combat rewrites.

---

## 6. Locked-In Game Design Decisions

| Area | Decision |
| :--- | :--- |
| **Core v1 Roster** | 4-Class Holy Trinity: **Spartan Warlord** (Tank), **Cleric** (Healer), **Assassin** (Physical DPS), **Magician** (Magic DPS). Expand later via TOML data. |
| **Leveling & Skills** | Level 1–100 cap, manual STR/AGI/INT allocation (+ town respecs), `Q W E R` + `D` combo abilities, auto-upgrading milestone passives, level-scaled auto-attack resource return. |
| **Lobby Scaling** | Classic TBR boss mechanics + dynamic player-count scaling (1–8) + duplicate classes allowed by default, with a toggleable `classic_raid_mode`. |
| **Equipment** | Modern Paper-Doll (`Weapon`, `Offhand`, `Helm`, `Chest`, `Boots`, `Amulet`, `Ring1`, `Ring2`) + Backpack + Bank. Stat-gated (not hard class-locked) so hybrid builds work. |
| **Loot & Sets** | Personal Loot (boss drops tradeable with kill participants for 15 min) + TBR Set Bonuses (2pc/4pc/6pc procs). |
| **Professions** | Max **2 professions per character** (enforced in Rust), supporting live Craft Commissions and async Work Orders. |
| **World Layout** | **Interconnected Zones + Waypoints** (*Diablo 2 / PoE* style) for modular Godot scenes & small Rust navmeshes. |
| **Cross-Platform** | Godot 4 thin client cross-exported to **Linux, Windows, and macOS** (pure GDScript/C# + standard shaders + WebSockets to avoid native client plugin friction). |

---

## 7. Build Roadmap & Status

- [x] **Milestone 0 — Architecture & `rpg-core` Schemas:** Cargo workspace, typed domain models, TOML data catalogs, validation unit tests (`cargo test` passing).
- [x] **Milestone 1 — "Walking & Hitting a Dummy":**
  - [x] `crates/game-server`: 30 Hz fixed-tick room simulation (`RoomSim`), WebSocket server (`/ws` with JSON + MessagePack framing, `/health`, `/rooms`), click-to-move, chase & auto-attack vs. self-resetting training dummy, resource generation, and integration tests.
  - [x] `client-godot`: Thin Godot 4 stylized low-poly 3D client (`sanctuary_town.tscn`, click-to-move/attack/stop, 60–144 FPS snapshot interpolation, floating damage/crit/block numbers, isometric camera, dual JSON + pure-GDScript MessagePack WebSocket client, local 30 Hz mock sandbox, and headless E2E tests against `game-server`).
- [ ] **Milestone 2 — "First Boss Fight":**
  - [x] Ability/status/synergy execution engine in `game-server` (all 4 classes' active abilities from `data/abilities.toml`), with rules in `rpg_core::casting`.
  - [x] `client-godot`: rigged class heroes (`CharacterRig`), server-driven hotbar with cooldowns/cast bar, `vfx_id`-keyed ability effects (`AbilityVfx`) and status visuals.
  - [x] Threat/aggro, monster camps (Grovekin + Ashblight elite) and the Mossback Golem boss with a telegraphed Ground Slam in `ashen_road`; client `ashen_road.tscn`, rank-tinted nameplates, model-height overhead UI and telegraph-synced boss animation.
  - [ ] 1 multi-phase Titan (model + AI).
- [ ] **Milestone 3 — "The Loot & Save Loop":**
  - [x] `crates/control-plane`: Laravel Rust scaffold, PostgreSQL migrations (`accounts`, `api_tokens`, `characters`, `character_professions`, `item_instances`, `lobbies`, `lobby_members`, `trade_ledger`, `craft_orders`), stateless bearer auth, character CRUD + stat allocation/respec, locked 1–8 player lobby lifecycle, HMAC-signed Layer 2 join tokens, and HTTP feature tests.
  - [ ] Inventory / Paper-Doll gear API, professions (2-cap), Personal Loot checkpoint saves, ACID direct trades, and live Craft Commissions.
- [ ] **Milestone 4 — "The Road":** Connect Town → Ashen Road → Sunken Temple → Titan Sanctum with Waypoints, quests, async Crafting Board Work Orders, and additional TBR classes via TOML.
