use std::collections::BTreeMap;

use laravel::db::{self, Json, col, values};
use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::validation::invalid;
use rpg_core::ids::CharacterId;
use rpg_core::registry::GameRegistry;
use serde::Serialize;

use crate::actions::inventory::{ItemView, Storage, lock_characters, lock_items, pair};
use crate::models::{Character, Item, TradeOffer, TradeStatus, rpg_now};

pub struct ProposeTrade {
    pub initiator_id: Uuid,
    pub recipient_id: Uuid,
    pub offered_item_ids: Vec<Uuid>,
    pub requested_item_ids: Vec<Uuid>,
    pub offered_gold: u64,
    pub requested_gold: u64,
}

#[derive(Serialize)]
pub struct TradeView {
    #[serde(flatten)]
    pub trade: TradeOffer,
    pub offered_items: Vec<ItemView>,
    pub requested_items: Vec<ItemView>,
}

#[derive(Serialize)]
struct TransferredItem {
    item_id: Uuid,
    template_id: String,
    quantity: i32,
    from_character_id: Uuid,
    to_character_id: Uuid,
}

pub async fn list(account_id: Uuid, registry: &GameRegistry) -> laravel::Result<Vec<TradeView>> {
    let character_ids = Character::query()
        .filter(Character::account_id.eq(account_id))
        .pluck(Character::id)
        .await?;

    let trades = TradeOffer::query()
        .filter(TradeOffer::initiator_id.is_in(&character_ids) | TradeOffer::recipient_id.is_in(&character_ids))
        .order_by(TradeOffer::created_at.desc())
        .limit(50)
        .get()
        .await?;

    let mut views = Vec::with_capacity(trades.len());
    for trade in trades {
        views.push(view(trade, registry).await?);
    }
    Ok(views)
}

pub async fn propose(account_id: Uuid, params: ProposeTrade, registry: &GameRegistry) -> laravel::Result<TradeView> {
    let initiator = Character::find_or_fail(params.initiator_id).await?;
    if initiator.account_id != account_id {
        laravel::abort!(404);
    }
    if params.recipient_id == initiator.id {
        invalid!(recipient_id => "You cannot trade with yourself.");
    }
    let Some(recipient) = Character::find(params.recipient_id).await? else {
        invalid!(recipient_id => "The selected recipient does not exist.");
    };
    if params.offered_item_ids.is_empty()
        && params.requested_item_ids.is_empty()
        && params.offered_gold == 0
        && params.requested_gold == 0
    {
        invalid!(offered_item_ids => "A trade must move at least one item or some gold.");
    }
    if params
        .offered_item_ids
        .iter()
        .any(|id| params.requested_item_ids.contains(id))
    {
        invalid!(requested_item_ids => "An item cannot be on both sides of a trade.");
    }

    let offered = Item::query()
        .filter(Item::id.is_in(&params.offered_item_ids))
        .get()
        .await?;
    let requested = Item::query()
        .filter(Item::id.is_in(&params.requested_item_ids))
        .get()
        .await?;

    if offered.len() != params.offered_item_ids.len() || offered.iter().any(|i| i.owner_character_id != initiator.id) {
        invalid!(offered_item_ids => "You can only offer items your character owns.");
    }
    if requested.len() != params.requested_item_ids.len()
        || requested.iter().any(|i| i.owner_character_id != recipient.id)
    {
        invalid!(requested_item_ids => "You can only request items the recipient owns.");
    }
    let now = rpg_now();
    for item in &offered {
        if let Err(error) = item.to_core().can_trade_to(CharacterId(recipient.id), now) {
            invalid!(offered_item_ids => format!("{}: {error}", item.template_id));
        }
    }
    for item in &requested {
        if let Err(error) = item.to_core().can_trade_to(CharacterId(initiator.id), now) {
            invalid!(requested_item_ids => format!("{}: {error}", item.template_id));
        }
    }
    if params.offered_gold > initiator.gold_u64() {
        invalid!(offered_gold => "Your character does not have that much gold.");
    }
    let held =
        held_mid_match(&offered, &initiator, registry).or_else(|| held_mid_match(&requested, &recipient, registry));
    if let Some(item) = held {
        laravel::abort!(409, mid_match_message(item));
    }
    let item_quantities: BTreeMap<Uuid, i32> = offered
        .iter()
        .chain(requested.iter())
        .map(|item| (item.id, item.quantity))
        .collect();

    let trade = create!(TradeOffer {
        initiator_id: initiator.id,
        recipient_id: recipient.id,
        offered_item_ids: params.offered_item_ids,
        requested_item_ids: params.requested_item_ids,
        item_quantities,
        offered_gold: params.offered_gold as i64,
        requested_gold: params.requested_gold as i64,
    })
    .await?;

    view(trade, registry).await
}

