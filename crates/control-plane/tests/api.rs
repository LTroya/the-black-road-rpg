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
    app.get("/api/catalog").await.assert_ok().assert_json_path("classes", 6);
}

#[laravel::test]
async fn the_api_lists_recipes_with_readable_names(app: Application) {
    let response = app.get("/api/catalog/recipes").await;
    let recipes = response.assert_ok().json();
    let cudgel = recipes
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["id"] == "forge_grovewarden_cudgel")
        .expect("cudgel recipe is listed");
    assert_eq!(cudgel["output_name"], "Grovewarden Cudgel");
    assert_eq!(cudgel["profession"], "blacksmith");
    assert_eq!(cudgel["ingredient_names"][0], "Living Bark");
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
