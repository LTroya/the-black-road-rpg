use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

use crate::actions::craft_orders::{self, CraftOrderView};
use crate::models::{Account, CraftOrder};

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    craft_order: CraftOrder,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<CraftOrderView>> {
    Ok(Json(
        craft_orders::fulfill(craft_order.id, account.id, &registry).await?,
    ))
}