/// Executes both sides of the swap in one transaction: trade row, then both characters in UUID
/// order, then every item in UUID order; any failed re-check rolls the whole exchange back.
pub async fn accept(trade_id: Uuid, account_id: Uuid, registry: &GameRegistry) -> laravel::Result<TradeView> {
    let trade = db::transaction(async |_| {
        let mut trade = lock_trade(trade_id).await?;
        let characters = lock_characters(&[trade.initiator_id, trade.recipient_id]).await?;
        let (mut initiator, mut recipient) = pair(characters, trade.initiator_id, trade.recipient_id)?;

        if recipient.account_id != account_id {
            if initiator.account_id == account_id {
                laravel::abort!(403, "Only the recipient can accept this trade.");
            }
            laravel::abort!(404);
        }
        if trade.status != TradeStatus::Pending {
            laravel::abort!(409, "This trade is no longer pending.");
        }

        let all_ids: Vec<Uuid> = trade
            .offered_item_ids
            .iter()
            .chain(trade.requested_item_ids.iter())
            .copied()
            .collect();
        let items = lock_items(&all_ids).await?;
        let now = rpg_now();

        let (mut offered, mut requested): (Vec<Item>, Vec<Item>) = items
            .into_iter()
            .partition(|item| trade.offered_item_ids.contains(&item.id));
        for (side, from, to) in [(&offered, &initiator, &recipient), (&requested, &recipient, &initiator)] {
            for item in side {
                if item.owner_character_id != from.id {
                    laravel::abort!(409, "An item in this trade has changed hands.");
                }
                if let Err(error) = item.to_core().can_trade_to(CharacterId(to.id), now) {
                    laravel::abort!(409, "{}: {error}", item.template_id);
                }
                // Offers saved before stack sizes were recorded have no entry and must be proposed again.
                if trade.item_quantities.get(&item.id) != Some(&item.quantity) {
                    laravel::abort!(
                        409,
                        "The {} stack changed size since this trade was proposed; propose it again.",
                        item.template_id
                    );
                }
            }
        }
        let held =
            held_mid_match(&offered, &initiator, registry).or_else(|| held_mid_match(&requested, &recipient, registry));
        if let Some(item) = held {
            laravel::abort!(409, mid_match_message(item));
        }

        let offered_gold = trade.offered_gold;
        let requested_gold = trade.requested_gold;
        if initiator.gold < offered_gold || recipient.gold < requested_gold {
            laravel::abort!(409, "One side no longer has enough gold for this trade.");
        }

        let mut initiator_storage = Storage::load(initiator.id).await?;
        let mut recipient_storage = Storage::load(recipient.id).await?;
        for item in &offered {
            initiator_storage.release(item.container, item.slot_index);
        }
        for item in &requested {
            recipient_storage.release(item.container, item.slot_index);
        }

        let mut transferred = Vec::new();
        for (side, storage, to) in [
            (&mut offered, &mut recipient_storage, &recipient),
            (&mut requested, &mut initiator_storage, &initiator),
        ] {
            for item in side.iter_mut() {
                let Some((container, slot_index)) = storage.take_any(false) else {
                    laravel::abort!(409, "Inventory is full; free some space before trading.");
                };
                transferred.push(TransferredItem {
                    item_id: item.id,
                    template_id: item.template_id.clone(),
                    quantity: item.quantity,
                    from_character_id: item.owner_character_id,
                    to_character_id: to.id,
                });
                update!(item {
                    owner_character_id: to.id,
                    container,
                    slot_index,
                })
                .await?;
            }
        }

        if offered_gold != requested_gold {
            update!(initiator { gold += requested_gold - offered_gold }).await?;
            update!(recipient { gold += offered_gold - requested_gold }).await?;
        }

        let ledger_id = laravel::str::uuid7();
        let shared_lobby = initiator
            .active_lobby_id
            .filter(|lobby| recipient.active_lobby_id == Some(*lobby));
        db::table("trade_ledger")
            .insert(values! {
                id: ledger_id,
                lobby_id: shared_lobby,
                character_a_id: initiator.id,
                character_a_name: initiator.name.clone(),
                character_b_id: recipient.id,
                character_b_name: recipient.name.clone(),
                a_to_b_gold: offered_gold,
                b_to_a_gold: requested_gold,
                transferred_items: Json(transferred),
                committed_at: laravel::now().timestamp(),
            })
            .await?;

        update!(trade {
            status: TradeStatus::Completed,
            ledger_id: Some(ledger_id),
            resolved_at: Some(laravel::now().timestamp()),
        })
        .await?;

        Ok(trade)
    })
    .await?;

    view(trade, registry).await
}

