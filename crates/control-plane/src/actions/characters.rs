use laravel::db::{self, col};
use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::validation::invalid;
use rpg_core::ids::ClassId;
use rpg_core::progression::XpProgress;
use rpg_core::registry::GameRegistry;
use rpg_core::stats::{
    DerivedStats, PrimaryStats, StatAllocationError, validate_stat_allocation,
};
use serde::Serialize;

use crate::models::{Account, Character, CraftOrder, CraftOrderStatus};

#[derive(Serialize)]
pub struct CharacterSheet {
    #[serde(flatten)]
    pub character: Character,
    pub available_stat_points: u32,
    pub respec_cost_gold: u64,
    pub xp_progress: XpProgress,
    pub derived_stats: Option<DerivedStats>,
}

impl CharacterSheet {
    pub fn from_character(character: Character, registry: &GameRegistry) -> Self {
        let available_stat_points = character.available_stat_points();
        let derived_stats = character.derived_stats(registry);

        Self {
            available_stat_points,
            respec_cost_gold: character.respec_cost(registry),
            xp_progress: XpProgress::new(character.level_u8(), character.xp.max(0) as u64),
            derived_stats,
            character,
        }
    }
}

pub async fn create(
    account: &Account,
    name: &str,
    class_id: &str,
    registry: &GameRegistry,
) -> laravel::Result<Character> {
    let Some(class) = registry.resolve_class(&ClassId::new(class_id)) else {
        invalid!(class_id => "The selected class does not exist.");
    };

    match create!(Character {
        account,
        name,
        class_id: class.id.as_str(),
    })
    .await
    {
        Ok(character) => Ok(character),
        Err(error) if db::is_unique_violation(&error) => {
            invalid!(name => "The character name has already been taken.");
        }
        Err(error) => Err(error),
    }
}

pub async fn delete(character_id: Uuid, account_id: Uuid) -> laravel::Result<()> {
    db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;

        if character.is_in_active_lobby() {
            laravel::abort!(409, "Cannot delete a character while in an active lobby.");
        }

        let open_commission = CraftOrder::query()
            .filter(CraftOrder::requester_id.eq(character_id) & CraftOrder::status.eq(CraftOrderStatus::Open))
            .exists()
            .await?;
        if open_commission {
            laravel::abort!(409, "Cancel this hero's open commissions first to recover the escrowed materials.");
        }

        character.delete().await?;

        Ok(())
    })
    .await
}

pub async fn allocate_stats(
    character_id: Uuid,
    account_id: Uuid,
    delta: PrimaryStats,
) -> laravel::Result<Character> {
    db::transaction(async |_| {
        let mut character = lock_owned_character(character_id, account_id).await?;

        if character.is_in_active_lobby() {
            laravel::abort!(
                409,
                "Cannot allocate stat points while in an active lobby."
            );
        }

        let updated = match validate_stat_allocation(
            character.level_u8(),
            character.allocated_stats(),
            delta,
        ) {
            Ok(stats) => stats,
            Err(StatAllocationError::ZeroAllocation) => {
                invalid!(strength => "Allocate at least 1 stat point.");
            }
            Err(StatAllocationError::InsufficientPoints {
                available,
                requested,
            }) => {
                invalid!(
                    strength => format!(
                        "Requested {requested} stat points, but only {available} available."
                    )
                );
            }
        };

        update!(character {
            alloc_strength: updated.strength as i32,
            alloc_agility: updated.agility as i32,
            alloc_intelligence: updated.intelligence as i32,
        })
        .await?;

        Ok(character)
    })
    .await
}

/// Refunds every allocated point for the gold price in `data/economy.toml` (a gold sink that
/// grows with level and with each paid respec).
pub async fn respec_stats(
    character_id: Uuid,
    account_id: Uuid,
    registry: &GameRegistry,
) -> laravel::Result<Character> {
    db::transaction(async |_| {
        let mut character = lock_owned_character(character_id, account_id).await?;

        if character.is_in_active_lobby() {
            laravel::abort!(409, "Cannot respec stat points while in an active lobby.");
        }

        let cost = match registry.economy.respec.validate(
            character.level_u8(),
            character.paid_respecs.max(0) as u32,
            character.allocated_stats().total(),
            character.gold.max(0) as u64,
        ) {
            Ok(cost) => cost,
            Err(error) => laravel::abort!(409, error.to_string()),
        };
        let paid = i32::from(cost > 0);

        update!(character {
            alloc_strength: 0,
            alloc_agility: 0,
            alloc_intelligence: 0,
            gold -= cost as i64,
            paid_respecs += paid,
        })
        .await?;
        crate::actions::inventory::unequip_unwearable(&character, registry).await?;

        Ok(character)
    })
    .await
}

pub(crate) async fn lock_owned_character(character_id: Uuid, account_id: Uuid) -> laravel::Result<Character> {
    let exists = db::table("characters")
        .filter(col("id").eq(character_id))
        .lock_for_update()
        .exists()
        .await?;

    if !exists {
        laravel::abort!(404);
    }

    let character = Character::find_or_fail(character_id).await?;
    if character.account_id != account_id {
        laravel::abort!(404);
    }

    Ok(character)
}
