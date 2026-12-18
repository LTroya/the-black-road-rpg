//! The live town: while a hero's match runs, its town actions (crafting, the merchant, quests,
//! gear, the bank) still happen here, each in its own transaction, and that transaction also
//! journals what the game server must mirror on the live hero (`RoomChange`). The room collects
//! the journal with its heartbeat (`RoomReport.synced_through` → `RoomReportReply.changes`).
//!
//! Every action captures the hero's town state with [`RoomSync::begin`] after locking the
//! character row and journals the difference with [`RoomSync::finish`] before committing, so one
//! code path covers every action and a change can never be journaled without happening (or the
//! other way round). Join tokens carry the newest journal id already in their loadout
//! (`CharacterLoadout.sync_head`), read under the same row lock.

use std::collections::BTreeMap;

use laravel::db::{self, Json, col, values};
use laravel::str::Uuid;
use rpg_core::ids::{CharacterId, ItemTemplateId};
use rpg_core::items::{ItemKind, equipment_bonuses};
use rpg_core::protocol::{ROOM_SYNC_MAX_CHANGES, RoomChange, RoomSyncEntry, SyncCursor};
use rpg_core::quests::QuestProgress;
use rpg_core::registry::GameRegistry;

use crate::actions::inventory::carried_items;
use crate::models::{Character, Container, Item};

/// A hero's town state as the room sees it, captured before an action.
pub struct RoomSync {
    lobby_id: Option<Uuid>,
    character_id: Uuid,
    items: BTreeMap<ItemTemplateId, i64>,
    gear: Vec<Uuid>,
    quests: Vec<QuestProgress>,
    xp: i64,
}

#[derive(db::FromRow)]
struct ChangeRow {
    id: i64,
    character_id: Uuid,
    change: Json<RoomChange>,
}

impl RoomSync {
    /// Captures what the room mirrors; free for a hero who is not in a match.
    pub async fn begin(character: &Character, registry: &GameRegistry) -> laravel::Result<Self> {
        let mut sync = Self {
            lobby_id: character.active_lobby_id,
            character_id: character.id,
            items: BTreeMap::new(),
            gear: Vec::new(),
            quests: Vec::new(),
            xp: character.xp,
        };
        if sync.lobby_id.is_some() {
            sync.items = tracked_items(character.id, registry).await?;
            sync.gear = worn_ids(character.id).await?;
            sync.quests = crate::actions::quests::loadout(character.id).await?;
        }
        Ok(sync)
    }

    /// Journals whatever the action changed for the room (`character` as it stands now).
    pub async fn finish(self, _character: &Character, registry: &GameRegistry) -> laravel::Result<()> {
        let Some(lobby_id) = self.lobby_id else {
            return Ok(());
        };
        let mut changes = Vec::new();

        let mut items = tracked_items(self.character_id, registry).await?;
        for template in self.items.keys() {
            items.entry(template.clone()).or_insert(0);
        }
        for (item_template_id, after) in items {
            let delta = after - self.items.get(&item_template_id).copied().unwrap_or(0);
            if delta != 0 {
                changes.push(RoomChange::Items {
                    item_template_id,
                    delta,
                });
            }
        }

        if worn_ids(self.character_id).await? != self.gear {
            changes.push(RoomChange::Gear {
                modifiers: gear_modifiers(self.character_id, registry).await?,
            });
        }

        let quests = crate::actions::quests::loadout(self.character_id).await?;
        let ids = |list: &[QuestProgress]| list.iter().map(|q| q.quest_id.clone()).collect::<Vec<_>>();
        if ids(&quests) != ids(&self.quests) {
            changes.push(RoomChange::Quests { active: quests });
        }

        // Read back rather than trusting the caller's copy: some actions update the row only.
        let xp = Character::find_or_fail(self.character_id).await?.xp;
        if xp > self.xp {
            changes.push(RoomChange::Xp {
                amount: (xp - self.xp) as u64,
            });
        }

        for change in changes {
            db::table("room_sync_changes")
                .insert(values! {
                    lobby_id: lobby_id,
                    character_id: self.character_id,
                    change: Json(change),
                })
                .await?;
        }
        Ok(())
    }
}

/// Newest journal id for this hero (call with its row locked, next to reading its loadout).
pub async fn head(character_id: Uuid) -> laravel::Result<i64> {
    Ok(db::table("room_sync_changes")
        .filter(col("character_id").eq(character_id))
        .max::<i64>("id")
        .await?
        .unwrap_or(0))
}

/// The lobby's town changes each hero has not applied yet, oldest first (at most
/// `ROOM_SYNC_MAX_CHANGES`; the rest follow on the next heartbeat).
pub async fn changes_after(lobby_id: Uuid, cursors: &[SyncCursor]) -> laravel::Result<Vec<RoomSyncEntry>> {
    let mut changes = Vec::new();
    for cursor in cursors.iter().take(MAX_ROOM_HEROES) {
        let rows: Vec<ChangeRow> = db::table("room_sync_changes")
            .select(["id", "character_id", "change"])
            .filter(
                col("lobby_id").eq(lobby_id)
                    & col("character_id").eq(cursor.character_id.0)
                    & col("id").gt(cursor.through),
            )
            .order_by(col("id").asc())
            .limit(ROOM_SYNC_MAX_CHANGES as u64)
            .get()
            .await?;
        changes.extend(rows.into_iter().map(|row| RoomSyncEntry {
            seq: row.id,
            character_id: CharacterId(row.character_id),
            change: row.change.0,
        }));
    }
    changes.sort_by_key(|entry| entry.seq);
    changes.truncate(ROOM_SYNC_MAX_CHANGES);
    Ok(changes)
}

/// A lobby holds at most 8 heroes; a report naming more is not trusted to cost more queries.
const MAX_ROOM_HEROES: usize = 8;

/// What the room counts: potions in the backpack (the belt) and summoning stones in the bags.
async fn tracked_items(character_id: Uuid, registry: &GameRegistry) -> laravel::Result<BTreeMap<ItemTemplateId, i64>> {
    let potions = carried_items(character_id, registry, ItemKind::Consumable, &[Container::Backpack]).await?;
    let stones = carried_items(
        character_id,
        registry,
        ItemKind::SummoningStone,
        &[Container::Backpack, Container::Bank],
    )
    .await?;
    Ok(potions
        .into_iter()
        .chain(stones)
        .map(|count| (count.item_template_id, i64::from(count.quantity)))
        .collect())
}

async fn worn_ids(character_id: Uuid) -> laravel::Result<Vec<Uuid>> {
    Item::query()
        .filter(Item::owner_character_id.eq(character_id) & Item::container.eq(Container::Equipped))
        .order_by(Item::id.asc())
        .pluck(Item::id)
        .await
}

pub(crate) async fn gear_modifiers(
    character_id: Uuid,
    registry: &GameRegistry,
) -> laravel::Result<Vec<rpg_core::stats::StatModifier>> {
    let equipped = Item::query()
        .filter(Item::owner_character_id.eq(character_id) & Item::container.eq(Container::Equipped))
        .get()
        .await?;
    Ok(equipment_bonuses(
        equipped
            .iter()
            .filter_map(|item| registry.items.get(&item.template_key())),
        &registry.sets,
        &registry.abilities,
    )
    .modifiers)
}
