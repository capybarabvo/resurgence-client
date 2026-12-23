//! Resource packs: .zip files in the instance's resourcepacks folder.

use crate::minecraft::download::{ensure_file, fetch, Job};
use crate::mods::{load_meta, modrinth, curseforge, save_meta, InstalledMod, Meta, Resolved};
use std::fs;
use std::path::{Path, PathBuf};

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

pub fn packs_dir(game_dir: &Path) -> PathBuf {
    game_dir.join("resourcepacks")
}

fn safe_zip_name(name: &str) -> Result<String, String> {
    let ok = !name.is_empty()
        && !name.contains('/')
        && !name.contains('\\')
        && !name.contains("..")
        && !name.chars().any(|c| c.is_control())
        && name.to_lowercase().ends_with(".zip");
    if ok {
        Ok(name.to_string())
    } else {
        Err(format!("Not a valid resource pack file name: {name}"))
    }
}

pub fn list(game_dir: &Path) -> Result<Vec<InstalledMod>, String> {
    let dir = packs_dir(game_dir);
    if !dir.exists() {
        return Ok(vec![]);
    }
    let meta = load_meta(&dir);
    let mut out = Vec::new();
    for entry in fs::read_dir(&dir).map_err(es)? {
        let file = entry.map_err(es)?.file_name().to_string_lossy().into_owned();
        if !file.to_lowercase().ends_with(".zip") {
            continue;
        }
        let m = meta.get(&file);
        out.push(InstalledMod {
            enabled: true,
            name: m
                .map(|m| m.name.clone())
                .unwrap_or_else(|| file[..file.len() - 4].to_string()),
            source: m.map(|m| m.source.clone()),
            project_id: m.map(|m| m.project_id.clone()),
            icon: m.and_then(|m| m.icon.clone()),
            file,
        });
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    Ok(out)
}

pub fn remove(game_dir: &Path, file: &str) -> Result<(), String> {
    let file = safe_zip_name(file)?;
    let dir = packs_dir(game_dir);
    fs::remove_file(dir.join(&file)).map_err(es)?;
    let mut meta = load_meta(&dir);
    if meta.remove(&file).is_some() {
        save_meta(&dir, &meta)?;
    }
    Ok(())
}

pub fn add_local(game_dir: &Path, src: &Path) -> Result<String, String> {
    let name = src
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .ok_or_else(|| "Invalid file".to_string())?;
    let name = safe_zip_name(&name)?;
    let dir = packs_dir(game_dir);
    fs::create_dir_all(&dir).map_err(es)?;
    fs::copy(src, dir.join(&name)).map_err(es)?;
    Ok(name)
}

pub async fn install_from_url(http: &reqwest::Client, game_dir: &Path, url: &str) -> Result<String, String> {
    if !url.starts_with("https://") {
        return Err("Only https links are allowed".to_string());
    }
    let path = url.split(|c| c == '?' || c == '#').next().unwrap_or(url);
    let name = path.rsplit('/').next().unwrap_or("");
    let name = safe_zip_name(name).map_err(|_| "The link must point directly to a .zip file".to_string())?;
    let bytes = fetch(http, url).await?;
    if !bytes.starts_with(b"PK") {
        return Err("That file is not a valid resource pack (.zip)".to_string());
    }
    let dir = packs_dir(game_dir);
    fs::create_dir_all(&dir).map_err(es)?;
    fs::write(dir.join(&name), &bytes).map_err(es)?;
    Ok(name)
}

pub async fn install(
    http: &reqwest::Client,
    game_dir: &Path,
    source: &str,
    id: &str,
    mc: &str,
    key: Option<&str>,
) -> Result<String, String> {
    let r: Resolved = match source {
        "modrinth" => modrinth::resolve(http, id, Some(mc), None).await?,
        "curseforge" => {
            let key = key.ok_or("Add your CurseForge API key first")?;
            curseforge::resolve_pack(http, key, id, mc).await?
        }
        _ => return Err(format!("Unknown source: {source}")),
    };
    let name = safe_zip_name(&r.filename)?;
    let dir = packs_dir(game_dir);
    fs::create_dir_all(&dir).map_err(es)?;
    ensure_file(http, &Job { url: r.url.clone(), dest: dir.join(&name), sha1: r.sha1.clone() }).await?;
    let mut meta = load_meta(&dir);
    meta.insert(
        name,
        Meta::of(source, &r),
    );
    save_meta(&dir, &meta)?;
    Ok(r.name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_zip_names_are_accepted() {
        assert!(safe_zip_name("Faithful.zip").is_ok());
        assert!(safe_zip_name("Faithful.ZIP").is_ok());
        assert!(safe_zip_name("../x.zip").is_err());
        assert!(safe_zip_name("mod.jar").is_err());
    }
}
