use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use rpg_core::ids::ZoneId;

pub const DEFAULT_TICK_RATE_HZ: u16 = 30;
pub const DEFAULT_BIND_ADDR: &str = "127.0.0.1:8100";
/// The shared sandbox room opens in the first combat biome (monsters + boss; see `data/zones.toml`).
pub const DEFAULT_ZONE_ID: &str = "ashen_road";
pub const DEFAULT_HANDSHAKE_TIMEOUT_SECS: u64 = 10;
pub const DEFAULT_OUTBOUND_QUEUE_CAP: usize = 64;
pub const DEFAULT_DEV_JOIN_SECRET: &str = "black-road-rpg-dev-join-secret";

/// Runtime configuration for the Layer 2 game server.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Socket address to bind HTTP + WebSocket listener.
    /// Defaults to `127.0.0.1:8100` (loopback). For Tailnet testing on ltroya-local-server,
    /// set `GAME_SERVER_BIND=100.90.65.100:8100`.
    pub bind_addr: SocketAddr,
    /// Path to `data/*.toml` catalogs loaded into `GameRegistry`.
    pub data_dir: PathBuf,
    /// Fixed simulation tick rate (20–60 Hz; default 30 Hz).
    pub tick_rate_hz: u16,
    /// Default zone spawned for the sandbox room when no zone is requested.
    pub default_zone: ZoneId,
    /// Maximum time a WebSocket client has to send `ClientMessage::Hello`.
    pub handshake_timeout: Duration,
    /// Per-client outbound channel capacity; full queues drop stale snapshots instead of stalling ticks.
    pub outbound_queue_capacity: usize,
    /// Shared HMAC-SHA256 secret used to verify Layer 1 `JoinTokenClaims` (`RPG_JOIN_TOKEN_SECRET`).
    pub join_token_secret: Vec<u8>,
    /// When `true`, `ClientMessage::Hello` must include a valid signed `join_token` from Layer 1.
    /// Defaults to `false` so local Milestone 1 sandbox prototyping works without control-plane.
    pub require_join_token: bool,
}

impl Default for ServerConfig {
    fn default() -> Self {
        Self {
            bind_addr: DEFAULT_BIND_ADDR
                .parse()
                .expect("default bind addr should be valid SocketAddr"),
            data_dir: resolve_default_data_dir(),
            tick_rate_hz: DEFAULT_TICK_RATE_HZ,
            default_zone: ZoneId::from(DEFAULT_ZONE_ID),
            handshake_timeout: Duration::from_secs(DEFAULT_HANDSHAKE_TIMEOUT_SECS),
            outbound_queue_capacity: DEFAULT_OUTBOUND_QUEUE_CAP,
            join_token_secret: DEFAULT_DEV_JOIN_SECRET.as_bytes().to_vec(),
            require_join_token: false,
        }
    }
}

impl ServerConfig {
    /// Loads configuration from environment variables with sensible local defaults.
    pub fn from_env() -> Result<Self, String> {
        let mut cfg = Self::default();

        if let Ok(bind) = std::env::var("GAME_SERVER_BIND") {
            cfg.bind_addr = bind
                .parse()
                .map_err(|e| format!("invalid GAME_SERVER_BIND '{bind}': {e}"))?;
        }

        if let Ok(dir) = std::env::var("RPG_DATA_DIR") {
            cfg.data_dir = PathBuf::from(dir);
        }

        if let Ok(hz) = std::env::var("GAME_SERVER_TICK_HZ") {
            let parsed: u16 = hz
                .parse()
                .map_err(|e| format!("invalid GAME_SERVER_TICK_HZ '{hz}': {e}"))?;
            if !(10..=120).contains(&parsed) {
                return Err(format!(
                    "GAME_SERVER_TICK_HZ must be between 10 and 120, got {parsed}"
                ));
            }
            cfg.tick_rate_hz = parsed;
        }

        if let Ok(zone) = std::env::var("GAME_SERVER_DEFAULT_ZONE")
            && !zone.trim().is_empty()
        {
            cfg.default_zone = ZoneId::new(zone.trim());
        }

        if let Ok(secret) = std::env::var("RPG_JOIN_TOKEN_SECRET")
            && !secret.trim().is_empty()
        {
            cfg.join_token_secret = secret.into_bytes();
        } else if let Ok(app_key) = std::env::var("APP_KEY")
            && !app_key.trim().is_empty()
        {
            cfg.join_token_secret = app_key.into_bytes();
        }

        if let Ok(require) = std::env::var("GAME_SERVER_REQUIRE_JOIN_TOKEN") {
            cfg.require_join_token = match require.trim().to_ascii_lowercase().as_str() {
                "1" | "true" | "yes" => true,
                "0" | "false" | "no" | "" => false,
                other => {
                    return Err(format!(
                        "invalid GAME_SERVER_REQUIRE_JOIN_TOKEN '{other}' (expected true/false)"
                    ));
                }
            };
        }

        Ok(cfg)
    }
}

/// Resolves the `data/` directory whether invoked from workspace root or `crates/game-server`.
pub fn resolve_default_data_dir() -> PathBuf {
    let candidates = [
        PathBuf::from("data"),
        PathBuf::from("../../data"),
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"),
    ];
    for candidate in &candidates {
        if candidate.join("classes.toml").is_file() {
            return candidate.clone();
        }
    }
    PathBuf::from("data")
}
