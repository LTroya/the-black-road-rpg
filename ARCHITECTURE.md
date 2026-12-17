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
│   └── zones.toml             # Interconnected Zones + Waypoints + Titans
├── db/                        # Initial SQL blueprint (migrated into control-plane)
│   └── 001_initial_schema.sql
├── crates/
│   ├── rpg-core/              # [DONE] Shared schemas, formulas, protocol, TOML registry
│   ├── control-plane/         # [LIVE] Layer 1 — Laravel Rust (https://blackroad.brokenbutfine.xyz)
│   └── game-server/           # [PLANNED] Layer 2 — Pure Rust 30 Hz authoritative sim
└── client-godot/              # [PLANNED] Layer 3 — Thin Godot 4 client (swappable)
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
- Deterministic stat pipeline (`compute_derived_stats`)
- Equipment requirement checks (`can_equip`), Personal Loot trade rules (`can_trade_to`), 2-profession cap (`validate_learn_profession`), and Craft Order validation (`validate_fulfill_craft_order`)
- Boss/Titan scaling curves (`BossEncounterDef::scaled_hp`)
- Client-agnostic network protocol (`ClientIntent`, `ServerSnapshot`)
- Boot-time `GameRegistry` TOML loader with cross-reference validation

---

## 4. Deep Dive: What `crates/control-plane` Owns (Layer 1 — Laravel Rust)

`crates/control-plane` is the **account, database, lobby, and economy backend** built with **Laravel Rust** (Tokio + Axum + PostgreSQL + Laravel Rust migrations in `database/migrations/`). It handles everything that must be **durable, secure, and ACID-transactional**, and **never** runs 30 Hz combat ticks:

1. **Accounts & Authentication**
   - Registration, login, password hashing, JWT/session issuance, and short-lived signed **game-room join tokens** for Layer 2.
2. **Database Migrations & Persistence**
   - Owns all PostgreSQL migrations via Laravel Rust (`laravel make:migration` / `laravel migrate`), compiled directly into the binary.
   - Manages `accounts`, `characters`, `character_professions`, `item_instances`, `lobbies`, `lobby_members`, `trade_ledger`, and `craft_orders`.
3. **Character & Inventory Management (Out-of-Combat)**
   - Create/delete characters, allocate STR/AGI/INT points, town stat respecs.
   - Paper-Doll equip/unequip validation (via `rpg-core`), Backpack ↔ Bank transfers, and learning professions (enforcing the **max 2 professions per character** rule in Rust inside a `SELECT ... FOR UPDATE` transaction—no hidden SQL triggers).
4. **Locked 8-Player Lobby Browser & Match Orchestration**
   - Create/list/join/ready-up lobbies (1–8 players, configurable `classic_raid_mode`, `allow_duplicate_classes`, `dynamic_scaling`).
   - On host **Start**: locks the lobby (`status = 'in_progress'`), loads the party's character snapshots from Postgres, spawns/assigns a `game-server` room, and hands each player a signed join token.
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

- Fixed **20–30 Hz simulation loop** per active 8-player lobby room, entirely in RAM.
- Loads exported zone navmeshes (`data/zones.toml` → `.nav` files) for authoritative movement, collision, and pathfinding.
- Executes abilities, cast times, cooldowns, status effects/synergies, threat/aggro tables, boss AI phases/telegraphs, and Personal Loot rolls.
- Flushes character XP, gold, waypoints, and loot snapshots back to `control-plane` at checkpoints, boss kills, and disconnect/match end.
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
- [ ] **Milestone 1 — "Walking & Hitting a Dummy":** `crates/game-server` 30 Hz tick loop + WebSocket server + minimal Godot 4 client (click-to-move, smooth interpolation, target dummy auto-attack & damage numbers).
- [ ] **Milestone 2 — "First Boss Fight":** Ability/status/synergy execution engine, threat/aggro, telegraphed boss AoEs, 4 core classes vs. 1 multi-phase Titan.
- [ ] **Milestone 3 — "The Loot & Save Loop":** Scaffold `crates/control-plane` with **Laravel Rust**, convert `db/001_initial_schema.sql` into Laravel Rust migrations, wire up auth, locked 8-player lobbies, Postgres saves, Paper-Doll gear, Personal Loot, ACID trades, and live Craft Commissions.
- [ ] **Milestone 4 — "The Road":** Connect Town → Ashen Road → Sunken Temple → Titan Sanctum with Waypoints, quests, async Crafting Board Work Orders, and additional TBR classes via TOML.
