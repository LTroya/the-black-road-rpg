pub mod abilities;
pub mod classes;
pub mod crafting;
pub mod ids;
pub mod items;
pub mod protocol;
pub mod registry;
pub mod stats;
pub mod world;

#[cfg(test)]
mod tests {
    use std::path::Path;

    use chrono::{Duration, Utc};

    use crate::crafting::{
        validate_fulfill_craft_order, validate_learn_profession, CharacterProfession, CraftOrder,
        CraftOrderStatus, ProfessionError, ProfessionKind,
    };
    use crate::ids::{CharacterId, CraftOrderId, ItemInstanceId, ItemTemplateId, RecipeId};
    use crate::items::{
        BindState, ContainerKind, EquipError, ItemInstance, TradeValidationError,
    };
    use crate::registry::GameRegistry;
    use crate::stats::{compute_derived_stats, ModifierOp, PrimaryStats, StatKind, StatModifier};
    use crate::world::LobbyConfig;

    #[test]
    fn loads_and_validates_sample_tbr_data_files() {
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let registry = GameRegistry::load_from_dir(&data_dir)
            .expect("sample data/*.toml files should parse and satisfy referential integrity");

        assert_eq!(registry.classes.len(), 4);
        assert!(registry.recipes.contains_key(&RecipeId::from("forge_adamantium_greatsword")));
    }

    #[test]
    fn enforces_max_two_professions_per_character() {
        let cid = CharacterId::new_v4();
        let existing = vec![
            CharacterProfession {
                character_id: cid,
                profession: ProfessionKind::Blacksmith,
                level: 50,
                xp: 0,
            },
            CharacterProfession {
                character_id: cid,
                profession: ProfessionKind::Armorsmith,
                level: 20,
                xp: 0,
            },
        ];

        assert_eq!(
            validate_learn_profession(&existing, ProfessionKind::Alchemist),
            Err(ProfessionError::ProfessionCapReached)
        );
        assert_eq!(
            validate_learn_profession(&existing, ProfessionKind::Blacksmith),
            Err(ProfessionError::AlreadyLearned(ProfessionKind::Blacksmith))
        );
    }

    #[test]
    fn validates_craft_commission_profession_requirements() {
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let registry = GameRegistry::load_from_dir(&data_dir).unwrap();
        let recipe = &registry.recipes[&RecipeId::from("forge_adamantium_greatsword")];

        let requester = CharacterId::new_v4();
        let crafter = CharacterId::new_v4();
        let order = CraftOrder {
            id: CraftOrderId::new_v4(),
            requester_id: requester,
            crafter_id: Some(crafter),
            recipe_id: recipe.id.clone(),
            tip_gold: 500,
            escrowed_item_ids: vec![],
            status: CraftOrderStatus::Open,
            created_at: Utc::now(),
        };

        let low_level_bs = vec![CharacterProfession {
            character_id: crafter,
            profession: ProfessionKind::Blacksmith,
            level: 10,
            xp: 0,
        }];
        assert!(matches!(
            validate_fulfill_craft_order(&order, recipe, crafter, &low_level_bs),
            Err(ProfessionError::ProfessionLevelTooLow { .. })
        ));

        let master_bs = vec![CharacterProfession {
            character_id: crafter,
            profession: ProfessionKind::Blacksmith,
            level: 60,
            xp: 0,
        }];
        assert_eq!(
            validate_fulfill_craft_order(&order, recipe, crafter, &master_bs),
            Ok(())
        );
    }

    #[test]
    fn blocks_twinking_and_enforces_party_trade_window() {
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let registry = GameRegistry::load_from_dir(&data_dir).unwrap();
        let sword_tpl = &registry.items[&ItemTemplateId::from("adamantium_greatsword")];

        let owner = CharacterId::new_v4();
        let party_ally = CharacterId::new_v4();
        let stranger = CharacterId::new_v4();
        let now = Utc::now();

        let item = ItemInstance {
            id: ItemInstanceId::new_v4(),
            template_id: sword_tpl.id.clone(),
            owner_character_id: owner,
            container: ContainerKind::Backpack,
            equip_slot: None,
            slot_index: 0,
            quantity: 1,
            bind_state: BindState::PartyWindow,
            tradeable_until: Some(now + Duration::minutes(15)),
            eligible_party_ids: vec![owner, party_ally],
            crafted_by_character_id: None,
        };

        // Level 1 character cannot equip a level 45 weapon.
        assert!(matches!(
            item.can_equip(sword_tpl, 1, PrimaryStats { strength: 10, agility: 10, intelligence: 10 }),
            Err(EquipError::LevelTooLow { required: 45, actual: 1 })
        ));

        // Party ally within 15 mins can receive it; stranger cannot.
        assert_eq!(item.can_trade_to(party_ally, now), Ok(()));
        assert_eq!(
            item.can_trade_to(stranger, now),
            Err(TradeValidationError::RecipientNotEligible)
        );
        assert_eq!(
            item.can_trade_to(party_ally, now + Duration::minutes(20)),
            Err(TradeValidationError::PartyWindowExpired)
        );
    }

    #[test]
    fn computes_stats_and_boss_scaling_deterministically() {
        let derived = compute_derived_stats(
            50,
            PrimaryStats { strength: 20, agility: 12, intelligence: 10 },
            PrimaryStats { strength: 3, agility: 1, intelligence: 1 },
            PrimaryStats { strength: 150, agility: 50, intelligence: 45 },
            &[StatModifier {
                stat: StatKind::MaxHp,
                op: ModifierOp::PercentAdd,
                value: 0.20,
            }],
        );
        assert!(derived.max_hp > 6000.0);

        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let registry = GameRegistry::load_from_dir(&data_dir).unwrap();
        let zone = &registry.zones[&crate::ids::ZoneId::from("titan_sanctum")];
        let boss = &zone.bosses[0];

        let dynamic = LobbyConfig::default();
        let classic = LobbyConfig {
            classic_raid_mode: true,
            ..Default::default()
        };
        assert!(boss.scaled_hp(1, &dynamic) < boss.scaled_hp(4, &dynamic));
        assert!(boss.scaled_hp(4, &dynamic) < boss.scaled_hp(8, &dynamic));
        assert_eq!(boss.scaled_hp(1, &classic), boss.scaled_hp(8, &classic));
    }
}
