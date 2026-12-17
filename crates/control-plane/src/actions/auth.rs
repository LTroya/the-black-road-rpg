use laravel::db;
use laravel::hash::{self, Password};
use laravel::model::{create, update};
use laravel::prelude::*;
use laravel::rate_limit::{self, Limit};
use laravel::str::{self, Uuid};
use laravel::validation::invalid;
use serde::Serialize;

use crate::models::{Account, ApiToken};

#[derive(Serialize)]
pub struct AuthSession {
    pub account: Account,
    pub token: String,
    pub token_type: &'static str,
}

pub async fn register(
    email: &str,
    username: &str,
    password: &Password,
    device_name: Option<&str>,
) -> laravel::Result<AuthSession> {
    let token_name = normalize_token_name(device_name);

    db::transaction(async |_| {
        let account = match create!(Account {
            email,
            username,
            password,
        })
        .await
        {
            Ok(account) => account,
            Err(error) if db::is_unique_violation(&error) => {
                invalid!(email => "An account with this email or username already exists.");
            }
            Err(error) => return Err(error),
        };

        let token = issue_token(&account, token_name).await?;

        Ok(AuthSession {
            account,
            token,
            token_type: "Bearer",
        })
    })
    .await
}

pub async fn login(
    email: &str,
    password: &Password,
    device_name: Option<&str>,
    client_ip: &str,
) -> laravel::Result<AuthSession> {
    let key = format!("api-login:{}|{client_ip}", email.ascii().to_lowercase());
    rate_limit::attempt(&key, Limit::per_minute(5)).await??;

    let Some(mut account) = Account::first_where(Account::email.eq(email)).await? else {
        invalid!(email => "These credentials do not match our records.");
    };

    if !hash::check(password, &account.password).await {
        invalid!(email => "These credentials do not match our records.");
    }

    if hash::needs_rehash(&account.password) {
        update!(account { password }).await?;
    }

    rate_limit::clear(&key).await?;

    let token = issue_token(&account, normalize_token_name(device_name)).await?;

    Ok(AuthSession {
        account,
        token,
        token_type: "Bearer",
    })
}

pub async fn issue_token(account: &Account, name: &str) -> laravel::Result<String> {
    let plaintext = str::random(64);
    let token_hash = ApiToken::hash_plaintext(&plaintext);

    create!(ApiToken {
        account,
        name,
        token_hash,
    })
    .await?;

    Ok(plaintext)
}

pub async fn revoke_token(token_id: Uuid) -> laravel::Result<()> {
    ApiToken::query()
        .filter(ApiToken::id.eq(token_id))
        .delete()
        .await?;

    Ok(())
}

fn normalize_token_name(device_name: Option<&str>) -> &str {
    device_name
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or("default")
}
