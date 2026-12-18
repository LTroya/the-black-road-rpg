use laravel::prelude::*;
use laravel::str::Uuid;
use rpg_core::registry::GameRegistry;

use crate::actions::craft_orders::{self, CraftOrderView};
use crate::models::{Account, CraftOrder};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreFulfillment {
    /// Required for board Work Orders: which of the caller's characters crafts it.
    #[serde(default)]
    pub crafter_id: Option<Uuid>,
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    craft_order: CraftOrder,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<StoreFulfillment>,
) -> laravel::Result<Json<CraftOrderView>> {
    Ok(Json(
        craft_orders::fulfill(craft_order.id, account.id, input.crafter_id, &registry).await?,
    ))
}
