use std::collections::HashMap;

use laravel::db::{self, Json, col, values};
use laravel::model::update;
use laravel::str::Uuid;
use rpg_core::ids::{CharacterId, QuestId};
use rpg_core::progression::apply_xp;
use rpg_core::protocol::QuestUpdate;
use rpg_core::quests::{
    MAX_ACTIVE_QUESTS, ObjectiveView, QuestDef, QuestError, QuestProgress, QuestStatus, available_quests,
    validate_accept,
};
use rpg_core::registry::GameRegistry;
use serde::Serialize;

use crate::actions::characters::lock_owned_character;
use crate::actions::inventory::{NewItems, Storage, grant};
use crate::models::{Character, rpg_now};

#[derive(db::FromRow)]
struct QuestRow {
    quest_id: String,
    status: String,
    progress: Json<Vec<u32>>,
}

impl QuestRow {
    fn status(&self) -> QuestStatus {
        serde_json::from_value(serde_json::Value::String(self.status.clone())).unwrap_or(QuestStatus::Active)
    }
}

#[derive(Serialize)]
pub struct QuestLog {
    pub character_id: Uuid,
    pub max_active: usize,
    pub active: Vec<QuestEntry>,
    pub available: Vec<QuestEntry>,
    pub finished: Vec<QuestEntry>,
}

#[derive(Serialize)]
pub struct QuestEntry {
    pub quest_id: String,
    pub display_name: String,
    pub summary: String,
    pub min_level: u8,
    pub status: Option<QuestStatus>,
    pub objectives: Vec<ObjectiveView>,
    pub completed: bool,
    pub rewards: RewardView,
    /// Why the hero cannot accept it yet (offers only).
    pub blocked: Option<String>,
}

#[derive(Serialize)]
pub struct RewardView {
    pub xp: u64,
    pub gold: u64,
    pub items: Vec<RewardItemView>,
}

#[derive(Serialize)]
pub struct RewardItemView {
    pub item_template_id: String,
    pub display_name: String,
    pub rarity: Option<rpg_core::items::ItemRarity>,
    pub quantity: u32,
}

#[derive(Serialize)]
pub struct TurnInReceipt {
    pub quest_id: String,
    pub xp_granted: u64,
    pub gold_granted: u64,
    pub items_granted: usize,
    pub levels_gained: u32,
    pub log: QuestLog,
}

async fn rows(character_id: Uuid) -> laravel::Result<Vec<QuestRow>> {
    db::table("character_quests")
        .select(["quest_id", "status", "progress"])
        .filter(col("character_id").eq(character_id))
        .order_by(col("accepted_at").asc())
        .get()
        .await
}

fn statuses(rows: &[QuestRow]) -> HashMap<QuestId, QuestStatus> {
    rows.iter()
        .map(|row| (QuestId::new(&row.quest_id), row.status()))
        .collect()
}

fn entry(def: &QuestDef, status: Option<QuestStatus>, progress: &[u32], registry: &GameRegistry) -> QuestEntry {
    let view = def.view(progress, &registry.monsters, &registry.zones);
    QuestEntry {
        quest_id: def.id.to_string(),
        display_name: def.display_name.clone(),
        summary: def.summary.clone(),
        min_level: def.min_level,
        status,
        completed: view.completed,
        objectives: view.objectives,
        rewards: RewardView {
            xp: def.rewards.xp,
            gold: def.rewards.gold,
            items: def
                .rewards
                .items
                .iter()
                .map(|item| {
                    let template = registry.items.get(&item.item_template_id);
                    RewardItemView {
                        item_template_id: item.item_template_id.to_string(),
                        display_name: template
                            .map_or_else(|| item.item_template_id.to_string(), |t| t.display_name.clone()),
                        rarity: template.map(|t| t.rarity),
                        quantity: item.quantity,
                    }
                })
                .collect(),
        },
        blocked: None,
    }
}

pub async fn log(character: &Character, registry: &GameRegistry) -> laravel::Result<QuestLog> {
    let rows = rows(character.id).await?;
    let taken = statuses(&rows);
    let (mut active, mut finished) = (Vec::new(), Vec::new());
    for row in &rows {
        let Some(def) = registry.quests.get(&QuestId::new(&row.quest_id)) else {
            continue;
        };
        let status = row.status();
        let item = entry(def, Some(status), &row.progress.0, registry);
        if status == QuestStatus::TurnedIn {
            finished.push(item);
        } else {
            active.push(item);
        }
    }
    let available = available_quests(&registry.quests, character.level_u8(), &taken)
        .into_iter()
        .map(|def| {
            let mut offer = entry(def, None, &[], registry);
            offer.blocked = validate_accept(def, character.level_u8(), &taken)
                .err()
                .map(|e| e.to_string());
            offer
        })
        .collect();

    Ok(QuestLog {
        character_id: character.id,
        max_active: MAX_ACTIVE_QUESTS,
        active,
        available,
        finished,
    })
}

/// Accepted (and completed, not yet turned in) quests for the join-token loadout.
pub async fn loadout(character_id: Uuid) -> laravel::Result<Vec<QuestProgress>> {
    Ok(rows(character_id)
        .await?
        .into_iter()
        .filter(|row| row.status() != QuestStatus::TurnedIn)
        .map(|row| QuestProgress {
            quest_id: QuestId::new(&row.quest_id),
            progress: row.progress.0,
        })
        .collect())
}

fn quest_def<'a>(registry: &'a GameRegistry, quest_id: &str) -> laravel::Result<&'a QuestDef> {
    match registry.quests.get(&QuestId::new(quest_id)) {
        Some(def) => Ok(def),
        None => laravel::abort!(404),
    }
}

