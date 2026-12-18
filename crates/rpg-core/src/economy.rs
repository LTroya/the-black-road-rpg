use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::ItemTemplateId;
use crate::items::{ItemKind, ItemRarity, ItemTemplate};

/// Gold sinks loaded from `data/economy.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EconomyConfig {
    #[serde(default)]
    pub respec: RespecPricing,
    #[serde(default)]
    pub merchant: MerchantConfig,
}

/// Price of refunding every allocated stat point.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RespecPricing {
    pub free_through_level: u8,
    pub base_gold: u64,
    pub gold_per_level: u64,
    pub repeat_step_percent: u32,
    pub max_repeat_steps: u32,
}

impl Default for RespecPricing {
    fn default() -> Self {
        Self {
            free_through_level: 5,
            base_gold: 50,
            gold_per_level: 12,
            repeat_step_percent: 25,
            max_repeat_steps: 8,
        }
    }
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RespecError {
    #[error("there are no allocated stat points to refund")]
    NothingToRefund,
    #[error("a respec costs {cost} gold, but the character only has {gold}")]
    NotEnoughGold { cost: u64, gold: u64 },
}

impl RespecPricing {
    /// Gold for the next respec at `level` after `paid_respecs` earlier paid ones.
    pub fn cost(&self, level: u8, paid_respecs: u32) -> u64 {
        if level <= self.free_through_level {
            return 0;
        }
        let base = self
            .base_gold
            .saturating_add(self.gold_per_level.saturating_mul(u64::from(level)));
        let steps = paid_respecs.min(self.max_repeat_steps);
        let percent = 100 + u64::from(self.repeat_step_percent) * u64::from(steps);
        base.saturating_mul(percent) / 100
    }

    /// The gold a respec charges, or why it is refused.
    pub fn validate(
        &self,
        level: u8,
        paid_respecs: u32,
        allocated_points: u32,
        gold: u64,
    ) -> Result<u64, RespecError> {
        if allocated_points == 0 {
            return Err(RespecError::NothingToRefund);
        }
        let cost = self.cost(level, paid_respecs);
        if cost > gold {
            return Err(RespecError::NotEnoughGold { cost, gold });
        }
        Ok(cost)
    }
}

/// The town merchant: buys any sellable item for its value and sells a fixed, unlimited stock.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerchantConfig {
    #[serde(default)]
    pub sell_value: SellValues,
    #[serde(default)]
    pub stock: Vec<MerchantOffer>,
}

/// Gold the merchant pays for one item, by rarity; equipment adds gold per required level.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct SellValues {
    pub common: u64,
    pub uncommon: u64,
    pub rare: u64,
    pub epic: u64,
    pub titan_set: u64,
    pub mythic: u64,
    pub equipment_gold_per_level: u64,
}

