use laravel::http::Created;
use laravel::prelude::*;
use laravel::str::Uuid;
use rpg_core::registry::GameRegistry;

use crate::actions::trades::{self, ProposeTrade, TradeView};
use crate::models::{Account, TradeOffer};

#[laravel::input]
#[validate(authenticated)]
pub struct StoreTrade {
    pub initiator_id: Uuid,
    pub recipient_id: Uuid,
    #[serde(default)]
    #[validate(max_items(16), distinct)]
    pub offered_item_ids: Vec<Uuid>,
    #[serde(default)]
    #[validate(max_items(16), distinct)]
    pub requested_item_ids: Vec<Uuid>,
    #[serde(default)]
    #[validate(max_value(1_000_000_000))]
    pub offered_gold: u64,
    #[serde(default)]
    #[validate(max_value(1_000_000_000))]
    pub requested_gold: u64,
}

pub async fn index(
    Authenticated(account): Authenticated<Account>,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<Vec<TradeView>>> {
    Ok(Json(trades::list(account.id, &registry).await?))
}

pub async fn store(
    Authenticated(account): Authenticated<Account>,
    registry: Inject<GameRegistry>,
    Valid(input): Valid<StoreTrade>,
) -> laravel::Result<Created<TradeView>> {
    let params = ProposeTrade {
        initiator_id: input.initiator_id,
        recipient_id: input.recipient_id,
        offered_item_ids: input.offered_item_ids,
        requested_item_ids: input.requested_item_ids,
        offered_gold: input.offered_gold,
        requested_gold: input.requested_gold,
    };

    Ok(Created(trades::propose(account.id, params, &registry).await?))
}

pub async fn show(
    Authenticated(account): Authenticated<Account>,
    trade_offer: TradeOffer,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<TradeView>> {
    Ok(Json(trades::show(trade_offer.id, account.id, &registry).await?))
}

pub async fn destroy(
    Authenticated(account): Authenticated<Account>,
    trade_offer: TradeOffer,
    registry: Inject<GameRegistry>,
) -> laravel::Result<Json<TradeView>> {
    Ok(Json(trades::cancel(trade_offer.id, account.id, &registry).await?))
}
