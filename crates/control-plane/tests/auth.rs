use app::models::{Account, ApiToken};
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn accounts_can_register_and_authenticate_with_bearer_token(
    app: Application,
) -> laravel::Result<()> {
    let response = app
        .post("/api/auth/register")
        .json(json!({
            "email": "Spartan@BlackRoad.gg",
            "username": "leonidas",
            "password": "StrongPassword123!",
            "device_name": "godot-linux",
        }))
        .await;

    response
        .assert_created()
        .assert_json_path("token_type", "Bearer")
        .assert_json_path("account.email", "spartan@blackroad.gg")
        .assert_json_path("account.username", "leonidas")
        .assert_json_missing_path("account.password")
        .assert_json_missing_path("account.remember_token");

    let body = response.json();
    let token = body["token"].as_str().expect("plaintext token returned");
    assert_eq!(token.len(), 64);

    app.assert_database_has(
        "api_tokens",
        json!({
            "name": "godot-linux",
            "token_hash": ApiToken::hash_plaintext(token),
        }),
    )
    .await;

    app.get("/api/auth/me")
        .token(token)
        .await
        .assert_ok()
        .assert_json_path("email", "spartan@blackroad.gg")
        .assert_json_path("username", "leonidas");

    Ok(())
}

#[laravel::test]
async fn registration_rejects_duplicate_email_username_and_invalid_input(
    app: Application,
) -> laravel::Result<()> {
    let existing = create!(Account::factory() {
        email: "hero@blackroad.gg",
        username: "existing_hero",
    })
    .await?;

    app.post("/api/auth/register")
        .json(json!({
            "email": existing.email.to_uppercase(),
            "username": existing.username,
            "password": "short",
        }))
        .await
        .assert_unprocessable()
        .assert_invalid(&["email", "username", "password"]);

    Ok(())
}

#[laravel::test]
async fn accounts_can_log_in_and_log_out_revoking_the_token(
    app: Application,
) -> laravel::Result<()> {
    let account = create!(Account::factory() {
        email: "cleric@blackroad.gg",
        username: "healer_one",
        password: "SecretPassword123!",
    })
    .await?;

    let login = app
        .post("/api/auth/login")
        .json(json!({
            "email": "Cleric@BlackRoad.gg",
            "password": "SecretPassword123!",
            "device_name": "desktop",
        }))
        .await;

    login
        .assert_ok()
        .assert_json_path("account.id", account.id.to_string())
        .assert_json_path("token_type", "Bearer");

    let token = login.json()["token"]
        .as_str()
        .expect("token returned")
        .to_owned();

    app.post("/api/auth/logout")
        .token(&token)
        .await
        .assert_no_content();

    app.assert_database_missing(
        "api_tokens",
        json!({ "token_hash": ApiToken::hash_plaintext(&token) }),
    )
    .await;

    app.get("/api/auth/me")
        .token(&token)
        .await
        .assert_unauthorized();

    Ok(())
}

#[laravel::test]
async fn login_rejects_wrong_password_and_throttles_repeated_failures(
    app: Application,
) -> laravel::Result<()> {
    let account = create!(Account::factory() {
        email: "assassin@blackroad.gg",
        password: "CorrectPassword123!",
    })
    .await?;

    for _ in 0..5 {
        app.post("/api/auth/login")
            .with_ip([198, 51, 100, 42])
            .json(json!({
                "email": account.email,
                "password": "WrongPassword123!",
            }))
            .await
            .assert_unprocessable()
            .assert_invalid(&["email"]);
    }

    app.post("/api/auth/login")
        .with_ip([198, 51, 100, 42])
        .json(json!({
            "email": account.email,
            "password": "CorrectPassword123!",
        }))
        .await
        .assert_too_many_requests();

    Ok(())
}

#[laravel::test]
async fn protected_endpoints_reject_missing_invalid_and_expired_tokens(
    app: Application,
) -> laravel::Result<()> {
    app.get("/api/auth/me").await.assert_unauthorized();
    app.get("/api/auth/me")
        .token("not-a-real-token")
        .await
        .assert_unauthorized();

    let account = Account::factory().create().await?;
    let expired_plaintext = "expired-token-value-1234567890";
    create!(ApiToken {
        account: &account,
        name: "expired",
        token_hash: ApiToken::hash_plaintext(expired_plaintext),
        expires_at: laravel::now().minus(1.minute()),
    })
    .await?;

    app.get("/api/auth/me")
        .token(expired_plaintext)
        .await
        .assert_unauthorized();

    Ok(())
}
