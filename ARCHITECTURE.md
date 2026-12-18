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
│   ├── classes.toml           # Playable classes (Holy Trinity core + Ranger, Hexweaver)
│   ├── abilities.toml         # Skills, status effects, combo synergies
│   ├── items.toml             # Materials, summoning stones, potions/elixirs, stat-gated gear
│   ├── sets.toml              # Multi-piece Set Bonuses (2pc/4pc/6pc)
│   ├── recipes.toml           # Profession recipes (e.g., 6-mat weapons)
│   ├── monsters.toml          # Monster stat blocks, ranks (normal/elite/boss), boss skills
│   ├── quests.toml            # Data-driven quests (kill / reach-zone objectives, XP·gold·item rewards)
│   ├── economy.toml           # Gold sinks (respec pricing) and the town merchant (sell values, stock)
│   └── zones.toml             # Interconnected Zones + Waypoints + Titans + monster spawn camps + solid scenery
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
- Ability casting & status rules (`casting::ability_for_slot`, `class_hotbar`, `validate_cast_readiness`, range/cone/line geometry, `apply_status` stacking, shields via `absorb_damage`, `dispel_debuffs`, `synergy_condition_met`); damage/heal-over-time statuses (`damage_over_time` / `heal_over_time` with `tick_interval_secs` + `tick_formula`, validated by the registry) snapshot the caster's stats on application (`apply_periodic_status`) and tick per stack through `advance_periodic`
- Equipment requirement checks (`can_equip`), Paper-Doll slot compatibility (`EquipSlot::accepts`, rings fit either finger), backpack/bank capacities (`BACKPACK_SLOTS` / `BANK_SLOTS`), gear + set-tier bonuses (`equipment_bonuses`), binding rules (`BindPolicy::initial_binding`, `bind_state_after_equip`, `effective_bind_state`), Personal Loot trade rules (`can_trade_to`), 2-profession cap (`validate_learn_profession`), profession leveling (`profession_level_after_xp`), escrow planning with stack splits (`plan_escrow`), and Craft Order validation (`validate_fulfill_craft_order`)
- HMAC-SHA256 signed, idempotent personal-loot checkpoints (`protocol::LootCheckpoint`, `sign_loot_checkpoint` / `verify_loot_checkpoint`, ±300 s freshness, drop/gold/XP bounds)
- Character progression (`progression`): XP curve (`xp_to_next_level`, `total_xp_for_level`, `level_for_xp`, `apply_xp` capped at level 100), `XpProgress` bars, kill XP from `MonsterDef::base_xp` (`xp_reward` in `monsters.toml` or level × rank curve) scaled by level difference (`kill_xp`: +10%/level above, −10%/level below, floor 10%)
- Boss/Titan scaling curves (`BossEncounterDef::scaled_hp`); summoned Titans (`BossEncounterDef::is_summoned`, `altar_pos`, `summoning_item_id`, `ALTAR_USE_RADIUS`, `AwakenError`)
- Set-bonus passives: `equipment_bonuses` folds each active tier's `granted_passive` (its `passive_modifiers` from `abilities.toml`) into the gear modifiers, so Layer 1 stats and the live loadout agree
- Economy (`economy`): `EconomyConfig` from `economy.toml`; `RespecPricing::cost` (free through a level, then base + per-level gold that rises by a step per paid respec up to a cap) and `validate` (nothing to refund / not enough gold); the town merchant (`MerchantConfig`: `sell_value` by rarity + equipment level, quest items refused; `validate_sale` from the backpack only, `validate_purchase` of stocked items ≤ `MAX_PURCHASE_QUANTITY`); the registry rejects stock priced at or below its buy-back value so buying and reselling can never mint gold
- Consumables (`consumables`): `ItemTemplate.consumable` (`ConsumableDef`: % max-HP heal, % max-resource restore, optional status, shared `cooldown_group` + `cooldown_secs`, `required_level`), `validate_use_consumable` (dead / none left / level / group cooldown / no effect), and `consumable_belt` (the HUD belt for a hero's carried stacks, or every consumable for sandbox heroes)
- Quests (`quests`): `QuestDef` objectives (`kill`, `reach_zone`) and rewards, `validate_accept` (level, prerequisites turned in, not already taken, ≤ `MAX_ACTIVE_QUESTS`), `available_quests`, counters that only grow and stop at the target (`record_kill`, `record_zone`, `merge`), and the `QuestView` both Layer 1 and the HUD render
- Zone travel (`world`): `travel_options` (connected roads first, then discovered waypoints by level) and `validate_travel` (known zone, reachable, within `WAYPOINT_USE_RADIUS` of the zone's `waypoint_pos`, party not in combat → `TravelError` codes)
- Monster rules (`monsters`): `MonsterDef` stat blocks → stat modifiers on the shared stat pipeline, threat from damage/heals, taunt threat, 110% target-switch rule (`pick_threat_target`), leash check, spawn-camp layout, skill aiming (`SkillAim`) and combos, and multi-phase bosses (`MonsterPhaseDef`, `phase_for_hp`: per-phase moveset, tell/cooldown scaling, speed bonuses, punish windows, summons)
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
   - Manages `accounts`, `api_tokens`, `characters`, `character_professions`, `item_instances`, `lobbies`, `lobby_members`, `trade_ledger`, `trade_offers`, `craft_orders` (+ `lobby_id`), `craft_order_escrow_items`, `loot_checkpoints`, and `character_quests`.
3. **Character & Inventory Management (Out-of-Combat)**
   - Create/list/view/delete characters (`GET/POST /api/characters`, `GET/DELETE /api/characters/{character}`; deletion is refused with `409` while the hero is in an active lobby or has open commissions holding escrowed materials), allocate STR/AGI/INT points (`POST /api/characters/{character}/stats`), stat respecs (`DELETE /api/characters/{character}/stats`: charges `respec_cost_gold` from `data/economy.toml` — a gold sink that grows with level and with `characters.paid_respecs`; sheets and inventory expose the next price), validated via `rpg-core` inside `FOR UPDATE` transactions with cross-account 404 isolation (`CharacterPolicy`).
   - Inventory & Paper-Doll: `GET /api/characters/{character}/inventory` (8 Paper-Doll slots, 30-cell backpack, 60-cell bank, escrow, active set tiers, base vs. gear-derived stats), `POST /api/characters/{character}/equipment` (requirements checked against gear-free stats, swap with the occupant, BoE/party-window items soulbind on equip), `DELETE /api/characters/{character}/equipment/{slot}`, `PATCH /api/characters/{character}/items/{item}` (backpack ↔ bank with swap; bank unreachable inside an active lobby), `DELETE /api/characters/{character}/items/{item}`. Equipment changes are blocked while `active_lobby_id` is set because Layer 2 snapshots stats at match start.
   - Professions: `GET/POST /api/characters/{character}/professions`, `DELETE /api/characters/{character}/professions/{profession}` — the **max 2 professions per character** rule runs in Rust (`validate_learn_profession`) inside a `SELECT ... FOR UPDATE` transaction on the character row (no hidden SQL triggers).
4. **Locked 8-Player Lobby Browser & Match Orchestration**
   - Create/list/view/join/ready-up/leave/close lobbies (`GET/POST /api/lobbies`, `GET/DELETE /api/lobbies/{lobby}`, `POST /api/lobbies/{lobby}/members`, `PATCH/DELETE /api/lobbies/{lobby}/members/{character}`) with configurable `max_players` (1–8), `classic_raid_mode`, `allow_duplicate_classes`, and `dynamic_scaling`.
   - On host **Start** (`POST /api/lobbies/{lobby}/start`): locks the lobby (`status = 'in_progress'`) and participating character rows in deterministic UUID order, validates readiness via `rpg-core`, sets `active_lobby_id` on every party character, assigns `game_server_addr`, and returns party snapshots + host join token.
   - Existing locked-session members can obtain or refresh signed join tokens for initial connect or reconnect via `POST /api/lobbies/{lobby}/join-tokens` (outsiders receive `403`; late joiners receive `409`).
   - Tracks `active_lobby_id` on characters so out-of-game API calls cannot race with live in-game inventory state.
5. **Atomic Economy: Direct Trades & Scam-Proof Craft Commissions**
   - **Lock order (every economy write):** parent row (trade offer / craft order) → characters in UUID order → item rows in UUID order. Any failed re-check aborts the whole transaction.
   - **Direct Trades:** `GET/POST /api/trades`, `GET/DELETE /api/trades/{trade_offer}`, `POST /api/trades/{trade_offer}/acceptance`. The initiator proposes items + gold for the recipient's items + gold (`trade_offers`, pre-validated with `can_trade_to`); on acceptance one transaction re-validates ownership, party windows and gold, places items in free cells (409 if full), moves gold, writes `trade_ledger`, and completes the offer. `trade_offers.item_quantities` snapshots every stack's size at proposal; a stack that shrank or grew since refuses the acceptance (409). Potions and Titan stones (`ItemKind::tracked_mid_match`) cannot leave a hero in an active lobby through trades or `DELETE …/items/{item}` (the game server counts them for the whole match), and the registry rejects recipes that use them as ingredients. `trade_ledger` is an append-only audit trail: it stores both character ids plus name snapshots without foreign keys, so deleting a hero never erases or blocks its trade history.
   - **Live Craft Commissions** (`GET/POST /api/craft-orders`, `GET/DELETE /api/craft-orders/{craft_order}`, `POST /api/craft-orders/{craft_order}/fulfillment`):
     - Requester and crafter must share a non-closed lobby; the crafter's profession/level is pre-checked. The tip leaves the requester's purse and `plan_escrow` moves every ingredient (splitting stacks; even soulbound or party-window Titan Core Shards) into `container = 'escrow'` + `craft_order_escrow_items`, still owned by the requester.
     - Fulfillment by the crafter's owner: one ACID transaction consumes the escrow, mints the output into the requester's inventory (`crafted_by_character_id = crafter`, `output_bind_policy`), pays the tip and grants profession XP.
     - Cancellation by either party returns the materials and refunds the tip.
   - **Async Crafting Board Work Orders:** `POST /api/craft-orders` without `crafter_id` escrows the materials and tip the same way but with no crafter and no lobby (≤ `MAX_OPEN_WORK_ORDERS` open per requester, `validate_post_work_order`). `GET /api/work-orders?crafter_id=` lists other accounts' open board orders (best tip first) with a `blocked` reason from `validate_fulfill_craft_order` for the chosen crafter. `POST …/fulfillment` with `{ crafter_id }` claims and fulfills in one transaction (the order row lock makes the first crafter win; the requester's own character is refused with `OwnWorkOrder`). Only the requester can cancel a board order.
   - **Crafting for yourself:** `POST /api/characters/{character}/crafts` `{ recipe_id }` works a recipe from the hero's own backpack/bank stacks (backpack first, `plan_escrow`), checks profession and level with `rpg_core::crafting::validate_craft_recipe` (the same check commissions use), grants the output (`crafted_by` = the hero) and the profession XP under the character lock; refused while the hero is in an active lobby.
   - **Town merchant:** `GET /api/catalog/merchant` lists the stock from `data/economy.toml`; `POST /api/characters/{character}/merchant-sales` `{ item_id, quantity }` sells part or all of a backpack stack for `ItemView.sell_value_gold` each, and `POST /api/characters/{character}/merchant-purchases` `{ item_template_id, quantity }` buys into the backpack/bank (a full inventory refuses the whole purchase). Both lock the character row, return the refreshed inventory and are refused while the hero is in an active lobby (the game server's loadout would drift).
   - **Catalog:** `GET /api/catalog` (counts) and `GET /api/catalog/recipes` (recipes with output/ingredient display names for the client crafting UI).
   - **Quests:** `character_quests` (status `active` → `completed` → `turned_in`, `progress` jsonb). `GET/POST /api/characters/{character}/quests` (log with active / available / finished entries; accepting and `DELETE /api/characters/{character}/quests/{quest}` abandoning are refused mid-match), `POST /api/characters/{character}/quests/{quest}/turn-in` pays XP (level-ups), gold and items in one transaction under the character lock. Accepted quests ride the join-token loadout (`CharacterLoadout.quests`); checkpoint `quests` counters are merged monotonically and flip finished quests to `completed`.
   - **Waypoints:** `characters.unlocked_waypoints` (starts with `sanctuary_town`) rides the join-token loadout (`CharacterLoadout.unlocked_waypoints`); checkpoint `waypoints` (zones that must exist with `has_waypoint`, else 422) are appended once under the character row lock.
   - **Personal Loot Checkpoints:** `POST /api/game-server/checkpoints` (server-to-server, no user token) verifies the `x-black-road-signature` HMAC with the shared join-token secret, requires a lobby that is in progress (or started and closed less than 15 minutes ago, so the final flush and retries still land) whose members are every recipient/participant, and grants drops (stack top-up, backpack → bank → overflow so earned loot is never lost; party-window binding seeded from the kill's participants) plus gold. `loot_checkpoints.id = checkpoint_id` makes replays idempotent (`duplicate: true`). Checkpoints also carry `consumed` items (a Titan summoning stone spent at its altar, `CheckpointReason::TitanSummoned`): they are taken from the hero's backpack/bank stacks (smallest first) in the same transaction; join-token loadouts report the stones each hero carries (`CharacterLoadout.summoning_items`). Potions drunk in the field ride the same `consumed` list on the periodic flush and come out of the backpack first; loadouts carry the backpack's consumables (`CharacterLoadout.consumables`).
6. **Optional Web Portal (Future)**
   - Since Laravel Rust ships with Inertia support, `control-plane` can also serve a web Character Armory, Boss Kill Leaderboards, or Public Crafting Board with zero extra backend stack.

---

## 5. Deep Dive: What `crates/game-server` Owns (Layer 2 — Pure Rust)

- Fixed **30 Hz simulation loop** (`RoomSim` + per-room Tokio actor in `RoomManager`) per active 1–8 player lobby room, entirely in RAM with zero DB I/O.
- Axum HTTP + WebSocket server (`GET /health`, `GET /rooms`, `GET /ws`) with automatic dual-format framing: **JSON over WebSocket Text frames** (easy Godot prototyping / CLI debugging) and **MessagePack over WebSocket Binary frames** (compact 30 Hz production traffic).
- Verifies Layer 1 HMAC-SHA256 `JoinTokenClaims` on `ClientMessage::Hello` (`RPG_JOIN_TOKEN_SECRET`, optional `GAME_SERVER_REQUIRE_JOIN_TOKEN=true`), routing authenticated clients into their signed `lobby_id` room while keeping local sandbox prototyping frictionless. Lobby rooms are created with the signed `JoinTokenClaims.lobby_config` (player cap, duplicate classes, `classic_raid_mode`, `dynamic_scaling`); the sandbox uses `LobbyConfig::default()`.
- Milestone 1 sandbox room spawns a self-resetting `TrainingDummy`, enforces `LobbyConfig` player cap & class rules from `GameRegistry`, runs click-to-move (`MoveTo` / `Stop`), chase-and-auto-attack (`AttackEntity`) with `rpg-core` damage/crit/block mitigation and TBR level-scaled auto-attack resource return.
- **Authoritative navigation** (`rpg_core::navigation`, used by `sim/mod.rs` / `sim/abilities.rs`): each zone is the ±40 m square minus its solid scenery from `data/zones.toml` — hand-placed `[[zones.obstacles]]` (circles, or rectangles turned like a Godot `rotation.y`) plus seeded `[[zones.obstacle_scatter]]` (boulders, trunks, rubble) placed deterministically off the entrance, waypoint, camps, boss, altar and `[[zones.clear_lanes]]` roads, always leaving `MIN_PASSAGE` between props. `NavMap` (agents are 0.45 m discs, 0.5 m grid) resolves clicks and spawns to the nearest walkable spot, plans 8-way A* paths smoothed by string pulling, and answers line of sight; each entity's `PathFollower` re-plans only when its goal drifts or the route is blocked, and gives up on unreachable goals instead of re-planning every tick. Click-to-move, chasing, leashing home and walking into cast range all follow paths; auto-attacks (heroes and monsters) and spells aimed at another entity also need line of sight, so a ranged hero behind a wall walks until it has a firing line. Boss telegraphs ignore it. The registry refuses scenery that leaves a waypoint, camp, boss or altar inside a prop or unreachable from the entrance. `Welcome.obstacles` sends the expanded list, so clients draw exactly what the server collides against. (`ZoneDef.navmesh_asset` is still unused: obstacles replace exported `.nav` meshes.)
- Executes data-driven abilities (`sim/abilities.rs`): server-side target resolution (clicked entity → point → current target → nearest enemy), walk-into-range queuing, cast times interrupted (and refunded) by movement, cooldowns, damage/heal/chain-heal/shield/status/dispel/resurrect/dash/resource effects, and status synergies (Sundered, Chilled → Meteor shatter, Exposed → guaranteed crit, Sanctuary Mark → chain heal, Hunter's Mark → Heartseeker crit, 3× Withering Hex → Reap). Periodic ticks land in entity-id order each step: DoT ticks are uncrittable `DamageDealt { periodic: true }` (the client skips the swing, bolt and flinch), HoT ticks heal players, and both fizzle once their caster leaves. Emits `AbilityCastStarted` / `AbilityResolved` (with `vfx_id`, origin, pos, radius, targets) / `CastInterrupted`, and per-player hotbar, cooldowns and cast progress in descriptors/snapshots.
- Monster AI (`sim/ai.rs`): spawns zone camps and the boss from `data/zones.toml` + `data/monsters.toml`, per-monster threat tables (damage × ability `threat_multiplier`, heals at 50%, War Cry taunt), proximity and social aggro, leash/evade back home at full HP, telegraphed boss skills (`BossTelegraph` → windup → radius damage + `AbilityResolved`, combos re-telegraph each hit), multi-phase bosses (HP thresholds announced with `BossPhaseChanged`, an optional one-time `rebirth_hp` heal, a roar pause, phase-gated skills with shorter tells, a rooted `staggered` punish window after every skill, and summon waves that die with the boss or reset with it), corpses + slot respawn timers, player death/respawn and out-of-combat regen. Boss HP rescales with player count while idle. `EntitySpawned` / `EntityDespawned` are broadcast before the snapshot that first contains them. The sandbox default zone is `ashen_road` (`GAME_SERVER_DEFAULT_ZONE`); the shared sandbox room reopens fresh there (`RoomSim::reset_empty_room`) whenever its last player leaves.
- Applies the signed loadout from the join token (`JoinTokenClaims.loadout`: name, class, level, allocated stats and gear/set modifiers computed by Layer 1 at match start) so persisted heroes fight with their real gear.
- **Personal Loot** (`sim/loot.rs`): when a monster dies, every player on its threat table gets an independent roll of the monster's `[monsters.loot]` table (gold range, independent `drops`, weighted `pick_one`); boss summons drop nothing. `LootDropped` events carry catalog display names/rarity for the client toast. Rolls for persisted characters are queued as `PersonalLoot`.
- **Loot flusher** (`loot_flush.rs`): batches each room's `PersonalLoot` into signed `LootCheckpoint`s (≤ 64 drops, gold summed per hero) and posts them over plain HTTP to `RPG_CONTROL_PLANE_URL` (internal Docker address, `Host` header from `RPG_CONTROL_PLANE_HOST`) every `GAME_SERVER_LOOT_FLUSH_SECS` (default 15 s), immediately on boss kills, and on shutdown. Stable checkpoint ids make retries idempotent; only business rejections (409/422) are final — 400/401/404/5xx are retried up to 40 times (~10 min) so a misconfiguration or deploy never destroys loot.
- **XP & live level-ups** (`sim/loot.rs`): every threat-table participant of a kill earns `kill_xp` (boss summons give nothing); a level-up rebuilds the stat profile (new level, milestone passives, worn gear), refills HP/resource and emits `XpGained` / `LevelUp`. Persisted heroes start from `CharacterLoadout.xp` and their gains ride the same signed checkpoints (`LootCheckpoint.xp`, summed per hero); Layer 1 applies them with `apply_xp` under the character row lock, so stat points become spendable after the run.
- **Waypoint travel** (`sim/travel.rs`): `TravelWaypoint` moves the whole party from the zone's stone (roads or discovered waypoints, refused mid-fight) — the room is rebuilt in the destination zone (camps, boss, training dummy in safe towns), heroes are placed at the entrance with statuses cleared and at least half HP, and every client gets a fresh `Welcome` (with `waypoint: WaypointView { pos, use_radius, destinations }`) before the snapshot carrying `ZoneTravelled`. Entering a zone discovers its waypoint (`WaypointDiscovered`); persisted heroes save it through a checkpoint flushed immediately (`CheckpointReason::Waypoint`).
- **Quest progress** (`sim/quests.rs`): kills (every threat-table participant; boss summons excluded) and zone arrivals advance the hero's accepted quests, the client gets `QuestProgressed` with the full `QuestView` (also in `Welcome.quests` for the tracker), and persisted heroes save counters through checkpoints — flushed immediately when a quest completes (`CheckpointReason::QuestCompleted`).
- **Titans** (`sim/titans.rs`): a summoned boss sleeps under its altar (`Welcome.altars: AltarView { pos, use_radius, summoning stone, ready, stones_carried }`) until a hero standing at it sends `AwakenTitan`. Persisted heroes need the stone from their loadout, which is spent through a checkpoint flushed immediately; sandbox heroes awaken it for free. The Titan rises already fighting its waker (`TitanAwakened`), a wipe sends it back under the altar and a kill re-arms it (`AltarReady`). The Shattered Colossus (`titan_sanctum`) runs four phases with Shardling summons, `each_player` skills (one circle under every hero) and an inverted `safe_inside` Gravity Collapse whose circle is the only safe ground.
- **Consumables** (`sim/consumables.rs`): `UseConsumable { item_template_id }` drinks from the hero's belt (`EntityDescriptor.consumables`): heals/restores, applies elixir statuses, starts the shared group cooldown (`EntitySnapshot.consumable_cooldowns`) and emits `ConsumableUsed`. Persisted heroes spend their carried stacks (queued as `PersonalLoot` consumption and flushed at once, `CheckpointReason::ItemsConsumed`); sandbox heroes drink for free. The room keeps a `CarriedLedger` per persisted hero (potions, stones, cooldown-group ready times on the room clock), so a reconnect with a reused or stale join token never carries more than the room last counted and keeps its cooldowns; a hero can hold only one live entity per room (`already_in_room`). Potions and stones looted mid-match are counted at once and the belt is resent (`BeltUpdated`). Elixirs refuse to refresh a buff with half or more of its duration left (`STATUS_REFRESH_SHARE`). Layer 1 logs a warning when a checkpoint spends more than a hero's bags hold.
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
- [x] **Milestone 2 — "First Boss Fight":**
  - [x] Ability/status/synergy execution engine in `game-server` (all 4 classes' active abilities from `data/abilities.toml`), with rules in `rpg_core::casting`.
  - [x] `client-godot`: rigged class heroes (`CharacterRig`), server-driven hotbar with cooldowns/cast bar, `vfx_id`-keyed ability effects (`AbilityVfx`) and status visuals.
  - [x] Threat/aggro, monster camps (Grovekin + Ashblight elite) and the Mossback Golem boss with a telegraphed Ground Slam in `ashen_road`; client `ashen_road.tscn`, rank-tinted nameplates, model-height overhead UI and telegraph-synced boss animation.
  - [x] Multi-phase Mossback Golem (Stirring → Rootbound → Earthshatter): new moves per phase, shorter tells, grovekin/elite summons, shrinking `staggered` punish windows; client phase banner, roar, `Boulder_Toss` clip and staggered visuals.
  - [x] 1 multi-phase Titan (model + AI): the Shattered Colossus (`assets/characters/shattered_colossus`, 5.5 m) and its Colossus Shardlings, awakened at an altar with an Echo of the Titan Stone (quest reward / rare Mossback Golem drop); client altar (G), top boss bar with phase, inverted safe-zone telegraphs and a sandbox level selector.
- [x] **Milestone 3 — "The Loot & Save Loop":**
  - [x] `crates/control-plane`: Laravel Rust scaffold, PostgreSQL migrations (`accounts`, `api_tokens`, `characters`, `character_professions`, `item_instances`, `lobbies`, `lobby_members`, `trade_ledger`, `craft_orders`), stateless bearer auth, character CRUD + stat allocation/respec, locked 1–8 player lobby lifecycle, HMAC-signed Layer 2 join tokens, and HTTP feature tests.
  - [x] Inventory / Paper-Doll gear API, professions (2-cap), Personal Loot checkpoint saves (signed, idempotent `POST /api/game-server/checkpoints`), ACID direct trades, and live Craft Commissions, with HTTP feature tests.
  - [x] `game-server` rolls personal drops from data-driven loot tables (Grovewarden starter set, Living Bark / Amber Resin / Mossheart Core materials, 5 starter recipes), applies the signed gear loadout, and flushes signed checkpoints to Layer 1.
  - [x] `client-godot`: Online window (L — login/register, heroes, lobby browser, ready/start, join-token connect), Hero window (I — Paper-Doll + backpack/bank, stats and set progress, professions, direct trades, Craft Commissions), loot toasts; `tests/e2e_online.gd` drives the full loop against a live deployment.
  - [x] Combat readability: kit weapons use a forward grip (no blade through the arm), `Attack_Slash` is a front chop that lands early, casters get `Attack_Cast` + a client-side bolt for ranged auto-attacks (`attack_range >= 4`).
  - [x] XP & levels: server-side curve and kill XP, live level-ups, XP persisted through checkpoints; client XP bar, "+N XP" text, level-up banner/pillar, and stat-point spending (+STR/+AGI/+INT, reset) in the Hero window.
- [x] **Milestone 4 — "The Road":**
  - [x] Lobby settings reach the game server (signed `lobby_config`), and set-bonus passives apply in combat.
  - [x] Waypoints: Town → Ashen Road → Sunken Temple → Titan Sanctum by road, discovered waypoints saved per hero; client waypoint dais (`WaypointStone`), travel menu (T, walks to the stone first), zone banner and discovery toast, placeholder ruins scenes for the Sunken Temple and Titan Sanctum (`ruins_zone_props.gd`).
  - [x] Quests: five Ashen Road quests in `data/quests.toml`, quest log + turn-in API, live progress in the game server saved through checkpoints; client Quests tab in the Hero window (I), HUD tracker and completion banner.
  - [x] Async Crafting Board Work Orders: post without a crafter, browse the board with per-crafter eligibility, first qualified crafter claims + fulfills atomically; client Crafting tab (board + my orders).
  - [x] Synced vitals: `EntityKind::Player.resource_type` reaches the client; overhead bars are left-anchored, camera-facing, ease toward server values with a damage trail and use the class resource color (rage / energy / mana); HUD player, target (with resource) and party frames ease the same way.
  - [x] Gold sink: paid stat respecs priced in `data/economy.toml` (free through level 5, then rising with level and each paid respec); the Hero window asks to confirm the price.
  - [x] The Cinderwood (levels 10–24, between the Ashen Road and the Sunken Temple): Cinderlings, Ashwing Harpies, Ashwing Broodmother elites (Cinder Dive) and the three-phase Cinder Phoenix (Kindling → Wildfire → Rebirth, which heals it back to 55% once via the data-driven `rebirth_hp` phase field); Cinderborn Regalia set, the first Phoenix Ash sources, four quests bridging Ashen Road → Cinderwood → Temple, and the `cinderwood_props.gd` burnt-forest scene.
  - [x] Sunken Temple (levels 25–40): Drowned Votaries, Abyssal Votary elites (Undertow Sweep) and the three-phase Echo Warden (Vigil → Tolling → Drowned Choir: tolls, an `each_player` Echo Wave, the Undertow and votary summons); Tideworn Vestments set, temple loot (Adamantium sources) and three temple quests; Titan and temple skills get their own client VFX.
  - [x] Additional classes via TOML: the Ranger (energy bow DPS: Piercing Arrow line shot, Hunter's Mark, Snare Volley, Heartseeker) and the Hexweaver (mana curse caster: stacking Withering Hex DoT, Blight Bloom, Dark Mending HoT, Reap), backed by the new periodic statuses; `rig_ranger` / `rig_hexweaver` built with the kit (new `archer` animation style), and the exported client ships its class list as `res://data/classes.json` (baked by `scripts/bake-client-data.py` during `scripts/export-*.sh`).
  - [x] Authoritative collision and pathfinding: data-driven zone obstacles (town walls/pillars/braziers/crates, the golem circle's standing stones, boulders and dead trees, the pyre's ring of burnt trunks, temple colonnades and rune pillars, rubble), A* paths with smoothing for movement, chase, leash and cast approach, and line of sight for attacks and targeted spells. The client draws one prop per `Welcome.obstacles` entry (`ObstacleProps` + each zone's `build_obstacles`); the offline sandbox reads the same list baked to `res://data/obstacles.json` (`cargo run -p rpg-core --example zone_obstacles`).
- [ ] **Milestone 5 — "Survive & Spend":**
  - [x] Consumables: healing/restoration draughts and the Elixir of the Grove in `data/items.toml` (monster drops, quest rewards, alchemist recipes); `UseConsumable` validated in `rpg-core` with shared group cooldowns on the server; HUD potion belt (keys 1–4) with counts, cooldowns and drink VFX; drunk potions spent through checkpoints, backpack first.
  - [x] Closing the loop: heroes craft recipes from their own materials (profession XP without a second player), and a town merchant buys loot for gold and sells potions and basic materials (Hero window → Merchant tab, Craft buttons in Professions), all priced in `data/economy.toml`.
