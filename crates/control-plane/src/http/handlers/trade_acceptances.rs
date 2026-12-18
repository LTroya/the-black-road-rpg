use laravel::prelude::*;
use rpg_core::registry::GameRegistry;

use crate::actions::trades::{self, TradeView};
use crate::models::{Account, TradeOffer};

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    trade_offer: TradeOffer,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<TradeView>> {
    Ok(Json(trades::accept(trade_offer.id, account.id, &registry).await?))
}
