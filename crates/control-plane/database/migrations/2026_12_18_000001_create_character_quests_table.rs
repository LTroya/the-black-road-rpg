use laravel::db::Transaction;

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("character_quests", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("character_id")
                .references("characters")
                .cascade_on_delete();
            table.string("quest_id");
            table
                .enumeration("status", ["active", "completed", "turned_in"])
                .default("active");
            table.jsonb("progress").default("[]");
            table.timestamp_tz("accepted_at").use_current();
            table.timestamp_tz("completed_at").nullable();
            table.timestamp_tz("turned_in_at").nullable();

            table.unique(["character_id", "quest_id"]);
        })
        .await?;

    Ok(())
}
