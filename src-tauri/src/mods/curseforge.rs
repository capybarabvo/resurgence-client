use super::{ModHit, Resolved};
use serde::de::DeserializeOwned;
use serde::Deserialize;

const BASE: &str = "https://api.curseforge.com/v1";
const MINECRAFT_GAME_ID: &str = "432";
const MODS_CLASS_ID: &str = "6";

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn loader_type(loader: &str) -> &'static str {
    match loader {
        "forge" => "1",
        "quilt" => "5",
        "neoforge" => "6",
        _ => "4", // fabric
    }
}

#[derive(Deserialize)]
struct Wrap<T> {
    data: T,
}

async fn get<T: DeserializeOwned>(
    http: &reqwest::Client,
    key: &str,
    path: &str,
    query: &[(&str, &str)],
) -> Result<T, String> {
    http.get(format!("{BASE}{path}"))
        .header("x-api-key", key)
        .query(query)
        .send().await.map_err(es)?
        .error_for_status().map_err(|e| format!("CurseForge rejected the request ({e}). Check your API key."))?
        .json().await.map_err(es)
}

#[derive(Deserialize)]
struct Author {
    name: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Links {
    website_url: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Logo {
    thumbnail_url: String,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfMod {
    id: u64,
    name: String,
    summary: String,
    #[serde(default)]
    authors: Vec<Author>,
    logo: Option<Logo>,
    #[serde(default)]
    links: Option<Links>,
    #[serde(default)]
    download_count: f64,
}

pub async fn search(
    http: &reqwest::Client,
    key: &str,
    query: &str,
    mc: &str,
    loader: &str,
    offset: u32,
) -> Result<Vec<ModHit>, String> {
    let index = offset.to_string();
    let mut q: Vec<(&str, &str)> = vec![
        ("index", index.as_str()),
        ("gameId", MINECRAFT_GAME_ID),
        ("classId", MODS_CLASS_ID),
        ("gameVersion", mc),
        ("modLoaderType", loader_type(loader)),
        ("pageSize", "20"),
    ];
    if query.trim().is_empty() {
        // No query: most popular first.
        q.push(("sortField", "2"));
        q.push(("sortOrder", "desc"));
    } else {
        q.push(("searchFilter", query));
    }
    let resp: Wrap<Vec<CfMod>> = get(http, key, "/mods/search", &q).await?;
    Ok(resp
        .data
        .into_iter()
        .map(|m| ModHit {
            source: "curseforge".into(),
            id: m.id.to_string(),
            name: m.name,
            summary: m.summary,
            author: m.authors.first().map(|a| a.name.clone()).unwrap_or_default(),
            icon_url: m.logo.map(|l| l.thumbnail_url),
            downloads: m.download_count as u64,
            url: m.links.and_then(|l| l.website_url),
        })
        .collect())
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfFile {
    file_name: String,
    download_url: Option<String>,
    #[serde(default)]
    hashes: Vec<CfHash>,
    #[serde(default)]
    dependencies: Vec<CfDep>,
    release_type: u32,
}
#[derive(Deserialize)]
struct CfHash {
    value: String,
    algo: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CfDep {
    mod_id: u64,
    relation_type: u32,
}

pub async fn resolve(
    http: &reqwest::Client,
    key: &str,
    id: &str,
    mc: &str,
    loader: &str,
) -> Result<Resolved, String> {
    let files: Wrap<Vec<CfFile>> = get(
        http,
        key,
        &format!("/mods/{id}/files"),
        &[("gameVersion", mc), ("modLoaderType", loader_type(loader)), ("pageSize", "20")],
    )
    .await?;
    let f = files
        .data
        .iter()
        .find(|f| f.release_type == 1)
        .or(files.data.first())
        .ok_or_else(|| format!("No version of this mod for Minecraft {mc} ({loader})"))?;
    let url = f.download_url.clone().ok_or(
        "The author doesn't allow downloads from other apps. Download the .jar from CurseForge and drop it here.",
    )?;
    let m: Wrap<CfMod> = get(http, key, &format!("/mods/{id}"), &[]).await?;
    Ok(Resolved {
        filename: f.file_name.clone(),
        url,
        sha1: f.hashes.iter().find(|h| h.algo == 1).map(|h| h.value.clone()),
        project_id: id.to_string(),
        name: m.data.name,
        icon: m.data.logo.map(|l| l.thumbnail_url),
        deps: f
            .dependencies
            .iter()
            .filter(|d| d.relation_type == 3)
            .map(|d| d.mod_id.to_string())
            .collect(),
    })
}

// ---- resource packs ----------------------------------------------------------------

const PACKS_CLASS_ID: &str = "12";

pub async fn search_packs(http: &reqwest::Client, key: &str, query: &str, mc: &str, offset: u32) -> Result<Vec<ModHit>, String> {
    let index = offset.to_string();
    let mut q: Vec<(&str, &str)> = vec![
        ("index", index.as_str()),
        ("gameId", MINECRAFT_GAME_ID),
        ("classId", PACKS_CLASS_ID),
        ("gameVersion", mc),
        ("pageSize", "20"),
    ];
    if query.trim().is_empty() {
        q.push(("sortField", "2"));
        q.push(("sortOrder", "desc"));
    } else {
        q.push(("searchFilter", query));
    }
    let resp: Wrap<Vec<CfMod>> = get(http, key, "/mods/search", &q).await?;
    Ok(resp
        .data
        .into_iter()
        .map(|m| ModHit {
            source: "curseforge".into(),
            id: m.id.to_string(),
            name: m.name,
            summary: m.summary,
            author: m.authors.first().map(|a| a.name.clone()).unwrap_or_default(),
            icon_url: m.logo.map(|l| l.thumbnail_url),
            downloads: m.download_count as u64,
            url: m.links.and_then(|l| l.website_url),
        })
        .collect())
}

pub async fn resolve_pack(http: &reqwest::Client, key: &str, id: &str, mc: &str) -> Result<Resolved, String> {
    let files: Wrap<Vec<CfFile>> = get(
        http,
        key,
        &format!("/mods/{id}/files"),
        &[("gameVersion", mc), ("pageSize", "20")],
    )
    .await?;
    let f = files
        .data
        .iter()
        .find(|f| f.release_type == 1)
        .or(files.data.first())
        .ok_or_else(|| format!("No version of this pack for Minecraft {mc}"))?;
    let url = f.download_url.clone().ok_or(
        "The author doesn't allow downloads from other apps. Download the .zip from CurseForge and drop it here.",
    )?;
    let m: Wrap<CfMod> = get(http, key, &format!("/mods/{id}"), &[]).await?;
    Ok(Resolved {
        filename: f.file_name.clone(),
        url,
        sha1: f.hashes.iter().find(|h| h.algo == 1).map(|h| h.value.clone()),
        project_id: id.to_string(),
        name: m.data.name,
        icon: m.data.logo.map(|l| l.thumbnail_url),
        deps: vec![],
    })
}
