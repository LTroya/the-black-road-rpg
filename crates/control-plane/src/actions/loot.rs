use std::collections::HashMap;
use std::collections::hash_map::Entry;

use chrono::DateTime;
use laravel::db::{self, Json, col, values};
use laravel::model::update;
use laravel::str::Uuid;
use laravel::validation::invalid;
use rpg_core::progression::apply_xp;
use rpg_core::protocol::{LootCheckpoint, LootCheckpointError};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::validate_stat_allocation;
use serde::Serialize;

use crate::actions::inventory::{NewItems, Storage, grant, lock_characters, lock_items};
use crate::models::{Container, Item, Lobby, LobbyStatus, from_chrono, rpg_now};

#[derive(Serialize)]
pub struct CheckpointReceipt {
    pub checkpoint_id: Uuid,
    pub duplicate: bool,
    pub items_granted: usize,
    pub gold_granted: u64,
    pub xp_granted: u64,
    pub levels_gained: u32,
    pub waypoints_unlocked: usize,
    pub quests_completed: usize,
    pub items_consumed: u32,
    /// Spent mid-match but no longer in the bags: taken as far as they go, never refused.
    pub items_short: u32,
    pub stat_points_allocated: u32,
    /// Spent mid-match beyond what the saved level allows (a bug): skipped and logged, never refused.
    pub stat_points_refused: u32,
}

impl CheckpointReceipt {
    fn duplicate(checkpoint_id: Uuid) -> Self {
        Self {
            checkpoint_id,
            duplicate: true,
            items_granted: 0,
            gold_granted: 0,
            xp_granted: 0,
            levels_gained: 0,
            waypoints_unlocked: 0,
            quests_completed: 0,
            items_consumed: 0,
            items_short: 0,
            stat_points_allocated: 0,
            stat_points_refused: 0,
        }
    }
}

pub fn rejection(error: LootCheckpointError) -> laravel::Error {
    let status = match error {
        LootCheckpointError::InvalidSignature | LootCheckpointError::Stale => 401,
        LootCheckpointError::Malformed => 400,
        _ => 422,
    };
    laravel::abort_with(status, error.to_string())
}

/// How long after a match ends Layer 2 may still deliver its final (or retried) checkpoints.
const CLOSED_LOBBY_GRACE_SECS: i64 = 15 * 60;

/// Loot earned in the last seconds of a match arrives after the host closes the lobby, so a lobby
/// that actually started keeps accepting checkpoints for a short grace period after closing.
fn accepts_loot(lobby: &Lobby) -> bool {
    match lobby.status {
        LobbyStatus::InProgress => true,
        LobbyStatus::Closed => {
            lobby.started_at.is_some()
                && laravel::now().timestamp().as_second() - lobby.updated_at.as_second() <= CLOSED_LOBBY_GRACE_SECS
        }
        LobbyStatus::Open => false,
    }
}

