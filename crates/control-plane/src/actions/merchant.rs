use laravel::db;
use laravel::model::update;
use laravel::str::Uuid;
use rpg_core::economy::MerchantError;
use rpg_core::ids::{CharacterId, ItemTemplateId};
use rpg_core::items::ItemTemplate;
use rpg_core::registry::GameRegistry;
use serde::Serialize;

use crate::actions::characters::lock_owned_character;
use crate::actions::inventory::{NewItems, Storage, grant, lock_owned_item, template_for};
use crate::actions::room_sync::RoomSync;
use crate::models::{Character, Container, rpg_now};

/// One line of the merchant's stock as the shop window shows it.
#[derive(Serialize)]
pub struct MerchantOfferView {
    pub item_template_id: ItemTemplateId,
    pub price_gold: u64,
    pub template: ItemTemplate,
}

pub fn stock(registry: &GameRegistry) -> Vec<MerchantOfferView> {
    registry
        .economy
        .merchant
        .stock
        .iter()
        .filter_map(|offer| {
            Some(MerchantOfferView {
                item_template_id: offer.item_template_id.clone(),
                price_gold: offer.price_gold,
                template: registry.items.get(&offer.item_template_id)?.clone(),
            })
        })
        .collect()
}

/// Sells part or all of a backpack stack for gold, under the character lock.
pub async fn sell(
    character_id: Uuid,
    account_id: Uuid,
    item_id: Uuid,
    quantity: u32,
    registry: &GameRegistry,
) -> laravel::Result<Character> {
    db::transaction(async |_| {
        let mut character = lock_owned_character(character_id, account_id).await?;
        let sync = RoomSync::begin(&character, registry).await?;
        let mut item = lock_owned_item(item_id, character.id).await?;
        let template = template_for(&item, registry)?;

        let gold = registry
            .economy
            .merchant
            .validate_sale(
                template,
                item.container == Container::Backpack,
                item.quantity_u32(),
                quantity,
            )
            .map_err(merchant_conflict)?;

        if quantity == item.quantity_u32() {
            item.delete().await?;
        } else {
            update!(item { quantity -= quantity as i32 }).await?;
        }
        update!(character { gold += gold as i64 }).await?;

        sync.finish(&character, registry).await?;
        Ok(character)
    })
    .await
}

/// Buys from the merchant's stock: gold leaves the purse and the items land in the backpack
/// (then the bank) in one transaction; a full inventory refuses the whole purchase.
pub async fn buy(
    character_id: Uuid,
    account_id: Uuid,
    item_template_id: &ItemTemplateId,
    quantity: u32,
    registry: &GameRegistry,
) -> laravel::Result<Character> {
    db::transaction(async |_| {
        let mut character = lock_owned_character(character_id, account_id).await?;
        let sync = RoomSync::begin(&character, registry).await?;

        let cost = registry
            .economy
            .merchant
            .validate_purchase(item_template_id, quantity, character.gold.max(0) as u64)
            .map_err(merchant_conflict)?;
        let Some(template) = registry.items.get(item_template_id) else {
            laravel::abort!(409, "Item template is no longer in the catalog.");
        };

        let mut storage = Storage::load(character.id).await?;
        grant(
            &mut storage,
            NewItems {
                owner_id: character.id,
                template,
                quantity,
                binding: template
                    .bind_policy
                    .initial_binding(rpg_now(), &[CharacterId(character.id)]),
                crafted_by: None,
                overflow: false,
            },
        )
        .await?;
        update!(character { gold -= cost as i64 }).await?;

        sync.finish(&character, registry).await?;
        Ok(character)
    })
    .await
}

fn merchant_conflict(error: MerchantError) -> laravel::Error {
    laravel::abort_with(409, error.to_string())
}
