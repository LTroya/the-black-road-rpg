//! Prints every zone's expanded obstacle list (hand-placed + seeded scatter) as JSON,
//! `{ "<zone_id>": [ObstacleDef, ...] }`, exactly as the game server sends it in `Welcome`.
//! `scripts/bake-client-data.py` bakes it for the offline client sandbox.
//!
//! `cargo run -q -p rpg-core --example zone_obstacles [data_dir]`

use std::collections::BTreeMap;
use std::path::PathBuf;

use rpg_core::navigation::zone_obstacles;
use rpg_core::registry::GameRegistry;

fn main() {
    let dir = std::env::args().nth(1).map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data"),
        PathBuf::from,
    );
    let registry = GameRegistry::load_from_dir(&dir).expect("data/*.toml should load");
    let zones: BTreeMap<_, _> = registry
        .zones
        .values()
        .map(|zone| {
            let obstacles = zone_obstacles(zone);
            let scattered = obstacles.len() - zone.obstacles.len();
            let wanted: usize = zone
                .obstacle_scatter
                .iter()
                .map(|s| usize::from(s.count))
                .sum();
            eprintln!(
                "{}: {} obstacles ({scattered}/{wanted} scattered)",
                zone.id,
                obstacles.len()
            );
            (zone.id.to_string(), obstacles)
        })
        .collect();
    println!(
        "{}",
        serde_json::to_string(&zones).expect("obstacles serialize")
    );
}
