//! Resurgence Client, the in-game part. Its jars stay out of the instance's mods folder: Fabric is
//! told where they are at launch, so they are always there, up to date, and never in the mod list.

use crate::minecraft::download::{already_ok, ensure_file, fetch, Job};
use crate::mods::{modrinth, safe_filename};
use crate::paths::Dirs;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};

const RELEASES: &str = "https://api.github.com/repos/capybarabvo/resurgence-mod/releases?per_page=100";
const DOWNLOADS: &str = "https://github.com/capybarabvo/resurgence-mod/releases/download/";
/// Release files are named `resurgence-client-<version>+<minecraft>.jar`: that is how versions are found.
const PREFIX: &str = "resurgence-client-";
const MOD_ID: &str = "resurgence-client";
const FABRIC_API: &str = "fabric-api";

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Deserialize)]
struct Release {
    assets: Vec<Asset>,
}
#[derive(Deserialize, Clone)]
struct Asset {
    name: String,
    size: u64,
    browser_download_url: String,
}

/// The Minecraft version a release file is for.
fn game_version(file: &str) -> Option<&str> {
    let (_, mc) = file.strip_prefix(PREFIX)?.strip_suffix(".jar")?.rsplit_once('+')?;
    (crate::instances::valid_version(mc) && safe_filename(file).is_ok()).then_some(mc)
}

/// (Minecraft version, file) of everything published, newest release first.
fn parse(bytes: &[u8]) -> Result<Vec<(String, Asset)>, String> {
    let releases: Vec<Release> = serde_json::from_slice(bytes).map_err(es)?;
    Ok(releases
        .into_iter()
        .flat_map(|r| r.assets)
        .filter(|a| a.browser_download_url.starts_with(DOWNLOADS))
        .filter_map(|a| Some((game_version(&a.name)?.to_string(), a)))
        .collect())
}

/// GitHub allows few anonymous requests per hour: launches can live with a list this old, in seconds.
const HOUR: u64 = 3600;

async fn published(http: &reqwest::Client, dirs: &Dirs, max_age: u64) -> Result<Vec<(String, Asset)>, String> {
    let file = dirs.client().join("releases.json");
    let fresh = fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map_or(false, |age| age.as_secs() < max_age);
    let saved = || fs::read(&file).ok().and_then(|b| parse(&b).ok()).filter(|l| !l.is_empty());
    if let (true, Some(list)) = (fresh, saved()) {
        return Ok(list);
    }
    match fetch(http, RELEASES).await {
        Ok(bytes) => {
            let list = parse(&bytes)?;
            fs::create_dir_all(dirs.client()).map_err(es)?;
            let _ = fs::write(&file, &bytes);
            Ok(list)
        }
        Err(e) => saved().ok_or(e),
    }
}

/// Minecraft versions Resurgence Client is out for, newest first.
pub async fn versions(http: &reqwest::Client, dirs: &Dirs) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = published(http, dirs, HOUR).await?.into_iter().map(|(mc, _)| mc).collect();
    out.sort_by_key(|v| std::cmp::Reverse(v.split('.').map(|n| n.parse().unwrap_or(0)).collect::<Vec<u32>>()));
    out.dedup();
    Ok(out)
}

/// Downloads the newest jar for this version, unless it is already here.
async fn client_jar(http: &reqwest::Client, dirs: &Dirs, dir: &Path, mc: &str) -> Result<PathBuf, String> {
    let (_, asset) = published(http, dirs, HOUR)
        .await?
        .into_iter()
        .find(|(v, _)| v == mc)
        .ok_or_else(|| format!("Resurgence Client is not out for Minecraft {mc} yet."))?;
    let job = Job { url: asset.browser_download_url, dest: dir.join(&asset.name), sha1: None };
    if !already_ok(&job, Some(asset.size)) {
        // Without a checksum ensure_file would keep a file that is merely there.
        let _ = fs::remove_file(&job.dest);
        ensure_file(http, &job).await?;
    }
    Ok(job.dest)
}

