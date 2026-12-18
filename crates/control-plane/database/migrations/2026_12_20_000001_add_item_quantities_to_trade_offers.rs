use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("trade_offers", |table| {
            table.jsonb("item_quantities").default("{}");
        })
        .await?;

    Ok(())
}
