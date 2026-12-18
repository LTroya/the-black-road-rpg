use laravel::db::Transaction;

/// The trade ledger is an append-only audit trail: it keeps each party's id and a name snapshot
/// instead of a foreign key, so deleting a hero never erases (or blocks on) its trade history.
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("trade_ledger", |table| {
            table.drop_foreign(["character_a_id"]);
            table.drop_foreign(["character_b_id"]);
            table.string("character_a_name").nullable();
            table.string("character_b_name").nullable();
            table.index("character_a_id");
            table.index("character_b_id");
        })
        .await?;

    tx.query(
        "UPDATE trade_ledger AS l \
         SET character_a_name = a.name, character_b_name = b.name \
         FROM characters AS a, characters AS b \
         WHERE a.id = l.character_a_id AND b.id = l.character_b_id",
    )
    .statement()
    .await?;

    Ok(())
}
