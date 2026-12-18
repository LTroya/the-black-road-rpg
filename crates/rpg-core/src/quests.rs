//! Data-driven quests (`data/quests.toml`). Layer 1 owns the quest log (accept, abandon, turn in
//! and rewards); Layer 2 counts objective progress live and saves it through loot checkpoints.
//! Both sides use these rules so progress can never exceed what a quest asks for.

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::ids::{ItemTemplateId, MonsterId, QuestId, ZoneId};
use crate::monsters::MonsterDef;
use crate::world::ZoneDef;

/// A hero can track this many quests at once.
pub const MAX_ACTIVE_QUESTS: usize = 10;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestDef {
    pub id: QuestId,
    pub display_name: String,
    pub summary: String,
    #[serde(default = "default_min_level")]
    pub min_level: u8,
    /// Quests that must be turned in before this one is offered.
    #[serde(default)]
    pub prerequisites: Vec<QuestId>,
    pub objectives: Vec<QuestObjective>,
    #[serde(default)]
    pub rewards: QuestRewards,
}

fn default_min_level() -> u8 {
    1
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum QuestObjective {
    /// Kill `count` monsters of this kind (any party member on the threat table counts).
    Kill { monster_id: MonsterId, count: u32 },
    /// Set foot in a zone.
    ReachZone { zone_id: ZoneId },
}

impl QuestObjective {
    pub fn target(&self) -> u32 {
        match self {
            Self::Kill { count, .. } => (*count).max(1),
            Self::ReachZone { .. } => 1,
        }
    }

    pub fn label(
        &self,
        monsters: &HashMap<MonsterId, MonsterDef>,
        zones: &HashMap<ZoneId, ZoneDef>,
    ) -> String {
        match self {
            Self::Kill { monster_id, .. } => {
                let name = monsters
                    .get(monster_id)
                    .map_or(monster_id.as_str(), |m| m.display_name.as_str());
                format!("Slay {name}")
            }
            Self::ReachZone { zone_id } => {
                let name = zones
                    .get(zone_id)
                    .map_or(zone_id.as_str(), |z| z.display_name.as_str());
                format!("Reach {name}")
            }
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestRewards {
    #[serde(default)]
    pub xp: u64,
    #[serde(default)]
    pub gold: u64,
    #[serde(default)]
    pub items: Vec<QuestRewardItem>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestRewardItem {
    pub item_template_id: ItemTemplateId,
    #[serde(default = "one")]
    pub quantity: u32,
}

fn one() -> u32 {
    1
}

/// One active quest's counters, one per objective (the join-token loadout carries these).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QuestProgress {
    pub quest_id: QuestId,
    pub progress: Vec<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QuestStatus {
    Active,
    Completed,
    TurnedIn,
}

/// A quest as a client shows it (tracker, quest log).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuestView {
    pub quest_id: QuestId,
    pub display_name: String,
    pub objectives: Vec<ObjectiveView>,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ObjectiveView {
    pub label: String,
    pub current: u32,
    pub target: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum QuestError {
    #[error("unknown quest '{0}'")]
    UnknownQuest(QuestId),
    #[error("requires level {0}")]
    LevelTooLow(u8),
    #[error("finish '{0}' first")]
    MissingPrerequisite(QuestId),
    #[error("quest already accepted or finished")]
    AlreadyTaken,
    #[error("you can track at most {MAX_ACTIVE_QUESTS} quests")]
    TooManyActive,
    #[error("quest is not active")]
    NotActive,
    #[error("quest objectives are not complete yet")]
    NotComplete,
}

impl QuestDef {
    /// Progress padded/clamped to this quest's objectives.
    pub fn normalize(&self, progress: &[u32]) -> Vec<u32> {
        self.objectives
            .iter()
            .enumerate()
            .map(|(i, obj)| progress.get(i).copied().unwrap_or(0).min(obj.target()))
            .collect()
    }

    pub fn is_complete(&self, progress: &[u32]) -> bool {
        self.objectives
            .iter()
            .enumerate()
            .all(|(i, obj)| progress.get(i).copied().unwrap_or(0) >= obj.target())
    }

    /// Progress only moves forward: element-wise max of what is stored and what was reported.
    pub fn merge(&self, stored: &[u32], reported: &[u32]) -> Vec<u32> {
        let stored = self.normalize(stored);
        let reported = self.normalize(reported);
        stored
            .iter()
            .zip(&reported)
            .map(|(a, b)| (*a).max(*b))
            .collect()
    }

    /// Counts a kill; returns true when a counter moved.
    pub fn record_kill(&self, progress: &mut Vec<u32>, monster: &MonsterId) -> bool {
        self.advance(
            progress,
            |obj| matches!(obj, QuestObjective::Kill { monster_id, .. } if monster_id == monster),
        )
    }

    /// Counts arriving in a zone; returns true when a counter moved.
    pub fn record_zone(&self, progress: &mut Vec<u32>, zone: &ZoneId) -> bool {
        self.advance(
            progress,
            |obj| matches!(obj, QuestObjective::ReachZone { zone_id } if zone_id == zone),
        )
    }

    fn advance(&self, progress: &mut Vec<u32>, matches: impl Fn(&QuestObjective) -> bool) -> bool {
        *progress = self.normalize(progress);
        let mut moved = false;
        for (i, obj) in self.objectives.iter().enumerate() {
            if matches(obj) && progress[i] < obj.target() {
                progress[i] += 1;
                moved = true;
            }
        }
        moved
    }

    pub fn view(
        &self,
        progress: &[u32],
        monsters: &HashMap<MonsterId, MonsterDef>,
        zones: &HashMap<ZoneId, ZoneDef>,
    ) -> QuestView {
        let progress = self.normalize(progress);
        QuestView {
            quest_id: self.id.clone(),
            display_name: self.display_name.clone(),
            objectives: self
                .objectives
                .iter()
                .zip(&progress)
                .map(|(obj, current)| ObjectiveView {
                    label: obj.label(monsters, zones),
                    current: *current,
                    target: obj.target(),
                })
                .collect(),
            completed: self.is_complete(&progress),
        }
    }
}

/// Whether a hero may accept `quest`, given its log (`quest id -> status`).
pub fn validate_accept(
    quest: &QuestDef,
    level: u8,
    log: &HashMap<QuestId, QuestStatus>,
) -> Result<(), QuestError> {
    if log.contains_key(&quest.id) {
        return Err(QuestError::AlreadyTaken);
    }
    if level < quest.min_level {
        return Err(QuestError::LevelTooLow(quest.min_level));
    }
    if let Some(missing) = quest
        .prerequisites
        .iter()
        .find(|id| log.get(*id) != Some(&QuestStatus::TurnedIn))
    {
        return Err(QuestError::MissingPrerequisite(missing.clone()));
    }
    let active = log
        .values()
        .filter(|s| matches!(s, QuestStatus::Active | QuestStatus::Completed))
        .count();
    if active >= MAX_ACTIVE_QUESTS {
        return Err(QuestError::TooManyActive);
    }
    Ok(())
}

/// Quests a hero could pick up now (prerequisites done, not yet taken), lowest level first.
pub fn available_quests<'a>(
    quests: &'a HashMap<QuestId, QuestDef>,
    level: u8,
    log: &HashMap<QuestId, QuestStatus>,
) -> Vec<&'a QuestDef> {
    let mut list: Vec<&QuestDef> = quests
        .values()
        .filter(|q| {
            !log.contains_key(&q.id)
                && q.prerequisites
                    .iter()
                    .all(|p| log.get(p) == Some(&QuestStatus::TurnedIn))
                && q.min_level <= level.saturating_add(2)
        })
        .collect();
    list.sort_by(|a, b| {
        a.min_level
            .cmp(&b.min_level)
            .then_with(|| a.id.as_str().cmp(b.id.as_str()))
    });
    list
}
