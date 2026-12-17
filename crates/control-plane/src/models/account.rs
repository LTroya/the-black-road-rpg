use laravel::auth::{Authenticatable, RememberToken};
use laravel::hash::PasswordHash;
use laravel::model::{Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;

#[model]
#[derive(Authenticatable)]
pub struct Account {
    pub id: Uuid,
    pub email: String,
    pub username: String,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

#[factory(Account)]
pub struct AccountFactory;

impl AccountFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Account> {
        create!(Account {
            email: fake.unique().email(),
            username: fake.unique().user_name(),
            email_verified_at: laravel::now(),
            password: "password",
        })
    }

    pub fn unverified(self) -> Self {
        self.state(|account, _| account.email_verified_at(None::<Timestamp>))
    }
}
