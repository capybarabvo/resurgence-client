use serde::{Deserialize, Serialize};
use std::path::Path;

fn default_ram() -> u32 {
    4096
}

fn default_version() -> String {
    crate::target::MINECRAFT_VERSION.to_string()
}

fn default_name() -> String {
    "Default".to_string()
}

/// Launch settings. The launcher keeps one set of defaults; an instance either follows
/// them (settings == None) or carries its own copy.
#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSettings {
    #[serde(default = "default_ram")]
    pub ram_mb: u32,
    /// Empty = find Java automatically.
    #[serde(default)]
    pub java_path: String,
    #[serde(default)]
    pub jvm_args: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub game_args: String,
}

impl Default for InstanceSettings {
    fn default() -> Self {
        Self {
            ram_mb: default_ram(),
            java_path: String::new(),
            jvm_args: String::new(),
            width: None,
            height: None,
            fullscreen: false,
            game_args: String::new(),
        }
    }
}

impl InstanceSettings {
    /// Clamps numbers and rejects odd text, so saved settings are always safe to use.
    pub fn sanitized(mut self) -> Result<Self, String> {
        self.ram_mb = self.ram_mb.clamp(1024, 32768);
        for (label, v) in [
            ("Java path", &self.java_path),
            ("JVM arguments", &self.jvm_args),
            ("Launch arguments", &self.game_args),
        ] {
            if v.len() > 2000 || v.chars().any(|c| c.is_control()) {
                return Err(format!("{label} contain invalid characters."));
            }
        }
        for v in [&mut self.width, &mut self.height] {
            if let Some(x) = v {
                *x = (*x).clamp(320, 7680);
            }
        }
        self.java_path = self.java_path.trim().to_string();
        self.jvm_args = self.jvm_args.trim().to_string();
        self.game_args = self.game_args.trim().to_string();
        Ok(self)
    }
}

#[derive(Serialize, Deserialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct InstanceConfig {
    /// Display name shown in the launcher.
    #[serde(default = "default_name")]
    pub name: String,
    /// "vanilla" or "fabric" for now.
    pub loader: String,
    /// Resurgence Client comes with the game. Only with "fabric".
    #[serde(default)]
    pub resurgence: bool,
    #[serde(default)]
    pub loader_version: Option<String>,
    /// None = follow the launcher's default settings.
    #[serde(default)]
    pub settings: Option<InstanceSettings>,
    /// Older installs have no version here: they were all made for the default one.
    #[serde(default = "default_version")]
    pub game_version: String,
    /// Account this instance always plays with. None = whichever account is active.
    #[serde(default)]
    pub account: Option<String>,
    /// Icon of the modpack it came from, if any.
    #[serde(default)]
    pub icon: Option<String>,
    /// Unix seconds.
    #[serde(default)]
    pub last_played: Option<u64>,
    #[serde(default)]
    pub play_secs: u64,
}

impl Default for InstanceConfig {
    fn default() -> Self {
        Self {
            name: default_name(),
            loader: "vanilla".into(),
            resurgence: false,
            loader_version: None,
            settings: None,
            game_version: default_version(),
            account: None,
            icon: None,
            last_played: None,
            play_secs: 0,
        }
    }
}

pub fn effective(cfg: &InstanceConfig, defaults: &InstanceSettings) -> InstanceSettings {
    cfg.settings.clone().unwrap_or_else(|| defaults.clone())
}

pub fn load(dir: &Path) -> InstanceConfig {
    std::fs::read_to_string(dir.join("instance.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(dir: &Path, cfg: &InstanceConfig) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(cfg).map_err(|e| e.to_string())?;
    crate::paths::write_atomic(&dir.join("instance.json"), &text)
}

/// Read-modify-write under a lock: the game's exit handler and the UI can both touch this file.
pub fn update(dir: &Path, change: impl FnOnce(&mut InstanceConfig)) -> Result<(), String> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let mut cfg = load(dir);
    change(&mut cfg);
    save(dir, &cfg)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clamps_and_validates() {
        let s = InstanceSettings { ram_mb: 10, width: Some(5), ..Default::default() }.sanitized().unwrap();
        assert_eq!(s.ram_mb, 1024);
        assert_eq!(s.width, Some(320));
        let bad = InstanceSettings { jvm_args: "-Xss1M\n-evil".into(), ..Default::default() };
        assert!(bad.sanitized().is_err());
    }

    #[test]
    fn reads_files_from_before_versions_existed() {
        let c: InstanceConfig = serde_json::from_str(r#"{"name":"Old","loader":"fabric"}"#).unwrap();
        assert_eq!(c.game_version, crate::target::MINECRAFT_VERSION);
        assert!(c.account.is_none() && c.play_secs == 0);
    }

    #[test]
    fn instance_follows_defaults_until_customized() {
        let defaults = InstanceSettings { ram_mb: 6144, ..Default::default() };
        let mut cfg = InstanceConfig::default();
        assert_eq!(effective(&cfg, &defaults).ram_mb, 6144);
        cfg.settings = Some(InstanceSettings { ram_mb: 2048, ..Default::default() });
        assert_eq!(effective(&cfg, &defaults).ram_mb, 2048);
    }
}
