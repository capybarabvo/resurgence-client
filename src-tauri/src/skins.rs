//! A local skin library: PNG files you collect, preview, and (when signed in) apply.

use crate::minecraft::download::{fetch, sha1_hex};
use crate::paths::Dirs;
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[derive(Serialize, Deserialize, Clone)]
struct Entry {
    id: String,
    name: String,
    variant: String,
    file: String,
}

#[derive(Serialize, Deserialize, Default)]
struct Index {
    #[serde(default)]
    skins: Vec<Entry>,
    #[serde(default)]
    selected: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SkinView {
    pub id: String,
    pub name: String,
    pub variant: String,
    pub data_url: String,
}

#[derive(Serialize)]
pub struct SkinList {
    pub skins: Vec<SkinView>,
    pub selected: Option<String>,
}

fn dir() -> Result<PathBuf, String> {
    Ok(Dirs::new()?.root.join("skins"))
}

fn load() -> Index {
    dir()
        .ok()
        .and_then(|d| fs::read_to_string(d.join("index.json")).ok())
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save(idx: &Index) -> Result<(), String> {
    let d = dir()?;
    fs::create_dir_all(&d).map_err(es)?;
    fs::write(d.join("index.json"), serde_json::to_string_pretty(idx).map_err(es)?).map_err(es)
}

fn validate_png(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() < 33 || bytes.len() > 1_000_000 || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("That is not a valid PNG skin.".to_string());
    }
    let w = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let h = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if w == 64 && (h == 64 || h == 32) {
        Ok(())
    } else {
        Err("Skins must be 64x64 (or 64x32) pixels.".to_string())
    }
}

fn clean_name(name: &str) -> String {
    let n: String = name.chars().filter(|c| !c.is_control()).take(32).collect();
    let n = n.trim().to_string();
    if n.is_empty() { "Skin".to_string() } else { n }
}

fn add_bytes(name: &str, bytes: &[u8], variant: &str) -> Result<(), String> {
    validate_png(bytes)?;
    let id: String = sha1_hex(bytes).chars().take(12).collect();
    let mut idx = load();
    if idx.skins.iter().any(|s| s.id == id) {
        return Err("You already have this skin.".to_string());
    }
    let d = dir()?;
    fs::create_dir_all(&d).map_err(es)?;
    let file = format!("{id}.png");
    fs::write(d.join(&file), bytes).map_err(es)?;
    let variant = if variant == "slim" { "slim" } else { "classic" };
    idx.skins.push(Entry { id: id.clone(), name: clean_name(name), variant: variant.to_string(), file });
    if idx.selected.is_none() {
        idx.selected = Some(id);
    }
    save(&idx)
}

pub fn list() -> Result<SkinList, String> {
    let idx = load();
    let d = dir()?;
    let mut skins = Vec::new();
    for e in &idx.skins {
        if let Ok(bytes) = fs::read(d.join(&e.file)) {
            skins.push(SkinView {
                id: e.id.clone(),
                name: e.name.clone(),
                variant: e.variant.clone(),
                data_url: format!("data:image/png;base64,{}", B64.encode(bytes)),
            });
        }
    }
    Ok(SkinList { skins, selected: idx.selected })
}

pub fn add_data(name: &str, data_base64: &str) -> Result<(), String> {
    let bytes = B64.decode(data_base64).map_err(es)?;
    add_bytes(name, &bytes, "classic")
}

pub fn add_path(path: &Path) -> Result<(), String> {
    let name = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let bytes = fs::read(path).map_err(es)?;
    add_bytes(&name, &bytes, "classic")
}

pub async fn add_username(http: &reqwest::Client, name: &str) -> Result<(), String> {
    let name = name.trim();
    if name.len() < 3 || name.len() > 16 || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err("That is not a valid Minecraft username.".to_string());
    }
    let resp = http
        .get(format!("https://api.mojang.com/users/profiles/minecraft/{name}"))
        .send().await.map_err(es)?;
    if resp.status().as_u16() == 404 || resp.status().as_u16() == 204 {
        return Err("No player with that name.".to_string());
    }
    let prof: Value = resp.error_for_status().map_err(es)?.json().await.map_err(es)?;
    let id = prof["id"].as_str().ok_or("Player not found")?.to_string();
    let display = prof["name"].as_str().unwrap_or(name).to_string();
    let (bytes, variant) = current_skin(http, &id).await?;
    add_bytes(&display, &bytes, variant)
}

