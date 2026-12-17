use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("accounts", |table| {
            table.uuid("id").primary();
            table.string("email").unique();
            table.string("username").unique();
            table.timestamp_tz("email_verified_at").nullable();
            table.string("password");
            table.remember_token();
            table.timestamps_tz();
        })
        .await
}
