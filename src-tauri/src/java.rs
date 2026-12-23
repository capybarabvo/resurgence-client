use crate::paths::Dirs;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::fs;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::process::Command;

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

#[cfg(windows)]
pub fn hide_console(cmd: &mut Command) {
    use std::os::windows::process::CommandExt;
    cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
}
#[cfg(not(windows))]
pub fn hide_console(_cmd: &mut Command) {}

/// Reads the major version out of `java -version` output ("21.0.1" -> 21, "1.8.0_292" -> 8).
pub fn parse_major(output: &str) -> Option<u32> {
    let start = output.find('"')?;
    let rest = &output[start + 1..];
    let end = rest.find('"')?;
    let mut parts = rest[..end].split(|c| c == '.' || c == '_' || c == '-' || c == '+');
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 {
        parts.next()?.parse().ok()
    } else {
        Some(first)
    }
}

fn major_of(java: &str) -> Option<u32> {
    let mut cmd = Command::new(java);
    cmd.arg("-version");
    hide_console(&mut cmd);
    let out = cmd.output().ok()?;
    parse_major(&String::from_utf8_lossy(&out.stderr))
}

/// Can Java `found` run a game made for Java `need`? Newer is fine from 17 on;
/// older versions of the game (and Fabric on them) break on anything but their own.
pub fn fits(found: u32, need: u32) -> bool {
    match need {
        0..=8 => found == 8,
        9..=16 => (need..=17).contains(&found),
        _ => found >= need,
    }
}

/// Finds a Java that fits `min`: JAVA_HOME first, then PATH.
pub fn find_java(min: u32) -> Result<String, String> {
    let exe = if cfg!(windows) { "java.exe" } else { "java" };
    let mut candidates: Vec<String> = Vec::new();
    if let Ok(home) = std::env::var("JAVA_HOME") {
        candidates.push(std::path::Path::new(&home).join("bin").join(exe).to_string_lossy().into_owned());
    }
    candidates.push("java".to_string());
    for c in candidates {
        if major_of(&c).map_or(false, |m| fits(m, min)) {
            return Ok(c);
        }
    }
    Err(format!("Java {min} or newer was not found. Install Java {min} and try again."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_java_versions() {
        assert_eq!(parse_major("java version \"21.0.12.1\" 2026-08-18 LTS"), Some(21));
        assert_eq!(parse_major("openjdk version \"17.0.9\" 2023-10-17"), Some(17));
        assert_eq!(parse_major("java version \"1.8.0_292\""), Some(8));
        assert_eq!(parse_major("nothing here"), None);
    }

    #[test]
    fn picks_a_java_the_game_can_run_on() {
        assert!(fits(8, 8) && !fits(21, 8));
        assert!(fits(17, 16) && !fits(21, 16));
        assert!(fits(21, 17) && fits(25, 21) && !fits(17, 21));
    }
}

/// Checks a user-chosen Java executable.
pub fn check_java(path: &str, min: u32) -> Result<(), String> {
    if !std::path::Path::new(path).is_absolute() {
        return Err("Use the full path to java.exe (for example C:\\Program Files\\Java\\jdk-21\\bin\\java.exe).".to_string());
    }
    match major_of(path) {
        Some(m) if m >= min => Ok(()),
        Some(m) => Err(format!("That Java is version {m}, but Java {min} or newer is needed.")),
        None => Err("That file could not be run as Java.".to_string()),
    }
}

/// The Java the launcher would use automatically.
pub fn detect(min: u32) -> Option<(String, u32)> {
    let path = find_java(min)
        .ok()
        .or_else(|| Dirs::new().ok().and_then(|d| runtime_java(&d, min)))?;
    let major = major_of(&path)?;
    Some((path, major))
}

// ---- Java the launcher downloads by itself ---------------------------------------------

type Progress = dyn Fn(&str, usize, usize) + Send + Sync;

fn runtime_dir(dirs: &Dirs, major: u32) -> PathBuf {
    dirs.root.join("runtime").join(format!("java-{major}"))
}

/// The launcher's own copy of Java, if it has been installed and still runs.
fn runtime_java(dirs: &Dirs, major: u32) -> Option<String> {
    let exe = runtime_dir(dirs, major).join("bin").join(if cfg!(windows) { "java.exe" } else { "java" });
    let path = exe.to_string_lossy().into_owned();
    if exe.is_file() && major_of(&path).map_or(false, |m| m >= major) {
        Some(path)
    } else {
        None
    }
}

#[derive(Deserialize)]
struct Asset {
    binary: Binary,
}
#[derive(Deserialize)]
struct Binary {
    package: Package,
}
#[derive(Deserialize)]
struct Package {
    link: String,
    checksum: String,
    name: String,
}

fn extract_runtime(bytes: &[u8], dir: &Path) -> Result<(), String> {
    let mut zip = zip::ZipArchive::new(Cursor::new(bytes)).map_err(es)?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(es)?;
        // enclosed_name drops paths that try to escape the folder.
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        // The archive has one top folder (jdk-21...-jre); we want its contents directly.
        let mut parts = rel.components();
        parts.next();
        let rest: PathBuf = parts.collect();
        if rest.as_os_str().is_empty() {
            continue;
        }
        let out = dir.join(rest);
        if entry.is_dir() {
            fs::create_dir_all(&out).map_err(es)?;
        } else {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent).map_err(es)?;
            }
            let mut file = fs::File::create(&out).map_err(es)?;
            std::io::copy(&mut entry, &mut file).map_err(es)?;
        }
    }
    Ok(())
}

