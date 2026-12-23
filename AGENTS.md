# Black Road RPG — Workspace Agent Guide

Read `ARCHITECTURE.md` before making structural changes and keep it updated when adding crates, tables, routes, or completing milestones.

When the user says “the wiki”, they mean the player-facing site in `crates/control-plane`. Update the relevant Inertia pages there and keep gameplay facts tied to the game catalog.

## Workspace Overview

- `crates/rpg-core` — Shared pure-Rust RPG domain schemas, deterministic stat formulas, equipment/trade/profession validators, network protocol (`ClientIntent` / `ServerSnapshot`), and TOML `GameRegistry`.
- `crates/control-plane` — Layer 1 (**Laravel Rust** + Inertia React + PostgreSQL 17). Owns accounts, migrations (`database/migrations/`), characters, locked 1–8 player lobbies, ACID trades, and scam-proof Craft Commissions / Work Orders. See `crates/control-plane/AGENTS.md` for Laravel Rust specifics and skills.
- `crates/game-server` — Layer 2 (Pure Rust 30 Hz authoritative simulation in RAM + Axum WebSocket server on `/ws`; zero DB queries mid-tick).
- `client-godot` *(planned)* — Layer 3 (Thin Godot 4 stylized low-poly 3D client; pure GDScript/C# + standard shaders + WebSockets so Linux/Windows/macOS cross-exports stay frictionless).
- `data/*.toml` — Authoritative data-driven game catalogs (classes, abilities, statuses, items, sets, recipes, zones).

## Non-Negotiable Architecture Rules

1. **Single source of truth in `rpg-core`:** Never duplicate stat formulas, equip checks, trade eligibility, boss scaling, or profession rules across `control-plane` and `game-server`. Put shared rules in `crates/rpg-core`.
2. **Data-driven hybrid IP:** Keep classes, skills, items, sets, recipes, and zones in `data/*.toml`. Never hardcode class/item IDs into combat or UI logic.
3. **No hidden SQL triggers for business logic:** Enforce rules like the **max 2 professions per character** cap in Rust (`rpg_core::crafting::validate_learn_profession`) inside a Postgres transaction (`SELECT ... FOR UPDATE` on the character row).
4. **Atomic economy invariants:** Every item trade and Craft Commission (`craft_orders` + `container = 'escrow'`) must execute in a single ACID Postgres transaction locking rows in deterministic UUID order.
5. **Keep the client thin:** Layer 3 (`client-godot`) renders 60–144 FPS interpolation, VFX, and HUD and emits `ClientIntent` only—never compute authoritative damage, loot, or cooldowns on the client.

## Server & Docker Rules (`ltroya-local-server`)

This repo lives at `/home/ltroya/Servers/black-road-rpg` on a shared Docker + Traefik + Cloudflare Tunnel host:

- **Public URL:** `https://blackroad.brokenbutfine.xyz` via Traefik (`proxy` external network, plain HTTP `:8000` inside container, `X-Forwarded-Proto=https` middleware). Never publish public `ports:` on the `app` container.
- **Databases stay in Docker (`internal` network):** Never install bare-metal PostgreSQL on the host. Loopback binding (`127.0.0.1:5432:5432`) is allowed for local `cargo test`, **never** bind `0.0.0.0` or LAN IPs.
- **Tailnet-only dev services:** Bind only to `100.90.65.100` on `ltroya`'s port range `8100–8199`.
- **Secrets:** Store secrets in `.env` (`chmod 600`), never in `docker-compose.yml` or git.
- **Shared-daemon etiquette:** Only run `docker compose` inside `/home/ltroya/Servers/black-road-rpg`. Never touch `traefik`, `notfound`, `proxy`, or `creatorex`'s containers, and **never** run `docker system/volume/network prune`.
- **Helm directory:** If you rename/move/remove a deployed web service, update `~/Servers/helm/site/services.json` and validate with `jq .`.

## Verification Commands

- Rust workspace tests: `mise exec -- cargo test --workspace`
- Rust lint: `mise exec -- cargo clippy --workspace --all-targets`
- Frontend check & build (in `crates/control-plane`): `npm run types:check && npm run build`
- Laravel CLI: `~/.laravel/bin/laravel <command>` (or `mise exec -- cargo run -p control-plane -- <command>`)
- Deploy / verify live service:
  ```bash
  docker compose up -d --build
  curl -sI -H 'Host: blackroad.brokenbutfine.xyz' http://localhost/
  curl -sI https://blackroad.brokenbutfine.xyz/
  ```

## Combat effects

- Read the [VFX guide](assets/vfx/README.md) before changing a skill, trail, projectile or warning. Start with the existing hooks, meshes, sockets and contact cues. Keep server results authoritative and boss warnings independent of cosmetic toggles.
- Rebuild the shared art with `python3 assets/vfx/bake.py` and verify with `--check`. Check both forms in the Heroes viewer and at gameplay zoom in the exported playground.

## 3D Characters (Blender)

- Read the [character kit guide](assets/characters/README.md) first. Identify the closest body, rig, gear and clips before generating anything. Inherit an existing definition for variants. For a new character copy `assets/characters/_template/` and put its unique geometry, palette, sockets and signature actions in `character.py`.
- Preserve editable bind meshes, textures and source motion for offline builds. Check the [generation cost](assets/characters/README.md#before-spending-credits) for the missing work. Verify Unlimited on the exact website job and check automated jobs separately.
- Use `assets/characters/_kit/brkit.py` for shared rigging, skinning, default actions, rendering and GLB export. Never write a new standalone 1,000+ line `build_<name>.py`. If something is missing from the kit, add it to `brkit.py` once.
- Iterate with `--quick` (single 512px front render, ~4 s); run the full build only when the shape is approved.
- Treat combo videos as choreography references. Author each basic attack for one server event and check contact, recovery and movement at [different attack speeds](assets/characters/README.md#basic-attacks-at-different-speeds) from the game camera. Verify both forms after shared changes.
