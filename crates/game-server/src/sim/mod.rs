mod abilities;
mod ai;
mod consumables;
pub mod entity;
mod loot;
mod playground;
pub mod prng;
mod quests;
pub mod sandbox_bag;
mod stat_points;
mod town_sync;
mod titans;
mod travel;

use consumables::CarriedLedger;
use std::collections::BTreeMap;
use std::f32::consts::TAU;
use std::sync::Arc;

use rpg_core::abilities::DamageSchool;
use rpg_core::casting::{advance_periodic, tick_statuses, CastError};
use rpg_core::combat::{auto_attack_interval_secs, auto_attack_raw_damage, DamageRequest};
use rpg_core::consumables::{ConsumableError, consumable_belt};
use rpg_core::ids::{CharacterId, ClassId, EntityId, LobbyId, ZoneId};
use rpg_core::navigation::NavMap;
use rpg_core::protocol::{
    ClientIntent, CombatEvent, EntityDescriptor, ItemCount, PlaygroundView, ServerSnapshot, Vec2,
};
use rpg_core::quests::QuestProgress;
use rpg_core::registry::GameRegistry;
use rpg_core::stats::StatAllocationError;
use rpg_core::stats::{PrimaryStats, StatModifier};
use rpg_core::world::{AwakenError, LobbyConfig, TownService, TravelError, ZoneDef};
use thiserror::Error;

use self::ai::SpawnSlot;
use self::entity::{EntityArchetype, SimEntity, DUMMY_IDLE_RESET_SECS};
use self::prng::RoomRng;

pub use self::loot::PersonalLoot;

