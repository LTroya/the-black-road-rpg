use laravel::db::{self, col, values};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use rpg_core::crafting::{
    CharacterProfession, MAX_PROFESSIONS_PER_CHARACTER, ProfessionError, ProfessionKind, profession_level_after_xp,
    validate_learn_profession,
};
use rpg_core::ids::CharacterId;
use serde::Serialize;

use crate::actions::characters::lock_owned_character;
use crate::models::CraftOrder;
use crate::models::CraftOrderStatus;

#[derive(db::FromRow, Serialize)]
pub struct ProfessionRow {
    pub profession: String,
    pub level: i16,
    pub xp: i64,
    pub learned_at: Timestamp,
}

#[derive(Serialize)]
pub struct ProfessionSheet {
    pub character_id: Uuid,
    pub max_professions: usize,
    pub professions: Vec<ProfessionRow>,
}

pub async fn sheet(character_id: Uuid) -> laravel::Result<ProfessionSheet> {
    Ok(ProfessionSheet {
        character_id,
        max_professions: MAX_PROFESSIONS_PER_CHARACTER,
        professions: rows(character_id).await?,
    })
}

pub async fn rows(character_id: Uuid) -> laravel::Result<Vec<ProfessionRow>> {
    db::table("character_professions")
        .select(["profession", "level", "xp", "learned_at"])
        .filter(col("character_id").eq(character_id))
        .order_by(col("learned_at").asc())
        .get()
        .await
}

pub async fn known(character_id: Uuid) -> laravel::Result<Vec<CharacterProfession>> {
    Ok(rows(character_id)
        .await?
        .into_iter()
        .filter_map(|row| {
            Some(CharacterProfession {
                character_id: CharacterId(character_id),
                profession: parse(&row.profession)?,
                level: row.level.max(1) as u16,
                xp: row.xp.max(0) as u64,
            })
        })
        .collect())
}

pub async fn learn(
    character_id: Uuid,
    account_id: Uuid,
    profession: ProfessionKind,
) -> laravel::Result<ProfessionSheet> {
    db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;
        let existing = known(character.id).await?;

        if let Err(error) = validate_learn_profession(&existing, profession) {
            return Err(profession_conflict(error));
        }

        db::table("character_professions")
            .insert(values! {
                character_id: character.id,
                profession: name(profession),
                level: 1_i16,
                xp: 0_i64,
                learned_at: laravel::now().timestamp(),
            })
            .await?;

        Ok(())
    })
    .await?;

    sheet(character_id).await
}

pub async fn forget(
    character_id: Uuid,
    account_id: Uuid,
    profession: ProfessionKind,
) -> laravel::Result<ProfessionSheet> {
    db::transaction(async |_| {
        let character = lock_owned_character(character_id, account_id).await?;

        let has_open_commissions = CraftOrder::query()
            .filter(CraftOrder::crafter_id.eq(character.id) & CraftOrder::status.eq(CraftOrderStatus::Open))
            .exists()
            .await?;
        if has_open_commissions {
            laravel::abort!(409, "Finish or cancel your open craft commissions first.");
        }

        let deleted = db::table("character_professions")
            .filter(col("character_id").eq(character.id) & col("profession").eq(name(profession)))
            .delete()
            .await?;
        if deleted == 0 {
            laravel::abort!(404);
        }

        Ok(())
    })
    .await?;

    sheet(character_id).await
}

/// Adds crafting XP to a profession row; the crafter's character row must already be locked.
pub(crate) async fn grant_xp(character_id: Uuid, profession: &CharacterProfession, gain: u64) -> laravel::Result<()> {
    let xp = profession.xp.saturating_add(gain);
    let level = profession_level_after_xp(profession.level, xp);

    db::table("character_professions")
        .filter(col("character_id").eq(character_id) & col("profession").eq(name(profession.profession)))
        .update(values! {
            xp: i64::try_from(xp).unwrap_or(i64::MAX),
            level: level as i16,
        })
        .await?;

    Ok(())
}

pub fn parse(value: &str) -> Option<ProfessionKind> {
    serde_json::from_value(serde_json::Value::String(value.to_owned())).ok()
}

pub fn name(profession: ProfessionKind) -> String {
    serde_json::to_value(profession)
        .ok()
        .and_then(|value| value.as_str().map(str::to_owned))
        .unwrap_or_default()
}

pub(crate) fn profession_conflict(error: ProfessionError) -> laravel::Error {
    laravel::abort_with(409, error.to_string())
}
