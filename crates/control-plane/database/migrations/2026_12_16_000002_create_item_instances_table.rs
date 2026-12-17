use laravel::db::{Driver, Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("item_instances", |table| {
            table.uuid("id").primary();
            table.string("template_id");
            table
                .foreign_uuid("owner_character_id")
                .references("characters")
                .cascade_on_delete();
            table.enumeration("container", ["equipped", "backpack", "bank", "escrow"]);
            table
                .enumeration(
                    "equip_slot",
                    [
                        "weapon", "offhand", "helm", "chest", "boots", "amulet", "ring1", "ring2",
                    ],
                )
                .nullable();
            table.small_integer("slot_index").default(0);
            table.integer("quantity").default(1);
            table.enumeration("bind_state", ["unbound", "party_window", "soulbound"]);
            table.timestamp_tz("tradeable_until").nullable();
            table.jsonb("eligible_party_ids").default("[]");
            table
                .foreign_uuid("crafted_by_character_id")
                .nullable()
                .references("characters")
                .null_on_delete();
            table.timestamps_tz();

            table.index(["owner_character_id", "container"]);
            table.check("item_instances_slot_index_check", col("slot_index").ge(0));
            table.check("item_instances_quantity_check", col("quantity").gt(0));
            table.check(
                "chk_equip_slot_consistency",
                (col("container").eq("equipped") & col("equip_slot").is_not_null())
                    | (col("container").ne("equipped") & col("equip_slot").is_null()),
            );
        })
        .await?;

    // Guarantee a character can never equip two items into the same Paper-Doll slot...
    if tx.driver() == Driver::Postgres {
        tx.query(
            "CREATE UNIQUE INDEX uq_items_equipped_slot \
             ON item_instances (owner_character_id, equip_slot) \
             WHERE container = 'equipped'",
        )
        .statement()
        .await?;
    }

    Ok(())
}
