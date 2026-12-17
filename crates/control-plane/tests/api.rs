use app::models::Account;
use laravel::testing::prelude::*;

#[laravel::test]
async fn the_api_reports_laravels_version(app: Application) {
    app.get("/api/version")
        .await
        .assert_ok()
        .assert_json(json!({ "laravel": laravel::VERSION }));
}

#[laravel::test]
async fn the_api_exposes_the_loaded_rpg_catalog_summary(app: Application) {
    app.get("/api/catalog").await.assert_ok().assert_json_path("classes", 4);
}

#[laravel::test]
async fn accounts_can_be_created_with_uuid_keys(app: Application) -> laravel::Result<()> {
    let account = Account::factory().create().await?;

    app.assert_model_exists(&account).await;
    app.assert_database_has(
        "accounts",
        json!({ "id": account.id.to_string(), "email": account.email, "username": account.username }),
    )
    .await;

    Ok(())
}