pub async fn cancel(trade_id: Uuid, account_id: Uuid, registry: &GameRegistry) -> laravel::Result<TradeView> {
    let trade = db::transaction(async |_| {
        let mut trade = lock_trade(trade_id).await?;
        let owners = Character::query()
            .filter(Character::id.is_in([trade.initiator_id, trade.recipient_id]))
            .pluck(Character::account_id)
            .await?;
        if !owners.contains(&account_id) {
            laravel::abort!(404);
        }
        if trade.status != TradeStatus::Pending {
            laravel::abort!(409, "This trade is no longer pending.");
        }

        update!(trade {
            status: TradeStatus::Cancelled,
            resolved_at: Some(laravel::now().timestamp()),
        })
        .await?;

        Ok(trade)
    })
    .await?;

    view(trade, registry).await
}

pub async fn show(trade_id: Uuid, account_id: Uuid, registry: &GameRegistry) -> laravel::Result<TradeView> {
    let trade = TradeOffer::find_or_fail(trade_id).await?;
    let visible = Character::query()
        .filter(Character::id.is_in([trade.initiator_id, trade.recipient_id]) & Character::account_id.eq(account_id))
        .exists()
        .await?;
    if !visible {
        laravel::abort!(404);
    }

    view(trade, registry).await
}

async fn view(trade: TradeOffer, registry: &GameRegistry) -> laravel::Result<TradeView> {
    let load = async |ids: &[Uuid]| -> laravel::Result<Vec<ItemView>> {
        Ok(Item::query()
            .filter(Item::id.is_in(ids))
            .order_by(Item::id.asc())
            .get()
            .await?
            .into_iter()
            .map(|item| ItemView::new(item, registry))
            .collect())
    };

    Ok(TradeView {
        offered_items: load(&trade.offered_item_ids).await?,
        requested_items: load(&trade.requested_item_ids).await?,
        trade,
    })
}

async fn lock_trade(trade_id: Uuid) -> laravel::Result<TradeOffer> {
    let exists = db::table("trade_offers")
        .filter(col("id").eq(trade_id))
        .lock_for_update()
        .exists()
        .await?;
    if !exists {
        laravel::abort!(404);
    }

    TradeOffer::find_or_fail(trade_id).await
}

/// The first potion or Titan stone a hero in an active lobby would hand over: the game server
/// counts those for the whole match, so they stay put until the hero leaves.
fn held_mid_match<'a>(items: &'a [Item], owner: &Character, registry: &GameRegistry) -> Option<&'a Item> {
    if !owner.is_in_active_lobby() {
        return None;
    }
    items.iter().find(|item| {
        registry
            .items
            .get(&item.template_key())
            .is_some_and(|template| template.kind.tracked_mid_match())
    })
}

fn mid_match_message(item: &Item) -> String {
    format!(
        "{} is on the hero's potion belt or altar list until the match ends; trade it after leaving the lobby.",
        item.template_id
    )
}
