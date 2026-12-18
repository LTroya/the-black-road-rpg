use app::models::{Account, Character};
use laravel::testing::prelude::*;

#[laravel::test]
async fn characters_learn_at_most_two_professions(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;
    let hero = Character::factory().for_(Character::account, &account).create().await?;
    let url = format!("/api/characters/{}/professions", hero.id);

    app.post(&url)
        .acting_as(&account)
        .json(json!({ "profession": "blacksmith" }))
        .await
        .assert_created()
        .assert_json_path("max_professions", 2)
        .assert_json_path("professions.0.profession", "blacksmith")
        .assert_json_path("professions.0.level", 1);

    app.post(&url)
        .acting_as(&account)
        .json(json!({ "profession": "blacksmith" }))
        .await
        .assert_status(409);

    app.post(&url)
        .acting_as(&account)
        .json(json!({ "profession": "alchemist" }))
        .await
        .assert_created();

    app.post(&url)
        .acting_as(&account)
        .json(json!({ "profession": "enchanter" }))
        .await
        .assert_status(409);
    app.assert_database_missing(
        "character_professions",
        json!({ "character_id": hero.id, "profession": "enchanter" }),
    )
    .await;

    app.post(&url)
        .acting_as(&account)
        .json(json!({ "profession": "necromancer" }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["profession"]);

    app.delete(format!("{url}/alchemist"))
        .acting_as(&account)
        .await
        .assert_ok();
    app.post(&url)
        .acting_as(&account)
        .json(json!({ "profession": "enchanter" }))
        .await
        .assert_created();

    app.get(&url)
        .acting_as(&account)
        .await
        .assert_ok()
        .assert_json_path("professions.1.profession", "enchanter");

    let stranger = Account::factory().create().await?;
    app.get(&url).acting_as(&stranger).await.assert_not_found();
    app.post(&url)
        .acting_as(&stranger)
        .json(json!({ "profession": "jewelcrafter" }))
        .await
        .assert_not_found();
    app.delete(format!("{url}/blacksmith"))
        .acting_as(&stranger)
        .await
        .assert_not_found();

    Ok(())
}
