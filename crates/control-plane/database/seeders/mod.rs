use laravel::db::seeder;
use laravel::model::create;

use crate::models::Account;

#[seeder(default, without_events)]
pub async fn database() -> laravel::Result<()> {
    create!(Account::factory() {
        username: "test_hero",
        email: "test@example.com",
    })
    .await?;

    Ok(())
}
