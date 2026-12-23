//! Waypoints: the whole party travels together from a zone's waypoint stone (roads to connected
//! zones, or any waypoint the traveller discovered). Reaching a zone discovers its waypoint for
//! every hero present; persisted heroes save it through the next checkpoint.

use std::sync::Arc;

use rpg_core::classes::ResourceType;
use rpg_core::ids::{CharacterId, EntityId, StatusId, ZoneId};
use rpg_core::navigation::NavMap;
use rpg_core::protocol::{CombatEvent, ServerMessage, WaypointView};
use rpg_core::world::{STARTING_WAYPOINT, WAYPOINT_USE_RADIUS, travel_options, validate_travel};

use super::entity::EntityArchetype;
use super::{DUMMY_DEFAULT_POS, PersonalLoot, RoomSim, SimError, training_yard};

impl RoomSim {
    /// The current zone's stone as `entity` sees it (`None` when the zone has no waypoint).
    pub fn waypoint_view(&self, entity: EntityId) -> Option<WaypointView> {
        let zone = self.registry.zones.get(&self.zone_id)?;
        if !zone.has_waypoint {
            return None;
        }
        let unlocked = self.waypoints.get(&entity).cloned().unwrap_or_default();
        Some(WaypointView {
            pos: zone.waypoint_pos,
            use_radius: WAYPOINT_USE_RADIUS,
            destinations: travel_options(&self.registry.zones, &self.zone_id, &unlocked),
        })
    }

    /// The `Welcome` a client needs after joining or after the party changed zone.
    pub fn welcome_for(&self, entity: EntityId, tick_rate_hz: u16) -> ServerMessage {
        let zone = self.registry.zones.get(&self.zone_id);
        ServerMessage::Welcome {
            your_entity_id: entity,
            playground: self.playground.clone(),
            tick_rate_hz,
            zone_id: self.zone_id.clone(),
            room_id: self.room_id,
            entities: self.descriptors(),
            waypoint: self.waypoint_view(entity),
            quests: self.quest_views(entity),
            altars: self.altar_views(entity),
            zone_name: zone.map(|z| z.display_name.clone()).unwrap_or_default(),
            half_extent: self.nav.half_extent(),
            sites: zone.map(|z| z.sites.clone()).unwrap_or_default(),
            obstacles: self.nav.obstacles().to_vec(),
        }
    }

    /// True once after the party changed zone (the room re-sends every client a `Welcome`).
    pub fn take_zone_change(&mut self) -> bool {
        std::mem::take(&mut self.zone_changed)
    }

    pub(super) fn register_waypoints(&mut self, entity: EntityId, known: Vec<ZoneId>) {
        let mut list = vec![ZoneId::from(STARTING_WAYPOINT)];
        for zone in known {
            if self
                .registry
                .zones
                .get(&zone)
                .is_some_and(|z| z.has_waypoint)
                && !list.contains(&zone)
            {
                list.push(zone);
            }
        }
        self.waypoints.insert(entity, list);
        self.discover_waypoint(entity);
    }

    /// Discovers the current zone's waypoint for `entity` (once).
    pub(super) fn discover_waypoint(&mut self, entity: EntityId) {
        let Some(zone) = self.registry.zones.get(&self.zone_id) else {
            return;
        };
        if !zone.has_waypoint {
            return;
        }
        let list = self.waypoints.entry(entity).or_default();
        if list.contains(&zone.id) {
            return;
        }
        list.push(zone.id.clone());
        let character_id: Option<CharacterId> = self.characters.get(&entity).copied();
        self.pending_events.push(CombatEvent::WaypointDiscovered {
            entity,
            zone_id: zone.id.clone(),
            display_name: zone.display_name.clone(),
            saved: character_id.is_some(),
        });
        if let Some(character_id) = character_id {
            self.pending_loot
                .push(PersonalLoot::waypoint(character_id, zone.id.clone()));
        }
    }

    /// Reopens an empty room in `zone` as if it were just created, so the shared sandbox never
    /// hands the next visitor the last party's zone or an awakened Titan. No-op with players in it.
    pub fn reset_empty_room(&mut self, zone: ZoneId) -> Result<(), SimError> {
        if self.player_count() > 0 {
            return Ok(());
        }
        let seed = self.rng.next_u64();
        *self = RoomSim::new(
            self.room_id,
            zone,
            self.config.clone(),
            Arc::clone(&self.registry),
            seed,
        )?;
        Ok(())
    }

