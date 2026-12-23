pub mod abilities;
pub mod casting;
pub mod classes;
pub mod combat;
pub mod consumables;
pub mod crafting;
pub mod economy;
pub mod ids;
pub mod items;
pub mod monsters;
pub mod navigation;
pub mod progression;
pub mod protocol;
pub mod quests;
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
    use crate::ids::{
        AccountId, CharacterId, ClassId, CraftOrderId, ItemInstanceId, ItemTemplateId, LobbyId,
        RecipeId,
    };
    use crate::items::{
        BindState, ContainerKind, EquipError, ItemInstance, TradeValidationError,
    };
    use crate::protocol::{sign_join_token, verify_join_token, JoinTokenClaims, JoinTokenError};
    use crate::registry::GameRegistry;
    use crate::stats::{
        available_stat_points, compute_derived_stats, validate_stat_allocation, ModifierOp,
        PrimaryStats, StatAllocationError, StatKind, StatModifier,
    };
    use crate::world::{
        validate_lobby_join, validate_lobby_start, LobbyConfig, LobbyMemberSnapshot, LobbyStatus,
        LobbyValidationError,
    };

    #[test]
    fn loads_and_validates_sample_tbr_data_files() {
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let registry = GameRegistry::load_from_dir(&data_dir)
            .expect("sample data/*.toml files should parse and satisfy referential integrity");

        assert_eq!(registry.classes.len(), 6);
        assert!(registry.recipes.contains_key(&RecipeId::from("forge_adamantium_greatsword")));
        assert_eq!(registry.economy.respec, crate::economy::RespecPricing::default());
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


        let board_order = CraftOrder {
            crafter_id: None,
            ..order
        };
        let anyone = CharacterId::new_v4();
        let mut anyone_bs = master_bs.clone();
        anyone_bs[0].character_id = anyone;
        assert_eq!(validate_fulfill_craft_order(&board_order, recipe, anyone, &anyone_bs), Ok(()));
        assert_eq!(
            validate_fulfill_craft_order(&board_order, recipe, requester, &anyone_bs),
            Err(ProfessionError::OwnWorkOrder)
        );
        assert_eq!(crate::crafting::validate_post_work_order(crate::crafting::MAX_OPEN_WORK_ORDERS - 1), Ok(()));
        assert_eq!(
            crate::crafting::validate_post_work_order(crate::crafting::MAX_OPEN_WORK_ORDERS),
            Err(ProfessionError::TooManyOpenWorkOrders)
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

    #[test]
    fn validates_stat_point_allocation_and_bounds() {
        let base = PrimaryStats::default();
        assert_eq!(available_stat_points(1, base), 0);
        assert_eq!(available_stat_points(3, base), 10);

        assert_eq!(
            validate_stat_allocation(3, base, PrimaryStats::default()),
            Err(StatAllocationError::ZeroAllocation)
        );
        assert_eq!(
            validate_stat_allocation(
                3,
                base,
                PrimaryStats {
                    strength: 6,
                    agility: 5,
                    intelligence: 0,
                }
            ),
            Err(StatAllocationError::InsufficientPoints {
                available: 10,
                requested: 11,
            })
        );

        let updated = validate_stat_allocation(
            3,
            base,
            PrimaryStats {
                strength: 6,
                agility: 4,
                intelligence: 0,
            },
        )
        .unwrap();
        assert_eq!(available_stat_points(3, updated), 0);
    }

    #[test]
    fn enforces_lobby_join_and_start_invariants() {
        let config = LobbyConfig {
            max_players: 2,
            allow_duplicate_classes: false,
            ..Default::default()
        };
        let host_acc = AccountId::new_v4();
        let host_char = CharacterId::new_v4();
        let member_acc = AccountId::new_v4();
        let member_char = CharacterId::new_v4();
        let spartan = ClassId::from("spartan_warlord");
        let cleric = ClassId::from("cleric");

        let members = vec![LobbyMemberSnapshot {
            account_id: host_acc,
            character_id: host_char,
            class_id: spartan.clone(),
            is_ready: true,
        }];

        assert_eq!(
            validate_lobby_join(
                LobbyStatus::InProgress,
                &config,
                &members,
                member_acc,
                member_char,
                &cleric,
                None,
            ),
            Err(LobbyValidationError::LobbyNotOpen)
        );
        assert_eq!(
            validate_lobby_join(
                LobbyStatus::Open,
                &config,
                &members,
                member_acc,
                member_char,
                &spartan,
                None,
            ),
            Err(LobbyValidationError::DuplicateClassNotAllowed {
                class_id: spartan.clone()
            })
        );
        assert_eq!(
            validate_lobby_join(
                LobbyStatus::Open,
                &config,
                &members,
                member_acc,
                member_char,
                &cleric,
                Some(LobbyId::new_v4()),
            ),
            Err(LobbyValidationError::CharacterInActiveLobby)
        );
        assert_eq!(
            validate_lobby_join(
                LobbyStatus::Open,
                &config,
                &members,
                member_acc,
                member_char,
                &cleric,
                None,
            ),
            Ok(())
        );

        let unready = vec![
            members[0].clone(),
            LobbyMemberSnapshot {
                account_id: member_acc,
                character_id: member_char,
                class_id: cleric,
                is_ready: false,
            },
        ];
        assert_eq!(
            validate_lobby_start(LobbyStatus::Open, &unready),
            Err(LobbyValidationError::MembersNotReady)
        );
        assert_eq!(validate_lobby_start(LobbyStatus::Open, &members), Ok(()));
    }

    #[test]
    fn signs_and_verifies_game_room_join_tokens() {
        let secret = b"test-join-token-secret";
        let claims = JoinTokenClaims {
            lobby_id: LobbyId::new_v4(),
            account_id: AccountId::new_v4(),
            character_id: CharacterId::new_v4(),
            game_server_addr: "ws://127.0.0.1:8100/ws".into(),
            issued_at: 1_700_000_000,
            expires_at: 1_700_000_300,
            token_id: uuid::Uuid::new_v4(),
            loadout: None,
            lobby_config: None,
        };

        let token = sign_join_token(&claims, secret).unwrap();
        let verified = verify_join_token(&token, secret, 1_700_000_100).unwrap();
        assert_eq!(verified, claims);

        assert_eq!(
            verify_join_token(&token, b"wrong-secret", 1_700_000_100),
            Err(JoinTokenError::InvalidSignature)
        );
        assert_eq!(
            verify_join_token(&token, secret, 1_700_000_300),
            Err(JoinTokenError::Expired)
        );
    }

    fn registry() -> GameRegistry {
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        GameRegistry::load_from_dir(&data_dir).expect("data files load")
    }

    #[test]
    fn mixed_healing_requires_a_real_ground_footprint() {
        let mut data = registry();
        let id = data
            .abilities
            .values()
            .find(|a| a.ally_heal.is_some())
            .unwrap()
            .id
            .clone();
        for bad in [0.0, -1.0, f32::NAN, f32::INFINITY] {
            data.abilities.get_mut(&id).unwrap().radius = bad;
            assert!(data.validate().is_err());
        }
        let ability = data.abilities.get_mut(&id).unwrap();
        ability.radius = 5.0;
        ability.target_type = crate::abilities::TargetType::SingleEnemy;
        assert!(data.validate().is_err());
    }

    #[test]
    fn class_aliases_cannot_shadow_classes_or_point_to_missing_classes() {
        let mut data = registry();
        data.class_aliases.insert("warlock".into(), "cleric".into());
        assert!(data.validate().is_err());
        data.class_aliases.remove(&"warlock".into());
        data.class_aliases.insert("old_name".into(), "unknown".into());
        assert!(data.validate().is_err());
    }

    #[test]
    fn milestone_passives_unlock_by_level_and_scale_with_the_best_rank() {
        use crate::ids::ClassId;
        let registry = registry();
        let spartan = &registry.classes[&ClassId::from("spartan_warlord")];
        let block = |level: u8| {
            let mods = registry.milestone_passive_modifiers(spartan, level);
            let (base, per_level) = (spartan.base_stats, spartan.stats_per_level);
            compute_derived_stats(level, base, per_level, PrimaryStats::default(), &mods).block_chance
        };
        assert!(registry.milestone_passive_modifiers(spartan, 14).is_empty());
        assert!((block(15) - block(14) - 0.15).abs() < 1e-4);
        // Rank 2 replaces rank 1 instead of stacking with it.
        let at_45 = registry.milestone_passive_modifiers(spartan, 45);
        let blocks: Vec<_> = at_45.iter().filter(|m| m.stat == StatKind::BlockChance).collect();
        assert_eq!(blocks.len(), 1);
        assert!((blocks[0].value - 0.30).abs() < 1e-4);
    }

    #[test]
    fn titan_stones_cannot_drop_from_low_level_monsters() {
        use crate::ids::MonsterId;
        use crate::monsters::LootEntryDef;
        let mut registry = registry();
        registry.validate().expect("shipped data is fine");
        let golem = registry.monsters.get_mut(&MonsterId::from("mossback_golem")).unwrap();
        golem.loot.drops.push(LootEntryDef {
            item_template_id: ItemTemplateId::from("stone_kronos_echo"),
            chance: 0.1,
            min_quantity: 1,
            max_quantity: 1,
        });
        let err = registry.validate().unwrap_err().to_string();
        assert!(err.contains("mossback_golem") && err.contains("boss_shattered_colossus"), "{err}");
    }

    #[test]
    fn rings_fit_either_finger_and_other_slots_are_exclusive() {
        use crate::items::EquipSlot;
        assert!(EquipSlot::Ring2.accepts(EquipSlot::Ring1));
        assert!(EquipSlot::Ring1.accepts(EquipSlot::Ring2));
        assert!(EquipSlot::Weapon.accepts(EquipSlot::Weapon));
        assert!(!EquipSlot::Offhand.accepts(EquipSlot::Weapon));
        assert_eq!(EquipSlot::ALL.len(), 8);
    }

    #[test]
    fn equipment_bonuses_stack_item_mods_and_unlocked_set_tiers() {
        use crate::ids::SetId;
        use crate::items::equipment_bonuses;
        let registry = registry();
        let set_id = SetId::from("adamantium_set");
        let pieces: Vec<_> = registry
            .items
            .values()
            .filter(|t| t.set_id.as_ref() == Some(&set_id))
            .collect();
        assert!(pieces.len() >= 2, "sample data ships at least 2 set pieces");

        let one = equipment_bonuses(pieces.iter().take(1).copied(), &registry.sets, &registry.abilities);
        assert_eq!(one.sets[0].pieces_equipped, 1);
        assert!(one.sets[0].active_tiers.is_empty());
        assert_eq!(one.sets[0].next_tier, Some(2));

        let two = equipment_bonuses(pieces.iter().take(2).copied(), &registry.sets, &registry.abilities);
        assert_eq!(two.sets[0].active_tiers, vec![2]);
        assert_eq!(two.sets[0].next_tier, Some(4));
        let item_mods: usize = pieces.iter().take(2).map(|t| t.stat_modifiers.len()).sum();
        let tier_mods = registry.sets[&set_id].tiers[0].stat_modifiers.len();
        assert_eq!(two.modifiers.len(), item_mods + tier_mods);
        assert!(two.granted_passives.is_empty());

        if pieces.len() >= 4 {
            let four = equipment_bonuses(pieces.iter().take(4).copied(), &registry.sets, &registry.abilities);
            let passive = crate::ids::AbilityId::from("adamantium_unyielding");
            assert_eq!(four.granted_passives, vec![passive.clone()]);
            let passive_mods = &registry.abilities[&passive].passive_modifiers;
            assert!(passive_mods.iter().all(|m| four.modifiers.contains(m)), "4pc passive reaches the gear modifiers");
        }
    }

    #[test]
    fn initial_binding_follows_template_policy() {
        use crate::items::{effective_bind_state, BindPolicy};
        let now = Utc::now();
        let (a, b) = (CharacterId::new_v4(), CharacterId::new_v4());

        let party = BindPolicy::PartyTradeWindow { window_secs: 900 }.initial_binding(now, &[b, a, a]);
        assert_eq!(party.bind_state, BindState::PartyWindow);
        assert_eq!(party.tradeable_until, Some(now + Duration::seconds(900)));
        assert_eq!(party.eligible_party_ids.len(), 2);

        let boe = BindPolicy::BindOnEquip.initial_binding(now, &[a]);
        assert_eq!(boe.bind_state, BindState::Unbound);
        assert_eq!(
            BindPolicy::BindOnEquip.bind_state_after_equip(BindState::Unbound),
            BindState::Soulbound
        );
        assert_eq!(
            BindPolicy::Unbound.bind_state_after_equip(BindState::Unbound),
            BindState::Unbound
        );
        assert_eq!(
            BindPolicy::PartyTradeWindow { window_secs: 900 }
                .bind_state_after_equip(BindState::PartyWindow),
            BindState::Soulbound
        );
        assert_eq!(
            effective_bind_state(BindState::PartyWindow, Some(now - Duration::seconds(1)), now),
            BindState::Soulbound
        );
        assert_eq!(
            BindPolicy::Soulbound.initial_binding(now, &[]).bind_state,
            BindState::Soulbound
        );
    }

    #[test]
    fn profession_xp_levels_up_without_ever_lowering() {
        use crate::crafting::{profession_level_after_xp, MAX_PROFESSION_LEVEL};
        assert_eq!(profession_level_after_xp(1, 0), 1);
        assert_eq!(profession_level_after_xp(1, 2_500), 3);
        assert_eq!(profession_level_after_xp(45, 1_200), 45);
        assert_eq!(profession_level_after_xp(1, u64::MAX), MAX_PROFESSION_LEVEL);
    }

    #[test]
    fn escrow_plan_splits_stacks_and_reports_missing_ingredients() {
        use crate::crafting::{plan_escrow, EscrowCandidate};
        let registry = registry();
        let recipe = &registry.recipes[&RecipeId::from("forge_adamantium_greatsword")];
        let mut candidates: Vec<EscrowCandidate> = recipe
            .ingredients
            .iter()
            .map(|i| EscrowCandidate {
                item_id: ItemInstanceId::new_v4(),
                template_id: i.item_template_id.clone(),
                quantity: i.quantity,
            })
            .collect();
        let ingot = ItemTemplateId::from("mat_adamantium_ingot");
        let ingot_pos = candidates.iter().position(|c| c.template_id == ingot).unwrap();
        candidates[ingot_pos].quantity = 4;
        candidates.push(EscrowCandidate {
            item_id: ItemInstanceId::new_v4(),
            template_id: ingot.clone(),
            quantity: 10,
        });

        let plan = plan_escrow(recipe, &candidates).expect("enough materials");
        let ingot_takes: Vec<_> = plan
            .iter()
            .filter(|t| candidates.iter().any(|c| c.item_id == t.item_id && c.template_id == ingot))
            .collect();
        assert_eq!(ingot_takes.len(), 2);
        assert!(ingot_takes[0].whole_stack && ingot_takes[0].quantity == 4);
        assert!(!ingot_takes[1].whole_stack && ingot_takes[1].quantity == 2);

        candidates.retain(|c| c.template_id != ingot || c.quantity == 4);
        let missing = plan_escrow(recipe, &candidates).unwrap_err();
        assert_eq!(missing.template_id, ingot);
        assert_eq!((missing.required, missing.available), (6, 4));
    }

    #[test]
    fn room_reports_are_signed_under_their_own_domain() {
        use crate::protocol::{
            sign_room_report, verify_loot_checkpoint, verify_room_report, LootCheckpointError,
            RoomReport,
        };
        let secret = b"room-secret";
        let report = RoomReport {
            lobby_id: LobbyId::new_v4(),
            players: 3,
            ended: false,
            issued_at: 1_700_000_000,
            synced: Vec::new(),
        };
        let (body, signature) = sign_room_report(&report, secret).unwrap();
        assert_eq!(
            verify_room_report(&body, &signature, secret, 1_700_000_030),
            Ok(report.clone())
        );
        assert_eq!(
            verify_room_report(&body, &signature, b"other", 1_700_000_030),
            Err(LootCheckpointError::InvalidSignature)
        );
        assert_eq!(
            verify_room_report(&body, &signature, secret, 1_700_009_000),
            Err(LootCheckpointError::Stale)
        );
        // A room report signature never passes as a loot checkpoint signature.
        assert_eq!(
            verify_loot_checkpoint(&body, &signature, secret, 1_700_000_030),
            Err(LootCheckpointError::InvalidSignature)
        );
    }

    #[test]
    fn loot_checkpoints_are_signed_fresh_and_bounded() {
        use crate::protocol::{
            sign_loot_checkpoint, verify_loot_checkpoint, CheckpointReason, GoldAward,
            LootCheckpoint, LootCheckpointError, LootDrop,
        };
        let secret = b"loot-secret";
        let (a, b) = (CharacterId::new_v4(), CharacterId::new_v4());
        let checkpoint = LootCheckpoint {
            checkpoint_id: uuid::Uuid::new_v4(),
            lobby_id: LobbyId::new_v4(),
            reason: CheckpointReason::BossKill,
            issued_at: 1_700_000_000,
            drops: vec![LootDrop {
                recipient: a,
                item_template_id: ItemTemplateId::from("mat_titan_core_shard"),
                quantity: 2,
                source_monster_id: None,
                participants: vec![a, b],
            }],
            gold: vec![GoldAward { character_id: b, amount: 250 }],
            xp: Vec::new(),
            waypoints: Vec::new(),
            quests: Vec::new(),
            consumed: Vec::new(),
            allocations: Vec::new(),
        };
        let (body, signature) = sign_loot_checkpoint(&checkpoint, secret).unwrap();
        assert_eq!(
            verify_loot_checkpoint(&body, &signature, secret, 1_700_000_100),
            Ok(checkpoint.clone())
        );
        assert_eq!(checkpoint.characters().len(), 2);
        assert_eq!(
            verify_loot_checkpoint(&body, &signature, b"other", 1_700_000_100),
            Err(LootCheckpointError::InvalidSignature)
        );
        let mut tampered = body.clone();
        let pos = tampered.iter().position(|c| *c == b'2').unwrap();
        tampered[pos] = b'9';
        assert_eq!(
            verify_loot_checkpoint(&tampered, &signature, secret, 1_700_000_100),
            Err(LootCheckpointError::InvalidSignature)
        );
        assert_eq!(
            verify_loot_checkpoint(&body, &signature, secret, 1_700_001_000),
            Err(LootCheckpointError::Stale)
        );

        let mut outsider = checkpoint.clone();
        outsider.drops[0].participants = vec![b];
        let (body, signature) = sign_loot_checkpoint(&outsider, secret).unwrap();
        assert_eq!(
            verify_loot_checkpoint(&body, &signature, secret, 1_700_000_000),
            Err(LootCheckpointError::RecipientNotParticipant)
        );
        let mut empty = checkpoint;
        empty.drops.clear();
        empty.gold.clear();
        assert_eq!(empty.validate(), Err(LootCheckpointError::Empty));

        // Points spent mid-match: at least one, never more than the level cap could hold.
        let spend = |strength| crate::protocol::StatAllocation {
            character_id: a,
            points: PrimaryStats { strength, ..PrimaryStats::default() },
        };
        empty.allocations = vec![spend(3)];
        assert_eq!(empty.validate(), Ok(()));
        empty.allocations = vec![spend(0)];
        assert_eq!(empty.validate(), Err(LootCheckpointError::InvalidAllocation));
        empty.allocations = vec![spend(10_000)];
        assert_eq!(empty.validate(), Err(LootCheckpointError::InvalidAllocation));
    }

    #[test]
    fn map_guides_require_unique_slugs_and_known_quests() {
        use crate::ids::{QuestId, ZoneId};

        let mut data = registry();
        let road = ZoneId::from("ashen_road");
        let second = ZoneId::from("cinderwood");
        let mut guide = data.zones[&road].guide.clone().unwrap();
        data.zones.get_mut(&second).unwrap().guide = Some(guide.clone());
        assert!(data.validate().unwrap_err().to_string().contains("duplicate map slug"));
        data.zones.get_mut(&second).unwrap().guide = None;
        guide.slug = "../other".into();
        data.zones.get_mut(&road).unwrap().guide = Some(guide.clone());
        assert!(data.validate().unwrap_err().to_string().contains("map slug"));
        guide.slug = "first-map".into();
        guide.quests.push(QuestId::from("q_missing"));
        data.zones.get_mut(&road).unwrap().guide = Some(guide);
        assert!(data.validate().unwrap_err().to_string().contains("q_missing"));
    }

    #[test]
    fn ashen_road_painted_routes_and_choir_floor_stay_open() {
        use crate::ids::ZoneId;
        use crate::navigation::{AGENT_RADIUS, NavMap};
        use crate::protocol::Vec2;

        let data = registry();
        let road = &data.zones[&ZoneId::from("ashen_road")];
        let nav = NavMap::for_zone(road);
        // The terrain bake paints these paths. Reachability via an unrelated
        // detour would still leave a painted path blocked by a wall or tree.
        assert!(!road.clear_lanes.is_empty());
        for lane in &road.clear_lanes {
            assert!(
                nav.segment_clear(lane.from, lane.to),
                "blocked trail from {:?} to {:?}",
                lane.from,
                lane.to
            );
        }
        assert!(nav.segment_clear(Vec2::ZERO, road.waypoint_pos));
        let altar = road.bosses[0].spawn_pos.unwrap();
        assert!(nav.segment_clear(Vec2::ZERO, altar));
        for obstacle in nav.obstacles() {
            assert!(
                obstacle.distance(altar) >= 8.0 + AGENT_RADIUS,
                "{} intrudes on the choir floor",
                obstacle.kind
            );
        }
    }

    #[test]
    fn ashen_camps_cover_the_valley_and_leave_room_to_disengage() {
        use crate::ids::ZoneId;
        use crate::monsters::spawn_group_positions;

        let data = registry();
        let road = &data.zones[&ZoneId::from("ashen_road")];
        let groups: Vec<_> = road.spawns.iter().filter(|s| s.count > 1).collect();
        assert_eq!(groups.len(), 14);
        assert_eq!(road.half_extent, 80.0);
        for x in [-1.0, 1.0] {
            for z in [-1.0, 1.0] {
                assert!(
                    groups
                        .iter()
                        .any(|s| s.pos.x * x > 30.0 && s.pos.z * z > 30.0)
                );
            }
        }
        for (i, a) in groups.iter().enumerate() {
            for b in &groups[..i] {
                assert!(a.camp != b.camp && a.pos.distance_to(b.pos) >= 28.0);
            }
        }
        // Check all individual monsters, including offset elites and the outside of each ring.
        let mut bodies = Vec::new();
        for s in &road.spawns {
            assert!(s.camp.is_some() && groups.iter().any(|g| g.camp == s.camp));
            let aggro = data.monsters[&s.monster_id].aggro_radius;
            for pos in spawn_group_positions(s.pos, s.count, s.spread) {
                assert!(pos.x.abs() > aggro + 3.0, "the central causeway is safe");
                assert!(pos.distance_to(road.waypoint_pos) > aggro + 3.0);
                bodies.push((s.camp.as_ref(), pos, aggro));
            }
        }
        for (i, (camp, pos, radius)) in bodies.iter().enumerate() {
            for (other, p, r) in &bodies[..i] {
                if camp != other {
                    assert!(
                        pos.distance_to(*p) > radius + r + 5.0,
                        "{camp:?} and {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn town_services_and_bounds_must_be_valid_even_without_scenery() {
        use crate::ids::ZoneId;
        let mut data = registry();
        let town = ZoneId::from("sanctuary_town");
        let original = data.zones[&town].clone();
        let nav = crate::navigation::NavMap::for_zone(&original);
        for l in &original.clear_lanes {
            assert!(nav.segment_clear(l.from, l.to), "blocked town lane {l:?}");
        }
        assert!(nav.segment_clear(crate::protocol::Vec2::ZERO, original.waypoint_pos));
        assert_eq!(original.sites.len(), 6);
        for limit in [f32::NAN, f32::INFINITY, -1.0, 0.0, 257.0] {
            data.zones.get_mut(&town).unwrap().half_extent = limit;
            assert!(data.validate().is_err());
        }
        let mut open = original.clone();
        open.obstacles.clear();
        open.clear_lanes.clear();
        open.sites[0].pos.x = open.half_extent + 0.25;
        data.zones.insert(town.clone(), open);
        assert!(data.validate().is_err());
        let mut duplicate = original;
        duplicate.sites.push(duplicate.sites[0].clone());
        data.zones.insert(town, duplicate);
        assert!(data.validate().is_err());
    }

    #[test]
    fn travel_follows_roads_and_discovered_waypoints() {
        use crate::ids::ZoneId;
        use crate::world::{travel_options, validate_travel, TravelError, TravelRoute, WAYPOINT_USE_RADIUS};
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let zones = GameRegistry::load_from_dir(&data_dir).unwrap().zones;
        let (town, road, temple, sanctum) = (
            ZoneId::from("sanctuary_town"),
            ZoneId::from("ashen_road"),
            ZoneId::from("sunken_temple"),
            ZoneId::from("titan_sanctum"),
        );
        let unlocked = vec![town.clone(), sanctum.clone()];

        let options: Vec<(ZoneId, TravelRoute)> = travel_options(&zones, &town, &unlocked)
            .into_iter()
            .map(|o| (o.zone_id, o.route))
            .collect();
        assert_eq!(options, [(road.clone(), TravelRoute::Road), (sanctum.clone(), TravelRoute::Waypoint)]);

        let near = WAYPOINT_USE_RADIUS - 0.1;
        assert_eq!(validate_travel(&zones, &town, &sanctum, &unlocked, near, false), Ok(TravelRoute::Waypoint));
        assert_eq!(validate_travel(&zones, &town, &road, &unlocked, near, false), Ok(TravelRoute::Road));
        assert_eq!(
            validate_travel(&zones, &town, &temple, &unlocked, near, false),
            Err(TravelError::NotReachable(temple.clone()))
        );
        assert_eq!(
            validate_travel(&zones, &town, &town, &unlocked, near, false),
            Err(TravelError::AlreadyThere(town.clone()))
        );
        assert!(matches!(
            validate_travel(&zones, &town, &ZoneId::from("nowhere"), &unlocked, near, false),
            Err(TravelError::UnknownZone(_))
        ));
        assert_eq!(
            validate_travel(&zones, &town, &road, &unlocked, WAYPOINT_USE_RADIUS + 1.0, false),
            Err(TravelError::TooFarFromWaypoint)
        );
        assert_eq!(validate_travel(&zones, &town, &road, &unlocked, near, true), Err(TravelError::InCombat));
    }

    #[test]
    fn quests_validate_prerequisites_and_count_progress_monotonically() {
        use std::collections::HashMap;

        use crate::ids::{MonsterId, QuestId, ZoneId};
        use crate::quests::{available_quests, validate_accept, QuestError, QuestStatus};
        let data_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data");
        let registry = GameRegistry::load_from_dir(&data_dir).unwrap();
        let grove = &registry.quests[&QuestId::from("q_thin_the_grove")];
        let ashblight = &registry.quests[&QuestId::from("q_ashblight")];
        let mut log: HashMap<QuestId, QuestStatus> = HashMap::new();

        assert_eq!(validate_accept(grove, 1, &log), Ok(()));
        assert_eq!(
            validate_accept(ashblight, 5, &log),
            Err(QuestError::MissingPrerequisite(grove.id.clone()))
        );
        let offered: Vec<&str> = available_quests(&registry.quests, 1, &log).iter().map(|q| q.id.as_str()).collect();
        assert!(offered.contains(&"q_thin_the_grove") && !offered.contains(&"q_ashblight"));

        log.insert(grove.id.clone(), QuestStatus::Active);
        assert_eq!(validate_accept(grove, 1, &log), Err(QuestError::AlreadyTaken));
        log.insert(grove.id.clone(), QuestStatus::TurnedIn);
        assert_eq!(validate_accept(ashblight, 1, &log), Err(QuestError::LevelTooLow(2)));
        assert_eq!(validate_accept(ashblight, 2, &log), Ok(()));

        let mut progress = Vec::new();
        assert!(!grove.record_kill(&mut progress, &MonsterId::from("grovekin_elite")));
        assert!(!grove.record_zone(&mut progress, &ZoneId::from("ashen_road")));
        for _ in 0..9 {
            grove.record_kill(&mut progress, &MonsterId::from("grovekin"));
        }
        assert_eq!(progress, vec![6], "counters stop at the objective");
        assert!(grove.is_complete(&progress));
        assert_eq!(grove.merge(&[4], &[2]), vec![4], "progress never moves backwards");
        assert_eq!(grove.merge(&[], &[99]), vec![6], "reported progress is clamped");

        let view = grove.view(&[3], &registry.monsters, &registry.zones);
        assert_eq!((view.objectives[0].label.as_str(), view.objectives[0].current, view.objectives[0].target), ("Slay Grovekin", 3, 6));
        assert!(!view.completed);
    }
}