/// The skin a player wears right now, and its arm model.
async fn current_skin(http: &reqwest::Client, id: &str) -> Result<(Vec<u8>, &'static str), String> {
    let session: Value = http
        .get(format!("https://sessionserver.mojang.com/session/minecraft/profile/{id}"))
        .send().await.map_err(es)?
        .error_for_status().map_err(|_| "Mojang is rate-limiting skin lookups. Try again in a minute.".to_string())?
        .json().await.map_err(es)?;
    let encoded = session["properties"][0]["value"].as_str().ok_or("This player has no skin data")?;
    let tex: Value = serde_json::from_slice(&B64.decode(encoded).map_err(es)?).map_err(es)?;
    let skin = &tex["textures"]["SKIN"];
    // Mojang still hands out http links; the same file is served over https.
    let url = skin["url"].as_str().ok_or("This player uses the default skin")?.replacen("http://", "https://", 1);
    if !url.starts_with("https://textures.minecraft.net/") {
        return Err("Unexpected skin location.".to_string());
    }
    let variant = if skin["metadata"]["model"].as_str() == Some("slim") { "slim" } else { "classic" };
    Ok((fetch(http, &url).await?, variant))
}

fn head_file(uuid: &str) -> Result<PathBuf, String> {
    if uuid.is_empty() || !uuid.chars().all(|c| c.is_ascii_hexdigit() || c == '-') {
        return Err("Unknown account".to_string());
    }
    Ok(Dirs::new()?.root.join("heads").join(format!("{uuid}.png")))
}

/// Skin of a signed-in account, for its avatar. Kept on disk for a day.
pub async fn account_skin(http: &reqwest::Client, uuid: &str) -> Result<String, String> {
    let file = head_file(uuid)?;
    let fresh = fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map_or(false, |age| age.as_secs() < 86_400);
    let bytes = if fresh {
        fs::read(&file).map_err(es)?
    } else {
        match current_skin(http, uuid).await {
            Ok((bytes, _)) => {
                validate_png(&bytes)?;
                if let Some(d) = file.parent() {
                    fs::create_dir_all(d).map_err(es)?;
                }
                fs::write(&file, &bytes).map_err(es)?;
                bytes
            }
            Err(e) => fs::read(&file).map_err(|_| e)?,
        }
    };
    Ok(format!("data:image/png;base64,{}", B64.encode(bytes)))
}

pub fn select(id: &str) -> Result<(), String> {
    let mut idx = load();
    if !idx.skins.iter().any(|s| s.id == id) {
        return Err("Skin not found".to_string());
    }
    idx.selected = Some(id.to_string());
    save(&idx)
}

pub fn set_variant(id: &str, variant: &str) -> Result<(), String> {
    let mut idx = load();
    let v = if variant == "slim" { "slim" } else { "classic" };
    match idx.skins.iter_mut().find(|s| s.id == id) {
        Some(s) => s.variant = v.to_string(),
        None => return Err("Skin not found".to_string()),
    }
    save(&idx)
}

pub fn remove(id: &str) -> Result<(), String> {
    let mut idx = load();
    if let Some(e) = idx.skins.iter().find(|s| s.id == id) {
        let _ = fs::remove_file(dir()?.join(&e.file));
    }
    idx.skins.retain(|s| s.id != id);
    if idx.selected.as_deref() == Some(id) {
        idx.selected = idx.skins.first().map(|s| s.id.clone());
    }
    save(&idx)
}

pub async fn apply(http: &reqwest::Client, id: &str) -> Result<(), String> {
    let idx = load();
    let e = idx.skins.iter().find(|s| s.id == id).ok_or("Skin not found")?;
    let bytes = fs::read(dir()?.join(&e.file)).map_err(es)?;
    let session = crate::auth::session(http, None)
        .await?
        .ok_or("Sign in first to change your skin.")?;
    let part = reqwest::multipart::Part::bytes(bytes)
        .file_name("skin.png")
        .mime_str("image/png")
        .map_err(es)?;
    let form = reqwest::multipart::Form::new().text("variant", e.variant.clone()).part("file", part);
    let resp = http
        .post("https://api.minecraftservices.com/minecraft/profile/skins")
        .bearer_auth(&session.access_token)
        .multipart(form)
        .send().await.map_err(es)?;
    if resp.status().is_success() {
        let _ = fs::remove_file(head_file(&session.uuid)?);
        Ok(())
    } else {
        Err(format!("Mojang rejected the skin ({}).", resp.status()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png_header(w: u32, h: u32) -> Vec<u8> {
        let mut b = b"\x89PNG\r\n\x1a\n".to_vec();
        b.extend_from_slice(&[0, 0, 0, 13]);
        b.extend_from_slice(b"IHDR");
        b.extend_from_slice(&w.to_be_bytes());
        b.extend_from_slice(&h.to_be_bytes());
        b.extend_from_slice(&[0u8; 20]);
        b
    }

    #[test]
    fn validates_skin_dimensions() {
        assert!(validate_png(&png_header(64, 64)).is_ok());
        assert!(validate_png(&png_header(64, 32)).is_ok());
        assert!(validate_png(&png_header(128, 128)).is_err());
        assert!(validate_png(b"not a png at all, definitely not a png file").is_err());
    }
}