    /// `ClientIntent::TravelWaypoint`: validates against the traveller's position and discoveries,
    /// then rebuilds the room in the destination zone and moves the whole party there.
    pub(super) fn travel(
        &mut self,
        traveller: EntityId,
        destination: ZoneId,
    ) -> Result<(), SimError> {
        let registry = Arc::clone(&self.registry);
        let here = registry
            .zones
            .get(&self.zone_id)
            .ok_or_else(|| SimError::UnknownZone(self.zone_id.clone()))?;
        let actor = self
            .entities
            .get(&traveller)
            .ok_or(SimError::UnknownEntity(traveller))?;
        let distance = if here.has_waypoint {
            actor.pos.distance_to(here.waypoint_pos)
        } else {
            f32::INFINITY
        };
        let unlocked = self.waypoints.get(&traveller).cloned().unwrap_or_default();
        let in_combat = self.entities.values().any(|e| {
            e.enemy()
                .is_some_and(|s| s.in_combat && !s.threat.is_empty())
        });
        validate_travel(
            &registry.zones,
            &self.zone_id,
            &destination,
            &unlocked,
            distance,
            in_combat,
        )
        .map_err(SimError::Travel)?;

        let players: Vec<EntityId> = self
            .entities
            .values()
            .filter(|e| e.is_player())
            .map(|e| e.id)
            .collect();
        self.entities.retain(|_, e| e.is_player());
        self.spawn_slots.clear();
        self.zone_id = destination.clone();
        let destination_zone = &registry.zones[&destination];
        self.nav = NavMap::for_zone(destination_zone);
        if destination_zone.is_safe_town {
            let pos = training_yard(destination_zone).unwrap_or(DUMMY_DEFAULT_POS);
            self.spawn_training_dummy("Training Dummy".into(), pos);
        }
        self.populate_zone_spawns();

        // Combat statuses stay behind, but a drunk elixir is paid for and travels with its hero.
        let elixir_statuses: Vec<&StatusId> = registry
            .items
            .values()
            .filter_map(|item| item.consumable.as_ref()?.status_id.as_ref())
            .collect();
        for (index, id) in players.iter().enumerate() {
            let spawn = self.next_player_spawn_pos(index);
            let Some(p) = self.entities.get_mut(id) else {
                continue;
            };
            p.statuses
                .retain(|status| elixir_statuses.contains(&&status.status_id));
            p.refresh_stats(&registry);
            p.hp = if p.is_alive() {
                p.hp.max(p.stats.max_hp * 0.5)
            } else {
                p.stats.max_hp
            };
            if p.resource <= 0.0
                && !matches!(
                    p.archetype,
                    EntityArchetype::Player {
                        resource_type: ResourceType::Rage,
                        ..
                    }
                )
            {
                p.resource = p.stats.max_resource;
            }
            p.pos = spawn;
            p.facing_radians =
                spawn.facing_angle_to(destination_zone.waypoint_pos) + std::f32::consts::PI;
            p.move_target = None;
            p.path.clear();
            p.attack_target = None;
            p.attack_move = None;
            p.casting = None;
            p.queued_cast = None;
            p.dead_secs = 0.0;
        }
        self.pending_spawned.clear();
        self.pending_despawned.clear();
        self.rescale_idle_bosses();
        self.pending_events.push(CombatEvent::ZoneTravelled {
            traveller,
            zone_id: destination.clone(),
            display_name: destination_zone.display_name.clone(),
        });
        for id in players {
            self.discover_waypoint(id);
            self.record_quest_zone(id);
        }
        self.zone_changed = true;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use rpg_core::ids::{ClassId, LobbyId};
    use rpg_core::protocol::{ClientIntent, EntityKind, Vec2};
    use rpg_core::registry::GameRegistry;
    use rpg_core::world::{LobbyConfig, TravelError, TravelRoute};

    use super::super::{PlayerJoin, RoomSim, SimError};
    use super::*;
    use crate::config::resolve_default_data_dir;

    fn room_in(zone: &str) -> RoomSim {
        let registry =
            GameRegistry::load_from_dir(&resolve_default_data_dir()).expect("data loads");
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from(zone),
            LobbyConfig::default(),
            Arc::new(registry),
            3,
        )
        .expect("room should initialize")
    }

