use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("lobbies", |table| {
            table.uuid("id").primary();
            table.string("name");
            table
                .foreign_uuid("host_account_id")
                .references("accounts");
            table
                .enumeration("status", ["open", "in_progress", "closed"])
                .default("open");
            table.small_integer("max_players").default(8);
            table.boolean("classic_raid_mode").default(false);
            table.boolean("allow_duplicate_classes").default(true);
            table.boolean("dynamic_scaling").default(true);
            table.string("game_server_addr").nullable();
            table.timestamp_tz("started_at").nullable();
            table.timestamps_tz();

            table.check(
                "lobbies_max_players_check",
                col("max_players").ge(1) & col("max_players").le(8),
            );
        })
        .await?;

    tx.schema()
        .create("lobby_members", |table| {
            table
                .foreign_uuid("lobby_id")
                .references("lobbies")
                .cascade_on_delete();
            table
                .foreign_uuid("character_id")
                .references("characters")
                .cascade_on_delete();
            table.boolean("is_ready").default(false);
            table.timestamp_tz("joined_at").use_current();

            table.primary(["lobby_id", "character_id"]);
        })
        .await
}
