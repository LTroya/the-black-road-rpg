use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("lobbies", |table| {
            table.timestamp_tz("room_seen_at").nullable();
            table.timestamp_tz("close_requested_at").nullable();
        })
        .await?;

    Ok(())
}
