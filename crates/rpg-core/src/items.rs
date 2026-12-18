use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Duration, Utc};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::abilities::AbilityDef;
use crate::ids::{AbilityId, CharacterId, ItemInstanceId, ItemTemplateId, SetId};
use crate::stats::{PrimaryStats, StatModifier};

pub const BACKPACK_SLOTS: u16 = 30;
pub const BANK_SLOTS: u16 = 60;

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

impl EquipSlot {
    pub const ALL: [EquipSlot; 8] = [
        EquipSlot::Weapon,
        EquipSlot::Offhand,
        EquipSlot::Helm,
        EquipSlot::Chest,
        EquipSlot::Boots,
        EquipSlot::Amulet,
        EquipSlot::Ring1,
        EquipSlot::Ring2,
    ];

    /// Paper-Doll slots an item declaring `self` may occupy (rings fit either finger).
    pub fn compatible_slots(self) -> &'static [EquipSlot] {
        match self {
            EquipSlot::Ring1 | EquipSlot::Ring2 => &[EquipSlot::Ring1, EquipSlot::Ring2],
            EquipSlot::Weapon => &[EquipSlot::Weapon],
            EquipSlot::Offhand => &[EquipSlot::Offhand],
            EquipSlot::Helm => &[EquipSlot::Helm],
            EquipSlot::Chest => &[EquipSlot::Chest],
            EquipSlot::Boots => &[EquipSlot::Boots],
            EquipSlot::Amulet => &[EquipSlot::Amulet],
        }
    }

    pub fn accepts(self, template_slot: EquipSlot) -> bool {
        template_slot.compatible_slots().contains(&self)
    }

    /// Where an item declaring `self` goes when the player did not pick a slot: the first free
    /// compatible slot, else the first one (its occupant is swapped back to the bags).
    pub fn default_target(self, occupied: impl Fn(EquipSlot) -> bool) -> EquipSlot {
        let compatible = self.compatible_slots();
        compatible
            .iter()
            .copied()
            .find(|&slot| !occupied(slot))
            .unwrap_or(compatible[0])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContainerKind {
    Equipped,
    Backpack,
    Bank,
    Escrow,
}

impl ContainerKind {
    /// Grid size of player-managed storage; `None` for Paper-Doll and escrow.
    pub fn capacity(self) -> Option<u16> {
        match self {
            ContainerKind::Backpack => Some(BACKPACK_SLOTS),
            ContainerKind::Bank => Some(BANK_SLOTS),
            ContainerKind::Equipped | ContainerKind::Escrow => None,
        }
    }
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

impl ItemKind {
    /// Kinds the game server counts on a hero for the whole match (potion belt, Titan stones).
    /// Town actions that add or remove them mid-match are journaled for the room
    /// (`RoomChange::Items`); direct trades still refuse them while a lobby runs.
    pub fn tracked_mid_match(self) -> bool {
        matches!(self, Self::Consumable | Self::SummoningStone)
    }
}

/// Template-level binding policy for newly dropped or crafted items.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BindPolicy {
    Unbound,
    BindOnEquip,
    /// Personal boss drop: tradeable only to participants of that kill for `window_secs`, then Soulbound.
    PartyTradeWindow {
        window_secs: u32,
    },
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

/// Binding columns for a freshly dropped or crafted item instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InitialBinding {
    pub bind_state: BindState,
    pub tradeable_until: Option<DateTime<Utc>>,
    pub eligible_party_ids: Vec<CharacterId>,
}

impl BindPolicy {
    /// `participants` are the characters present for the kill (or the requester for crafts).
    pub fn initial_binding(
        self,
        now: DateTime<Utc>,
        participants: &[CharacterId],
    ) -> InitialBinding {
        match self {
            BindPolicy::Unbound | BindPolicy::BindOnEquip => InitialBinding {
                bind_state: BindState::Unbound,
                tradeable_until: None,
                eligible_party_ids: Vec::new(),
            },
            BindPolicy::PartyTradeWindow { window_secs } => {
                let mut eligible = participants.to_vec();
                eligible.sort();
                eligible.dedup();
                InitialBinding {
                    bind_state: BindState::PartyWindow,
                    tradeable_until: Some(now + Duration::seconds(i64::from(window_secs))),
                    eligible_party_ids: eligible,
                }
            }
            BindPolicy::Soulbound => InitialBinding {
                bind_state: BindState::Soulbound,
                tradeable_until: None,
                eligible_party_ids: Vec::new(),
            },
        }
    }

    /// Binding after the item is worn: BoE and party-window drops lock to the wearer.
    pub fn bind_state_after_equip(self, current: BindState) -> BindState {
        match (self, current) {
            (_, BindState::Soulbound) => BindState::Soulbound,
            (BindPolicy::BindOnEquip, _) | (_, BindState::PartyWindow) => BindState::Soulbound,
            (_, state) => state,
        }
    }
}

/// Party-window drops become plain soulbound once their trade window has passed.
pub fn effective_bind_state(
    state: BindState,
    tradeable_until: Option<DateTime<Utc>>,
    now: DateTime<Utc>,
) -> BindState {
    match (state, tradeable_until) {
        (BindState::PartyWindow, Some(until)) if now <= until => BindState::PartyWindow,
        (BindState::PartyWindow, _) => BindState::Soulbound,
        (state, _) => state,
    }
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
    /// What drinking it does (`kind = "consumable"` only).
    #[serde(default)]
    pub consumable: Option<crate::consumables::ConsumableDef>,
}

fn default_one() -> u32 {
    1
}

impl ItemTemplate {
    /// Two stacks merge only when they share template and an equivalent binding;
    /// party-window drops never merge because each carries its own eligibility list.
    pub fn stacks_with(&self, a: BindState, b: BindState) -> bool {
        self.max_stack > 1 && a == b && a != BindState::PartyWindow
    }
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

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActiveSetBonus {
    pub set_id: SetId,
    pub display_name: String,
    pub pieces_equipped: u8,
    pub active_tiers: Vec<u8>,
    pub next_tier: Option<u8>,
}

/// Everything worn gear contributes on top of base + allocated stats.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct EquipmentBonuses {
    pub modifiers: Vec<StatModifier>,
    pub sets: Vec<ActiveSetBonus>,
    pub granted_passives: Vec<AbilityId>,
}

/// Sums item modifiers plus every set tier unlocked by the equipped templates. A tier's
/// `granted_passive` contributes its ability's `passive_modifiers` to `modifiers`, so the passive
/// reaches combat through the same gear loadout.
pub fn equipment_bonuses<'a>(
    equipped: impl IntoIterator<Item = &'a ItemTemplate>,
    sets: &HashMap<SetId, SetDef>,
    abilities: &HashMap<AbilityId, AbilityDef>,
) -> EquipmentBonuses {
    let mut bonuses = EquipmentBonuses::default();
    let mut set_counts: BTreeMap<&SetId, u8> = BTreeMap::new();
    for template in equipped {
        bonuses
            .modifiers
            .extend(template.stat_modifiers.iter().copied());
        if let Some(set_id) = &template.set_id {
            *set_counts.entry(set_id).or_default() += 1;
        }
    }
    for (set_id, pieces) in set_counts {
        let Some(set) = sets.get(set_id) else {
            continue;
        };
        let mut active_tiers = Vec::new();
        let mut next_tier: Option<u8> = None;
        for tier in &set.tiers {
            if pieces >= tier.pieces_required {
                active_tiers.push(tier.pieces_required);
                bonuses
                    .modifiers
                    .extend(tier.stat_modifiers.iter().copied());
                if let Some(passive) = &tier.granted_passive {
                    if let Some(ability) = abilities.get(passive) {
                        bonuses
                            .modifiers
                            .extend(ability.passive_modifiers.iter().copied());
                    }
                    bonuses.granted_passives.push(passive.clone());
                }
            } else {
                next_tier =
                    Some(next_tier.map_or(tier.pieces_required, |n| n.min(tier.pieces_required)));
            }
        }
        bonuses.sets.push(ActiveSetBonus {
            set_id: set.id.clone(),
            display_name: set.display_name.clone(),
            pieces_equipped: pieces,
            active_tiers,
            next_tier,
        });
    }
    bonuses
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
