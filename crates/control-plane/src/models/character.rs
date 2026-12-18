use laravel::auth::{Access, policy};
use laravel::db::Json;
use laravel::model::{BelongsTo, Faker, IntoCreate, create, factory, model};
use laravel::str::Uuid;
use laravel::time::Timestamp;
use rpg_core::ids::{ClassId, LobbyId};
use rpg_core::registry::GameRegistry;
use rpg_core::stats::{
    DerivedStats, PrimaryStats, StatModifier, available_stat_points, compute_derived_stats,
};

use crate::models::Account;

#[model]
pub struct Character {
    pub id: Uuid,
    pub account_id: Uuid,
    pub name: String,
    pub class_id: String,
    #[default]
    pub level: i16,
    #[default]
    pub xp: i64,
    #[default]
    pub gold: i64,
    #[default]
    pub alloc_strength: i32,
    #[default]
    pub alloc_agility: i32,
    #[default]
    pub alloc_intelligence: i32,
    #[default]
    pub unlocked_waypoints: Json<Vec<String>>,
    #[default]
    pub paid_respecs: i32,
    pub active_lobby_id: Option<Uuid>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl Character {
    pub fn level_u8(&self) -> u8 {
        self.level.clamp(1, i16::from(rpg_core::stats::MAX_CHARACTER_LEVEL)) as u8
    }

    pub fn allocated_stats(&self) -> PrimaryStats {
        PrimaryStats {
            strength: self.alloc_strength.max(0) as u32,
            agility: self.alloc_agility.max(0) as u32,
            intelligence: self.alloc_intelligence.max(0) as u32,
        }
    }

    pub fn available_stat_points(&self) -> u32 {
        available_stat_points(self.level_u8(), self.allocated_stats())
    }

    /// Gold the next stat respec costs (`data/economy.toml`).
    pub fn respec_cost(&self, registry: &GameRegistry) -> u64 {
        registry
            .economy
            .respec
            .cost(self.level_u8(), self.paid_respecs.max(0) as u32)
    }

    pub fn is_in_active_lobby(&self) -> bool {
        self.active_lobby_id.is_some()
    }

    pub fn active_lobby_rpg_id(&self) -> Option<LobbyId> {
        self.active_lobby_id.map(LobbyId)
    }

    pub fn derived_stats(&self, registry: &GameRegistry) -> Option<DerivedStats> {
        self.derived_stats_with(registry, &[])
    }

    pub fn derived_stats_with(
        &self,
        registry: &GameRegistry,
        modifiers: &[StatModifier],
    ) -> Option<DerivedStats> {
        let class = registry.classes.get(&ClassId::new(&self.class_id))?;
        // Same layering as Layer 2: milestone passives first, then gear.
        let mut all = registry.milestone_passive_modifiers(class, self.level_u8());
        all.extend_from_slice(modifiers);

        Some(compute_derived_stats(
            self.level_u8(),
            class.base_stats,
            class.stats_per_level,
            self.allocated_stats(),
            &all,
        ))
    }

    pub fn gold_u64(&self) -> u64 {
        self.gold.max(0) as u64
    }
}

pub struct CharacterPolicy;

#[policy]
impl CharacterPolicy {
    pub fn view(account: &Account, character: &Character) -> Access {
        Self::owns(account, character)
    }

    pub fn update(account: &Account, character: &Character) -> Access {
        Self::owns(account, character)
    }

    pub fn delete(account: &Account, character: &Character) -> Access {
        Self::owns(account, character)
    }
}

impl CharacterPolicy {
    fn owns(account: &Account, character: &Character) -> Access {
        if account.id == character.account_id {
            Access::allow()
        } else {
            Access::deny_as_not_found()
        }
    }
}

#[factory(Character)]
pub struct CharacterFactory;

impl CharacterFactory {
    fn definition(fake: &mut Faker) -> impl IntoCreate<Character> {
        create!(Character {
            account: Account::factory(),
            name: format!("Hero_{}", fake.unique().user_name()),
            class_id: "spartan_warlord",
        })
    }

    pub fn class(self, class_id: impl Into<String>) -> Self {
        let class_id = class_id.into();
        self.state(move |character, _| character.class_id(&class_id))
    }

    pub fn level(self, level: i16) -> Self {
        self.state(move |character, _| character.level(level))
    }

    pub fn in_lobby(self, lobby_id: Uuid) -> Self {
        self.state(move |character, _| character.active_lobby_id(Some(lobby_id)))
    }
}