async fn install_runtime(dirs: &Dirs, major: u32, http: &reqwest::Client, on: &Progress) -> Result<(), String> {
    if !cfg!(windows) || std::env::consts::ARCH != "x86_64" {
        return Err(format!(
            "Java {major} was not found. Install it and try again (automatic download works on 64-bit Windows)."
        ));
    }
    let stage = format!("Downloading Java {major}");
    on(&stage, 0, 100);

    // Eclipse Temurin, the free OpenJDK build; the API also gives us the file's SHA-256.
    let assets: Vec<Asset> = http
        .get(format!("https://api.adoptium.net/v3/assets/latest/{major}/hotspot"))
        .query(&[("architecture", "x64"), ("image_type", "jre"), ("os", "windows"), ("vendor", "eclipse")])
        .send().await.map_err(es)?
        .error_for_status().map_err(es)?
        .json().await.map_err(es)?;
    let pkg = assets
        .into_iter()
        .next()
        .ok_or("No Java download was found for this computer.")?
        .binary
        .package;
    if !pkg.link.starts_with("https://") || !pkg.name.to_lowercase().ends_with(".zip") {
        return Err("Unexpected Java download.".to_string());
    }

    let mut resp = http.get(&pkg.link).send().await.map_err(es)?.error_for_status().map_err(es)?;
    let total = resp.content_length().unwrap_or(0);
    let mut bytes: Vec<u8> = Vec::with_capacity(total as usize);
    while let Some(chunk) = resp.chunk().await.map_err(es)? {
        bytes.extend_from_slice(&chunk);
        if total > 0 {
            on(&stage, ((bytes.len() as u64 * 100) / total) as usize, 100);
        }
    }
    let digest = format!("{:x}", Sha256::digest(&bytes));
    if !digest.eq_ignore_ascii_case(&pkg.checksum) {
        return Err("The Java download is damaged (checksum mismatch). Try again.".to_string());
    }

    on("Installing Java", 100, 100);
    let target = runtime_dir(dirs, major);
    let tmp = target.with_extension("tmp");
    let _ = fs::remove_dir_all(&tmp);
    extract_runtime(&bytes, &tmp)?;
    let _ = fs::remove_dir_all(&target);
    fs::rename(&tmp, &target).map_err(es)?;
    Ok(())
}

/// Java for the game: one already on the PC, else the launcher's own copy, else download it once.
pub async fn ensure(need: u32, http: &reqwest::Client, on: &Progress) -> Result<String, String> {
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _turn = TURN.lock().await;
    if let Ok(path) = find_java(need) {
        return Ok(path);
    }
    // Java 16 is no longer distributed; 17 runs the one version that asked for it.
    let min = if need == 16 { 17 } else { need };
    let dirs = Dirs::new()?;
    if let Some(path) = runtime_java(&dirs, min) {
        return Ok(path);
    }
    install_runtime(&dirs, min, http, on).await?;
    runtime_java(&dirs, min).ok_or_else(|| "Java was downloaded but could not be started.".to_string())
}
