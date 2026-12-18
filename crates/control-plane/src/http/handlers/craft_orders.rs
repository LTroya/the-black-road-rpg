use laravel::http::Created;
use laravel::prelude::*;
use laravel::str::Uuid;
use rpg_core::registry::GameRegistry;

use crate::actions::craft_orders::{self, CommissionParams, CraftOrderView};
use crate::models::{Account, CraftOrder};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreCraftOrder {
    pub requester_id: Uuid,
    /// Leave out to post a public Work Order to the Crafting Board.
    #[serde(default)]
    pub crafter_id: Option<Uuid>,
    #[validate(required, max_length(128))]
    pub recipe_id: String,
    #[serde(default)]
    #[validate(max_value(1_000_000_000))]
    pub tip_gold: u64,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<Vec<CraftOrderView>>> {
    Ok(Json(craft_orders::list(account.id, &registry).await?))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<StoreCraftOrder>,
) -> laravel::Result<Created<CraftOrderView>> {
    let params = CommissionParams {
        requester_id: input.requester_id,
        crafter_id: input.crafter_id,
        recipe_id: input.recipe_id,
        tip_gold: input.tip_gold,
    };

    Ok(Created(craft_orders::create(account.id, params, &registry).await?))
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    craft_order: CraftOrder,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<CraftOrderView>> {
    Ok(Json(craft_orders::show(craft_order.id, account.id, &registry).await?))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    craft_order: CraftOrder,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<CraftOrderView>> {
    Ok(Json(craft_orders::cancel(craft_order.id, account.id, &registry).await?))
}