const PLAYER_SPAWN_RING_RADIUS: f32 = 2.5;
const DUMMY_DEFAULT_POS: Vec2 = Vec2::new(6.0, 0.0);
const POSITION_EPSILON: f32 = 1e-4;
/// How far (m) from the hero an attack-move order picks its next foe.
pub const ATTACK_MOVE_ACQUIRE_RADIUS: f32 = 9.0;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum SimError {
    #[error("this command is only available in the private playground")]
    NotPlayground,
    #[error("this activity is unavailable in the playground")]
    PlaygroundRestricted,
    #[error("invalid playground configuration")]
    InvalidPlayground,
    #[error("unknown zone '{0}'")]
    UnknownZone(ZoneId),
    #[error("unknown class '{0}'")]
    UnknownClass(ClassId),
    #[error("room is full (max {max_players} players)")]
    RoomFull { max_players: u8 },
    #[error("duplicate class '{0}' is disabled in this lobby")]
    DuplicateClassDisallowed(ClassId),
    #[error("unknown entity '{0:?}'")]
    UnknownEntity(EntityId),
    #[error("invalid movement coordinates")]
    InvalidPosition,
    #[error("target entity '{0:?}' is not a valid attack target")]
    InvalidAttackTarget(EntityId),
    #[error("intent '{0}' is not implemented in Milestone 1")]
    IntentNotImplemented(&'static str),
    #[error(transparent)]
    Cast(#[from] CastError),
    #[error(transparent)]
    Travel(#[from] TravelError),
    #[error(transparent)]
    Awaken(#[from] AwakenError),
    #[error(transparent)]
    Consumable(#[from] ConsumableError),
    #[error("this hero is already in the room")]
    AlreadyInRoom,
    #[error(transparent)]
    Bag(#[from] sandbox_bag::BagError),
    #[error(transparent)]
    Allocation(#[from] StatAllocationError),
}

/// Who joins the room: a sandbox hero (client-chosen class/level) or a Layer 1 character whose
/// build arrived inside a signed join token.
#[derive(Debug, Clone)]
pub struct PlayerJoin {
    pub display_name: String,
    pub class_id: ClassId,
    pub level: u8,
    /// Total experience; `None` starts at the beginning of `level`.
    pub xp: Option<u64>,
    pub character_id: Option<CharacterId>,
    pub allocated: PrimaryStats,
    pub gear_modifiers: Vec<StatModifier>,
    /// Waypoints already discovered (persisted heroes); the starting town is always known.
    pub waypoints: Vec<ZoneId>,
    /// Accepted quests and their saved counters.
    pub quests: Vec<QuestProgress>,
    /// Summoning stones in the hero's bags (Titan altars).
    pub summoning_items: Vec<ItemCount>,
    /// Potions and elixirs in the hero's backpack (persisted heroes; sandbox heroes get an
    /// unlimited belt of every consumable).
    pub consumables: Vec<ItemCount>,
    /// Newest town change already in this loadout (`sim::town_sync`).
    pub sync_head: i64,
}

impl PlayerJoin {
    pub fn sandbox(display_name: String, class_id: ClassId, level: u8) -> Self {
        Self {
            display_name,
            class_id,
            level,
            xp: None,
            character_id: None,
            allocated: PrimaryStats::default(),
            gear_modifiers: Vec::new(),
            waypoints: Vec::new(),
            quests: Vec::new(),
            summoning_items: Vec::new(),
            consumables: Vec::new(),
            sync_head: 0,
        }
    }
}

/// Pure, synchronous, deterministic 30 Hz world simulation for a single locked 1–8 player room.
/// Zero database or network I/O ever occurs inside `RoomSim`.
#[derive(Debug)]
pub struct RoomSim {
    pub room_id: LobbyId,
    pub zone_id: ZoneId,
    pub config: LobbyConfig,
    pub tick: u64,
    playground: Option<PlaygroundView>,
    registry: Arc<GameRegistry>,
    /// Walkable space of the current zone (arena bounds + scenery), rebuilt on travel.
    nav: NavMap,
    next_entity_id: u32,
    entities: BTreeMap<EntityId, SimEntity>,
    pending_events: Vec<CombatEvent>,
    rng: RoomRng,
    spawn_slots: Vec<SpawnSlot>,
    /// Entities created / removed during ticks, for `EntitySpawned` / `EntityDespawned`.
    pending_spawned: Vec<EntityDescriptor>,
    pending_despawned: Vec<EntityId>,
    /// Players backed by a persisted Layer 1 character (personal loot is saved for them).
    characters: BTreeMap<EntityId, CharacterId>,
    pending_loot: Vec<PersonalLoot>,
    /// Discovered waypoints per player (`sim::travel`).
    waypoints: BTreeMap<EntityId, Vec<ZoneId>>,
    /// Accepted quests per player (`sim::quests`).
    quests: BTreeMap<EntityId, Vec<QuestProgress>>,
    /// Summoning stones carried by persisted heroes (`sim::titans`).
    stones: BTreeMap<EntityId, Vec<ItemCount>>,
    /// What each persisted hero still carries, kept across reconnects and travel
    /// (`sim::consumables`).
    carried: BTreeMap<CharacterId, CarriedLedger>,
    /// Loot kept by sandbox heroes for this room only (`sim::sandbox_bag`).
    sandbox_bags: BTreeMap<EntityId, sandbox_bag::SandboxBag>,
    /// Simulated seconds since the room opened (cooldowns that outlive a reconnect).
    elapsed_secs: f64,
    zone_changed: bool,
}

impl RoomSim {
    pub fn new(
        room_id: LobbyId,
        zone_id: ZoneId,
        config: LobbyConfig,
        registry: Arc<GameRegistry>,
        rng_seed: u64,
    ) -> Result<Self, SimError> {
        Self::open_zone(room_id, zone_id, config, registry, rng_seed, Some(DUMMY_DEFAULT_POS))
    }

    pub(crate) fn open_zone(
        room_id: LobbyId,
        zone_id: ZoneId,
        config: LobbyConfig,
        registry: Arc<GameRegistry>,
        rng_seed: u64,
        training_dummy: Option<Vec2>,
    ) -> Result<Self, SimError> {
        let Some(zone) = registry.zones.get(&zone_id) else {
            return Err(SimError::UnknownZone(zone_id));
        };
        let nav = NavMap::for_zone(zone);
        let training_dummy = training_yard(zone).or(training_dummy);

        let mut sim = Self::empty(room_id, zone_id, config, registry, rng_seed, nav);
        if let Some(pos) = training_dummy {
            sim.spawn_training_dummy("Training Dummy".into(), pos);
        }
        sim.populate_zone_spawns();
        sim.pending_spawned.clear();
        Ok(sim)
    }

    fn empty(
        room_id: LobbyId,
        zone_id: ZoneId,
        config: LobbyConfig,
        registry: Arc<GameRegistry>,
        rng_seed: u64,
        nav: NavMap,
    ) -> Self {
        Self {
            room_id,
            zone_id,
            config,
            playground: None,
            tick: 0,
            registry,
            nav,
            next_entity_id: 1,
            entities: BTreeMap::new(),
            pending_events: Vec::new(),
            rng: RoomRng::from_seed(rng_seed),
            spawn_slots: Vec::new(),
            pending_spawned: Vec::new(),
            pending_despawned: Vec::new(),
            characters: BTreeMap::new(),
            pending_loot: Vec::new(),
            waypoints: BTreeMap::new(),
            quests: BTreeMap::new(),
            stones: BTreeMap::new(),
            carried: BTreeMap::new(),
            sandbox_bags: BTreeMap::new(),
            elapsed_secs: 0.0,
            zone_changed: false,
        }
    }

    pub fn registry(&self) -> &GameRegistry {
        &self.registry
    }

    pub fn player_count(&self) -> usize {
        if self.is_playground() {
            return usize::from(self.entities.contains_key(&playground::HERO));
        }
        self.entities.values().filter(|e| e.is_player()).count()
    }

    pub fn entity(&self, id: EntityId) -> Option<&SimEntity> {
        self.entities.get(&id)
    }

    pub fn descriptors(&self) -> Vec<EntityDescriptor> {
        self.entities.values().map(SimEntity::to_descriptor).collect()
    }

    pub fn spawn_training_dummy(&mut self, display_name: String, pos: Vec2) -> EntityDescriptor {
        let id = self.allocate_entity_id();
        let clamped = self.clamp_walkable_pos(pos);
        let dummy = SimEntity::new_training_dummy(id, display_name, clamped);
        let desc = dummy.to_descriptor();
        self.entities.insert(id, dummy);
        desc
    }

    pub fn spawn_player(
        &mut self,
        display_name: String,
        class_id: &ClassId,
        level: u8,
    ) -> Result<EntityDescriptor, SimError> {
        self.spawn_character(PlayerJoin::sandbox(display_name, class_id.clone(), level))
    }

    pub fn spawn_character(&mut self, join: PlayerJoin) -> Result<EntityDescriptor, SimError> {
        if self.is_playground() {
            return self.join_playground(join);
        }
        let PlayerJoin {
            display_name,
            class_id,
            level,
            xp,
            character_id,
            allocated,
            gear_modifiers,
            waypoints,
            quests,
            summoning_items,
            consumables,
            sync_head,
        } = join;
        if let Some(character_id) = character_id
            && self.characters.values().any(|c| *c == character_id)
        {
            return Err(SimError::AlreadyInRoom);
        }
        let current_players = self.player_count();
        if current_players >= self.config.max_players as usize {
            return Err(SimError::RoomFull {
                max_players: self.config.max_players,
            });
        }

        let class_def = self
            .registry
            .resolve_class(&class_id)
            .ok_or(SimError::UnknownClass(class_id))?
            .clone();
        let class_id = &class_def.id;

        if !self.config.allow_duplicate_classes
            && self
                .entities
                .values()
                .any(|e| e.player_class_id() == Some(class_id))
        {
            return Err(SimError::DuplicateClassDisallowed(class_id.clone()));
        }

        let id = self.allocate_entity_id();
        let spawn_pos = self.next_player_spawn_pos(current_players);
        let clean_name = sanitize_display_name(&display_name, id);
        let mut player =
            SimEntity::new_player(id, clean_name, &class_def, level, spawn_pos, &self.registry);
        let facing = self
            .registry
            .zones
            .get(&self.zone_id)
            .and_then(training_yard)
            .unwrap_or(DUMMY_DEFAULT_POS);
        player.facing_radians = spawn_pos.facing_angle_to(facing);
        if let Some(xp) = xp {
            player.set_total_xp(xp);
        }
        if let Some(character_id) = character_id {
            let allocated = self.ledger_allocated(character_id, allocated);
            player.apply_loadout(allocated, &gear_modifiers, &self.registry);
        }
        let (consumables, summoning_items) = match character_id {
            Some(character_id) => {
                let carried = self.reconcile_carried(character_id, consumables, summoning_items);
                let ledger = self.carried.entry(character_id).or_default();
                ledger.synced_through = ledger.synced_through.max(sync_head);
                player.consumable_cooldowns = carried.cooldowns;
                (carried.consumables, carried.stones)
            }
            None => (consumables, summoning_items),
        };
        player.belt = consumable_belt(
            self.registry.items.values(),
            character_id.is_some().then_some(consumables.as_slice()),
        );
        if let Some(character_id) = character_id {
            self.characters.insert(id, character_id);
        }

        self.entities.insert(id, player);
        self.push_stat_points(id);
        self.register_quests(id, quests);
        self.register_stones(id, summoning_items);
        self.register_waypoints(id, waypoints);
        self.record_quest_zone(id);
        self.rescale_idle_bosses();
        Ok(self.entities[&id].to_descriptor())
    }

    /// Drains personal loot earned by persisted characters since the last call; the room hands it
    /// to the checkpoint flusher (network I/O never happens inside the simulation).
    pub fn take_loot(&mut self) -> Vec<PersonalLoot> {
        std::mem::take(&mut self.pending_loot)
    }

    /// Drains entities spawned / despawned by the simulation since the last call, so the room
    /// can broadcast `EntitySpawned` / `EntityDespawned` before the next snapshot.
    pub fn take_lifecycle(&mut self) -> (Vec<EntityDescriptor>, Vec<EntityId>) {
        (
            std::mem::take(&mut self.pending_spawned),
            std::mem::take(&mut self.pending_despawned),
        )
    }

    pub fn despawn_entity(&mut self, id: EntityId) -> bool {
        self.characters.remove(&id);
        self.waypoints.remove(&id);
        self.quests.remove(&id);
        self.stones.remove(&id);
        self.sandbox_bags.remove(&id);
        let removed = self.entities.remove(&id);
        let Some(removed) = removed else {
            return false;
        };
        // Clear any targeting / threat references to the removed entity.
        for entity in self.entities.values_mut() {
            if entity.attack_target == Some(id) {
                entity.attack_target = None;
            }
            if let Some(state) = entity.enemy_mut() {
                state.threat.retain(|(who, _)| *who != id);
                if state.taunt.is_some_and(|(who, _)| who == id) {
                    state.taunt = None;
                }
            }
        }
        if removed.is_player() {
            self.rescale_idle_bosses();
        }
        true
    }

    /// Processes a single uniform `ClientIntent` for an entity.
    pub fn apply_intent(&mut self, actor_id: EntityId, intent: ClientIntent) -> Result<(), SimError> {
        if !self.entities.contains_key(&actor_id) {
            return Err(SimError::UnknownEntity(actor_id));
        }

        match intent {
            ClientIntent::Playground { command } => self.practice(actor_id, command),
            ClientIntent::TravelWaypoint { .. }
            | ClientIntent::AwakenTitan { .. }
            | ClientIntent::AllocateStats { .. }
            | ClientIntent::EquipSandboxItem { .. }
            | ClientIntent::UnequipSandboxItem { .. }
            | ClientIntent::UseConsumable { .. }
                if self.is_playground() => Err(SimError::PlaygroundRestricted),
            ClientIntent::MoveTo { pos } => {
                if !pos.is_finite() {
                    return Err(SimError::InvalidPosition);
                }
                // A click on scenery walks up to its near side (see `NavMap::resolve_toward`).
                let from = self.entities[&actor_id].pos;
                let dest = self.nav.resolve_toward(pos, from);
                let actor = self
                    .entities
                    .get_mut(&actor_id)
                    .ok_or(SimError::UnknownEntity(actor_id))?;
                actor.move_target = Some(dest);
                actor.attack_target = None;
                actor.attack_move = None;
                self.interrupt_cast(actor_id);
                Ok(())
            }
            ClientIntent::AttackMove { pos } => {
                if !pos.is_finite() {
                    return Err(SimError::InvalidPosition);
                }
                let from = self.entities[&actor_id].pos;
                let dest = self.nav.resolve_toward(pos, from);
                let actor = self
                    .entities
                    .get_mut(&actor_id)
                    .ok_or(SimError::UnknownEntity(actor_id))?;
                actor.attack_move = Some(dest);
                actor.move_target = Some(dest);
                actor.attack_target = None;
                actor.queued_cast = None;
                self.interrupt_cast(actor_id);
                self.update_attack_move(actor_id);
                Ok(())
            }
            ClientIntent::AttackEntity { target } => {
                if target == actor_id {
                    return Err(SimError::InvalidAttackTarget(target));
                }
                let valid_target = self
                    .entities
                    .get(&target)
                    .is_some_and(|e| e.is_alive() && e.is_attackable_by_player());
                if !valid_target {
                    return Err(SimError::InvalidAttackTarget(target));
                }
                let actor = self
                    .entities
                    .get_mut(&actor_id)
                    .ok_or(SimError::UnknownEntity(actor_id))?;
                actor.attack_target = Some(target);
                actor.move_target = None;
                actor.attack_move = None;
                // Picking a new auto-attack target abandons a cast still walking into range.
                actor.queued_cast = None;
                Ok(())
            }
            ClientIntent::Stop => {
                let actor = self
                    .entities
                    .get_mut(&actor_id)
                    .ok_or(SimError::UnknownEntity(actor_id))?;
                actor.move_target = None;
                actor.attack_target = None;
                actor.attack_move = None;
                self.interrupt_cast(actor_id);
                Ok(())
            }
            ClientIntent::CastAbility { slot, target } => {
                self.request_cast(actor_id, slot, target)?;
                // A spell ends an attack-move order (as it does a plain move or attack).
                if let Some(actor) = self.entities.get_mut(&actor_id) {
                    actor.attack_move = None;
                }
                Ok(())
            }
            ClientIntent::AllocateStats { points } => self.allocate_stats(actor_id, points),
            ClientIntent::UseConsumable { item_template_id } => {
                self.use_consumable(actor_id, item_template_id)
            }
            ClientIntent::TravelWaypoint { destination_zone } => self.travel(actor_id, destination_zone),
            ClientIntent::EquipSandboxItem { uid, slot } => self.equip_sandbox_item(actor_id, uid, slot),
            ClientIntent::UnequipSandboxItem { slot } => self.unequip_sandbox_item(actor_id, slot),
            ClientIntent::AwakenTitan { boss_id } => self.awaken_titan(actor_id, boss_id),
            ClientIntent::RequestDirectTrade { .. } => {
                Err(SimError::IntentNotImplemented("request_direct_trade"))
            }
            ClientIntent::RequestCraftCommission { .. } => {
                Err(SimError::IntentNotImplemented("request_craft_commission"))
            }
            ClientIntent::RespondCraftCommission { .. } => {
                Err(SimError::IntentNotImplemented("respond_craft_commission"))
            }
        }
    }

    /// Advances the authoritative simulation by one fixed timestep `dt_secs` and emits a `ServerSnapshot`.
    pub fn step(&mut self, dt_secs: f32) -> ServerSnapshot {
        self.tick = self.tick.saturating_add(1);
        let dt = dt_secs.max(0.0);
        self.elapsed_secs += f64::from(dt);

        let entity_ids: Vec<EntityId> = self.entities.keys().copied().collect();

        // Advance cooldowns and status durations for every entity.
        let registry = Arc::clone(&self.registry);
        let mut periodic = Vec::new();
        for entity in self.entities.values_mut() {
            entity.attack_cooldown_secs = (entity.attack_cooldown_secs - dt).max(0.0);
            entity.ability_cooldowns.retain(|_, remaining| {
                *remaining -= dt;
                *remaining > 0.0
            });
            entity.consumable_cooldowns.retain(|_, remaining| {
                *remaining -= dt;
                *remaining > 0.0
            });
            let ticks = advance_periodic(&mut entity.statuses, &registry, dt);
            if !ticks.is_empty() {
                periodic.push((entity.id, ticks));
            }
            if tick_statuses(&mut entity.statuses, &registry, dt) {
                entity.refresh_stats(&registry);
            }
        }
        // Damage/heal-over-time ticks land in entity-id order so runs stay deterministic.
        periodic.sort_by_key(|(id, _)| *id);
        for (target, ticks) in periodic {
            self.apply_periodic_ticks(target, ticks);
        }

        // Monster brains pick targets / skills before everyone moves and swings.
        self.run_monster_ai(dt);

        for actor_id in entity_ids {
            let alive = self.entities.get(&actor_id).is_some_and(|e| e.is_alive());
            if alive && (self.advance_cast(actor_id, dt) || self.advance_queued_cast(actor_id, dt)) {
                continue;
            }
            // Telegraphs, punish windows and phase roars root the monster in place.
            if alive && self.entities.get(&actor_id).is_some_and(SimEntity::is_holding) {
                continue;
            }
            if alive {
                self.update_attack_move(actor_id);
            }

            let Some(actor_snapshot) = self.entities.get(&actor_id).map(|e| {
                (
                    e.is_alive(),
                    e.pos,
                    e.stats,
                    e.attack_range,
                    e.attack_cooldown_secs,
                    e.attack_target,
                    e.move_target,
                )
            }) else {
                continue;
            };

            let (alive, actor_pos, attacker_stats, attack_range, cooldown, attack_target, move_target) =
                actor_snapshot;
            if !alive {
                continue;
            }

            // 1. Handle attack/chase behavior
            if let Some(target_id) = attack_target {
                let target_info = self
                    .entities
                    .get(&target_id)
                    .filter(|t| t.is_alive() && self.entities[&actor_id].can_attack(t))
                    .map(|t| t.pos);

                let Some(target_pos) = target_info else {
                    if let Some(actor) = self.entities.get_mut(&actor_id) {
                        actor.attack_target = None;
                    }
                    continue;
                };

                let dist = actor_pos.distance_to(target_pos);
                let facing = if dist > POSITION_EPSILON {
                    actor_pos.facing_angle_to(target_pos)
                } else {
                    self.entities[&actor_id].facing_radians
                };
                let in_sight = self.nav.line_of_sight(actor_pos, target_pos);

                // The final fractional step may round back to the same world position.
                // Use the movement tolerance here too so the chase can finish.
                if dist > attack_range + POSITION_EPSILON || !in_sight {
                    // Chase around scenery until in range and in sight. A straight approach stops
                    // exactly at attack_range to prevent overshoot jitter.
                    let max_step = attacker_stats.move_speed * dt;
                    let step_len = if in_sight && self.nav.segment_clear(actor_pos, target_pos) {
                        max_step.min((dist - attack_range).max(0.0))
                    } else {
                        max_step
                    };
                    let nav = &self.nav;
                    if let Some(actor) = self.entities.get_mut(&actor_id) {
                        let next_pos = actor.path.advance(nav, actor_pos, target_pos, step_len);
                        actor.facing_radians = if next_pos.distance_to(actor_pos) > POSITION_EPSILON
                        {
                            actor_pos.facing_angle_to(next_pos)
                        } else {
                            facing
                        };
                        actor.pos = next_pos;
                    }
                } else {
                    if let Some(actor) = self.entities.get_mut(&actor_id) {
                        actor.facing_radians = facing;
                    }

                    if cooldown <= 0.0 {
                        self.deal_damage(
                            actor_id,
                            target_id,
                            DamageRequest {
                                raw_damage: auto_attack_raw_damage(&attacker_stats),
                                school: DamageSchool::Physical,
                                can_crit: true,
                                guaranteed_crit: false,
                            },
                            1.0,
                        );

                        // Reset attack swing timer & apply TBR auto-attack resource return
                        if let Some(actor) = self.entities.get_mut(&actor_id) {
                            actor.attack_cooldown_secs = auto_attack_interval_secs(&attacker_stats);
                            if let EntityArchetype::Player {
                                level,
                                auto_attack_resource,
                                ..
                            } = actor.archetype
                            {
                                let gain = auto_attack_resource.amount_at_level(level);
                                actor.resource =
                                    (actor.resource + gain).min(actor.stats.max_resource);
                            }
                        }
                    }
                }
                continue;
            }

            // 2. Handle click-to-move
            if let Some(dest) = move_target {
                let step_dist = attacker_stats.move_speed * dt;
                let nav = &self.nav;
                if let Some(actor) = self.entities.get_mut(&actor_id) {
                    let next_pos = actor.path.advance(nav, actor_pos, dest, step_dist);
                    if next_pos.distance_to(actor_pos) > POSITION_EPSILON {
                        actor.facing_radians = actor_pos.facing_angle_to(next_pos);
                    }
                    actor.pos = next_pos;
                    // Arrived, or the rest of the way is blocked (nothing left to walk).
                    if next_pos.distance_to(dest) <= POSITION_EPSILON || actor.path.is_stuck() {
                        actor.move_target = None;
                        actor.path.clear();
                    }
                }
            }
        }

        // 3. Training dummy auto-reset (on reaching 0 HP or after 5s out-of-combat idle).
        for entity in self.entities.values_mut() {
            if let EntityArchetype::TrainingDummy {
                idle_since_damaged_secs,
            } = &mut entity.archetype
            {
                if entity.hp < entity.stats.max_hp {
                    *idle_since_damaged_secs += dt;
                    if entity.hp <= 0.0 || *idle_since_damaged_secs >= DUMMY_IDLE_RESET_SECS {
                        *idle_since_damaged_secs = 0.0;
                        entity.statuses.clear();
                        entity.refresh_stats(&registry);
                        entity.hp = entity.stats.max_hp;
                    }
                } else {
                    *idle_since_damaged_secs = 0.0;
                }
            }
        }

        // 4. Corpses, respawns, player death/respawn and out-of-combat regeneration.
        self.update_lifecycle(dt);

        ServerSnapshot {
            tick: self.tick,
            zone_id: self.zone_id.clone(),
            entities: self.entities.values().map(SimEntity::to_snapshot).collect(),
            events: std::mem::take(&mut self.pending_events),
        }
    }

    fn allocate_entity_id(&mut self) -> EntityId {
        let id = EntityId(self.next_entity_id);
        self.next_entity_id = self.next_entity_id.saturating_add(1);
        id
    }

    /// The walkable point nearest to `pos` (inside the arena, outside every obstacle).
    /// Attack-move: with no live foe, engage the nearest hostile in sight within
    /// [`ATTACK_MOVE_ACQUIRE_RADIUS`]; with none either, keep walking (the remembered
    /// `move_target`), and once the walk is over the order is done.
    fn update_attack_move(&mut self, actor_id: EntityId) {
        let Some(actor) = self.entities.get(&actor_id) else {
            return;
        };
        if actor.attack_move.is_none() {
            return;
        }
        let fighting = actor
            .attack_target
            .and_then(|t| self.entities.get(&t))
            .is_some_and(|t| {
                t.is_alive() && actor.can_attack(t) && !t.enemy().is_some_and(|s| s.evading)
            });
        if fighting {
            return;
        }
        let foe = self.nearest_hostile_in_sight(actor_id, ATTACK_MOVE_ACQUIRE_RADIUS);
        let Some(actor) = self.entities.get_mut(&actor_id) else {
            return;
        };
        actor.attack_target = foe;
        if foe.is_none() && actor.move_target.is_none() {
            actor.attack_move = None;
        }
    }

    /// The closest living foe of `actor_id` within `radius` and in line of sight (ties go to the
    /// lower id). Monsters walking home after a leash are skipped: they cannot be pulled back.
    pub fn nearest_hostile_in_sight(&self, actor_id: EntityId, radius: f32) -> Option<EntityId> {
        let actor = self.entities.get(&actor_id)?;
        self.entities
            .values()
            .filter(|e| e.id != actor_id && e.is_alive() && actor.can_attack(e))
            .filter(|e| !e.enemy().is_some_and(|s| s.evading))
            .map(|e| (actor.pos.distance_to(e.pos), e.id, e.pos))
            .filter(|&(d, _, pos)| d <= radius && self.nav.line_of_sight(actor.pos, pos))
            .min_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)))
            .map(|(_, id, _)| id)
    }

    fn clamp_walkable_pos(&self, pos: Vec2) -> Vec2 {
        self.nav.resolve(pos)
    }

    pub fn nav(&self) -> &NavMap {
        &self.nav
    }

    fn next_player_spawn_pos(&self, player_index: usize) -> Vec2 {
        if player_index == 0 {
            return Vec2::ZERO;
        }
        let max_slots = self.config.max_players.max(1) as f32;
        let angle = (player_index as f32 / max_slots) * TAU;
        self.clamp_walkable_pos(Vec2::new(
            angle.cos() * PLAYER_SPAWN_RING_RADIUS,
            angle.sin() * PLAYER_SPAWN_RING_RADIUS,
        ))
    }
}

fn training_yard(zone: &ZoneDef) -> Option<Vec2> {
    zone.sites
        .iter()
        .find(|s| s.service == TownService::Training)
        .map(|s| s.pos)
}

fn sanitize_display_name(raw: &str, id: EntityId) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return format!("Hero-{}", id.0);
    }
    trimmed.chars().take(32).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::resolve_default_data_dir;

    const DT_30HZ: f32 = 1.0 / 30.0;

    fn test_registry() -> Arc<GameRegistry> {
        Arc::new(
            GameRegistry::load_from_dir(&resolve_default_data_dir())
                .expect("sample data/*.toml should load"),
        )
    }

    fn new_test_room(config: LobbyConfig, seed: u64) -> RoomSim {
        RoomSim::new(
            LobbyId::new_v4(),
            ZoneId::from("sanctuary_town"),
            config,
            test_registry(),
            seed,
        )
        .expect("room should initialize")
    }

    #[test]
    fn click_to_move_advances_at_move_speed_and_stops_at_destination() {
        let mut sim = new_test_room(LobbyConfig::default(), 1);
        let player = sim
            .spawn_player("Leonidas".into(), &ClassId::from("spartan_warlord"), 1)
            .unwrap();

        let dest = Vec2::new(0.0, 11.0);
        sim.apply_intent(player.id, ClientIntent::MoveTo { pos: dest })
            .unwrap();

        // Base move_speed is 5.5 u/s -> 11.0 units takes exactly 2.0 seconds (60 ticks at 30 Hz).
        for _ in 0..30 {
            sim.step(DT_30HZ);
        }
        let halfway = sim.entity(player.id).unwrap();
        assert!((halfway.pos.z - 5.5).abs() < 0.05);
        assert!(halfway.facing_radians.abs() < 1e-3); // +Z is 0 rad

        for _ in 0..31 {
            sim.step(DT_30HZ);
        }
        let arrived = sim.entity(player.id).unwrap();
        assert_eq!(arrived.pos, dest);
        assert!(arrived.move_target.is_none());
    }

    #[test]
    fn melee_hero_chases_dummy_into_range_attacks_and_builds_rage() {
        let mut sim = new_test_room(LobbyConfig::default(), 7);
        let dummy_id = sim
            .descriptors()
            .into_iter()
            .find(|e| matches!(e.kind, rpg_core::protocol::EntityKind::TrainingDummy))
            .expect("dummy should exist")
            .id;

        let spartan = sim
            .spawn_player("Leonidas".into(), &ClassId::from("spartan_warlord"), 15)
            .unwrap();
        assert_eq!(spartan.resource, 0.0, "Spartan Warlord starts at 0 Rage");

        sim.apply_intent(
            spartan.id,
            ClientIntent::AttackEntity { target: dummy_id },
        )
        .unwrap();

        let mut damage_events = Vec::new();
        for _ in 0..90 {
            let snap = sim.step(DT_30HZ);
            for ev in snap.events {
                if let CombatEvent::DamageDealt { .. } = ev {
                    damage_events.push(ev);
                }
            }
        }

        assert!(
            damage_events.len() >= 2,
            "expected at least 2 auto-attacks in 3 seconds, got {}",
            damage_events.len()
        );

        let hero = sim.entity(spartan.id).unwrap();
        let dummy = sim.entity(dummy_id).unwrap();
        assert!(
            hero.pos.distance_to(dummy.pos) <= hero.attack_range + 0.01,
            "hero should stop inside melee attack_range"
        );
        assert!(hero.resource > 0.0, "auto-attacks should build Rage");
        assert!(dummy.hp < dummy.stats.max_hp, "dummy should take damage");
    }

    #[test]
    fn melee_attack_starts_when_the_final_chase_step_rounds_to_the_range_boundary() {
        let mut sim = new_test_room(LobbyConfig::default(), 11);
        let target = sim.spawn_training_dummy("Range marker".into(), Vec2::new(0.0, 30.0));
        let hero = sim.spawn_player("Jackal".into(), &ClassId::from("assassin"), 10).unwrap();
        sim.entities.get_mut(&hero.id).unwrap().pos = Vec2::new(0.0, 22.0);
        sim.apply_intent(hero.id, ClientIntent::AttackEntity { target: target.id }).unwrap();
        for _ in 0..60 {
            sim.step(DT_30HZ);
        }
        let hero = sim.entity(hero.id).unwrap();
        let gap = hero.pos.distance_to(target.pos);
        assert!(gap <= hero.attack_range + POSITION_EPSILON);
        assert!(
            sim.entity(target.id).unwrap().hp < target.hp,
            "the hero stopped {gap} m away with a {} m reach but never attacked", hero.attack_range
        );
    }

    #[test]
    fn ranged_hero_attacks_immediately_when_already_in_range() {
        let mut sim = new_test_room(LobbyConfig::default(), 99);
        let dummy_id = sim.descriptors()[0].id;
        // Magician attack_range is 10.5, dummy is 6.0 units away -> attacks on first tick!
        let mage = sim
            .spawn_player("Merlin".into(), &ClassId::from("magician"), 1)
            .unwrap();

        sim.apply_intent(mage.id, ClientIntent::AttackEntity { target: dummy_id })
            .unwrap();
        let snap = sim.step(DT_30HZ);
        let hits = snap
            .events
            .iter()
            .filter(|e| matches!(e, CombatEvent::DamageDealt { .. }))
            .count();
        assert_eq!(hits, 1, "the first tick already lands a hit");
        // Magician didn't need to move from spawn (0, 0)
        assert_eq!(sim.entity(mage.id).unwrap().pos, Vec2::ZERO);
    }

    #[test]
    fn dummy_resets_after_idle_timeout() {
        let mut sim = new_test_room(LobbyConfig::default(), 3);
        let dummy_id = sim.descriptors()[0].id;
        let mage = sim
            .spawn_player("Merlin".into(), &ClassId::from("magician"), 1)
            .unwrap();

        sim.apply_intent(mage.id, ClientIntent::AttackEntity { target: dummy_id })
            .unwrap();
        sim.step(DT_30HZ);
        assert!(sim.entity(dummy_id).unwrap().hp < sim.entity(dummy_id).unwrap().stats.max_hp);

        // Stop attacking and wait > 5 seconds
        sim.apply_intent(mage.id, ClientIntent::Stop).unwrap();
        for _ in 0..155 {
            sim.step(DT_30HZ);
        }
        let dummy = sim.entity(dummy_id).unwrap();
        assert_eq!(dummy.hp, dummy.stats.max_hp);
    }

    #[test]
    fn legacy_join_uses_the_warlock_rig_hotbar_and_duplicate_class_limit() {
        let mut sim = new_test_room(
            LobbyConfig {
                allow_duplicate_classes: false,
                ..Default::default()
            },
            11,
        );
        let player = sim.spawn_player("Keeper".into(), &"hexweaver".into(), 15).unwrap();
        let rpg_core::protocol::EntityKind::Player { class_id, visual_rig_id, .. } = player.kind else {
            panic!("expected a player");
        };
        assert_eq!(class_id.as_str(), "warlock");
        assert_eq!(visual_rig_id, "rig_warlock");
        assert_eq!(player.abilities.len(), 4);
        assert!(player.abilities.iter().all(|a| a.ability_id.as_str().starts_with("warlock_")));
        assert_eq!(
            sim.spawn_player("Briar".into(), &"warlock".into(), 1),
            Err(SimError::DuplicateClassDisallowed("warlock".into()))
        );
    }

    #[test]
    fn enforces_max_players_and_duplicate_class_rules() {
        let mut sim = new_test_room(
            LobbyConfig {
                max_players: 2,
                allow_duplicate_classes: false,
                ..Default::default()
            },
            11,
        );

        sim.spawn_player("P1".into(), &ClassId::from("spartan_warlord"), 1)
            .unwrap();
        assert_eq!(
            sim.spawn_player("P2".into(), &ClassId::from("spartan_warlord"), 1),
            Err(SimError::DuplicateClassDisallowed(ClassId::from(
                "spartan_warlord"
            )))
        );
        sim.spawn_player("P2".into(), &ClassId::from("cleric"), 1)
            .unwrap();
        assert_eq!(
            sim.spawn_player("P3".into(), &ClassId::from("assassin"), 1),
            Err(SimError::RoomFull { max_players: 2 })
        );
    }

    #[test]
    fn rejects_non_finite_positions_and_clamps_arena_bounds() {
        let mut sim = new_test_room(LobbyConfig::default(), 5);
        let hero = sim
            .spawn_player("Scout".into(), &ClassId::from("assassin"), 1)
            .unwrap();

        assert_eq!(
            sim.apply_intent(
                hero.id,
                ClientIntent::MoveTo {
                    pos: Vec2::new(f32::NAN, 0.0)
                }
            ),
            Err(SimError::InvalidPosition)
        );

        sim.apply_intent(
            hero.id,
            ClientIntent::MoveTo {
                pos: Vec2::new(999.0, -999.0),
            },
        )
        .unwrap();
        let target = sim.entity(hero.id).unwrap().move_target.unwrap();
        let limit = sim.nav().half_extent();
        assert_eq!(target, Vec2::new(limit, -limit));
    }

    #[test]
    fn heroes_walk_around_town_walls_without_ever_entering_scenery() {
        let mut sim = new_test_room(LobbyConfig::default(), 3);
        assert!(!sim.nav().obstacles().is_empty(), "the town has walls");
        let hero = sim
            .spawn_player("Leonidas".into(), &ClassId::from("spartan_warlord"), 1)
            .unwrap();
        // Straight west runs into the courtyard's west wall (x = -12).
        let dest = Vec2::new(-16.0, 0.0);
        assert!(!sim.nav().segment_clear(Vec2::ZERO, dest));
        sim.apply_intent(hero.id, ClientIntent::MoveTo { pos: dest })
            .unwrap();
        let mut walked = 0.0;
        let mut last = sim.entity(hero.id).unwrap().pos;
        for _ in 0..30 * 20 {
            sim.step(DT_30HZ);
            let pos = sim.entity(hero.id).unwrap().pos;
            assert!(sim.nav().is_walkable(pos), "{pos:?} is inside scenery");
            assert!(
                sim.nav().segment_clear(last, pos),
                "{last:?} -> {pos:?} cut through scenery"
            );
            walked += last.distance_to(pos);
            last = pos;
        }
        let hero = sim.entity(hero.id).unwrap();
        assert_eq!(hero.pos, dest);
        assert!(hero.move_target.is_none());
        assert!(walked > 22.0, "took the long way round ({walked:.1} m)");
    }

    #[test]
    fn clicks_on_scenery_resolve_to_the_nearest_walkable_spot() {
        let mut sim = new_test_room(LobbyConfig::default(), 4);
        let hero = sim
            .spawn_player("Leonidas".into(), &ClassId::from("spartan_warlord"), 1)
            .unwrap();
        // A brazier stands at (7.6, 5.2).
        sim.apply_intent(
            hero.id,
            ClientIntent::MoveTo {
                pos: Vec2::new(7.6, 5.2),
            },
        )
        .unwrap();
        let dest = sim.entity(hero.id).unwrap().move_target.unwrap();
        assert!(sim.nav().is_walkable(dest) && dest.distance_to(Vec2::new(7.6, 5.2)) < 1.4);
    }

    #[test]
    fn ranged_attacks_need_line_of_sight_so_the_attacker_walks_around_the_wall() {
        let mut sim = new_test_room(LobbyConfig::default(), 5);
        let dummy = sim.spawn_training_dummy("Wall Dummy".into(), Vec2::new(-14.0, 0.0));
        let ranger = sim
            .spawn_player("Arwen".into(), &ClassId::from("ranger"), 10)
            .unwrap();
        let start = Vec2::new(-9.5, 0.0);
        sim.entities.get_mut(&ranger.id).unwrap().pos = start;
        let range = sim.entity(ranger.id).unwrap().attack_range;
        assert!(start.distance_to(dummy.pos) < range, "in range...");
        assert!(
            !sim.nav().line_of_sight(start, dummy.pos),
            "...but behind the wall"
        );

        sim.apply_intent(ranger.id, ClientIntent::AttackEntity { target: dummy.id })
            .unwrap();
        let mut first_hit = None;
        for tick in 0..30 * 15 {
            let snap = sim.step(DT_30HZ);
            let hit = snap.events.iter().any(|e| {
                matches!(e, CombatEvent::DamageDealt { source, target, .. } if *source == ranger.id && *target == dummy.id)
            });
            if hit {
                first_hit = Some((tick, sim.entity(ranger.id).unwrap().pos));
                break;
            }
        }
        let (tick, pos) = first_hit.expect("the ranger should find a firing line");
        assert!(tick > 30, "had to walk first (hit on tick {tick})");
        assert!(
            sim.nav().line_of_sight(pos, dummy.pos),
            "fired from {pos:?} without sight"
        );
        assert!(pos.distance_to(dummy.pos) <= range + 1e-3);
    }

    #[test]
    fn welcome_sends_the_zone_obstacles_the_server_collides_against() {
        let mut sim = new_test_room(LobbyConfig::default(), 6);
        let hero = sim
            .spawn_player("Leonidas".into(), &ClassId::from("spartan_warlord"), 1)
            .unwrap();
        let rpg_core::protocol::ServerMessage::Welcome { obstacles, .. } =
            sim.welcome_for(hero.id, 30)
        else {
            panic!("expected a welcome");
        };
        assert_eq!(obstacles, sim.nav().obstacles());
        assert!(obstacles.iter().any(|o| o.kind == "wall"));
    }
}
