pub mod client_link;
pub mod codec;
pub mod config;
pub mod loot_flush;
pub mod net;
pub mod rate_limit;
pub mod room;
pub mod sim;

use std::sync::Arc;

use rpg_core::registry::GameRegistry;
use tokio::net::TcpListener;

use crate::config::ServerConfig;
use crate::net::build_router;
use crate::room::RoomManager;

/// Boots the game server with a validated `GameRegistry` and binds a `TcpListener`.
pub async fn start_server(
    config: ServerConfig,
) -> Result<(TcpListener, axum::Router, Arc<RoomManager>), Box<dyn std::error::Error + Send + Sync>>
{
    let registry = Arc::new(GameRegistry::load_from_dir(&config.data_dir)?);
    tracing::info!(
        data_dir = %config.data_dir.display(),
        classes = registry.classes.len(),
        abilities = registry.abilities.len(),
        zones = registry.zones.len(),
        "Loaded RPG data registry for Layer 2 game server"
    );

    let bind_addr = config.bind_addr;
    let rooms = RoomManager::new(registry, config)?;
    let router = build_router(Arc::clone(&rooms));
    let listener = TcpListener::bind(bind_addr).await?;
    Ok((listener, router, rooms))
}
