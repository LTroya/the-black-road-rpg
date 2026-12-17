use laravel::auth::RequestGuard;
use laravel::container::singleton;
use laravel::model::update;
use laravel::prelude::*;
use laravel::str::Uuid;

use crate::models::{Account, ApiToken};

#[derive(Clone, Copy, Debug)]
pub struct CurrentApiToken(pub Uuid);

#[singleton]
pub struct ApiTokenGuard;

impl RequestGuard for ApiTokenGuard {
    type User = Account;

    async fn user(&self, request: &mut Request) -> laravel::Result<Option<Account>> {
        let Some(plaintext) = request.bearer_token() else {
            return Ok(None);
        };

        let token_hash = ApiToken::hash_plaintext(plaintext);
        let Some(mut token) = ApiToken::query()
            .filter(ApiToken::token_hash.eq(token_hash))
            .with(ApiToken::account)
            .first()
            .await?
        else {
            return Ok(None);
        };

        if token.is_expired() {
            return Ok(None);
        }

        let account: Account = (*token.account).clone();
        let token_id = token.id;
        update!(token { last_used_at: laravel::now() }).await?;
        request.extensions_mut().insert(CurrentApiToken(token_id));

        Ok(Some(account))
    }
}
