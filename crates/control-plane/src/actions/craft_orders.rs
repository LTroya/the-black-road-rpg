use laravel::db::{self, col, values};
use laravel::model::{create, update};
use laravel::str::Uuid;
use laravel::validation::invalid;
use rpg_core::crafting::{self, EscrowCandidate, RecipeDef, plan_escrow, validate_fulfill_craft_order};
use rpg_core::ids::{CharacterId, CraftOrderId, ItemInstanceId, RecipeId};
use rpg_core::registry::GameRegistry;
use serde::Serialize;

use crate::actions::inventory::{ItemView, NewItems, Storage, grant, lock_characters, lock_items, pair};
use crate::actions::professions::{self, profession_conflict};
use crate::models::{Character, Container, CraftOrder, CraftOrderStatus, Item, Lobby, LobbyStatus, rpg_now, to_chrono};

pub struct CommissionParams {
    pub requester_id: Uuid,
    /// `None` posts a public Work Order to the Crafting Board.
    pub crafter_id: Option<Uuid>,
    pub recipe_id: String,
    pub tip_gold: u64,
}

#[derive(Serialize)]
pub struct CraftOrderView {
    #[serde(flatten)]
    pub order: CraftOrder,
    pub recipe: Option<RecipeDef>,
    pub escrow_items: Vec<ItemView>,
    pub output_item: Option<ItemView>,
}

/// A Crafting Board entry as seen by a would-be crafter.
#[derive(Serialize)]
pub struct WorkOrderView {
    #[serde(flatten)]
    pub order: CraftOrderView,
    pub requester_name: String,
    /// Why the chosen crafter cannot fulfill it yet (`None` = ready to craft).
    pub blocked: Option<String>,
}

#[derive(db::FromRow)]
struct EscrowRow {
    item_instance_id: Uuid,
    reserved_quantity: i32,
}

pub async fn list(account_id: Uuid, registry: &GameRegistry) -> laravel::Result<Vec<CraftOrderView>> {
    let character_ids = Character::query()
        .filter(Character::account_id.eq(account_id))
        .pluck(Character::id)
        .await?;

    let orders = CraftOrder::query()
        .filter(CraftOrder::requester_id.is_in(&character_ids) | CraftOrder::crafter_id.is_in(&character_ids))
        .order_by(CraftOrder::created_at.desc())
        .limit(50)
        .get()
        .await?;

    let mut views = Vec::with_capacity(orders.len());
    for order in orders {
        views.push(view(order, registry).await?);
    }
    Ok(views)
}

pub async fn show(order_id: Uuid, account_id: Uuid, registry: &GameRegistry) -> laravel::Result<CraftOrderView> {
    let order = CraftOrder::find_or_fail(order_id).await?;
    let parties: Vec<Uuid> = std::iter::once(order.requester_id).chain(order.crafter_id).collect();
    let visible = Character::query()
        .filter(Character::id.is_in(&parties) & Character::account_id.eq(account_id))
        .exists()
        .await?;
    if !visible {
        laravel::abort!(404);
    }

    view(order, registry).await
}

