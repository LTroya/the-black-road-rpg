use laravel::prelude::*;
use laravel::str::Uuid;
use rpg_core::registry::GameRegistry;

use crate::actions::craft_orders::{self, WorkOrderView};
use crate::models::Account;

#[laravel::query]
pub struct BoardFilter {
    pub crafter_id: Option<Uuid>,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    registry: Inject<GameRegistry>,
    Query(filter): Query<BoardFilter>,
) -> laravel::Result<Json<Vec<WorkOrderView>>> {
    Ok(Json(
        craft_orders::board(account.id, filter.crafter_id, &registry).await?,
    ))
}
