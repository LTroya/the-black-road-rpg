use laravel::model::model;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use rpg_core::crafting;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum CraftOrderStatus {
    Open,
    Fulfilled,
    Cancelled,
}

impl From<CraftOrderStatus> for crafting::CraftOrderStatus {
    fn from(status: CraftOrderStatus) -> Self {
        match status {
            CraftOrderStatus::Open => Self::Open,
            CraftOrderStatus::Fulfilled => Self::Fulfilled,
            CraftOrderStatus::Cancelled => Self::Cancelled,
        }
    }
}

#[model]
pub struct CraftOrder {
    pub id: Uuid,
    pub requester_id: Uuid,
    pub crafter_id: Option<Uuid>,
    pub lobby_id: Option<Uuid>,
    pub recipe_id: String,
    #[default]
    pub tip_gold: i64,
    #[default]
    pub status: CraftOrderStatus,
    pub output_item_id: Option<Uuid>,
    pub resolved_at: Option<Timestamp>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}
