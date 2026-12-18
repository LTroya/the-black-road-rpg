use laravel::db::{Driver, Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("trade_offers", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("initiator_id")
                .references("characters")
                .cascade_on_delete();
            table
                .foreign_uuid("recipient_id")
                .references("characters")
                .cascade_on_delete();
            table.jsonb("offered_item_ids").default("[]");
            table.jsonb("requested_item_ids").default("[]");
            table.big_integer("offered_gold").default(0);
            table.big_integer("requested_gold").default(0);
            table
                .enumeration("status", ["pending", "completed", "cancelled"])
                .default("pending");
            table
                .foreign_uuid("ledger_id")
                .nullable()
                .references("trade_ledger")
                .null_on_delete();
            table.timestamp_tz("resolved_at").nullable();
            table.timestamps_tz();

            table.index(["recipient_id", "status"]);
            table.index(["initiator_id", "status"]);
            table.check("trade_offers_offered_gold_check", col("offered_gold").ge(0));
            table.check("trade_offers_requested_gold_check", col("requested_gold").ge(0));
            table.check(
                "trade_offers_distinct_parties_check",
                col("initiator_id").ne(col("recipient_id")),
            );
        })
        .await?;

    tx.schema()
        .create("loot_checkpoints", |table| {
            table.uuid("id").primary();
            table.foreign_uuid("lobby_id").references("lobbies").cascade_on_delete();
            table.string("reason");
            table.integer("drops_count").default(0);
            table.big_integer("gold_total").default(0);
            table.timestamp_tz("issued_at");
            table.timestamp_tz("received_at").use_current();

            table.index(["lobby_id"]);
        })
        .await?;

    tx.schema()
        .alter("craft_orders", |table| {
            table
                .foreign_uuid("lobby_id")
                .nullable()
                .references("lobbies")
                .null_on_delete();
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        tx.query(
            "CREATE INDEX idx_item_instances_owner_template \
             ON item_instances (owner_character_id, template_id) \
             WHERE container IN ('backpack', 'bank')",
        )
        .statement()
        .await?;
    }

    Ok(())
}