impl Default for SellValues {
    fn default() -> Self {
        Self {
            common: 2,
            uncommon: 8,
            rare: 30,
            epic: 90,
            titan_set: 250,
            mythic: 400,
            equipment_gold_per_level: 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MerchantOffer {
    pub item_template_id: ItemTemplateId,
    pub price_gold: u64,
}

/// Most of one item a single purchase may buy.
pub const MAX_PURCHASE_QUANTITY: u32 = 100;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum MerchantError {
    #[error("the merchant does not buy {0}")]
    NotSellable(String),
    #[error("only items in the backpack can be sold")]
    NotInBackpack,
    #[error("that stack only holds {available}")]
    NotEnoughItems { available: u32 },
    #[error("the merchant does not sell {0}")]
    NotStocked(String),
    #[error("buy between 1 and {MAX_PURCHASE_QUANTITY} at a time")]
    BadQuantity,
    #[error("that costs {cost} gold, but the character only has {gold}")]
    NotEnoughGold { cost: u64, gold: u64 },
}

impl MerchantConfig {
    /// Gold for one item, or `None` when the merchant refuses it (quest items).
    pub fn sell_value(&self, template: &ItemTemplate) -> Option<u64> {
        if template.kind == ItemKind::QuestItem {
            return None;
        }
        let v = &self.sell_value;
        let base = match template.rarity {
            ItemRarity::Common => v.common,
            ItemRarity::Uncommon => v.uncommon,
            ItemRarity::Rare => v.rare,
            ItemRarity::Epic => v.epic,
            ItemRarity::TitanSet => v.titan_set,
            ItemRarity::Mythic => v.mythic,
        };
        let level_bonus = if template.kind == ItemKind::Equipment {
            v.equipment_gold_per_level
                .saturating_mul(u64::from(template.requirements.min_level))
        } else {
            0
        };
        Some(base.saturating_add(level_bonus))
    }

    /// Gold paid for `quantity` items of a backpack stack holding `stack_quantity`.
    pub fn validate_sale(
        &self,
        template: &ItemTemplate,
        in_backpack: bool,
        stack_quantity: u32,
        quantity: u32,
    ) -> Result<u64, MerchantError> {
        let value = self
            .sell_value(template)
            .ok_or_else(|| MerchantError::NotSellable(template.display_name.clone()))?;
        if !in_backpack {
            return Err(MerchantError::NotInBackpack);
        }
        if quantity == 0 || quantity > stack_quantity {
            return Err(MerchantError::NotEnoughItems {
                available: stack_quantity,
            });
        }
        Ok(value.saturating_mul(u64::from(quantity)))
    }

    pub fn offer(&self, item_template_id: &ItemTemplateId) -> Option<&MerchantOffer> {
        self.stock
            .iter()
            .find(|o| &o.item_template_id == item_template_id)
    }

    /// Gold a purchase costs, or why it is refused.
    pub fn validate_purchase(
        &self,
        item_template_id: &ItemTemplateId,
        quantity: u32,
        gold: u64,
    ) -> Result<u64, MerchantError> {
        let offer = self
            .offer(item_template_id)
            .ok_or_else(|| MerchantError::NotStocked(item_template_id.to_string()))?;
        if quantity == 0 || quantity > MAX_PURCHASE_QUANTITY {
            return Err(MerchantError::BadQuantity);
        }
        let cost = offer.price_gold.saturating_mul(u64::from(quantity));
        if cost > gold {
            return Err(MerchantError::NotEnoughGold { cost, gold });
        }
        Ok(cost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn respecs_are_free_early_then_scale_with_level_and_repeats() {
        let pricing = RespecPricing::default();
        assert_eq!(pricing.cost(5, 3), 0);
        assert_eq!(pricing.cost(10, 0), 170);
        assert_eq!(pricing.cost(10, 2), 255);
        assert_eq!(pricing.cost(10, 50), pricing.cost(10, 8));
        assert_eq!(pricing.cost(10, 8), 510);

        assert_eq!(
            pricing.validate(10, 0, 0, 1_000),
            Err(RespecError::NothingToRefund)
        );
        assert_eq!(
            pricing.validate(10, 0, 4, 100),
            Err(RespecError::NotEnoughGold {
                cost: 170,
                gold: 100
            })
        );
        assert_eq!(pricing.validate(10, 0, 4, 170), Ok(170));
        assert_eq!(pricing.validate(3, 0, 4, 0), Ok(0));
    }

    fn template(kind: ItemKind, rarity: ItemRarity, min_level: u8) -> ItemTemplate {
        let mut item: ItemTemplate = toml::from_str(&format!(
            r#"
            id = "thing"
            display_name = "Thing"
            description = ""
            rarity = "common"
            kind = "material"
            bind_policy = {{ type = "unbound" }}
            requirements = {{ min_level = {min_level} }}
            "#
        ))
        .unwrap();
        item.kind = kind;
        item.rarity = rarity;
        item
    }

    #[test]
    fn the_merchant_buys_by_rarity_and_level_and_sells_its_stock() {
        let merchant = MerchantConfig {
            stock: vec![MerchantOffer {
                item_template_id: ItemTemplateId::new("draught"),
                price_gold: 15,
            }],
            ..MerchantConfig::default()
        };
        let bark = template(ItemKind::Material, ItemRarity::Common, 0);
        let blade = template(ItemKind::Equipment, ItemRarity::Rare, 20);
        let letter = template(ItemKind::QuestItem, ItemRarity::Common, 0);
        assert_eq!(merchant.sell_value(&bark), Some(2));
        assert_eq!(merchant.sell_value(&blade), Some(90));
        assert_eq!(merchant.sell_value(&letter), None);

        assert_eq!(merchant.validate_sale(&bark, true, 5, 3), Ok(6));
        assert_eq!(
            merchant.validate_sale(&bark, false, 5, 3),
            Err(MerchantError::NotInBackpack)
        );
        assert_eq!(
            merchant.validate_sale(&bark, true, 2, 3),
            Err(MerchantError::NotEnoughItems { available: 2 })
        );
        assert!(matches!(
            merchant.validate_sale(&letter, true, 1, 1),
            Err(MerchantError::NotSellable(_))
        ));

        let draught = ItemTemplateId::new("draught");
        assert_eq!(merchant.validate_purchase(&draught, 4, 100), Ok(60));
        assert_eq!(
            merchant.validate_purchase(&draught, 4, 50),
            Err(MerchantError::NotEnoughGold { cost: 60, gold: 50 })
        );
        assert_eq!(
            merchant.validate_purchase(&draught, 0, 100),
            Err(MerchantError::BadQuantity)
        );
        assert!(matches!(
            merchant.validate_purchase(&ItemTemplateId::new("sword"), 1, 100),
            Err(MerchantError::NotStocked(_))
        ));
    }
}
