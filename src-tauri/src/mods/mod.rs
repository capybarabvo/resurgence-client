pub mod curseforge;
pub mod modrinth;

use crate::minecraft::download::{ensure_file, fetch, sha1_hex, Job};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct ModHit {
    pub source: String,
    pub id: String,
    pub name: String,
    pub summary: String,
    pub author: String,
    pub icon_url: Option<String>,
    pub downloads: u64,
    pub url: Option<String>,
}

pub struct Resolved {
    pub filename: String,
    pub url: String,
    pub sha1: Option<String>,
    pub project_id: String,
    pub name: String,
    pub icon: Option<String>,
    pub deps: Vec<String>,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Meta {
    pub source: String,
    pub project_id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledMod {
    pub file: String,
    pub enabled: bool,
    pub name: String,
    pub source: Option<String>,
    pub project_id: Option<String>,
    pub icon: Option<String>,
}

pub fn mods_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("mods")
}

pub fn load_meta(dir: &Path) -> HashMap<String, Meta> {
    fs::read_to_string(dir.join(".resurgence.json"))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_meta(dir: &Path, meta: &HashMap<String, Meta>) -> Result<(), String> {
    let text = serde_json::to_string_pretty(meta).map_err(es)?;
    fs::write(dir.join(".resurgence.json"), text).map_err(es)
}

pub fn base_name(file: &str) -> &str {
    file.strip_suffix(".disabled").unwrap_or(file)
}

/// File names come from the network or the user: never allow paths or odd characters.
pub fn safe_filename(name: &str) -> Result<String, String> {
    let ok = !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && !name.chars().any(|c| c.is_control())
        && (name.ends_with(".jar") || name.ends_with(".jar.disabled"));
    if ok {
        Ok(name.to_string())
    } else {
        Err(format!("Not a valid mod file name: {name}"))
    }
}

pub fn list(game_dir: &Path) -> Result<Vec<InstalledMod>, String> {
    let dir = mods_dir(game_dir);
    if !dir.exists() {
        return Ok(vec![]);
    }
    let meta = load_meta(&dir);
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).map_err(es)? {
        let entry = entry.map_err(es)?;
        let file = entry.file_name().to_string_lossy().into_owned();
        if !(file.ends_with(".jar") || file.ends_with(".jar.disabled")) {
            continue;
        }
        let base = base_name(&file).to_string();
        let m = meta.get(&base);
        out.push(InstalledMod {
            enabled: file.ends_with(".jar"),
            name: m
                .map(|m| m.name.clone())
                .unwrap_or_else(|| base.trim_end_matches(".jar").to_string()),
            source: m.map(|m| m.source.clone()),
            project_id: m.map(|m| m.project_id.clone()),
            icon: m.and_then(|m| m.icon.clone()),
            file,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

pub fn set_enabled(game_dir: &Path, file: &str, enabled: bool) -> Result<(), String> {
    let file = safe_filename(file)?;
    let dir = mods_dir(game_dir);
    let base = base_name(&file).to_string();
    let target = if enabled { base } else { format!("{base}.disabled") };
    if target != file {
        fs::rename(dir.join(&file), dir.join(target)).map_err(es)?;
    }
    Ok(())
}

pub fn remove(game_dir: &Path, file: &str) -> Result<(), String> {
    let file = safe_filename(file)?;
    let dir = mods_dir(game_dir);
    fs::remove_file(dir.join(&file)).map_err(es)?;
    let mut meta = load_meta(&dir);
    if meta.remove(base_name(&file)).is_some() {
        save_meta(&dir, &meta)?;
    }
    Ok(())
}

pub fn add_local(game_dir: &Path, src: &Path) -> Result<String, String> {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| "Invalid file".to_string())?;
    let name = safe_filename(&name)?;
    let dir = mods_dir(game_dir);
    fs::create_dir_all(&dir).map_err(es)?;
    fs::copy(src, dir.join(&name)).map_err(es)?;
    Ok(name)
}

pub async fn install_from_url(http: &reqwest::Client, game_dir: &Path, url: &str) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("Only https links are allowed".into());
    }
    let path = url.split(|c| c == '?' || c == '#').next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or("");
    let name = safe_filename(name).map_err(|_| "The link must point directly to a .jar file".to_string())?;
    let bytes = fetch(http, url).await?;
    if !bytes.starts_with(b"PK") {
        return Err("That file is not a valid mod (.jar)".into());
    }
    let dir = mods_dir(game_dir);
    fs::create_dir_all(&dir).map_err(es)?;
    fs::write(dir.join(&name), &bytes).map_err(es)?;
    Ok(name)
}

async fn resolve(
    http: &reqwest::Client,
    source: &str,
    key: Option<&str>,
    id: &str,
    mc: &str,
    loader: &str,
) -> Result<Resolved, String> {
    match source {
        "modrinth" => modrinth::resolve(http, id, Some(mc), Some(loader)).await,
        "curseforge" => {
            let key = key.ok_or("Add your CurseForge API key first")?;
            curseforge::resolve(http, key, id, mc, loader).await
        }
        _ => Err(format!("Unknown source: {source}")),
    }
}

fn is_installed(dir: &Path, source: &str, project_id: &str) -> bool {
    load_meta(dir).iter().any(|(file, m)| {
        m.source == source
            && m.project_id == project_id
            && (dir.join(file).exists() || dir.join(format!("{file}.disabled")).exists())
    })
}

async fn install_resolved(
    http: &reqwest::Client,
    dir: &Path,
    source: &str,
    r: &Resolved,
) -> Result<(), String> {
    let name = safe_filename(&r.filename)?;
    ensure_file(http, &Job { url: r.url.clone(), dest: dir.join(&name), sha1: r.sha1.clone() }).await?;
    let mut meta = load_meta(dir);
    // A newer build has another file name. Two versions of one mod side by side crash the game.
    let old: Vec<String> = meta
        .iter()
        .filter(|(file, m)| **file != name && m.source == source && m.project_id == r.project_id)
        .map(|(file, _)| file.clone())
        .collect();
    for file in old {
        remove_file(dir, &file)?;
        meta.remove(&file);
    }
    let _ = fs::remove_file(dir.join(format!("{name}.disabled")));
    meta.insert(name, Meta::of(source, r));
    save_meta(dir, &meta)
}

impl Meta {
    pub fn of(source: &str, r: &Resolved) -> Self {
        Meta { source: source.to_string(), project_id: r.project_id.clone(), name: r.name.clone(), icon: r.icon.clone() }
    }
}

/// Deletes a mod whether it is enabled or not; already gone is fine.
fn remove_file(dir: &Path, base: &str) -> Result<(), String> {
    for name in [base.to_string(), format!("{base}.disabled")] {
        match fs::remove_file(dir.join(name)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("Could not replace {base}: {e}. Close the game first."));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Installs change files and their index together: one at a time.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[derive(Serialize)]
pub struct Update {
    pub file: String,
    pub version: String,
}

/// Mods with a newer release on Modrinth, found by checksum (so it works for dropped files too).
async fn newer(
    http: &reqwest::Client,
    game_dir: &Path,
    mc: &str,
    loader: &str,
) -> Result<Vec<(InstalledMod, modrinth::Version)>, String> {
    let dir = mods_dir(game_dir);
    let installed = list(game_dir)?;
    let hashed = tokio::task::spawn_blocking(move || {
        installed
            .into_iter()
            .filter_map(|m| Some((sha1_hex(&fs::read(dir.join(&m.file)).ok()?), m)))
            .collect::<HashMap<_, _>>()
    })
    .await
    .map_err(es)?;
    if hashed.is_empty() {
        return Ok(vec![]);
    }
    let hashes: Vec<&String> = hashed.keys().collect();
    let mut latest = modrinth::latest(http, &hashes, mc, loader).await?;
    let mut out: Vec<_> = hashed
        .into_iter()
        .filter_map(|(hash, m)| {
            let v = latest.remove(&hash)?;
            let current = v.files.iter().any(|f| f.hashes.sha1.as_deref() == Some(hash.as_str()));
            (!current).then_some((m, v))
        })
        .collect();
    out.sort_by(|a, b| a.0.name.cmp(&b.0.name));
    Ok(out)
}

pub async fn check_updates(http: &reqwest::Client, game_dir: &Path, mc: &str, loader: &str) -> Result<Vec<Update>, String> {
    let found = newer(http, game_dir, mc, loader).await?;
    Ok(found.into_iter().map(|(m, v)| Update { file: m.file, version: v.version_number }).collect())
}

/// Replaces every outdated mod, keeping disabled ones disabled. Returns how many changed.
pub async fn update_all(http: &reqwest::Client, game_dir: &Path, mc: &str, loader: &str) -> Result<usize, String> {
    let _turn = TURN.lock().await;
    let dir = mods_dir(game_dir);
    let found = newer(http, game_dir, mc, loader).await?;
    let ids: Vec<&str> = found.iter().map(|(_, v)| v.project_id.as_str()).collect();
    let info = modrinth::projects(http, &ids).await?;
    let mut done = 0;
    for (old, v) in &found {
        let (name, icon) = info.get(&v.project_id).cloned().unwrap_or((old.name.clone(), None));
        let r = modrinth::resolved(v, name, icon)?;
        let new = safe_filename(&r.filename)?;
        install_resolved(http, &dir, "modrinth", &r).await?;
        // Files that were dropped in by hand are not in the index.
        if base_name(&old.file) != new {
            remove_file(&dir, base_name(&old.file))?;
        }
        if !old.enabled {
            set_enabled(game_dir, &new, false)?;
        }
        done += 1;
    }
    Ok(done)
}

/// Installs a mod plus its required dependencies (from the same source). Returns installed names.
pub async fn install(
    http: &reqwest::Client,
    game_dir: &Path,
    source: &str,
    id: &str,
    mc: &str,
    loader: &str,
    key: Option<&str>,
) -> Result<Vec<String>, String> {
    let _turn = TURN.lock().await;
    let dir = mods_dir(game_dir);
    fs::create_dir_all(&dir).map_err(es)?;
    let mut queue = vec![id.to_string()];
    let mut seen = HashSet::new();
    let mut plan: Vec<Resolved> = Vec::new();
    while let Some(pid) = queue.pop() {
        if !seen.insert(pid.clone()) {
            continue;
        }
        if seen.len() > 25 {
            return Err("This mod pulls in too many dependencies".into());
        }
        if pid != id && is_installed(&dir, source, &pid) {
            continue;
        }
        let r = resolve(http, source, key, &pid, mc, loader).await?;
        queue.extend(r.deps.iter().cloned());
        plan.push(r);
    }
    let mut names = Vec::new();
    for r in plan.iter().rev() {
        install_resolved(http, &dir, source, r).await?;
        names.push(r.name.clone());
    }
    Ok(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unsafe_file_names() {
        assert!(safe_filename("sodium-0.6.jar").is_ok());
        assert!(safe_filename("../evil.jar").is_err());
        assert!(safe_filename("a/b.jar").is_err());
        assert!(safe_filename("a\\b.jar").is_err());
        assert!(safe_filename("tool.exe").is_err());
        assert!(safe_filename("").is_err());
    }

    #[test]
    fn removing_an_old_version_finds_disabled_files() {
        let dir = std::env::temp_dir().join(format!("resurgence-mods-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a.jar.disabled"), b"x").unwrap();
        remove_file(&dir, "a.jar").unwrap();
        assert!(!dir.join("a.jar.disabled").exists());
        assert!(remove_file(&dir, "a.jar").is_ok());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn disabled_suffix_roundtrip() {
        assert_eq!(base_name("x.jar.disabled"), "x.jar");
        assert_eq!(base_name("x.jar"), "x.jar");
    }
}
