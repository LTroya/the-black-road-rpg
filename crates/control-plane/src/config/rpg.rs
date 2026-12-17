use std::path::{Path, PathBuf};

use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Rpg {
    #[env("RPG_DATA_DIR")]
    pub data_dir: Option<String>,
}

impl Rpg {
    pub fn resolved_data_dir(&self) -> PathBuf {
        match &self.data_dir {
            Some(dir) if !dir.trim().is_empty() => PathBuf::from(dir),
            _ => Path::new(env!("CARGO_MANIFEST_DIR")).join("../../data"),
        }
    }
}
