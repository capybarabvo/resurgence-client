use super::{ModHit, Resolved};
use serde::de::DeserializeOwned;
use serde::Deserialize;
use std::collections::HashMap;

const API: &str = "https://api.modrinth.com/v2";

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

async fn get<T: DeserializeOwned>(
    http: &reqwest::Client,
    url: &str,
    query: &[(&str, &str)],
) -> Result<T, String> {
    http.get(url)
        .query(query)
        .send().await.map_err(es)?
        .error_for_status().map_err(es)?
        .json().await.map_err(es)
}

#[derive(Deserialize)]
struct SearchResp {
    hits: Vec<Hit>,
}
#[derive(Deserialize)]
struct Hit {
    project_id: String,
    slug: String,
    title: String,
    description: String,
    author: String,
    icon_url: Option<String>,
    downloads: u64,
}

/// `kind` is Modrinth's project type: "mod", "resourcepack" or "modpack".
pub async fn search(
    http: &reqwest::Client,
    kind: &str,
    query: &str,
    mc: Option<&str>,
    loader: Option<&str>,
    offset: u32,
) -> Result<Vec<ModHit>, String> {
    let mut facets = vec![[format!("project_type:{kind}")]];
    facets.extend(mc.map(|v| [format!("versions:{v}")]));
    facets.extend(loader.map(|l| [format!("categories:{l}")]));
    let facets = serde_json::json!(facets).to_string();
    // No query: show the most downloaded first.
    let index = if query.trim().is_empty() { "downloads" } else { "relevance" };
    let offset = offset.to_string();
    let resp: SearchResp = get(
        http,
        &format!("{API}/search"),
        &[("query", query), ("facets", &facets), ("index", index), ("limit", "20"), ("offset", &offset)],
    )
    .await?;
    Ok(resp
        .hits
        .into_iter()
        .map(|h| ModHit {
            source: "modrinth".into(),
            id: h.project_id,
            name: h.title,
            summary: h.description,
            author: h.author,
            icon_url: h.icon_url,
            downloads: h.downloads,
            url: Some(format!("https://modrinth.com/{kind}/{}", h.slug)),
        })
        .collect())
}

#[derive(Deserialize)]
pub struct Version {
    pub project_id: String,
    pub version_number: String,
    version_type: String,
    pub files: Vec<File>,
    dependencies: Vec<Dep>,
}
#[derive(Deserialize)]
pub struct File {
    url: String,
    filename: String,
    primary: bool,
    pub hashes: Hashes,
}
#[derive(Deserialize)]
pub struct Hashes {
    pub sha1: Option<String>,
}
#[derive(Deserialize)]
struct Dep {
    project_id: Option<String>,
    dependency_type: String,
}
#[derive(Deserialize)]
struct Project {
    id: String,
    title: String,
    icon_url: Option<String>,
}

/// Project id -> (title, icon).
pub async fn projects(http: &reqwest::Client, ids: &[&str]) -> Result<HashMap<String, (String, Option<String>)>, String> {
    let mut out = HashMap::new();
    // Ids travel in the address, which has a length limit.
    for part in ids.chunks(100) {
        let list: Vec<Project> =
            get(http, &format!("{API}/projects"), &[("ids", serde_json::json!(part).to_string().as_str())]).await?;
        out.extend(list.into_iter().map(|p| (p.id, (p.title, p.icon_url))));
    }
    Ok(out)
}

/// File checksum -> newest release of that project for this game version and loader.
pub async fn latest(
    http: &reqwest::Client,
    sha1: &[&String],
    mc: &str,
    loader: &str,
) -> Result<HashMap<String, Version>, String> {
    http.post(format!("{API}/version_files/update"))
        .json(&serde_json::json!({
            "hashes": sha1,
            "algorithm": "sha1",
            "loaders": [loader],
            "game_versions": [mc],
            "version_types": ["release"],
        }))
        .send().await.map_err(es)?
        .error_for_status().map_err(es)?
        .json().await.map_err(es)
}

pub fn resolved(v: &Version, name: String, icon: Option<String>) -> Result<Resolved, String> {
    let f = v
        .files
        .iter()
        .find(|f| f.primary)
        .or(v.files.first())
        .ok_or("This version has no files")?;
    Ok(Resolved {
        filename: f.filename.clone(),
        url: f.url.clone(),
        sha1: f.hashes.sha1.clone(),
        project_id: v.project_id.clone(),
        name,
        icon,
        deps: v
            .dependencies
            .iter()
            .filter(|d| d.dependency_type == "required")
            .filter_map(|d| d.project_id.clone())
            .collect(),
    })
}

/// The newest release (or, failing that, any build) of a project that matches the filters.
pub async fn resolve(
    http: &reqwest::Client,
    id: &str,
    mc: Option<&str>,
    loader: Option<&str>,
) -> Result<Resolved, String> {
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err("Unknown project".to_string());
    }
    let mut query = Vec::new();
    let games = mc.map(|v| serde_json::json!([v]).to_string());
    let loaders = loader.map(|l| serde_json::json!([l]).to_string());
    if let Some(g) = &games {
        query.push(("game_versions", g.as_str()));
    }
    if let Some(l) = &loaders {
        query.push(("loaders", l.as_str()));
    }
    let versions: Vec<Version> = get(http, &format!("{API}/project/{id}/version"), &query).await?;
    let v = versions
        .iter()
        .find(|v| v.version_type == "release")
        .or(versions.first())
        .ok_or_else(|| match mc {
            Some(mc) => format!("There is no version of this for Minecraft {mc}."),
            None => "There is no version of this for Fabric.".to_string(),
        })?;
    let project: Project = get(http, &format!("{API}/project/{id}"), &[]).await?;
    resolved(v, project.title, project.icon_url)
}
