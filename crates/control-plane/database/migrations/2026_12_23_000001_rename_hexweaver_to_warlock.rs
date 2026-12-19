use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.query("UPDATE characters SET class_id = 'warlock' WHERE class_id = 'hexweaver'")
        .statement()
        .await?;

    Ok(())
}
