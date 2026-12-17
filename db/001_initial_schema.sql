-- Layer 1 (Laravel Rust + PostgreSQL) Initial Schema
-- Mirrors `crates/rpg-core` schemas and enforces critical invariants at the DB layer.

CREATE EXTENSION IF NOT EXISTS "pgcrypto";

-- =============================================================================
-- 1. ACCOUNTS & CHARACTERS
-- =============================================================================

CREATE TABLE accounts (
    id              UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    email           TEXT NOT NULL UNIQUE,
    username        TEXT NOT NULL UNIQUE,
    password_hash   TEXT NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE characters (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    account_id          UUID NOT NULL REFERENCES accounts(id) ON DELETE CASCADE,
    name                TEXT NOT NULL UNIQUE,
    class_id            TEXT NOT NULL, -- validated against rpg-core GameRegistry
    level               SMALLINT NOT NULL DEFAULT 1 CHECK (level BETWEEN 1 AND 100),
    xp                  BIGINT NOT NULL DEFAULT 0 CHECK (xp >= 0),
    gold                BIGINT NOT NULL DEFAULT 0 CHECK (gold >= 0),
    alloc_strength      INT NOT NULL DEFAULT 0 CHECK (alloc_strength >= 0),
    alloc_agility       INT NOT NULL DEFAULT 0 CHECK (alloc_agility >= 0),
    alloc_intelligence  INT NOT NULL DEFAULT 0 CHECK (alloc_intelligence >= 0),
    unlocked_waypoints  TEXT[] NOT NULL DEFAULT ARRAY['sanctuary_town'],
    -- Non-null while character is inside a live Layer 2 game instance (prevents race with async lobby API)
    active_lobby_id     UUID,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at          TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_characters_account ON characters(account_id);

-- =============================================================================
-- 2. PROFESSIONS (Capped at 2 per character in Rust via rpg_core::crafting)
-- =============================================================================
-- Enforced in Layer 1 (Laravel Rust) inside a transaction:
--   1. SELECT id FROM characters WHERE id = $1 FOR UPDATE;
--   2. Load existing rows -> rpg_core::crafting::validate_learn_profession(...)
--   3. INSERT INTO character_professions (...)

CREATE TABLE character_professions (
    character_id    UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    profession      TEXT NOT NULL CHECK (profession IN (
                        'blacksmith', 'armorsmith', 'alchemist', 'jewelcrafter', 'enchanter'
                    )),
    level           SMALLINT NOT NULL DEFAULT 1 CHECK (level >= 1),
    xp              BIGINT NOT NULL DEFAULT 0 CHECK (xp >= 0),
    learned_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (character_id, profession)
);

-- =============================================================================
-- 3. ITEM INSTANCES (Paper-Doll + Backpack + Bank + Craft Escrow)
-- =============================================================================

CREATE TABLE item_instances (
    id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    template_id             TEXT NOT NULL, -- matches data/items.toml
    owner_character_id      UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    container               TEXT NOT NULL CHECK (container IN ('equipped', 'backpack', 'bank', 'escrow')),
    equip_slot              TEXT CHECK (equip_slot IN (
                                'weapon', 'offhand', 'helm', 'chest', 'boots', 'amulet', 'ring1', 'ring2'
                            )),
    slot_index              SMALLINT NOT NULL DEFAULT 0 CHECK (slot_index >= 0),
    quantity                INT NOT NULL DEFAULT 1 CHECK (quantity > 0),
    bind_state              TEXT NOT NULL CHECK (bind_state IN ('unbound', 'party_window', 'soulbound')),
    tradeable_until         TIMESTAMPTZ,
    eligible_party_ids      UUID[] NOT NULL DEFAULT ARRAY[]::UUID[],
    crafted_by_character_id UUID REFERENCES characters(id) ON DELETE SET NULL,
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),

    -- Equip slot must be set iff container = 'equipped'
    CONSTRAINT chk_equip_slot_consistency CHECK (
        (container = 'equipped' AND equip_slot IS NOT NULL)
        OR (container <> 'equipped' AND equip_slot IS NULL)
    )
);

CREATE INDEX idx_items_owner_container ON item_instances(owner_character_id, container);

-- Guarantees a character can never equip two items into the same Paper-Doll slot
CREATE UNIQUE INDEX uq_items_equipped_slot
    ON item_instances(owner_character_id, equip_slot)
    WHERE container = 'equipped';

-- =============================================================================
-- 4. LOCKED 8-PLAYER LOBBIES (Classic WC3 Battle.net flow)
-- =============================================================================

CREATE TABLE lobbies (
    id                      UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    name                    TEXT NOT NULL,
    host_account_id         UUID NOT NULL REFERENCES accounts(id),
    status                  TEXT NOT NULL DEFAULT 'open'
                                CHECK (status IN ('open', 'in_progress', 'closed')),
    max_players             SMALLINT NOT NULL DEFAULT 8 CHECK (max_players BETWEEN 1 AND 8),
    classic_raid_mode       BOOLEAN NOT NULL DEFAULT FALSE,
    allow_duplicate_classes BOOLEAN NOT NULL DEFAULT TRUE,
    dynamic_scaling         BOOLEAN NOT NULL DEFAULT TRUE,
    game_server_addr        TEXT, -- assigned when Layer 1 spawns Layer 2 room
    created_at              TIMESTAMPTZ NOT NULL DEFAULT now(),
    started_at              TIMESTAMPTZ
);

CREATE TABLE lobby_members (
    lobby_id        UUID NOT NULL REFERENCES lobbies(id) ON DELETE CASCADE,
    character_id    UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    is_ready        BOOLEAN NOT NULL DEFAULT FALSE,
    joined_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    PRIMARY KEY (lobby_id, character_id)
);

-- =============================================================================
-- 5. ATOMIC TRADE LEDGER & SCAM-PROOF CRAFT COMMISSIONS / WORK ORDERS
-- =============================================================================

CREATE TABLE trade_ledger (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    lobby_id            UUID REFERENCES lobbies(id) ON DELETE SET NULL,
    character_a_id      UUID NOT NULL REFERENCES characters(id),
    character_b_id      UUID NOT NULL REFERENCES characters(id),
    a_to_b_gold         BIGINT NOT NULL DEFAULT 0 CHECK (a_to_b_gold >= 0),
    b_to_a_gold         BIGINT NOT NULL DEFAULT 0 CHECK (b_to_a_gold >= 0),
    transferred_items   JSONB NOT NULL, -- audit trail of item_instance_ids & quantities
    committed_at        TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE craft_orders (
    id                  UUID PRIMARY KEY DEFAULT gen_random_uuid(),
    requester_id        UUID NOT NULL REFERENCES characters(id) ON DELETE CASCADE,
    -- NULL = public async Work Order on Crafting Board; NOT NULL = targeted live commission
    crafter_id          UUID REFERENCES characters(id) ON DELETE SET NULL,
    recipe_id           TEXT NOT NULL, -- matches data/recipes.toml
    tip_gold            BIGINT NOT NULL DEFAULT 0 CHECK (tip_gold >= 0),
    status              TEXT NOT NULL DEFAULT 'open'
                            CHECK (status IN ('open', 'fulfilled', 'cancelled')),
    output_item_id      UUID REFERENCES item_instances(id) ON DELETE SET NULL,
    created_at          TIMESTAMPTZ NOT NULL DEFAULT now(),
    resolved_at         TIMESTAMPTZ
);

CREATE INDEX idx_craft_orders_open ON craft_orders(status, recipe_id) WHERE status = 'open';

-- Links escrowed item_instances (container = 'escrow') to a craft_order so they cannot be double-spent
CREATE TABLE craft_order_escrow_items (
    craft_order_id      UUID NOT NULL REFERENCES craft_orders(id) ON DELETE CASCADE,
    item_instance_id    UUID NOT NULL UNIQUE REFERENCES item_instances(id) ON DELETE RESTRICT,
    reserved_quantity   INT NOT NULL CHECK (reserved_quantity > 0),
    PRIMARY KEY (craft_order_id, item_instance_id)
);