fn quest_conflict(error: QuestError) -> laravel::Error {
    laravel::abort_with(409, error.to_string())
}

/// Accepting and abandoning happen between matches: the game server tracks the quests it was
/// handed at match start.
fn refuse_mid_match(character: &Character) -> laravel::Result<()> {
    if character.is_in_active_lobby() {
        laravel::abort!(409, "Accept or abandon quests between matches.");
    }
    Ok(())
}

pub async fn accept(
    character_id: Uuid,
    account_id: Uuid,
    quest_id: &str,
    registry: &GameRegistry,
) -> laravel::Result<QuestLog> {
    let def = quest_def(registry, quest_id)?;
    let character = db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;
        refuse_mid_match(&character)?;
        let taken = statuses(&rows(character.id).await?);
        validate_accept(def, character.level_u8(), &taken).map_err(quest_conflict)?;

        db::table("character_quests")
            .insert(values! {
                id: laravel::str::uuid7(),
                character_id: character.id,
                quest_id: def.id.to_string(),
                status: "active",
                progress: Json(def.normalize(&[])),
            })
            .await?;

        Ok(character)
    })
    .await?;

    log(&character, registry).await
}

pub async fn abandon(
    character_id: Uuid,
    account_id: Uuid,
    quest_id: &str,
    registry: &GameRegistry,
) -> laravel::Result<QuestLog> {
    let character = db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;
        refuse_mid_match(&character)?;
        let deleted = db::table("character_quests")
            .filter(
                col("character_id").eq(character.id)
                    & col("quest_id").eq(quest_id)
                    & col("status").is_in(["active", "completed"]),
            )
            .delete()
            .await?;
        if deleted == 0 {
            laravel::abort!(404);
        }
        Ok(character)
    })
    .await?;

    log(&character, registry).await
}

/// Pays out a finished quest in one transaction: gold, XP (with level-ups) and items.
pub async fn turn_in(
    character_id: Uuid,
    account_id: Uuid,
    quest_id: &str,
    registry: &GameRegistry,
) -> laravel::Result<TurnInReceipt> {
    let def = quest_def(registry, quest_id)?;
    let (character, items_granted, levels_gained) = db::transaction(async |_| {
        let mut character = lock_owned_character(character_id, account_id).await?;
        let row: Option<QuestRow> = db::table("character_quests")
            .select(["quest_id", "status", "progress"])
            .filter(col("character_id").eq(character.id) & col("quest_id").eq(quest_id))
            .lock_for_update()
            .first()
            .await?;
        let Some(row) = row else {
            return Err(quest_conflict(QuestError::NotActive));
        };
        match row.status() {
            QuestStatus::TurnedIn => return Err(quest_conflict(QuestError::NotActive)),
            _ if !def.is_complete(&row.progress.0) => return Err(quest_conflict(QuestError::NotComplete)),
            _ => {}
        }

        let rewards = &def.rewards;
        let mut storage = Storage::load(character.id).await?;
        let mut items_granted = 0;
        for reward in &rewards.items {
            let template = &registry.items[&reward.item_template_id];
            items_granted += grant(
                &mut storage,
                NewItems {
                    owner_id: character.id,
                    template,
                    quantity: reward.quantity,
                    binding: template
                        .bind_policy
                        .initial_binding(rpg_now(), &[CharacterId(character.id)]),
                    crafted_by: None,
                    overflow: true,
                },
            )
            .await?
            .len();
        }

        let gain = apply_xp(character.level_u8(), character.xp.max(0) as u64, rewards.xp);
        let gold = character
            .gold
            .saturating_add(i64::try_from(rewards.gold).unwrap_or(i64::MAX));
        update!(character {
            xp: gain.total_xp as i64,
            level: i16::from(gain.level),
            gold,
        })
        .await?;

        db::table("character_quests")
            .filter(col("character_id").eq(character.id) & col("quest_id").eq(quest_id))
            .update(values! {
                status: "turned_in",
                turned_in_at: laravel::now().timestamp(),
            })
            .await?;

        Ok((character, items_granted, u32::from(gain.levels_gained)))
    })
    .await?;

    Ok(TurnInReceipt {
        quest_id: def.id.to_string(),
        xp_granted: def.rewards.xp,
        gold_granted: def.rewards.gold,
        items_granted,
        levels_gained,
        log: log(&character, registry).await?,
    })
}

/// Merges checkpoint counters into accepted quests (characters already locked by the caller).
/// Progress only grows; quests the hero abandoned or already turned in are ignored.
pub(crate) async fn apply_updates(updates: &[QuestUpdate], registry: &GameRegistry) -> laravel::Result<usize> {
    let mut completed = 0;
    for update in updates {
        let Some(def) = registry.quests.get(&update.progress.quest_id) else {
            continue;
        };
        let row: Option<QuestRow> = db::table("character_quests")
            .select(["quest_id", "status", "progress"])
            .filter(
                col("character_id").eq(update.character_id.0)
                    & col("quest_id").eq(def.id.as_str())
                    & col("status").eq("active"),
            )
            .first()
            .await?;
        let Some(row) = row else {
            continue;
        };
        let merged = def.merge(&row.progress.0, &update.progress.progress);
        let done = def.is_complete(&merged);
        let query = db::table("character_quests")
            .filter(col("character_id").eq(update.character_id.0) & col("quest_id").eq(def.id.as_str()));
        if done {
            completed += 1;
            query
                .update(values! {
                    progress: Json(merged),
                    status: "completed",
                    completed_at: laravel::now().timestamp(),
                })
                .await?;
        } else {
            query.update(values! { progress: Json(merged) }).await?;
        }
    }
    Ok(completed)
}
