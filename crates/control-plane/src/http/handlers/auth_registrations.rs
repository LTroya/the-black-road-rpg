use laravel::hash::Password;
use laravel::http::Created;
use laravel::prelude::*;

use crate::actions::auth::{self, AuthSession};
use crate::models::Account;

#[laravel::input]
#[validate(anyone)]
pub struct RegisterAccount {
    #[transform(lowercase)]
    #[validate(bail, required, email, max_length(255), unique(Account::email))]
    pub email: String,
    #[validate(
        bail,
        required,
        min_length(3),
        max_length(32),
        alpha_dash,
        unique(Account::username)
    )]
    pub username: String,
    #[validate(required, password)]
    pub password: Password,
    #[validate(max_length(64))]
    pub device_name: Option<String>,
}

pub async fn store(Valid(input): Valid<RegisterAccount>) -> laravel::Result<Created<AuthSession>> {
    let session = auth::register(
        &input.email,
        &input.username,
        &input.password,
        input.device_name.as_deref(),
    )
    .await?;

    Ok(Created(session))
}
