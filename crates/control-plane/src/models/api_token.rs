use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::{self, Uuid};
use laravel::time::Timestamp;
use sha2::{Digest, Sha256};

use crate::models::Account;

#[model]
pub struct ApiToken {
    pub id: Uuid,
    pub account_id: Uuid,
    #[default]
    pub name: String,
    #[serde(skip)]
    pub token_hash: String,
    pub last_used_at: Option<Timestamp>,
    pub expires_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl ApiToken {
    pub fn hash_plaintext(token: &str) -> String {
        hex::encode(Sha256::digest(token.as_bytes()))
    }

    pub fn is_expired(&self) -> bool {
        self.expires_at
            .is_some_and(|expires_at| expires_at <= laravel::now().timestamp())
    }
}

#[factory(ApiToken)]
pub struct ApiTokenFactory;

impl ApiTokenFactory {
    fn definition(_fake: &mut Faker) -> impl IntoCreate<ApiToken> {
        create!(ApiToken {
            account: Account::factory(),
            name: "default",
            token_hash: ApiToken::hash_plaintext(&str::random(64)),
        })
    }
}