/// Persists a signed personal-loot checkpoint exactly once; replays return the original receipt.
pub async fn record(checkpoint: LootCheckpoint, registry: &GameRegistry) -> laravel::Result<CheckpointReceipt> {
    if let Some(drop) = checkpoint
        .drops
        .iter()
        .find(|drop| !registry.items.contains_key(&drop.item_template_id))
    {
        invalid!(drops => format!("Unknown item template {}.", drop.item_template_id));
    }
    if let Some(unlock) = checkpoint
        .waypoints
        .iter()
        .find(|unlock| !registry.zones.get(&unlock.zone_id).is_some_and(|zone| zone.has_waypoint))
    {
        invalid!(waypoints => format!("Zone {} has no waypoint.", unlock.zone_id));
    }
    if let Some(update) = checkpoint
        .quests
        .iter()
        .find(|update| !registry.quests.contains_key(&update.progress.quest_id))
    {
        invalid!(quests => format!("Unknown quest {}.", update.progress.quest_id));
    }
    if let Some(spent) = checkpoint
        .consumed
        .iter()
        .find(|spent| !registry.items.contains_key(&spent.item_template_id))
    {
        invalid!(consumed => format!("Unknown item template {}.", spent.item_template_id));
    }

    let already_recorded = db::table("loot_checkpoints")
        .filter(col("id").eq(checkpoint.checkpoint_id))
        .exists()
        .await?;
    if already_recorded {
        return Ok(CheckpointReceipt::duplicate(checkpoint.checkpoint_id));
    }

    let lobby = Lobby::find_or_fail(checkpoint.lobby_id.0).await?;
    if !accepts_loot(&lobby) {
        laravel::abort!(409, "Loot can only be checkpointed for an in-progress or just-finished lobby.");
    }
    let members: Vec<Uuid> = db::table("lobby_members")
        .filter(col("lobby_id").eq(lobby.id))
        .pluck("character_id")
        .await?;
    let characters: Vec<Uuid> = checkpoint.characters().into_iter().map(|id| id.0).collect();
    if characters.iter().any(|id| !members.contains(id)) {
        invalid!(drops => "Every recipient and participant must be a member of the lobby.");
    }

    let gold_total: u64 = checkpoint.gold.iter().map(|award| award.amount).sum();
    let issued_at = DateTime::from_timestamp(checkpoint.issued_at, 0).unwrap_or_else(rpg_now);

    db::transaction(async |_| {
        let inserted = db::transaction(async |_| {
            db::table("loot_checkpoints")
                .insert(values! {
                    id: checkpoint.checkpoint_id,
                    lobby_id: lobby.id,
                    reason: serde_json::to_value(checkpoint.reason)
                        .ok()
                        .and_then(|v| v.as_str().map(str::to_owned))
                        .unwrap_or_default(),
                    drops_count: checkpoint.drops.len() as i32,
                    gold_total: gold_total as i64,
                    issued_at: from_chrono(issued_at),
                })
                .await
        })
        .await;
        match inserted {
            Ok(_) => {}
            Err(error) if db::is_unique_violation(&error) => {
                return Ok(CheckpointReceipt::duplicate(checkpoint.checkpoint_id));
            }
            Err(error) => return Err(error),
        }

        let mut locked = lock_characters(&characters).await?;

        let mut storages: HashMap<Uuid, Storage> = HashMap::new();
        let mut items_granted = 0;
        for drop in &checkpoint.drops {
            let recipient = drop.recipient.0;
            let template = &registry.items[&drop.item_template_id];
            let participants = if drop.participants.is_empty() {
                vec![drop.recipient]
            } else {
                drop.participants.clone()
            };
            let storage = match storages.entry(recipient) {
                Entry::Occupied(entry) => entry.into_mut(),
                Entry::Vacant(entry) => entry.insert(Storage::load(recipient).await?),
            };
            items_granted += grant(
                storage,
                NewItems {
                    owner_id: recipient,
                    template,
                    quantity: drop.quantity,
                    binding: template.bind_policy.initial_binding(issued_at, &participants),
                    crafted_by: None,
                    overflow: true,
                },
            )
            .await?
            .len();
        }

        for award in &checkpoint.gold {
            db::table("characters")
                .filter(col("id").eq(award.character_id.0))
                .increment("gold", award.amount as i64)
                .await?;
        }

        let mut levels_gained = 0;
        for award in &checkpoint.xp {
            let Some(character) = locked.iter_mut().find(|c| c.id == award.character_id.0) else {
                continue;
            };
            let gain = apply_xp(character.level_u8(), character.xp.max(0) as u64, award.amount);
            levels_gained += u32::from(gain.levels_gained);
            update!(character {
                xp: gain.total_xp as i64,
                level: i16::from(gain.level),
            })
            .await?;
            // Stat points spent in this checkpoint are checked against the level just reached.
            character.level = i16::from(gain.level);
        }

        let mut waypoints_unlocked = 0;
        for unlock in &checkpoint.waypoints {
            let Some(character) = locked.iter_mut().find(|c| c.id == unlock.character_id.0) else {
                continue;
            };
            let zone = unlock.zone_id.as_str().to_owned();
            if character.unlocked_waypoints.0.contains(&zone) {
                continue;
            }
            let mut unlocked = character.unlocked_waypoints.0.clone();
            unlocked.push(zone);
            waypoints_unlocked += 1;
            update!(character {
                unlocked_waypoints: Json(unlocked),
            })
            .await?;
        }

        let quests_completed = crate::actions::quests::apply_updates(&checkpoint.quests, registry).await?;

        let mut items_consumed = 0;
        let mut items_short = 0;
        for spent in &checkpoint.consumed {
            let taken = consume(spent.character_id.0, spent.item_template_id.as_str(), spent.quantity).await?;
            if taken < spent.quantity {
                // Tracked items cannot leave a hero mid-lobby, so this means a bug or a lobby closed
                // under a live room. Refusing would also throw away the rest of the party's loot in
                // this checkpoint, so take what is there and leave a trail.
                tracing::warn!(
                    checkpoint = %checkpoint.checkpoint_id,
                    character = %spent.character_id.0,
                    item = spent.item_template_id.as_str(),
                    spent = spent.quantity,
                    taken,
                    "a hero spent items mid-match that its bags no longer hold"
                );
                items_short += spent.quantity - taken;
            }
            items_consumed += taken;
        }

        let mut stat_points_allocated = 0;
        let mut stat_points_refused = 0;
        for allocation in &checkpoint.allocations {
            let Some(character) = locked.iter_mut().find(|c| c.id == allocation.character_id.0) else {
                continue;
            };
            match validate_stat_allocation(character.level_u8(), character.allocated_stats(), allocation.points) {
                Ok(updated) => {
                    stat_points_allocated += allocation.points.total();
                    update!(character {
                        alloc_strength: updated.strength as i32,
                        alloc_agility: updated.agility as i32,
                        alloc_intelligence: updated.intelligence as i32,
                    })
                    .await?;
                }
                Err(error) => {
                    // The room checks the same rule against the same level, so this only follows a
                    // bug; refusing would throw away the rest of the party's checkpoint.
                    tracing::warn!(
                        checkpoint = %checkpoint.checkpoint_id,
                        character = %allocation.character_id.0,
                        %error,
                        "a hero spent stat points mid-match that its saved level does not allow"
                    );
                    stat_points_refused += allocation.points.total();
                }
            }
        }

        Ok(CheckpointReceipt {
            checkpoint_id: checkpoint.checkpoint_id,
            duplicate: false,
            waypoints_unlocked,
            quests_completed,
            items_consumed,
            items_short,
            stat_points_allocated,
            stat_points_refused,
            items_granted,
            gold_granted: gold_total,
            xp_granted: checkpoint.xp.iter().map(|award| award.amount).sum(),
            levels_gained,
        })
    })
    .await
}

/// Takes up to `quantity` of a template from the hero's bags (smallest stacks first). The game
/// server already acted on the item, so a stack that went missing is not an error.
async fn consume(character_id: Uuid, template_id: &str, quantity: u32) -> laravel::Result<u32> {
    let stack_ids = Item::query()
        .filter(
            Item::owner_character_id.eq(character_id)
                & Item::container.is_in([Container::Backpack, Container::Bank])
                & Item::template_id.eq(template_id),
        )
        .pluck(Item::id)
        .await?;
    let mut stacks = lock_items(&stack_ids).await?;
    // Backpack first (the potion belt drinks from it), then the smallest stacks.
    stacks.sort_by_key(|item| {
        (
            item.container != Container::Backpack,
            item.quantity,
            item.id,
        )
    });

    let mut left = quantity as i32;
    for mut stack in stacks {
        if left == 0 {
            break;
        }
        let take = stack.quantity.min(left);
        left -= take;
        if take == stack.quantity {
            stack.delete().await?;
        } else {
            update!(stack { quantity -= take }).await?;
        }
    }
    Ok(quantity - left as u32)
}