/// Opens a live commission: the tip leaves the requester's purse and every ingredient moves into
/// escrow (still owned by the requester) in the same transaction.
pub async fn create(
    account_id: Uuid,
    params: CommissionParams,
    registry: &GameRegistry,
) -> laravel::Result<CraftOrderView> {
    let Some(recipe) = registry.recipes.get(&RecipeId::new(&params.recipe_id)) else {
        invalid!(recipe_id => "The selected recipe does not exist.");
    };
    if params.crafter_id == Some(params.requester_id) {
        invalid!(crafter_id => "Commissions are placed with another player's crafter.");
    }
    if let Some(crafter_id) = params.crafter_id
        && Character::find(crafter_id).await?.is_none()
    {
        invalid!(crafter_id => "The selected crafter does not exist.");
    }

    let order = db::transaction(async |_| {
        let party: Vec<Uuid> = std::iter::once(params.requester_id).chain(params.crafter_id).collect();
        let mut characters = lock_characters(&party).await?;
        let Some(index) = characters.iter().position(|c| c.id == params.requester_id) else {
            laravel::abort!(404);
        };
        let mut requester = characters.swap_remove(index);
        if requester.account_id != account_id {
            laravel::abort!(404);
        }

        let lobby_id = match characters.pop() {
            Some(crafter) => {
                let Some(lobby_id) = shared_lobby(requester.id, crafter.id).await? else {
                    laravel::abort!(409, "Requester and crafter must share an active lobby.");
                };
                let draft = crafting::CraftOrder {
                    id: CraftOrderId::new_v4(),
                    requester_id: CharacterId(requester.id),
                    crafter_id: Some(CharacterId(crafter.id)),
                    recipe_id: recipe.id.clone(),
                    tip_gold: params.tip_gold,
                    escrowed_item_ids: Vec::new(),
                    status: crafting::CraftOrderStatus::Open,
                    created_at: rpg_now(),
                };
                let crafter_professions = professions::known(crafter.id).await?;
                validate_fulfill_craft_order(&draft, recipe, CharacterId(crafter.id), &crafter_professions)
                    .map_err(profession_conflict)?;
                Some(lobby_id)
            }
            None => {
                let open = CraftOrder::query()
                    .filter(
                        CraftOrder::requester_id.eq(requester.id)
                            & CraftOrder::lobby_id.is_null()
                            & CraftOrder::status.eq(CraftOrderStatus::Open),
                    )
                    .count()
                    .await?;
                crafting::validate_post_work_order(open as usize).map_err(profession_conflict)?;
                None
            }
        };

        if params.tip_gold > requester.gold_u64() {
            invalid!(tip_gold => "Your character does not have that much gold.");
        }

        let ingredient_ids: Vec<String> = recipe
            .ingredients
            .iter()
            .map(|i| i.item_template_id.to_string())
            .collect();
        let stack_ids = Item::query()
            .filter(
                Item::owner_character_id.eq(requester.id)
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

        let order = create!(CraftOrder {
            requester_id: requester.id,
            crafter_id: params.crafter_id,
            lobby_id,
            recipe_id: recipe.id.as_str(),
            tip_gold: params.tip_gold as i64,
        })
        .await?;

        for take in plan {
            let Some(stack) = stacks.iter_mut().find(|item| item.id == take.item_id.0) else {
                laravel::abort!(409);
            };
            let escrowed_id = if take.whole_stack {
                update!(stack {
                    container: Container::Escrow,
                    slot_index: 0,
                })
                .await?;
                stack.id
            } else {
                update!(stack { quantity -= take.quantity as i32 }).await?;
                create!(Item {
                    template_id: stack.template_id.as_str(),
                    owner_character_id: stack.owner_character_id,
                    container: Container::Escrow,
                    slot_index: 0,
                    quantity: take.quantity as i32,
                    bind_state: stack.bind_state,
                    tradeable_until: stack.tradeable_until,
                    eligible_party_ids: stack.eligible_party_ids.0.clone(),
                    crafted_by_character_id: stack.crafted_by_character_id,
                })
                .await?
                .id
            };

            db::table("craft_order_escrow_items")
                .insert(values! {
                    craft_order_id: order.id,
                    item_instance_id: escrowed_id,
                    reserved_quantity: take.quantity as i32,
                })
                .await?;
        }

        if params.tip_gold > 0 {
            update!(requester { gold -= params.tip_gold as i64 }).await?;
        }

        Ok(order)
    })
    .await?;

    view(order, registry).await
}

/// The crafter consumes the escrow, the requester receives the output, and the crafter gets the
/// tip and profession XP, all atomically.
/// Work Orders on the board have no assigned crafter: whoever fulfills one first (with
/// `crafter_id`, any qualified character of theirs) claims it in the same transaction.
pub async fn fulfill(
    order_id: Uuid,
    account_id: Uuid,
    chosen_crafter: Option<Uuid>,
    registry: &GameRegistry,
) -> laravel::Result<CraftOrderView> {
    let order = db::transaction(async |_| {
        let mut order = lock_order(order_id).await?;
        let Some(crafter_id) = order.crafter_id.or(chosen_crafter) else {
            invalid!(crafter_id => "Choose which of your characters crafts this Work Order.");
        };
        if order.requester_id == crafter_id {
            return Err(profession_conflict(crafting::ProfessionError::OwnWorkOrder));
        }
        let characters = lock_characters(&[order.requester_id, crafter_id]).await?;
        let (requester, mut crafter) = pair(characters, order.requester_id, crafter_id)?;

        if crafter.account_id != account_id {
            if requester.account_id == account_id {
                laravel::abort!(403, "Only the assigned crafter can fulfill this commission.");
            }
            laravel::abort!(404);
        }

        let recipe = registry
            .recipes
            .get(&RecipeId::new(&order.recipe_id))
            .ok_or_else(|| laravel::abort_with(409, "Recipe is no longer in the catalog."))?;
        let escrow = escrow_rows(order.id).await?;
        let crafter_professions = professions::known(crafter.id).await?;
        let core_order = crafting::CraftOrder {
            id: CraftOrderId(order.id),
            requester_id: CharacterId(requester.id),
            crafter_id: order.crafter_id.map(CharacterId),
            recipe_id: recipe.id.clone(),
            tip_gold: order.tip_gold.max(0) as u64,
            escrowed_item_ids: escrow.iter().map(|r| ItemInstanceId(r.item_instance_id)).collect(),
            status: order.status.into(),
            created_at: to_chrono(order.created_at),
        };
        if let Err(error) =
            validate_fulfill_craft_order(&core_order, recipe, CharacterId(crafter.id), &crafter_professions)
        {
            return Err(profession_conflict(error));
        }
        if order.lobby_id.is_some() && shared_lobby(requester.id, crafter.id).await? != order.lobby_id {
            laravel::abort!(
                409,
                "The commission lobby has ended; cancel it to recover the materials."
            );
        }

        let escrow_ids: Vec<Uuid> = escrow.iter().map(|r| r.item_instance_id).collect();
        let escrowed = lock_items(&escrow_ids).await?;
        let intact = escrowed.len() == escrow.len()
            && escrowed.iter().all(|item| {
                item.owner_character_id == requester.id
                    && item.container == Container::Escrow
                    && escrow
                        .iter()
                        .any(|r| r.item_instance_id == item.id && r.reserved_quantity == item.quantity)
            });
        if !intact {
            laravel::abort!(409, "Escrowed materials do not match this commission.");
        }

        db::table("craft_order_escrow_items")
            .filter(col("craft_order_id").eq(order.id))
            .delete()
            .await?;
        Item::query().filter(Item::id.is_in(&escrow_ids)).delete().await?;

        let output = registry
            .items
            .get(&recipe.output_item_id)
            .ok_or_else(|| laravel::abort_with(409, "Recipe output is no longer in the catalog."))?;
        let mut storage = Storage::load(requester.id).await?;
        let granted = grant(
            &mut storage,
            NewItems {
                owner_id: requester.id,
                template: output,
                quantity: recipe.output_quantity,
                binding: recipe
                    .output_bind_policy
                    .initial_binding(rpg_now(), &[CharacterId(requester.id)]),
                crafted_by: Some(crafter.id),
                overflow: true,
            },
        )
        .await?;

        if order.tip_gold > 0 {
            update!(crafter { gold += order.tip_gold }).await?;
        }
        if let Some(profession) = crafter_professions.iter().find(|p| p.profession == recipe.profession) {
            professions::grant_xp(crafter.id, profession, recipe.profession_xp_gain).await?;
        }

        update!(order {
            crafter_id: Some(crafter.id),
            status: CraftOrderStatus::Fulfilled,
            output_item_id: granted.last().copied(),
            resolved_at: Some(laravel::now().timestamp()),
        })
        .await?;

        Ok(order)
    })
    .await?;

    view(order, registry).await
}

/// Either party may cancel an open commission; materials return to the requester and the tip is
/// refunded.
pub async fn cancel(order_id: Uuid, account_id: Uuid, registry: &GameRegistry) -> laravel::Result<CraftOrderView> {
    let order = db::transaction(async |_| {
        let mut order = lock_order(order_id).await?;
        let party_ids: Vec<Uuid> = std::iter::once(order.requester_id).chain(order.crafter_id).collect();
        let characters = lock_characters(&party_ids).await?;
        if !characters.iter().any(|c| c.account_id == account_id) {
            laravel::abort!(404);
        }
        if order.status != CraftOrderStatus::Open {
            laravel::abort!(409, "This commission is no longer open.");
        }
        let Some(mut requester) = characters.into_iter().find(|c| c.id == order.requester_id) else {
            laravel::abort!(404);
        };

        let escrow = escrow_rows(order.id).await?;
        let escrow_ids: Vec<Uuid> = escrow.iter().map(|r| r.item_instance_id).collect();
        let escrowed = lock_items(&escrow_ids).await?;

        db::table("craft_order_escrow_items")
            .filter(col("craft_order_id").eq(order.id))
            .delete()
            .await?;

        let mut storage = Storage::load(requester.id).await?;
        for mut item in escrowed {
            let Some((container, slot_index)) = storage.take_any(true) else {
                laravel::abort!(409);
            };
            update!(item { container, slot_index }).await?;
        }

        if order.tip_gold > 0 {
            update!(requester { gold += order.tip_gold }).await?;
        }

        update!(order {
            status: CraftOrderStatus::Cancelled,
            resolved_at: Some(laravel::now().timestamp()),
        })
        .await?;

        Ok(order)
    })
    .await?;

    view(order, registry).await
}

/// Open Work Orders from other accounts, best tips first. With `crafter_id` (one of the
/// caller's characters) each entry says whether that character can craft it.
pub async fn board(
    account_id: Uuid,
    crafter_id: Option<Uuid>,
    registry: &GameRegistry,
) -> laravel::Result<Vec<WorkOrderView>> {
    let crafter_professions = match crafter_id {
        Some(id) => {
            let owned = Character::query()
                .filter(Character::id.eq(id) & Character::account_id.eq(account_id))
                .exists()
                .await?;
            if !owned {
                laravel::abort!(404);
            }
            Some((id, professions::known(id).await?))
        }
        None => None,
    };
    let own_characters = Character::query()
        .filter(Character::account_id.eq(account_id))
        .pluck(Character::id)
        .await?;

    let orders = CraftOrder::query()
        .filter(
            CraftOrder::crafter_id.is_null()
                & CraftOrder::status.eq(CraftOrderStatus::Open)
                & CraftOrder::requester_id.is_not_in(&own_characters),
        )
        .order_by(CraftOrder::tip_gold.desc())
        .order_by(CraftOrder::created_at.asc())
        .limit(50)
        .get()
        .await?;

    let mut entries = Vec::with_capacity(orders.len());
    for order in orders {
        let requester_name = Character::find(order.requester_id)
            .await?
            .map(|c| c.name)
            .unwrap_or_default();
        let blocked = match (
            &crafter_professions,
            registry.recipes.get(&RecipeId::new(&order.recipe_id)),
        ) {
            (_, None) => Some("Recipe is no longer in the catalog.".to_owned()),
            (None, Some(_)) => None,
            (Some((id, known)), Some(recipe)) => {
                let draft = crafting::CraftOrder {
                    id: CraftOrderId(order.id),
                    requester_id: CharacterId(order.requester_id),
                    crafter_id: None,
                    recipe_id: recipe.id.clone(),
                    tip_gold: order.tip_gold.max(0) as u64,
                    escrowed_item_ids: Vec::new(),
                    status: crafting::CraftOrderStatus::Open,
                    created_at: to_chrono(order.created_at),
                };
                validate_fulfill_craft_order(&draft, recipe, CharacterId(*id), known)
                    .err()
                    .map(|error| error.to_string())
            }
        };
        entries.push(WorkOrderView {
            order: view(order, registry).await?,
            requester_name,
            blocked,
        });
    }
    Ok(entries)
}

async fn view(order: CraftOrder, registry: &GameRegistry) -> laravel::Result<CraftOrderView> {
    let escrow_ids: Vec<Uuid> = escrow_rows(order.id)
        .await?
        .into_iter()
        .map(|r| r.item_instance_id)
        .collect();
    let escrow_items = Item::query()
        .filter(Item::id.is_in(&escrow_ids))
        .order_by(Item::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|item| ItemView::new(item, registry))
        .collect();
    let output_item = match order.output_item_id {
        Some(id) => Item::find(id).await?.map(|item| ItemView::new(item, registry)),
        None => None,
    };

    Ok(CraftOrderView {
        recipe: registry.recipes.get(&RecipeId::new(&order.recipe_id)).cloned(),
        escrow_items,
        output_item,
        order,
    })
}

async fn escrow_rows(order_id: Uuid) -> laravel::Result<Vec<EscrowRow>> {
    db::table("craft_order_escrow_items")
        .select(["item_instance_id", "reserved_quantity"])
        .filter(col("craft_order_id").eq(order_id))
        .order_by(col("item_instance_id").asc())
        .get()
        .await
}

async fn lock_order(order_id: Uuid) -> laravel::Result<CraftOrder> {
    let exists = db::table("craft_orders")
        .filter(col("id").eq(order_id))
        .lock_for_update()
        .exists()
        .await?;
    if !exists {
        laravel::abort!(404);
    }

    CraftOrder::find_or_fail(order_id).await
}

/// The non-closed lobby both characters currently belong to, if any.
async fn shared_lobby(a: Uuid, b: Uuid) -> laravel::Result<Option<Uuid>> {
    let lobbies_of = async |character_id: Uuid| -> laravel::Result<Vec<Uuid>> {
        db::table("lobby_members")
            .filter(col("character_id").eq(character_id))
            .pluck("lobby_id")
            .await
    };
    let theirs = lobbies_of(b).await?;
    let common: Vec<Uuid> = lobbies_of(a)
        .await?
        .into_iter()
        .filter(|lobby| theirs.contains(lobby))
        .collect();

    Ok(Lobby::query()
        .filter(Lobby::id.is_in(&common) & Lobby::status.ne(LobbyStatus::Closed))
        .order_by(Lobby::id.asc())
        .pluck(Lobby::id)
        .await?
        .into_iter()
        .next())
}
