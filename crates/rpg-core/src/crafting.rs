use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::{CharacterId, CraftOrderId, ItemInstanceId, ItemTemplateId, RecipeId};
use crate::items::BindPolicy;

/// Each character can learn at most 2 professions, encouraging players to seek out
/// Blacksmiths, Armorsmiths, Alchemists, etc.
pub const MAX_PROFESSIONS_PER_CHARACTER: usize = 2;
pub const PROFESSION_XP_PER_LEVEL: u64 = 1000;
pub const MAX_PROFESSION_LEVEL: u16 = 100;
/// Public Crafting Board orders a single character may keep open at once.
pub const MAX_OPEN_WORK_ORDERS: usize = 5;

/// Level reached after accumulating `xp`; never lowers a level granted some other way.
pub fn profession_level_after_xp(current_level: u16, xp: u64) -> u16 {
    let earned = 1 + xp / PROFESSION_XP_PER_LEVEL;
    let earned = u16::try_from(earned).unwrap_or(MAX_PROFESSION_LEVEL);
    current_level.max(earned).min(MAX_PROFESSION_LEVEL)
}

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

/// A stack the requester could commit to escrow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EscrowCandidate {
    pub item_id: ItemInstanceId,
    pub template_id: ItemTemplateId,
    pub quantity: u32,
}

/// How much of one stack gets reserved; a partial take splits the stack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EscrowTake {
    pub item_id: ItemInstanceId,
    pub quantity: u32,
    pub whole_stack: bool,
}

#[derive(Debug, Error, PartialEq, Eq)]
#[error("missing ingredient {template_id}: need {required}, have {available}")]
pub struct MissingIngredient {
    pub template_id: ItemTemplateId,
    pub required: u32,
    pub available: u32,
}

/// Picks stacks (in the order given) that cover every recipe ingredient exactly.
pub fn plan_escrow(
    recipe: &RecipeDef,
    candidates: &[EscrowCandidate],
) -> Result<Vec<EscrowTake>, MissingIngredient> {
    let mut left: Vec<u32> = candidates.iter().map(|c| c.quantity).collect();
    let mut takes: Vec<EscrowTake> = Vec::new();
    for ingredient in &recipe.ingredients {
        let mut remaining = ingredient.quantity;
        for (index, stack) in candidates.iter().enumerate() {
            if remaining == 0 {
                break;
            }
            if stack.template_id != ingredient.item_template_id || left[index] == 0 {
                continue;
            }
            let quantity = remaining.min(left[index]);
            left[index] -= quantity;
            remaining -= quantity;
            match takes.iter_mut().find(|t| t.item_id == stack.item_id) {
                Some(take) => take.quantity += quantity,
                None => takes.push(EscrowTake {
                    item_id: stack.item_id,
                    quantity,
                    whole_stack: false,
                }),
            }
        }
        if remaining > 0 {
            let available = candidates
                .iter()
                .filter(|c| c.template_id == ingredient.item_template_id)
                .map(|c| c.quantity)
                .sum();
            return Err(MissingIngredient {
                template_id: ingredient.item_template_id.clone(),
                required: ingredient.quantity,
                available,
            });
        }
    }
    for take in &mut takes {
        take.whole_stack = candidates
            .iter()
            .any(|c| c.item_id == take.item_id && c.quantity == take.quantity);
    }
    Ok(takes)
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
    #[error(
        "a character can keep at most {MAX_OPEN_WORK_ORDERS} Work Orders open on the Crafting Board"
    )]
    TooManyOpenWorkOrders,
    #[error("you cannot fulfill your own Work Order with the same character")]
    OwnWorkOrder,
}

/// Caps how many public Work Orders a requester keeps on the board (live commissions are exempt).
pub fn validate_post_work_order(open_work_orders: usize) -> Result<(), ProfessionError> {
    if open_work_orders >= MAX_OPEN_WORK_ORDERS {
        return Err(ProfessionError::TooManyOpenWorkOrders);
    }
    Ok(())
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
    if let Some(assigned) = order.crafter_id
        && assigned != crafter_id
    {
        return Err(ProfessionError::CrafterMismatch);
    }
    if order.requester_id == crafter_id {
        return Err(ProfessionError::OwnWorkOrder);
    }
    validate_craft_recipe(recipe, crafter_professions)
}

/// Whether a crafter knows the recipe's profession at a high enough level: the check shared by
/// commissions, Work Orders and crafting with one's own materials.
pub fn validate_craft_recipe(
    recipe: &RecipeDef,
    crafter_professions: &[CharacterProfession],
) -> Result<(), ProfessionError> {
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
