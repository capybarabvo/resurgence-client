use crate::instance::InstanceSettings;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    #[serde(default)]
    pub curseforge_key: Option<String>,
    /// Azure application (client) ID that replaces the built-in one. Not a secret.
    #[serde(default)]
    pub ms_client_id: Option<String>,
    /// Starting launch settings for every instance.
    #[serde(default)]
    pub defaults: InstanceSettings,
    /// In-game options (options.txt keys) written when an instance is first created.
    #[serde(default)]
    pub game_options: BTreeMap<String, String>,
    /// Folder id of the instance the launcher currently uses.
    #[serde(default)]
    pub active_instance: Option<String>,
    /// Minimize the launcher while a game runs, so its window uses almost nothing.
    #[serde(default)]
    pub minimize_on_play: bool,
}

pub fn load(root: &Path) -> Settings {
    std::fs::read_to_string(root.join("settings.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(root: &Path, s: &Settings) -> Result<(), String> {
    std::fs::create_dir_all(root).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(s).map_err(|e| e.to_string())?;
    crate::paths::write_atomic(&root.join("settings.json"), &text)
}
