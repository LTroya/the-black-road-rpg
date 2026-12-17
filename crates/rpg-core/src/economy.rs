use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Gold sinks loaded from `data/economy.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EconomyConfig {
    #[serde(default)]
    pub respec: RespecPricing,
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
}
