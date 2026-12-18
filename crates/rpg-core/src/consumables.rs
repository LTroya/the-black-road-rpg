//! Potions and elixirs (`ItemKind::Consumable` + `[items.consumable]` in `data/items.toml`):
//! what drinking one does, its shared cooldown group and the checks before a hero may drink.
//! The game server applies them mid-match; Layer 1 removes the spent stacks via checkpoints.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::StatusId;
use crate::items::ItemTemplate;
use crate::protocol::{ConsumableSlotInfo, ItemCount};

/// Effect of one consumable. Every consumable in a `cooldown_group` (e.g. all potions) shares
/// one timer, so heroes cannot chain-drink different potions.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ConsumableDef {
    /// Fraction of max HP restored at once (`0.3` = 30%).
    #[serde(default)]
    pub heal_max_hp_pct: f32,
    /// Fraction of max rage / energy / mana restored at once.
    #[serde(default)]
    pub restore_resource_pct: f32,
    /// A status applied to the drinker (elixir buffs).
    #[serde(default)]
    pub status_id: Option<StatusId>,
    pub cooldown_group: String,
    pub cooldown_secs: f32,
    /// Minimum hero level to drink it.
    #[serde(default = "default_required_level")]
    pub required_level: u8,
}

fn default_required_level() -> u8 {
    1
}

impl ConsumableDef {
    pub fn is_valid(&self) -> bool {
        let pct = |v: f32| v.is_finite() && (0.0..=1.0).contains(&v);
        pct(self.heal_max_hp_pct)
            && pct(self.restore_resource_pct)
            && (self.heal_max_hp_pct > 0.0
                || self.restore_resource_pct > 0.0
                || self.status_id.is_some())
            && !self.cooldown_group.trim().is_empty()
            && self.cooldown_secs.is_finite()
            && self.cooldown_secs > 0.0
            && self.required_level >= 1
    }

    /// HP and resource it restores for a hero with these maximums.
    pub fn restore_amounts(&self, max_hp: f32, max_resource: f32) -> (f32, f32) {
        (
            max_hp * self.heal_max_hp_pct,
            max_resource * self.restore_resource_pct,
        )
    }
}

/// The drinker's state when it asks to use a consumable.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrinkerState {
    pub alive: bool,
    pub level: u8,
    /// How many it carries; `None` for sandbox heroes (no bags, unlimited).
    pub carried: Option<u32>,
    /// Seconds left on the consumable's cooldown group.
    pub cooldown_remaining: f32,
    pub hp: f32,
    pub max_hp: f32,
    pub resource: f32,
    pub max_resource: f32,
    /// Share (0..=1) of the consumable's own status still left on the hero, if it is active.
    pub status_left: Option<f32>,
}

/// An elixir may be drunk again once less than this share of its buff is left, so a drink is
/// never wasted on a fresh buff.
pub const STATUS_REFRESH_SHARE: f32 = 0.5;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum ConsumableError {
    #[error("'{0}' is not a consumable")]
    NotConsumable(String),
    #[error("you cannot drink while dead")]
    Dead,
    #[error("you have no {0} left")]
    NoneLeft(String),
    #[error("requires level {0}")]
    LevelTooLow(u8),
    #[error("{name} is ready in {remaining_secs}s")]
    OnCooldown { name: String, remaining_secs: u32 },
    #[error("{0} would have no effect")]
    NoEffect(String),
}

impl ConsumableError {
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotConsumable(_) => "not_consumable",
            Self::Dead => "dead",
            Self::NoneLeft(_) => "no_consumable_left",
            Self::LevelTooLow(_) => "level_too_low",
            Self::OnCooldown { .. } => "consumable_on_cooldown",
            Self::NoEffect(_) => "consumable_no_effect",
        }
    }
}

/// Whether the hero may drink `def` (named `name`) right now. A potion that would restore
/// nothing (full HP / resource, no status) is refused so a misclick never wastes one.
pub fn validate_use_consumable(
    name: &str,
    def: &ConsumableDef,
    state: DrinkerState,
) -> Result<(), ConsumableError> {
    if !state.alive {
        return Err(ConsumableError::Dead);
    }
    if state.carried == Some(0) {
        return Err(ConsumableError::NoneLeft(name.to_owned()));
    }
    if state.level < def.required_level {
        return Err(ConsumableError::LevelTooLow(def.required_level));
    }
    if state.cooldown_remaining > 0.0 {
        return Err(ConsumableError::OnCooldown {
            name: name.to_owned(),
            remaining_secs: state.cooldown_remaining.ceil() as u32,
        });
    }
    let heals = def.heal_max_hp_pct > 0.0 && state.hp < state.max_hp;
    let restores = def.restore_resource_pct > 0.0 && state.resource < state.max_resource;
    let buffs = def.status_id.is_some()
        && state
            .status_left
            .is_none_or(|left| left < STATUS_REFRESH_SHARE);
    if !heals && !restores && !buffs {
        return Err(ConsumableError::NoEffect(name.to_owned()));
    }
    Ok(())
}

