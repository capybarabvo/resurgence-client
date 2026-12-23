//! Modrinth modpacks (.mrpack): a zip with a list of files to download plus files to copy over.

use crate::instance::{self, InstanceConfig};
use crate::instances;
use crate::minecraft::download::{download_all, ensure_file, Job};
use crate::mods::{modrinth, save_meta, Meta};
use crate::paths::Dirs;
use crate::settings;
use serde::Deserialize;
use std::collections::HashMap;
use std::fs;
use std::io::Read;
use std::path::{Component, Path, PathBuf};

const INDEX: &str = "modrinth.index.json";
/// The only places the format lets a pack download from.
const HOSTS: [&str; 4] = ["cdn.modrinth.com", "github.com", "raw.githubusercontent.com", "gitlab.com"];

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Deserialize)]
struct Index {
    name: String,
    files: Vec<PackFile>,
    dependencies: HashMap<String, String>,
}
#[derive(Deserialize)]
struct PackFile {
    path: String,
    hashes: Hashes,
    #[serde(default)]
    env: Option<Env>,
    downloads: Vec<String>,
}
#[derive(Deserialize)]
struct Hashes {
    sha1: String,
}
#[derive(Deserialize)]
struct Env {
    client: String,
}

/// A path inside the instance, or None if it tries to point anywhere else.
fn inside(path: &str) -> Option<PathBuf> {
    let p = Path::new(path);
    let ok = !path.is_empty()
        && !path.contains(['\\', ':'])
        && p.components().all(|c| matches!(c, Component::Normal(_)));
    ok.then(|| p.to_path_buf())
}

fn allowed(url: &str) -> bool {
    reqwest::Url::parse(url).map_or(false, |u| u.scheme() == "https" && u.host_str().map_or(false, |h| HOSTS.contains(&h)))
}

/// ".../data/<project>/versions/..." on Modrinth's own CDN.
fn project_of(url: &str) -> Option<&str> {
    url.strip_prefix("https://cdn.modrinth.com/data/")?.split('/').next()
}

fn config(index: &Index, defaults: instance::InstanceSettings) -> Result<InstanceConfig, String> {
    let game_version = index.dependencies.get("minecraft").cloned().unwrap_or_default();
    if !instances::valid_version(&game_version) {
        return Err("This modpack does not say which Minecraft version it needs.".to_string());
    }
    if let Some(other) = ["forge", "neoforge", "quilt-loader"].iter().find(|l| index.dependencies.contains_key(**l)) {
        return Err(format!("This modpack needs {other}. Only Fabric modpacks work for now."));
    }
    let loader_version = index.dependencies.get("fabric-loader").cloned();
    if loader_version.as_deref().map_or(false, |v| !instances::valid_version(v)) {
        return Err("This modpack asks for an invalid Fabric version.".to_string());
    }
    let short: String = index.name.trim().chars().take(40).collect();
    Ok(InstanceConfig {
        name: instances::clean_name(&short).unwrap_or_else(|_| "Modpack".to_string()),
        loader: if loader_version.is_some() { "fabric" } else { "vanilla" }.to_string(),
        loader_version,
        game_version,
        settings: Some(defaults),
        ..Default::default()
    })
}

/// Is this zip a Modrinth pack (rather than a Resurgence export)?
pub fn is_pack(path: &Path) -> bool {
    fs::File::open(path)
        .ok()
        .and_then(|f| zip::ZipArchive::new(f).ok())
        .map_or(false, |z| z.index_for_name(INDEX).is_some())
}

fn read_index(pack: &Path) -> Result<Index, String> {
    let mut zip = zip::ZipArchive::new(fs::File::open(pack).map_err(es)?).map_err(es)?;
    if zip.len() > 100_000 {
        return Err("That archive is too large.".to_string());
    }
    let mut text = String::new();
    zip.by_name(INDEX)
        .map_err(|_| "That file is not a Modrinth modpack.".to_string())?
        .take(20_000_000)
        .read_to_string(&mut text)
        .map_err(es)?;
    serde_json::from_str(&text).map_err(es)
}

/// `overrides` is copied first, then `client-overrides` on top of it.
fn extract_overrides(pack: &Path, dir: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(fs::File::open(pack).map_err(es)?).map_err(es)?;
    for prefix in ["overrides/", "client-overrides/"] {
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(es)?;
            if entry.is_dir() {
                continue;
            }
            let name = entry.name().replace('\\', "/");
            let Some(rel) = name.strip_prefix(prefix).and_then(inside) else {
                continue;
            };
            let target = dir.join(rel);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent).map_err(es)?;
            }
            std::io::copy(&mut entry, &mut fs::File::create(&target).map_err(es)?).map_err(es)?;
        }
    }
    Ok(())
}

type Progress = dyn Fn(&str, usize, usize) + Send + Sync;

