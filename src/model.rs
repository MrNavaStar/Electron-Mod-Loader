use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use uuid::Uuid;

pub type AppResult<T> = Result<T, String>;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ElectronApp {
    pub id: Uuid,
    pub name: String,
    pub executable: PathBuf,
    pub enabled_mods: Vec<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Config {
    pub apps: Vec<ElectronApp>,
}

pub struct ModFile {
    pub name: String,
    pub description: Option<String>,
}
