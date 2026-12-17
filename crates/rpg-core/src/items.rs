use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::{AbilityId, CharacterId, ItemInstanceId, ItemTemplateId, SetId};
use crate::stats::{PrimaryStats, StatModifier};

/// Modern Paper-Doll equipment slots (separate from backpack & bank).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EquipSlot {
    Weapon,
    Offhand,
    Helm,
    Chest,
    Boots,
    Amulet,
    Ring1,
    Ring2,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainerKind {
    Equipped,
    Backpack,
    Bank,
    Escrow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemRarity {
    Common,
    Uncommon,
    Rare,
    Epic,
    TitanSet,
    Mythic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemKind {
    Equipment,
    Material,
    Consumable,
    SummoningStone,
    QuestItem,
}

/// Template-level binding policy for newly dropped or crafted items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BindPolicy {
    Unbound,
    BindOnEquip,
    /// Personal boss drop: tradeable only to participants of that kill for `window_secs`, then Soulbound.
    PartyTradeWindow { window_secs: u32 },
    Soulbound,
}

/// Runtime binding state stored on an `ItemInstance` in Postgres.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BindState {
    Unbound,
    PartyWindow,
    Soulbound,
}

/// Stat-gated equip requirements (intentionally no hard class lock so DPS can build hybrid/tanky).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquipRequirements {
    #[serde(default)]
    pub min_level: u8,
    #[serde(default)]
    pub min_strength: u32,
    #[serde(default)]
    pub min_agility: u32,
    #[serde(default)]
    pub min_intelligence: u32,
}

impl EquipRequirements {
    pub fn check(&self, level: u8, stats: PrimaryStats) -> Result<(), EquipError> {
        if level < self.min_level {
            return Err(EquipError::LevelTooLow {
                required: self.min_level,
                actual: level,
            });
        }
        if stats.strength < self.min_strength {
            return Err(EquipError::InsufficientStat {
                stat: "strength",
                required: self.min_strength,
                actual: stats.strength,
            });
        }
        if stats.agility < self.min_agility {
            return Err(EquipError::InsufficientStat {
                stat: "agility",
                required: self.min_agility,
                actual: stats.agility,
            });
        }
        if stats.intelligence < self.min_intelligence {
            return Err(EquipError::InsufficientStat {
                stat: "intelligence",
                required: self.min_intelligence,
                actual: stats.intelligence,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemTemplate {
    pub id: ItemTemplateId,
    pub display_name: String,
    pub description: String,
    pub rarity: ItemRarity,
    pub kind: ItemKind,
    #[serde(default = "default_one")]
    pub max_stack: u32,
    pub bind_policy: BindPolicy,
    #[serde(default)]
    pub equip_slot: Option<EquipSlot>,
    #[serde(default)]
    pub requirements: EquipRequirements,
    #[serde(default)]
    pub stat_modifiers: Vec<StatModifier>,
    #[serde(default)]
    pub set_id: Option<SetId>,
    /// Client-only mesh/attachment ID (bone socket determined by `equip_slot`).
    #[serde(default)]
    pub visual_mesh_id: Option<String>,
}

fn default_one() -> u32 {
    1
}

/// TBR-style multi-piece armor/weapon set bonuses (e.g., 2pc / 4pc / 6pc).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetBonusTier {
    pub pieces_required: u8,
    #[serde(default)]
    pub stat_modifiers: Vec<StatModifier>,
    #[serde(default)]
    pub granted_passive: Option<AbilityId>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SetDef {
    pub id: SetId,
    pub display_name: String,
    pub tiers: Vec<SetBonusTier>,
}

/// Persistent item instance owned by a single character row in Postgres.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ItemInstance {
    pub id: ItemInstanceId,
    pub template_id: ItemTemplateId,
    pub owner_character_id: CharacterId,
    pub container: ContainerKind,
    pub equip_slot: Option<EquipSlot>,
    pub slot_index: u16,
    pub quantity: u32,
    pub bind_state: BindState,
    pub tradeable_until: Option<DateTime<Utc>>,
    pub eligible_party_ids: Vec<CharacterId>,
    pub crafted_by_character_id: Option<CharacterId>,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EquipError {
    #[error("item is not equippable")]
    NotEquippable,
    #[error("character level {actual} is below required level {required}")]
    LevelTooLow { required: u8, actual: u8 },
    #[error("insufficient {stat}: required {required}, have {actual}")]
    InsufficientStat {
        stat: &'static str,
        required: u32,
        actual: u32,
    },
    #[error("item is locked in escrow")]
    LockedInEscrow,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum TradeValidationError {
    #[error("item is locked in escrow")]
    LockedInEscrow,
    #[error("item is currently equipped; unequip it before trading")]
    ItemEquipped,
    #[error("item is soulbound and cannot be traded")]
    Soulbound,
    #[error("party boss-drop trade window has expired")]
    PartyWindowExpired,
    #[error("recipient did not participate in the boss kill for this drop")]
    RecipientNotEligible,
}

impl ItemInstance {
    /// Validates whether this item can be equipped by a character with the given level/stats.
    pub fn can_equip(
        &self,
        template: &ItemTemplate,
        level: u8,
        stats: PrimaryStats,
    ) -> Result<EquipSlot, EquipError> {
        if self.container == ContainerKind::Escrow {
            return Err(EquipError::LockedInEscrow);
        }
        let slot = template.equip_slot.ok_or(EquipError::NotEquippable)?;
        template.requirements.check(level, stats)?;
        Ok(slot)
    }

    /// Server-side anti-cheat validation for direct player-to-player trades.
    pub fn can_trade_to(
        &self,
        recipient_id: CharacterId,
        now: DateTime<Utc>,
    ) -> Result<(), TradeValidationError> {
        if self.container == ContainerKind::Escrow {
            return Err(TradeValidationError::LockedInEscrow);
        }
        if self.container == ContainerKind::Equipped {
            return Err(TradeValidationError::ItemEquipped);
        }
        match self.bind_state {
            BindState::Unbound => Ok(()),
            BindState::Soulbound => Err(TradeValidationError::Soulbound),
            BindState::PartyWindow => {
                let until = self
                    .tradeable_until
                    .ok_or(TradeValidationError::PartyWindowExpired)?;
                if now > until {
                    return Err(TradeValidationError::PartyWindowExpired);
                }
                if !self.eligible_party_ids.contains(&recipient_id) {
                    return Err(TradeValidationError::RecipientNotEligible);
                }
                Ok(())
            }
        }
    }
}
