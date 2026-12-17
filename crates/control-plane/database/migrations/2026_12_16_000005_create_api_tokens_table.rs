use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("api_tokens", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("account_id")
                .references("accounts")
                .cascade_on_delete();
            table.string("name").default("default");
            table.string("token_hash").unique();
            table.timestamp_tz("last_used_at").nullable();
            table.timestamp_tz("expires_at").nullable();
            table.timestamps_tz();

            table.index("account_id");
        })
        .await
}
