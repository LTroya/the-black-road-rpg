use std::path::{Path, PathBuf};

use laravel::config::Section;

const DEFAULT_GAME_SERVER_ADDR: &str = "ws://127.0.0.1:8100/ws";
const DEFAULT_JOIN_TOKEN_TTL_SECS: i64 = 300;
const DEV_FALLBACK_JOIN_SECRET: &str = "black-road-rpg-dev-join-secret";

#[derive(Debug, Clone, Section)]
pub struct Rpg {
    #[env("RPG_DATA_DIR")]
    pub data_dir: Option<String>,
    #[env("RPG_JOIN_TOKEN_SECRET")]
    pub join_token_secret: Option<String>,
    #[env("APP_KEY")]
    pub app_key: Option<String>,
    #[env("RPG_GAME_SERVER_ADDR")]
    pub game_server_addr: Option<String>,
    #[env("RPG_JOIN_TOKEN_TTL_SECS")]
    pub join_token_ttl_secs: Option<i64>,
}

impl Rpg {
    pub fn resolved_data_dir(&self) -> PathBuf {
        match &self.data_dir {
            Some(dir) if !dir.trim().is_empty() => PathBuf::from(dir),
            _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"),
        }
    }

    pub fn resolved_join_token_secret(&self) -> Vec<u8> {
        if let Some(secret) = &self.join_token_secret
            && !secret.trim().is_empty()
        {
            return secret.as_bytes().to_vec();
        }
        if let Some(app_key) = &self.app_key
            && !app_key.trim().is_empty()
        {
            return app_key.as_bytes().to_vec();
        }
        DEV_FALLBACK_JOIN_SECRET.as_bytes().to_vec()
    }

    pub fn resolved_game_server_addr(&self) -> String {
        match &self.game_server_addr {
            Some(addr) if !addr.trim().is_empty() => addr.trim().to_owned(),
            _ => DEFAULT_GAME_SERVER_ADDR.to_owned(),
        }
    }

    pub fn resolved_join_token_ttl_secs(&self) -> i64 {
        self.join_token_ttl_secs
            .filter(|ttl| *ttl > 0)
            .unwrap_or(DEFAULT_JOIN_TOKEN_TTL_SECS)
    }
}
