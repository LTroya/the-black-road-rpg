use laravel::db::{Transaction, col};

pub async fn migrate(tx: &mut Transaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("characters", |table| {
            table.uuid("id").primary();
            table
                .foreign_uuid("account_id")
                .references("accounts")
                .cascade_on_delete();
            table.string("name").unique();
            table.string("class_id");
            table.small_integer("level").default(1);
            table.big_integer("xp").default(0);
            table.big_integer("gold").default(0);
            table.integer("alloc_strength").default(0);
            table.integer("alloc_agility").default(0);
            table.integer("alloc_intelligence").default(0);
            table
                .jsonb("unlocked_waypoints")
                .default(r#"["sanctuary_town"]"#);
            table.uuid("active_lobby_id").nullable();
            table.timestamps_tz();

            table.index("account_id");
            table.check(
                "characters_level_check",
                col("level").ge(1) & col("level").le(100),
            );
            table.check("characters_xp_check", col("xp").ge(0));
            table.check("characters_gold_check", col("gold").ge(0));
            table.check(
                "characters_alloc_strength_check",
                col("alloc_strength").ge(0),
            );
            table.check("characters_alloc_agility_check", col("alloc_agility").ge(0));
            table.check(
                "characters_alloc_intelligence_check",
                col("alloc_intelligence").ge(0),
            );
        })
        .await?;

    tx.schema()
        .create("character_professions", |table| {
            table
                .foreign_uuid("character_id")
                .references("characters")
                .cascade_on_delete();
            table.enumeration(
                "profession",
                [
                    "blacksmith",
                    "armorsmith",
                    "alchemist",
                    "jewelcrafter",
                    "enchanter",
                ],
            );
            table.small_integer("level").default(1);
            table.big_integer("xp").default(0);
            table.timestamp_tz("learned_at").use_current();

            table.primary(["character_id", "profession"]);
            table.check("character_professions_level_check", col("level").ge(1));
            table.check("character_professions_xp_check", col("xp").ge(0));
        })
        .await
}
