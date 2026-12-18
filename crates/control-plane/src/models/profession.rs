use laravel::prelude::*;
use rpg_core::crafting::ProfessionKind;
use serde::{Deserialize, Serialize};

/// Column/input mirror of `rpg_core::crafting::ProfessionKind` for `character_professions`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum Profession {
    Blacksmith,
    Armorsmith,
    Alchemist,
    Jewelcrafter,
    Enchanter,
}

impl From<Profession> for ProfessionKind {
    fn from(profession: Profession) -> Self {
        match profession {
            Profession::Blacksmith => Self::Blacksmith,
            Profession::Armorsmith => Self::Armorsmith,
            Profession::Alchemist => Self::Alchemist,
            Profession::Jewelcrafter => Self::Jewelcrafter,
            Profession::Enchanter => Self::Enchanter,
        }
    }
}
