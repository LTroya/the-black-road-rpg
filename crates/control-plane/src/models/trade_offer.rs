use std::collections::BTreeMap;

use laravel::db::Json;
use laravel::model::model;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TradeStatus {
    Pending,
    Completed,
    Cancelled,
}

#[model]
pub struct TradeOffer {
    pub id: Uuid,
    pub initiator_id: Uuid,
    pub recipient_id: Uuid,
    #[default]
    pub offered_item_ids: Json<Vec<Uuid>>,
    #[default]
    pub requested_item_ids: Json<Vec<Uuid>>,
    /// Stack sizes when the trade was proposed; a stack that changed since refuses the trade.
    #[default]
    pub item_quantities: Json<BTreeMap<Uuid, i32>>,
    #[default]
    pub offered_gold: i64,
    #[default]
    pub requested_gold: i64,
    #[default]
    pub status: TradeStatus,
    pub ledger_id: Option<Uuid>,
    pub resolved_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