/// A hero's potion belt: the consumables it carries, or for sandbox heroes (`carried = None`)
/// every consumable in the catalog, unlimited. Ordered by cooldown group, level, then id.
pub fn consumable_belt<'a>(
    catalog: impl IntoIterator<Item = &'a ItemTemplate>,
    carried: Option<&[ItemCount]>,
) -> Vec<ConsumableSlotInfo> {
    let mut belt: Vec<ConsumableSlotInfo> = catalog
        .into_iter()
        .filter_map(|template| {
            let def = template.consumable.as_ref()?;
            let quantity = match carried {
                None => None,
                Some(list) => Some(
                    list.iter()
                        .filter(|c| c.item_template_id == template.id)
                        .map(|c| c.quantity)
                        .sum::<u32>(),
                )
                .filter(|q| *q > 0),
            };
            if carried.is_some() && quantity.is_none() {
                return None;
            }
            Some(ConsumableSlotInfo {
                item_template_id: template.id.clone(),
                display_name: template.display_name.clone(),
                description: template.description.clone(),
                rarity: template.rarity,
                quantity,
                cooldown_group: def.cooldown_group.clone(),
                cooldown_secs: def.cooldown_secs,
                required_level: def.required_level,
            })
        })
        .collect();
    belt.sort_by(|a, b| {
        (&a.cooldown_group, a.required_level, &a.item_template_id).cmp(&(
            &b.cooldown_group,
            b.required_level,
            &b.item_template_id,
        ))
    });
    belt
}

#[cfg(test)]
mod tests {
    use super::*;

    fn potion() -> ConsumableDef {
        ConsumableDef {
            heal_max_hp_pct: 0.3,
            restore_resource_pct: 0.0,
            status_id: None,
            cooldown_group: "potion".into(),
            cooldown_secs: 20.0,
            required_level: 1,
        }
    }

    fn hurt() -> DrinkerState {
        DrinkerState {
            alive: true,
            level: 5,
            carried: Some(2),
            cooldown_remaining: 0.0,
            hp: 40.0,
            max_hp: 100.0,
            resource: 10.0,
            max_resource: 100.0,
            status_left: None,
        }
    }

    #[test]
    fn potions_restore_a_share_of_the_maximums() {
        assert_eq!(potion().restore_amounts(500.0, 100.0), (150.0, 0.0));
        assert!(potion().is_valid());
        let empty = ConsumableDef {
            heal_max_hp_pct: 0.0,
            ..potion()
        };
        assert!(!empty.is_valid(), "a consumable needs an effect");
        let silly = ConsumableDef {
            heal_max_hp_pct: 1.5,
            ..potion()
        };
        assert!(!silly.is_valid());
    }

    #[test]
    fn drinking_checks_life_stock_level_cooldown_and_usefulness() {
        let p = potion();
        assert_eq!(validate_use_consumable("Draught", &p, hurt()), Ok(()));
        let sandbox = DrinkerState {
            carried: None,
            ..hurt()
        };
        assert_eq!(validate_use_consumable("Draught", &p, sandbox), Ok(()));
        let cases = [
            (
                DrinkerState {
                    alive: false,
                    ..hurt()
                },
                ConsumableError::Dead,
            ),
            (
                DrinkerState {
                    carried: Some(0),
                    ..hurt()
                },
                ConsumableError::NoneLeft("Draught".into()),
            ),
            (
                DrinkerState {
                    cooldown_remaining: 4.0,
                    ..hurt()
                },
                ConsumableError::OnCooldown {
                    name: "Draught".into(),
                    remaining_secs: 4,
                },
            ),
            (
                DrinkerState {
                    hp: 100.0,
                    ..hurt()
                },
                ConsumableError::NoEffect("Draught".into()),
            ),
        ];
        for (state, err) in cases {
            assert_eq!(validate_use_consumable("Draught", &p, state), Err(err));
        }
        let elixir = ConsumableDef {
            heal_max_hp_pct: 0.0,
            status_id: Some(StatusId::from("elixir_of_the_grove")),
            required_level: 8,
            ..potion()
        };
        assert_eq!(
            validate_use_consumable("Elixir", &elixir, hurt()),
            Err(ConsumableError::LevelTooLow(8))
        );
        let full = DrinkerState {
            hp: 100.0,
            level: 9,
            ..hurt()
        };
        assert_eq!(
            validate_use_consumable("Elixir", &elixir, full),
            Ok(()),
            "buffs work at full HP"
        );
        let fresh = DrinkerState {
            status_left: Some(0.9),
            ..full
        };
        assert_eq!(
            validate_use_consumable("Elixir", &elixir, fresh),
            Err(ConsumableError::NoEffect("Elixir".into())),
            "a fresh buff is not refreshed"
        );
        let fading = DrinkerState {
            status_left: Some(0.3),
            ..full
        };
        assert_eq!(validate_use_consumable("Elixir", &elixir, fading), Ok(()));
    }
}
