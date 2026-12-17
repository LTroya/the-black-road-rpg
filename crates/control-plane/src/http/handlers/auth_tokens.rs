use laravel::hash::Password;
use laravel::http::NoContent;
use laravel::prelude::*;
use laravel::validation::ValidRequest;

use crate::actions::auth::{self, AuthSession};
use crate::http::guards::CurrentApiToken;
use crate::models::Account;

#[laravel::input]
#[validate(anyone)]
pub struct LoginCredentials {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[validate(max_length(64))]
    pub device_name: Option<String>,
}

pub async fn show(Authenticated(account): Authenticated<Account>) -> Json<Account> {
    Json(account)
}

pub async fn store(input: ValidRequest<LoginCredentials>) -> laravel::Result<Json<AuthSession>> {
    let (credentials, request) = input.into_parts();
    let client_ip = request.ip().to_string();

    let session = auth::login(
        &credentials.email,
        &credentials.password,
        credentials.device_name.as_deref(),
        &client_ip,
    )
    .await?;

    Ok(Json(session))
}

pub async fn destroy(
    Authenticated(_account): Authenticated<Account>,
    request: Request,
) -> laravel::Result<NoContent> {
    if let Some(current) = request.extension::<CurrentApiToken>().copied() {
        auth::revoke_token(current.0).await?;
    }

    Ok(NoContent)
}
