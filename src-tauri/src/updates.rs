//! Is there something newer than what is on this computer? For the launcher and for the in-game client.

use crate::client::{self, ClientStatus};
use crate::minecraft::download::fetch;
use crate::paths::Dirs;
use serde::{Deserialize, Serialize};

const RELEASES: &str = "https://api.github.com/repos/capybarabvo/resurgence-client/releases?per_page=30";
/// Where the window may send the browser for a new launcher.
pub const PAGES: &str = "https://github.com/capybarabvo/resurgence-client/releases/";

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct Asset {
    name: String,
}

#[derive(Serialize)]
pub struct Newer {
    version: String,
    url: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Updates {
    current: &'static str,
    launcher: Option<Newer>,
    client: Vec<ClientStatus>,
}

/// "v1.2.3" -> [1, 2, 3]. Tags that are not a version (pre_alpha) are None.
fn numbers(tag: &str) -> Option<Vec<u32>> {
    tag.trim_start_matches('v').split('.').map(|n| n.parse().ok()).collect()
}

/// The newest release that has an installer, if it is newer than `current`.
fn newer(bytes: &[u8], current: &str) -> Result<Option<Newer>, String> {
    let releases: Vec<Release> = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
    let best = releases
        .into_iter()
        .filter(|r| r.html_url.starts_with(PAGES) && r.assets.iter().any(|a| a.name.ends_with("-setup.exe")))
        .filter_map(|r| Some((numbers(&r.tag_name)?, r)))
        .max_by(|a, b| a.0.cmp(&b.0));
    Ok(best
        .filter(|(v, _)| Some(v) > numbers(current).as_ref())
        .map(|(_, r)| Newer { version: r.tag_name.trim_start_matches('v').to_string(), url: r.html_url }))
}

pub async fn check(http: &reqwest::Client, dirs: &Dirs) -> Result<Updates, String> {
    let current = env!("CARGO_PKG_VERSION");
    let offline = |_| "Could not check for updates. Look at your connection and try again.".to_string();
    let launcher = newer(&fetch(http, RELEASES).await.map_err(offline)?, current)?;
    Ok(Updates { current, launcher, client: client::status(http, dirs).await? })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_only_newer_releases_with_an_installer() {
        let r = |tag: &str, file: &str| format!(r#"{{"tag_name":"{tag}","html_url":"{PAGES}tag/{tag}","assets":[{{"name":"{file}"}}]}}"#);
        let list = format!(
            "[{},{},{},{}]",
            r("v0.9.0", "a-setup.exe"), r("v0.10.0", "a-setup.exe"), r("v0.11.0", "notes.txt"), r("pre_alpha", "a-setup.exe")
        );
        let found = |current| newer(list.as_bytes(), current).unwrap().map(|n| n.version);
        assert_eq!(found("0.1.0").as_deref(), Some("0.10.0"));
        assert_eq!(found("0.10.0"), None);
        assert_eq!(found("1.0.0"), None);
    }
}
