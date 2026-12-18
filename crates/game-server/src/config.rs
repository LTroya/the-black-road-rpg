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
pub const DEFAULT_LOOT_FLUSH_SECS: u64 = 15;
/// Sustained client frames per second (hold-to-move sends ~9/s) and the burst on top of it.
pub const DEFAULT_CLIENT_FRAMES_PER_SEC: f32 = 20.0;
pub const DEFAULT_CLIENT_FRAME_BURST: u32 = 40;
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
    /// Layer 1 base URL (`RPG_CONTROL_PLANE_URL`, e.g. `http://black-road-rpg:8000`) that receives
    /// signed personal-loot checkpoints. `None` keeps loot in-session only.
    pub control_plane_url: Option<String>,
    /// `Host` header for checkpoint posts (`RPG_CONTROL_PLANE_HOST`): Layer 1 only answers its
    /// public host in production, even when reached over the private network.
    pub control_plane_host: Option<String>,
    /// How often non-boss loot is checkpointed (`GAME_SERVER_LOOT_FLUSH_SECS`).
    pub loot_flush_interval: Duration,
    /// Inbound frame budget per connection (see `rate_limit`): excess frames are dropped and a
    /// sustained flood at more than twice this rate is disconnected.
    pub client_frames_per_sec: f32,
    pub client_frame_burst: u32,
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
            control_plane_url: None,
            control_plane_host: None,
            loot_flush_interval: Duration::from_secs(DEFAULT_LOOT_FLUSH_SECS),
            client_frames_per_sec: DEFAULT_CLIENT_FRAMES_PER_SEC,
            client_frame_burst: DEFAULT_CLIENT_FRAME_BURST,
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

        if let Ok(url) = std::env::var("RPG_CONTROL_PLANE_URL")
            && !url.trim().is_empty()
        {
            cfg.control_plane_url = Some(url.trim().trim_end_matches('/').to_owned());
        }

        if let Ok(host) = std::env::var("RPG_CONTROL_PLANE_HOST")
            && !host.trim().is_empty()
        {
            cfg.control_plane_host = Some(host.trim().to_owned());
        }

        if let Ok(secs) = std::env::var("GAME_SERVER_LOOT_FLUSH_SECS") {
            let parsed: u64 = secs
                .parse()
                .map_err(|e| format!("invalid GAME_SERVER_LOOT_FLUSH_SECS '{secs}': {e}"))?;
            cfg.loot_flush_interval = Duration::from_secs(parsed.clamp(1, 600));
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
