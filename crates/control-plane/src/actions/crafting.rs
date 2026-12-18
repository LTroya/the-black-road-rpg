use laravel::db;
use laravel::model::update;
use laravel::str::Uuid;
use laravel::validation::invalid;
use rpg_core::crafting::{EscrowCandidate, plan_escrow, validate_craft_recipe};
use rpg_core::ids::{CharacterId, ItemInstanceId, RecipeId};
use rpg_core::registry::GameRegistry;
use serde::Serialize;

use crate::actions::characters::lock_owned_character;
use crate::actions::inventory::{ItemView, NewItems, Storage, grant, lock_items};
use crate::actions::room_sync::RoomSync;
use crate::actions::professions::{self, ProfessionSheet, profession_conflict};
use crate::models::{Container, Item, rpg_now};

#[derive(Serialize)]
pub struct CraftResult {
    pub recipe_id: RecipeId,
    pub crafted: Vec<ItemView>,
    pub professions: ProfessionSheet,
}

/// A crafter works a recipe from their own backpack/bank materials: the ingredients are used up,
/// the output lands in their inventory and the profession earns XP, all in one transaction.
pub async fn craft(
    character_id: Uuid,
    account_id: Uuid,
    recipe_id: &str,
    registry: &GameRegistry,
) -> laravel::Result<CraftResult> {
    let Some(recipe) = registry.recipes.get(&RecipeId::new(recipe_id)) else {
        invalid!(recipe_id => "The selected recipe does not exist.");
    };
    let Some(output) = registry.items.get(&recipe.output_item_id) else {
        laravel::abort!(409, "Recipe output is no longer in the catalog.");
    };

    let crafted = db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;
        let sync = RoomSync::begin(&character, registry).await?;

        let known = professions::known(character.id).await?;
        validate_craft_recipe(recipe, &known).map_err(profession_conflict)?;

        let ingredient_ids: Vec<String> = recipe
            .ingredients
            .iter()
            .map(|i| i.item_template_id.to_string())
            .collect();
        let stack_ids = Item::query()
            .filter(
                Item::owner_character_id.eq(character.id)
                    & Item::container.is_in([Container::Backpack, Container::Bank])
                    & Item::template_id.is_in(&ingredient_ids),
            )
            .pluck(Item::id)
            .await?;
        let mut stacks = lock_items(&stack_ids).await?;
        stacks.sort_by_key(|item| (item.container == Container::Bank, item.slot_index, item.id));

        let candidates: Vec<EscrowCandidate> = stacks
            .iter()
            .map(|item| EscrowCandidate {
                item_id: ItemInstanceId(item.id),
                template_id: item.template_key(),
                quantity: item.quantity_u32(),
            })
            .collect();
        let plan = match plan_escrow(recipe, &candidates) {
            Ok(plan) => plan,
            Err(missing) => invalid!(recipe_id => missing.to_string()),
        };

        for take in plan {
            let Some(index) = stacks.iter().position(|item| item.id == take.item_id.0) else {
                laravel::abort!(409);
            };
            let mut stack = stacks.swap_remove(index);
            if take.whole_stack {
                stack.delete().await?;
            } else {
                update!(stack { quantity -= take.quantity as i32 }).await?;
            }
        }

        let mut storage = Storage::load(character.id).await?;
        let granted = grant(
            &mut storage,
            NewItems {
                owner_id: character.id,
                template: output,
                quantity: recipe.output_quantity,
                binding: recipe
                    .output_bind_policy
                    .initial_binding(rpg_now(), &[CharacterId(character.id)]),
                crafted_by: Some(character.id),
                overflow: false,
            },
        )
        .await?;

        if let Some(profession) = known.iter().find(|p| p.profession == recipe.profession) {
            professions::grant_xp(character.id, profession, recipe.profession_xp_gain).await?;
        }

        sync.finish(&character, registry).await?;
        Ok(granted)
    })
    .await?;

    let items = Item::query().filter(Item::id.is_in(&crafted)).get().await?;
    Ok(CraftResult {
        recipe_id: recipe.id.clone(),
        crafted: items.into_iter().map(|item| ItemView::new(item, registry)).collect(),
        professions: professions::sheet(character_id).await?,
    })
}