async fn fill(http: &reqwest::Client, pack: &Path, index: &Index, dir: &Path, on: &Progress) -> Result<(), String> {
    let mut jobs = Vec::new();
    let mut tracked: Vec<(String, String)> = Vec::new();
    for f in &index.files {
        if f.env.as_ref().map_or(false, |e| e.client == "unsupported") {
            continue;
        }
        let rel = inside(&f.path).ok_or_else(|| format!("This modpack has an unsafe path: {}", f.path))?;
        let url = f
            .downloads
            .iter()
            .find(|u| allowed(u))
            .ok_or_else(|| format!("This modpack downloads {} from a site that is not allowed.", f.path))?;
        if let (Some(file), Some(project)) = (f.path.strip_prefix("mods/"), project_of(url)) {
            tracked.push((file.to_string(), project.to_string()));
        }
        jobs.push(Job { url: url.clone(), dest: dir.join(rel), sha1: Some(f.hashes.sha1.clone()) });
    }
    download_all(http, jobs, &|done, total| on("Downloading modpack", done, total)).await?;

    on("Copying modpack files", 1, 1);
    let (from, to) = (pack.to_path_buf(), dir.to_path_buf());
    tokio::task::spawn_blocking(move || extract_overrides(&from, &to)).await.map_err(es)??;

    // Names and icons for the mod list. Only cosmetic, so failing here is fine.
    let ids: Vec<&str> = tracked.iter().map(|(_, p)| p.as_str()).collect();
    let info = modrinth::projects(http, &ids).await.unwrap_or_default();
    let meta: HashMap<String, Meta> = tracked
        .into_iter()
        .map(|(file, project_id)| {
            let (name, icon) = info
                .get(&project_id)
                .cloned()
                .unwrap_or_else(|| (file.trim_end_matches(".jar").to_string(), None));
            (file, Meta { source: "modrinth".to_string(), project_id, name, icon })
        })
        .collect();
    if !meta.is_empty() {
        save_meta(&dir.join("mods"), &meta)?;
    }
    Ok(())
}

/// Builds a new instance from a pack file. Nothing shows up in the library until it is complete.
pub async fn import(
    http: &reqwest::Client,
    dirs: &Dirs,
    pack: &Path,
    icon: Option<String>,
    on: &Progress,
) -> Result<String, String> {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _turn = TURN.lock().await;
    let index = read_index(pack)?;
    let mut cfg = config(&index, settings::load(&dirs.root).defaults)?;
    cfg.icon = icon;
    instances::ensure_default(dirs)?;

    let work = dirs.root.join("tmp").join("modpack");
    let _ = fs::remove_dir_all(&work);
    fs::create_dir_all(&work).map_err(es)?;
    let built = match fill(http, pack, &index, &work, on).await {
        Ok(()) => instance::save(&work, &cfg),
        Err(e) => Err(e),
    };
    let id = instances::unique_id(dirs, &instances::slug(&cfg.name));
    let moved = built.and_then(|_| fs::rename(&work, dirs.instance(&id)).map_err(es));
    if moved.is_err() {
        let _ = fs::remove_dir_all(&work);
    }
    moved.map(|_| id)
}

/// Downloads the newest Fabric build of a Modrinth modpack and imports it.
pub async fn install(http: &reqwest::Client, dirs: &Dirs, project: &str, on: &Progress) -> Result<String, String> {
    on("Fetching modpack", 0, 1);
    let r = modrinth::resolve(http, project, None, Some("fabric")).await?;
    if !r.filename.ends_with(".mrpack") || !allowed(&r.url) {
        return Err("This project has no modpack file.".to_string());
    }
    let file = dirs.root.join("tmp").join(format!("{}.mrpack", instances::slug(project)));
    ensure_file(http, &Job { url: r.url, dest: file.clone(), sha1: r.sha1 }).await?;
    let result = import(http, dirs, &file, r.icon, on).await;
    let _ = fs::remove_file(&file);
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_stay_inside_the_instance() {
        assert!(inside("mods/sodium.jar").is_some());
        for bad in ["", "../x.jar", "mods/../../x", "/etc/x", "C:/x", "mods\\..\\x"] {
            assert!(inside(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn only_known_hosts_over_https() {
        assert!(allowed("https://cdn.modrinth.com/data/a/versions/b/c.jar"));
        assert!(!allowed("http://cdn.modrinth.com/x.jar"));
        assert!(!allowed("https://cdn.modrinth.com.evil.example/x.jar"));
        assert!(!allowed("https://user@evil.example/cdn.modrinth.com"));
    }

    #[test]
    fn reads_versions_and_refuses_other_loaders() {
        let index = |deps: &str| -> Index {
            serde_json::from_str(&format!(r#"{{"name":"Pack","files":[],"dependencies":{deps}}}"#)).unwrap()
        };
        let c = config(&index(r#"{"minecraft":"1.20.1","fabric-loader":"0.16.0"}"#), Default::default()).unwrap();
        assert_eq!((c.loader.as_str(), c.game_version.as_str()), ("fabric", "1.20.1"));
        assert_eq!(c.loader_version.as_deref(), Some("0.16.0"));
        assert!(config(&index(r#"{"minecraft":"1.20.1","neoforge":"1"}"#), Default::default()).is_err());
        assert!(config(&index(r#"{"minecraft":"../x"}"#), Default::default()).is_err());
    }
}
