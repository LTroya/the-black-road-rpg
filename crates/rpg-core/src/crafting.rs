use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::{CharacterId, CraftOrderId, ItemInstanceId, ItemTemplateId, RecipeId};
use crate::items::BindPolicy;

/// Each character can learn at most 2 professions, encouraging players to seek out
/// Blacksmiths, Armorsmiths, Alchemists, etc.
pub const MAX_PROFESSIONS_PER_CHARACTER: usize = 2;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfessionKind {
    Blacksmith,
    Armorsmith,
    Alchemist,
    Jewelcrafter,
    Enchanter,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CharacterProfession {
    pub character_id: CharacterId,
    pub profession: ProfessionKind,
    pub level: u16,
    pub xp: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeIngredient {
    pub item_template_id: ItemTemplateId,
    pub quantity: u32,
}

/// Data-driven crafting recipe loaded from `data/recipes.toml`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecipeDef {
    pub id: RecipeId,
    pub display_name: String,
    pub profession: ProfessionKind,
    pub required_profession_level: u16,
    pub profession_xp_gain: u64,
    pub ingredients: Vec<RecipeIngredient>,
    pub output_item_id: ItemTemplateId,
    #[serde(default = "default_output_qty")]
    pub output_quantity: u32,
    pub output_bind_policy: BindPolicy,
}

fn default_output_qty() -> u32 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CraftOrderStatus {
    Open,
    Fulfilled,
    Cancelled,
}

/// Represents either a live in-lobby Craft Commission or an async Crafting Board Work Order.
/// Materials stay owned by `requester_id` in `ContainerKind::Escrow` until atomically consumed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CraftOrder {
    pub id: CraftOrderId,
    pub requester_id: CharacterId,
    /// `Some(crafter)` for a targeted live commission; `None` for a public Work Order.
    pub crafter_id: Option<CharacterId>,
    pub recipe_id: RecipeId,
    pub tip_gold: u64,
    pub escrowed_item_ids: Vec<ItemInstanceId>,
    pub status: CraftOrderStatus,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProfessionError {
    #[error("character already knows the maximum of {MAX_PROFESSIONS_PER_CHARACTER} professions")]
    ProfessionCapReached,
    #[error("character already knows profession {0:?}")]
    AlreadyLearned(ProfessionKind),
    #[error("crafter does not know required profession {0:?}")]
    MissingProfession(ProfessionKind),
    #[error("crafter profession level {actual} is below required level {required}")]
    ProfessionLevelTooLow { required: u16, actual: u16 },
    #[error("craft order is not open (current status: {0:?})")]
    OrderNotOpen(CraftOrderStatus),
    #[error("craft order is assigned to a different crafter")]
    CrafterMismatch,
}

/// Enforces the 2-profession cap before inserting a new profession row in Layer 1.
pub fn validate_learn_profession(
    existing: &[CharacterProfession],
    new_profession: ProfessionKind,
) -> Result<(), ProfessionError> {
    if existing.iter().any(|p| p.profession == new_profession) {
        return Err(ProfessionError::AlreadyLearned(new_profession));
    }
    if existing.len() >= MAX_PROFESSIONS_PER_CHARACTER {
        return Err(ProfessionError::ProfessionCapReached);
    }
    Ok(())
}

/// Validates whether a crafter can fulfill a live commission or async Work Order.
pub fn validate_fulfill_craft_order(
    order: &CraftOrder,
    recipe: &RecipeDef,
    crafter_id: CharacterId,
    crafter_professions: &[CharacterProfession],
) -> Result<(), ProfessionError> {
    if order.status != CraftOrderStatus::Open {
        return Err(ProfessionError::OrderNotOpen(order.status));
    }
    if let Some(assigned) = order.crafter_id {
        if assigned != crafter_id {
            return Err(ProfessionError::CrafterMismatch);
        }
    }
    let prof = crafter_professions
        .iter()
        .find(|p| p.profession == recipe.profession)
        .ok_or(ProfessionError::MissingProfession(recipe.profession))?;

    if prof.level < recipe.required_profession_level {
        return Err(ProfessionError::ProfessionLevelTooLow {
            required: recipe.required_profession_level,
            actual: prof.level,
        });
    }
    Ok(())
}