    fn persisted_hero(sim: &mut RoomSim) -> (EntityId, CharacterId) {
        let character_id = CharacterId::new_v4();
        let mut join = PlayerJoin::sandbox("Leonidas".into(), ClassId::from("spartan_warlord"), 10);
        join.character_id = Some(character_id);
        let id = sim.spawn_character(join).unwrap().id;
        (id, character_id)
    }

    fn stand_at_stone(sim: &mut RoomSim, who: EntityId) {
        let stone = sim.waypoint_view(who).expect("zone has a stone").pos;
        sim.entities.get_mut(&who).unwrap().pos = stone;
    }

    fn travel(sim: &mut RoomSim, who: EntityId, zone: &str) -> Result<(), SimError> {
        sim.apply_intent(
            who,
            ClientIntent::TravelWaypoint {
                destination_zone: ZoneId::from(zone),
            },
        )
    }

    #[test]
    fn a_drunk_elixir_survives_the_road_but_combat_statuses_do_not() {
        use rpg_core::casting::ActiveStatus;

        let mut sim = room_in("sanctuary_town");
        let (hero, _) = persisted_hero(&mut sim);
        let status = |id: &str| ActiveStatus {
            status_id: StatusId::from(id),
            stacks: 1,
            remaining_secs: 600.0,
            shield: 0.0,
            source: Some(hero),
            tick_amount: 0.0,
            next_tick_secs: 0.0,
        };
        let statuses = &mut sim.entities.get_mut(&hero).unwrap().statuses;
        statuses.push(status("elixir_of_the_grove"));
        statuses.push(status("sundered"));

        stand_at_stone(&mut sim, hero);
        travel(&mut sim, hero, "ashen_road").unwrap();

        let kept: Vec<&str> = sim.entities[&hero]
            .statuses
            .iter()
            .map(|s| s.status_id.as_str())
            .collect();
        assert_eq!(kept, ["elixir_of_the_grove"]);
    }

