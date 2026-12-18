use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

use crate::actions::merchant::{self, MerchantOfferView};

pub async fn index(registry: Inject<GameRegistry>) -> Json<Vec<MerchantOfferView>> {
    Json(merchant::stock(&registry))
}
