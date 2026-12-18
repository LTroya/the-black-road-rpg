use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("characters", |table| {
            table.integer("paid_respecs").default(0);
        })
        .await?;

    Ok(())
}