    #[test]
    fn the_party_travels_by_road_and_discovers_and_saves_the_new_waypoint() {
        let mut sim = room_in("sanctuary_town");
        let (hero, character) = persisted_hero(&mut sim);
        let friend = sim
            .spawn_player("Ally".into(), &ClassId::from("cleric"), 10)
            .unwrap()
            .id;
        assert!(
            sim.take_loot().is_empty(),
            "the starting town is already known"
        );

        let view = sim.waypoint_view(hero).expect("town has a stone");
        let roads: Vec<&str> = view
            .destinations
            .iter()
            .map(|d| d.zone_id.as_str())
            .collect();
        assert_eq!(roads, ["ashen_road"]);
        assert_eq!(
            travel(&mut sim, hero, "ashen_road"),
            Err(SimError::Travel(TravelError::TooFarFromWaypoint)),
            "the town stone stands away from the entrance"
        );
        stand_at_stone(&mut sim, hero);
        assert!(matches!(
            travel(&mut sim, hero, "sunken_temple"),
            Err(SimError::Travel(TravelError::NotReachable(_)))
        ));

        travel(&mut sim, hero, "ashen_road").unwrap();
        assert!(sim.take_zone_change());
        assert!(!sim.take_zone_change(), "the zone change is reported once");
        assert_eq!(sim.zone_id, ZoneId::from("ashen_road"));
        let descriptors = sim.descriptors();
        assert!(
            descriptors
                .iter()
                .any(|e| matches!(e.kind, EntityKind::Enemy { .. })),
            "the road is populated"
        );
        assert!(
            !descriptors
                .iter()
                .any(|e| matches!(e.kind, EntityKind::TrainingDummy))
        );
        assert!(sim.entity(friend).is_some(), "the whole party moved");

        let loot = sim.take_loot();
        assert_eq!(loot.len(), 1, "only the persisted hero saves the discovery");
        assert_eq!(
            (loot[0].character_id, loot[0].waypoint.clone()),
            (character, Some(ZoneId::from("ashen_road")))
        );
        let events = sim.step(1.0 / 30.0).events;
        assert!(
            events
                .iter()
                .any(|e| matches!(e, CombatEvent::ZoneTravelled { .. }))
        );
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, CombatEvent::WaypointDiscovered { .. }))
                .count(),
            2
        );

        // Back to town: no monsters, the dummy is back, and nothing new to save.
        let view = sim.waypoint_view(hero).unwrap();
        let back: Vec<&str> = view
            .destinations
            .iter()
            .map(|d| d.zone_id.as_str())
            .collect();
        assert_eq!(back, ["sanctuary_town", "cinderwood"]);
        stand_at_stone(&mut sim, hero);
        travel(&mut sim, hero, "sanctuary_town").unwrap();
        assert!(
            !sim.descriptors()
                .iter()
                .any(|e| matches!(e.kind, EntityKind::Enemy { .. }))
        );
        assert!(
            sim.descriptors()
                .iter()
                .any(|e| matches!(e.kind, EntityKind::TrainingDummy))
        );
        assert!(sim.take_loot().is_empty());
    }

    #[test]
    fn an_empty_room_reopens_in_its_home_zone() {
        let mut sim = room_in("ashen_road");
        let hero = sim
            .spawn_player("Scout".into(), &ClassId::from("assassin"), 30)
            .unwrap()
            .id;
        sim.reset_empty_room(ZoneId::from("sanctuary_town"))
            .unwrap();
        assert_eq!(
            sim.zone_id.as_str(),
            "ashen_road",
            "players keep the room where it is"
        );

        sim.despawn_entity(hero);
        sim.reset_empty_room(ZoneId::from("sanctuary_town"))
            .unwrap();
        assert_eq!(sim.zone_id.as_str(), "sanctuary_town");
        assert!(sim.entities.values().all(|e| !e.is_player()));
        assert!(
            sim.take_lifecycle().0.is_empty(),
            "the reopened room starts with no pending spawns"
        );
    }

    #[test]
    fn travel_is_refused_away_from_the_stone_or_mid_fight() {
        let mut sim = room_in("ashen_road");
        let hero = sim
            .spawn_player("Leonidas".into(), &ClassId::from("spartan_warlord"), 10)
            .unwrap()
            .id;
        let stone = sim.waypoint_view(hero).unwrap().pos;

        sim.entities.get_mut(&hero).unwrap().pos = stone + Vec2::new(20.0, 0.0);
        assert_eq!(
            travel(&mut sim, hero, "sanctuary_town"),
            Err(SimError::Travel(TravelError::TooFarFromWaypoint))
        );

        sim.entities.get_mut(&hero).unwrap().pos = stone;
        let monster = sim
            .entities
            .values()
            .find(|e| e.enemy().is_some())
            .unwrap()
            .id;
        let state = sim.entities.get_mut(&monster).unwrap().enemy_mut().unwrap();
        state.in_combat = true;
        state.threat.push((hero, 10.0));
        assert_eq!(
            travel(&mut sim, hero, "sanctuary_town"),
            Err(SimError::Travel(TravelError::InCombat))
        );
        assert!(!sim.take_zone_change());
        assert_eq!(sim.zone_id, ZoneId::from("ashen_road"));
    }

    #[test]
    fn heroes_can_jump_to_waypoints_they_discovered_before() {
        let mut sim = room_in("sanctuary_town");
        let mut join = PlayerJoin::sandbox("Veteran".into(), ClassId::from("magician"), 40);
        join.waypoints = vec![ZoneId::from("titan_sanctum"), ZoneId::from("not_a_zone")];
        let hero = sim.spawn_character(join).unwrap().id;
        stand_at_stone(&mut sim, hero);

        let view = sim.waypoint_view(hero).unwrap();
        let routes: Vec<(&str, TravelRoute)> = view
            .destinations
            .iter()
            .map(|d| (d.zone_id.as_str(), d.route))
            .collect();
        assert_eq!(
            routes,
            [
                ("ashen_road", TravelRoute::Road),
                ("titan_sanctum", TravelRoute::Waypoint)
            ]
        );
        travel(&mut sim, hero, "titan_sanctum").unwrap();
        assert_eq!(sim.zone_id, ZoneId::from("titan_sanctum"));
        assert!(sim.entity(hero).unwrap().is_alive());
    }
}