async fn api_jar(http: &reqwest::Client, dir: &Path, mc: &str) -> Result<PathBuf, String> {
    let r = modrinth::resolve(http, FABRIC_API, Some(mc), Some("fabric")).await?;
    let dest = dir.join(safe_filename(&r.filename)?);
    ensure_file(http, &Job { url: r.url, dest: dest.clone(), sha1: r.sha1 }).await?;
    Ok(dest)
}

fn jars_named(dir: &Path, prefix: &str) -> Vec<PathBuf> {
    fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .filter(|e| {
                    let n = e.file_name().to_string_lossy().into_owned();
                    n.starts_with(prefix) && n.ends_with(".jar")
                })
                .map(|e| e.path())
                .collect()
        })
        .unwrap_or_default()
}

/// Deletes older builds, or falls back to the last one when the new one can't be had.
fn settle(dir: &Path, prefix: &str, got: Result<PathBuf, String>) -> Result<PathBuf, String> {
    let here = jars_named(dir, prefix);
    match got {
        Ok(new) => {
            // A game that is still running may hold the old one: then it goes next time.
            here.iter().filter(|p| **p != new).for_each(|p| drop(fs::remove_file(p)));
            Ok(new)
        }
        Err(e) => newest(here).ok_or(e),
    }
}

fn newest(files: Vec<PathBuf>) -> Option<PathBuf> {
    files.into_iter().max_by_key(|p| fs::metadata(p).and_then(|m| m.modified()).ok())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ClientStatus {
    minecraft: String,
    installed: Option<String>,
    latest: Option<String>,
    outdated: bool,
}

/// "resurgence-client-1.0.0+1.21.11.jar" -> "1.0.0"
fn mod_version(file: &str) -> String {
    file.trim_start_matches(PREFIX).split('+').next().unwrap_or(file).to_string()
}

fn compare(dir: &Path, mc: &str, list: &[(String, Asset)]) -> ClientStatus {
    let latest = list.iter().find(|(v, _)| v == mc).map(|(_, a)| a);
    let here = newest(jars_named(dir, PREFIX)).and_then(|p| Some(p.file_name()?.to_string_lossy().into_owned()));
    // The same name with another size is a file that was published again.
    let same = latest.map_or(true, |a| fs::metadata(dir.join(&a.name)).map_or(false, |m| m.len() == a.size));
    ClientStatus {
        minecraft: mc.to_string(),
        outdated: here.is_some() && !same,
        installed: here.as_deref().map(mod_version),
        latest: latest.map(|a| mod_version(&a.name)),
    }
}

/// For every Minecraft version that a Resurgence Client instance uses. Always asks GitHub.
pub async fn status(http: &reqwest::Client, dirs: &Dirs) -> Result<Vec<ClientStatus>, String> {
    let mut used: Vec<String> =
        crate::instances::list(dirs)?.into_iter().filter(|i| i.loader == "resurgence").map(|i| i.game_version).collect();
    used.sort();
    used.dedup();
    if used.is_empty() {
        return Ok(vec![]);
    }
    let list = published(http, dirs, 0).await?;
    Ok(used.iter().map(|mc| compare(&dirs.client().join(mc), mc, &list)).collect())
}

/// Two downloads of the same file would write over each other.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Downloads the newest jar wherever an older one is in use.
pub async fn update(http: &reqwest::Client, dirs: &Dirs) -> Result<(), String> {
    let _turn = TURN.lock().await;
    for s in status(http, dirs).await?.into_iter().filter(|s| s.outdated) {
        let dir = dirs.client().join(&s.minecraft);
        let new = client_jar(http, dirs, &dir, &s.minecraft).await?;
        settle(&dir, PREFIX, Ok(new))?;
    }
    Ok(())
}

/// Ids of the mods that are switched on in this instance.
fn enabled_ids(game_dir: &Path) -> Vec<String> {
    #[derive(Deserialize)]
    struct Info {
        id: String,
    }
    let id = |jar: &Path| -> Option<String> {
        let mut zip = zip::ZipArchive::new(fs::File::open(jar).ok()?).ok()?;
        let mut text = String::new();
        zip.by_name("fabric.mod.json").ok()?.take(1_000_000).read_to_string(&mut text).ok()?;
        serde_json::from_str::<Info>(&text).ok().map(|i| i.id)
    };
    jars_named(&crate::mods::mods_dir(game_dir), "").iter().filter_map(|j| id(j)).collect()
}

/// The jars to add at launch. One the player installed themselves wins: twice the same mod can stop the game.
pub async fn jars(http: &reqwest::Client, dirs: &Dirs, mc: &str, game_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let _turn = TURN.lock().await;
    let dir = dirs.client().join(mc);
    let own = enabled_ids(game_dir);
    let mut out = Vec::new();
    if !own.iter().any(|i| i == MOD_ID) {
        out.push(settle(&dir, PREFIX, client_jar(http, dirs, &dir, mc).await)?);
    }
    if !own.iter().any(|i| i == FABRIC_API) {
        out.push(settle(&dir, FABRIC_API, api_jar(http, &dir, mc).await)?);
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_game_version_in_release_files() {
        assert_eq!(game_version("resurgence-client-1.0.0+1.21.11.jar"), Some("1.21.11"));
        for bad in [
            "resurgence-client-1.0.0.jar",
            "resurgence-client-1.0.0+1.21.11-sources.jar.txt",
            "other-1.0.0+1.21.11.jar",
            "resurgence-client-1.0.0+../x.jar",
            "resurgence-client-../1+1.21.11.jar",
        ] {
            assert_eq!(game_version(bad), None, "{bad}");
        }
    }

    #[test]
    fn only_takes_files_of_the_mod_repository() {
        let json = format!(
            r#"[{{"assets":[{{"name":"resurgence-client-2+1.21.11.jar","size":1,"browser_download_url":"{DOWNLOADS}v2/a.jar"}},
                {{"name":"resurgence-client-2+1.21.8.jar","size":1,"browser_download_url":"https://evil.example/a.jar"}}]}}]"#
        );
        let list = parse(json.as_bytes()).unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].0, "1.21.11");
    }

    #[test]
    fn knows_when_an_installed_jar_is_old() {
        let dir = std::env::temp_dir().join(format!("resurgence-status-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let asset = |name: &str| ("1.21.11".to_string(), Asset { name: name.into(), size: 1, browser_download_url: String::new() });
        let list = [asset("resurgence-client-2.0+1.21.11.jar"), asset("resurgence-client-1.0+1.21.11.jar")];
        assert!(!compare(&dir, "1.21.11", &list).outdated, "nothing here yet is not an update");
        fs::write(dir.join("resurgence-client-1.0+1.21.11.jar"), b"x").unwrap();
        let s = compare(&dir, "1.21.11", &list);
        assert_eq!((s.outdated, s.installed.as_deref(), s.latest.as_deref()), (true, Some("1.0"), Some("2.0")));
        assert!(!compare(&dir, "1.21.11", &list[1..]).outdated);
        assert!(!compare(&dir, "1.21.11", &[]).outdated);
        fs::write(dir.join("resurgence-client-1.0+1.21.11.jar"), b"other size").unwrap();
        assert!(compare(&dir, "1.21.11", &list[1..]).outdated);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_the_newest_jar_and_survives_a_failed_download() {
        let dir = std::env::temp_dir().join(format!("resurgence-client-test-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let (old, new) = (dir.join("resurgence-client-1+1.21.11.jar"), dir.join("resurgence-client-2+1.21.11.jar"));
        fs::write(&old, b"x").unwrap();
        assert_eq!(settle(&dir, PREFIX, Err("offline".into())).unwrap(), old);
        assert!(settle(&dir, FABRIC_API, Err("offline".into())).is_err());
        fs::write(&new, b"x").unwrap();
        assert_eq!(settle(&dir, PREFIX, Ok(new.clone())).unwrap(), new);
        assert!(!old.exists() && new.exists());
        let _ = fs::remove_dir_all(&dir);
    }
}
