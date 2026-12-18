use laravel::db::Transaction;

/// Town actions a hero takes through Layer 1 while its match runs, for the game server's room to
/// pick up with its next heartbeat (`RoomReportReply.changes`).
pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("room_sync_changes", |table| {
            table.id();
            table.foreign_uuid("lobby_id").references("lobbies").cascade_on_delete();
            table
                .foreign_uuid("character_id")
                .references("characters")
                .cascade_on_delete();
            table.jsonb("change");
            table.timestamp_tz("created_at").use_current();

            table.index(["lobby_id", "id"]);
        })
        .await?;

    Ok(())
}
