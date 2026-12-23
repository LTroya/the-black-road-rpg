use std::collections::BTreeMap;

use laravel::inertia::{self, Page, props};
use laravel::prelude::*;
use rpg_core::monsters::{MonsterDef, MonsterRank};
use rpg_core::protocol::Vec2;
use rpg_core::registry::GameRegistry;
use rpg_core::world::{DEFAULT_MAX_LOBBY_PLAYERS, LobbyConfig, ZoneDef};
use serde::Serialize;

#[derive(Serialize)]
struct Enemy<'a> {
    rig: &'a str,
    name: &'a str,
    rank: MonsterRank,
    level: u8,
    count: u32,
    hp: f32,
}

#[derive(Serialize)]
struct Camp<'a> {
    pos: Vec2,
    occupants: BTreeMap<&'a str, u32>,
    elite: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Wave<'a> {
    name: &'a str,
    count: u8,
    on_enter: bool,
    every_secs: f32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Phase<'a> {
    name: &'a str,
    hp_below: f32,
    recovery_secs: f32,
    skills: Vec<&'a str>,
    summons: Vec<Wave<'a>>,
}

#[derive(Serialize)]
struct Quest<'a> {
    name: &'a str,
    level: u8,
    objectives: Vec<String>,
    requires: Vec<&'a str>,
    xp: u64,
    gold: u64,
    items: Vec<String>,
}

pub async fn show(Params(slug): Params<String>, registry: Inject<GameRegistry>) -> laravel::Result<Page> {
    let Some((zone, guide)) = registry.guided_zone(&slug) else {
        laravel::abort!(404);
    };
    let destinations: Vec<_> = zone
        .connected_zones
        .iter()
        .map(|id| &registry.zones[id].display_name)
        .collect();
    let neighbours: Vec<_> = zone
        .connected_zones
        .iter()
        .filter_map(|id| {
            let neighbour = &registry.zones[id];
            let guide = neighbour.guide.as_ref()?;
            Some(serde_json::json!({ "slug": guide.slug, "title": neighbour.display_name }))
        })
        .collect();
    if zone.is_safe_town {
        return Ok(inertia::render(
            "MapGuide",
            props! {
                slug,
                title => &zone.display_name,
                isSafeTown => true,
                sideMetres => zone.half_extent * 2.0,
                waypoint => zone.waypoint_pos,
                destinations,
                neighbours,
                sites => &zone.sites,
            },
        ));
    }

    let Some((boss, monster, position)) = zone
        .bosses
        .iter()
        .find_map(|boss| Some((boss, registry.monsters.get(boss.monster_id.as_ref()?)?, boss.spawn_pos?)))
    else {
        laravel::abort!(404);
    };

    let party_hp: Vec<_> = (1..=DEFAULT_MAX_LOBBY_PLAYERS)
        .map(|size| boss.scaled_hp(size, &LobbyConfig::default()))
        .collect();
    let mut enemies = population(zone, &registry);
    enemies.push(Enemy {
        rig: &monster.visual_rig_id,
        name: &boss.display_name,
        level: boss.level,
        rank: monster.rank,
        count: 1,
        hp: party_hp[0],
    });

    let quests: Vec<_> = guide
        .quests
        .iter()
        .map(|id| {
            let quest = &registry.quests[id];
            Quest {
                name: &quest.display_name,
                level: quest.min_level,
                objectives: quest
                    .objectives
                    .iter()
                    .map(|objective| {
                        let label = objective.label(&registry.monsters, &registry.zones);
                        with_quantity(&label, objective.target())
                    })
                    .collect(),
                requires: quest
                    .prerequisites
                    .iter()
                    .map(|id| registry.quests[id].display_name.as_str())
                    .collect(),
                xp: quest.rewards.xp,
                gold: quest.rewards.gold,
                items: quest
                    .rewards
                    .items
                    .iter()
                    .map(|item| with_quantity(&registry.items[&item.item_template_id].display_name, item.quantity))
                    .collect(),
            }
        })
        .collect();

    Ok(inertia::render(
        "MapGuide",
        props! {
            slug,
            title => &zone.display_name,
            isSafeTown => false,
            sideMetres => zone.half_extent * 2.0,
            neighbours,
            levelMin => zone.recommended_level_min,
            levelMax => zone.recommended_level_max,
            waypoint => zone.waypoint_pos,
            destinations,
            camps => camps(zone, &registry),
            enemies,
            bossPosition => position,
            partyHp => party_hp,
            phases => phases(monster, &registry),
            quests,
        },
    ))
}

fn with_quantity(label: &str, quantity: u32) -> String {
    if quantity == 1 {
        label.to_owned()
    } else {
        format!("{label} × {quantity}")
    }
}

fn camps<'a>(zone: &'a ZoneDef, registry: &'a GameRegistry) -> BTreeMap<&'a str, Camp<'a>> {
    let mut camps = BTreeMap::new();
    for spawn in &zone.spawns {
        let Some(key) = spawn.camp.as_deref() else { continue };
        let enemy = &registry.monsters[&spawn.monster_id];
        let camp = camps.entry(key).or_insert_with(|| Camp {
            pos: spawn.pos,
            occupants: BTreeMap::new(),
            elite: false,
        });
        // Pin the main pack, even if its flanking elite appears first in the catalog.
        if enemy.rank == MonsterRank::Normal {
            camp.pos = spawn.pos;
        }
        camp.elite |= enemy.rank == MonsterRank::Elite;
        *camp.occupants.entry(enemy.display_name.as_str()).or_default() += u32::from(spawn.count);
    }
    camps
}

fn population<'a>(zone: &ZoneDef, registry: &'a GameRegistry) -> Vec<Enemy<'a>> {
    let mut counts = BTreeMap::new();
    for spawn in &zone.spawns {
        *counts.entry(&spawn.monster_id).or_insert(0) += u32::from(spawn.count);
    }
    let mut enemies: Vec<_> = counts
        .into_iter()
        .map(|(id, count)| {
            let monster = &registry.monsters[id];
            Enemy {
                rig: &monster.visual_rig_id,
                name: &monster.display_name,
                level: monster.level,
                rank: monster.rank,
                hp: monster.max_hp,
                count,
            }
        })
        .collect();
    enemies.sort_by_key(|enemy| enemy.level);
    enemies
}

fn phases<'a>(monster: &'a MonsterDef, registry: &'a GameRegistry) -> Vec<Phase<'a>> {
    monster
        .phases
        .iter()
        .map(|phase| Phase {
            name: &phase.name,
            hp_below: phase.hp_below,
            recovery_secs: phase.recovery_secs,
            skills: phase
                .skills
                .iter()
                .filter_map(|id| {
                    monster
                        .skills
                        .iter()
                        .find(|skill| &skill.id == id)
                        .map(|skill| skill.display_name.as_str())
                })
                .collect(),
            summons: phase
                .summons
                .iter()
                .map(|s| Wave {
                    name: &registry.monsters[&s.monster_id].display_name,
                    count: s.count,
                    on_enter: s.on_enter,
                    every_secs: s.every_secs,
                })
                .collect(),
        })
        .collect()
}
