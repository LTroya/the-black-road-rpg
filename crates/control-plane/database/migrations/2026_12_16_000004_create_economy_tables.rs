use laravel::db::{Driver, Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("trade_ledger", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("lobby_id")
                .nullable()
                .references("lobbies")
                .null_on_delete();
            table
                .foreign_uuid("character_a_id")
                .references("characters");
            table
                .foreign_uuid("character_b_id")
                .references("characters");
            table.big_integer("a_to_b_gold").default(0);
            table.big_integer("b_to_a_gold").default(0);
            table.jsonb("transferred_items");
            table.timestamp_tz("committed_at").use_current();

            table.check("trade_ledger_a_to_b_gold_check", col("a_to_b_gold").ge(0));
            table.check("trade_ledger_b_to_a_gold_check", col("b_to_a_gold").ge(0));
        })
        .await?;

    tx.schema()
        .create("craft_orders", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("requester_id")
                .references("characters")
                .cascade_on_delete();
            table
                .foreign_uuid("crafter_id")
                .nullable()
                .references("characters")
                .null_on_delete();
            table.string("recipe_id");
            table.big_integer("tip_gold").default(0);
            table
                .enumeration("status", ["open", "fulfilled", "cancelled"])
                .default("open");
            table
                .foreign_uuid("output_item_id")
                .nullable()
                .references("item_instances")
                .null_on_delete();
            table.timestamp_tz("resolved_at").nullable();
            table.timestamps_tz();

            table.check("craft_orders_tip_gold_check", col("tip_gold").ge(0));
        })
        .await?;

    if tx.driver() == Driver::Postgres {
        tx.query(
            "CREATE INDEX idx_craft_orders_open \
             ON craft_orders (status, recipe_id) \
             WHERE status = 'open'",
        )
        .statement()
        .await?;
    }

    tx.schema()
        .create("craft_order_escrow_items", |table| {
            table
                .foreign_uuid("craft_order_id")
                .references("craft_orders")
                .cascade_on_delete();
            table
                .foreign_uuid("item_instance_id")
                .unique()
                .references("item_instances")
                .restrict_on_delete();
            table.integer("reserved_quantity");

            table.primary(["craft_order_id", "item_instance_id"]);
            table.check(
                "craft_order_escrow_items_reserved_quantity_check",
                col("reserved_quantity").gt(0),
            );
        })
        .await
}
