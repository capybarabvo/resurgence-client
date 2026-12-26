use super::{args::build_command_args, download::*, rules::rules_allow, types::*};
use crate::instance::InstanceConfig;
use crate::paths::Dirs;
use std::collections::HashMap;
use std::fs::{self, File};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub type Progress = dyn Fn(&str, usize, usize) + Send + Sync;

const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const ASSET_BASE: &str = "https://resources.download.minecraft.net";

fn es<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

fn os_name() -> &'static str {
    if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "osx"
    } else {
        "linux"
    }
}

fn arch_name() -> &'static str {
    match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86" => "x86",
        _ => "x86_64",
    }
}

fn extract_natives(jars: &[PathBuf], out: &Path) -> Result<(), String> {
    fs::create_dir_all(out).map_err(es)?;
    for jar in jars {
        let mut zip = zip::ZipArchive::new(File::open(jar).map_err(es)?).map_err(es)?;
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).map_err(es)?;
            let name = entry.name().to_string();
            let lower = name.to_lowercase();
            let is_native = lower.ends_with(".dll")
                || lower.ends_with(".so")
                || lower.ends_with(".dylib")
                || lower.ends_with(".jnilib");
            if entry.is_dir() || !is_native {
                continue;
            }
            if let Some(file_name) = Path::new(&name).file_name() {
                let path = out.join(file_name);
                // Already there: skip it. Another running game may have this very file loaded.
                if fs::metadata(&path).map_or(false, |m| m.len() == entry.size()) {
                    continue;
                }
                let mut dest = match File::create(&path) {
                    Ok(f) => f,
                    Err(_) if path.exists() => continue,
                    Err(e) => return Err(es(e)),
                };
                std::io::copy(&mut entry, &mut dest).map_err(es)?;
            }
        }
    }
    Ok(())
}

/// "…:natives-windows-arm64" is for another processor than "…:natives-windows".
fn native_for_arch(name: &str, arch: &str) -> bool {
    let suffix = if name.ends_with("-arm64") || name.ends_with("-aarch_64") {
        "arm64"
    } else if name.ends_with("-x86") {
        "x86"
    } else {
        return arch == "x86_64" || !name.contains(":natives-windows");
    };
    suffix == arch
}

async fn manifest(http: &reqwest::Client, dirs: &Dirs) -> Result<VersionManifest, String> {
    let file = dirs.versions().join("manifest.json");
    let fresh = fs::metadata(&file)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.elapsed().ok())
        .map_or(false, |age| age.as_secs() < 6 * 3600);
    let read = || fs::read(&file).ok().and_then(|b| serde_json::from_slice::<VersionManifest>(&b).ok());
    if fresh {
        if let Some(m) = read() {
            return Ok(m);
        }
    }
    match fetch(http, MANIFEST_URL).await {
        Ok(bytes) => {
            let m = serde_json::from_slice(&bytes).map_err(es)?;
            fs::create_dir_all(dirs.versions()).map_err(es)?;
            let _ = fs::write(&file, &bytes);
            Ok(m)
        }
        // Offline: an old list is better than none.
        Err(e) => read().ok_or(e),
    }
}

/// Release versions the launcher can run, newest first. 1.14 is where Fabric starts.
pub async fn releases(http: &reqwest::Client) -> Result<Vec<String>, String> {
    let list = manifest(http, &Dirs::new()?).await?;
    Ok(list
        .versions
        .into_iter()
        .filter(|v| v.kind == "release" && v.release_time.as_str() >= "2019-04-23")
        .map(|v| v.id)
        .collect())
}

pub struct Prepared {
    pub meta: VersionMeta,
    pub classpath: String,
    pub game_dir: PathBuf,
    pub assets_root: PathBuf,
    pub natives_dir: PathBuf,
    pub libraries_dir: PathBuf,
    pub root: PathBuf,
    pub extra_jvm: Vec<String>,
    pub extra_game: Vec<String>,
}

/// Downloads and verifies everything needed to run `version_id`.
async fn prepare(http: &reqwest::Client, on: &Progress, id: &str, cfg: &InstanceConfig) -> Result<Prepared, String> {
    // Two instances started together share libraries and assets: download for one at a time.
    static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let _turn = TURN.lock().await;

    let version_id = cfg.game_version.as_str();
    if !crate::instances::valid_version(version_id) {
        return Err("This instance has an invalid Minecraft version.".to_string());
    }
    let dirs = Dirs::new()?;
    let (os, arch) = (os_name(), arch_name());

    let version_dir = dirs.versions().join(version_id);
    let meta_file = version_dir.join(format!("{version_id}.json"));
    // A released version's metadata never changes: reuse the saved copy and skip the network.
    let cached: Option<VersionMeta> = fs::read_to_string(&meta_file)
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok());
    let mut meta: VersionMeta = match cached {
        Some(m) => m,
        None => {
            on("Fetching version info", 0, 1);
            let manifest = manifest(http, &dirs).await?;
            let entry = manifest
                .versions
                .iter()
                .find(|v| v.id == version_id)
                .ok_or_else(|| format!("Minecraft {version_id} was not found in the official version list"))?;
            let text = http
                .get(&entry.url)
                .send().await.map_err(es)?
                .error_for_status().map_err(es)?
                .text().await.map_err(es)?;
            let m: VersionMeta = serde_json::from_str(&text).map_err(es)?;
            fs::create_dir_all(&version_dir).map_err(es)?;
            fs::write(&meta_file, &text).map_err(es)?;
            m
        }
    };

    let mut jobs: Vec<Job> = Vec::new();
    let mut sizes: HashMap<PathBuf, u64> = HashMap::new();
    let mut classpath: Vec<PathBuf> = Vec::new();
    let mut native_jars: Vec<PathBuf> = Vec::new();
    let libraries_dir = dirs.libraries();

    for lib in &meta.libraries {
        if let Some(rules) = &lib.rules {
            if !rules_allow(rules, os, arch) {
                continue;
            }
        }
        let classified = lib
            .natives
            .get(os)
            .and_then(|key| lib.downloads.as_ref()?.classifiers.get(key));
        if let Some(nat) = classified {
            let dest = libraries_dir.join(&nat.path);
            if let Some(sz) = nat.size {
                sizes.insert(dest.clone(), sz);
            }
            jobs.push(Job { url: nat.url.clone(), dest: dest.clone(), sha1: Some(nat.sha1.clone()) });
            native_jars.push(dest);
        }
        let Some(art) = lib.downloads.as_ref().and_then(|d| d.artifact.as_ref()) else {
            continue;
        };
        let dest = libraries_dir.join(&art.path);
        if let Some(sz) = art.size {
            sizes.insert(dest.clone(), sz);
        }
        jobs.push(Job { url: art.url.clone(), dest: dest.clone(), sha1: Some(art.sha1.clone()) });
        if lib.name.contains(":natives-") && native_for_arch(&lib.name, arch) {
            native_jars.push(dest.clone());
        }
        classpath.push(dest);
    }

    let client_jar = version_dir.join(format!("{version_id}.jar"));
    if let Some(sz) = meta.downloads.client.size {
        sizes.insert(client_jar.clone(), sz);
    }
    jobs.push(Job {
        url: meta.downloads.client.url.clone(),
        dest: client_jar.clone(),
        sha1: Some(meta.downloads.client.sha1.clone()),
    });
    classpath.push(client_jar);

    // Mod loader: its libraries go first on the classpath and it replaces the main class.
    let mut extra_jvm: Vec<String> = Vec::new();
    let mut extra_game: Vec<String> = Vec::new();
    if cfg.loader == "fabric" {
        on("Fetching Fabric loader", 0, 1);
        let lp = crate::loaders::fabric::profile(http, &libraries_dir, version_id, cfg.loader_version.as_deref()).await?;
        meta.main_class = lp.main_class;
        jobs.extend(lp.jobs);
        let mut cp = lp.classpath;
        cp.extend(classpath);
        classpath = cp;
        extra_jvm = lp.jvm;
        extra_game = lp.game;
        if cfg.resurgence {
            on("Fetching Resurgence Client", 0, 1);
            let jars = crate::client::jars(http, &dirs, version_id, &crate::instances::existing(&dirs, id)?).await?;
            let list = std::env::join_paths(&jars).map_err(es)?;
            if !jars.is_empty() {
                extra_jvm.push(format!("-Dfabric.addMods={}", list.to_string_lossy()));
            }
        }
    }

    // Mojang's logging setup closes the Log4Shell hole in the versions that shipped with it.
    let java_major = meta.java_version.as_ref().map_or(8, |j| j.major_version);
    if java_major < 17 || version_id == "1.18" {
        if let Some(log) = meta.logging.as_ref().and_then(|l| l.client.as_ref()) {
            let name = Path::new(&log.file.id).file_name().ok_or("Bad logging file name")?;
            let dest = dirs.assets().join("log_configs").join(name);
            if let Some(sz) = log.file.size {
                sizes.insert(dest.clone(), sz);
            }
            jobs.push(Job { url: log.file.url.clone(), dest: dest.clone(), sha1: Some(log.file.sha1.clone()) });
            extra_jvm.push(log.argument.replace("${path}", &dest.to_string_lossy()));
        }
    }

    // Asset index first: it tells us which asset files to fetch.
    let assets_root = dirs.assets();
    let index_path = assets_root.join("indexes").join(format!("{}.json", meta.asset_index.id));
    ensure_file(
        http,
        &Job {
            url: meta.asset_index.url.clone(),
            dest: index_path.clone(),
            sha1: Some(meta.asset_index.sha1.clone()),
        },
    )
    .await?;
    let index: AssetIndex = serde_json::from_slice(&fs::read(&index_path).map_err(es)?).map_err(es)?;
    for obj in index.objects.values() {
        let prefix = obj.hash.get(..2).ok_or("Bad asset index")?;
        let dest = assets_root.join("objects").join(prefix).join(&obj.hash);
        if let Some(sz) = obj.size {
            sizes.insert(dest.clone(), sz);
        }
        jobs.push(Job {
            url: format!("{ASSET_BASE}/{prefix}/{}", obj.hash),
            dest,
            sha1: Some(obj.hash.clone()),
        });
    }

    // Only files that are missing or damaged are downloaded; otherwise this stage never appears.
    let todo: Vec<Job> = jobs
        .into_iter()
        .filter(|j| !already_ok(j, sizes.get(&j.dest).copied()))
        .collect();
    if !todo.is_empty() {
        download_all(http, todo, &|done, total| on("Downloading game files", done, total)).await?;
    }

    on("Preparing natives", 1, 1);
    let natives_dir = dirs.natives(version_id);
    extract_natives(&native_jars, &natives_dir)?;

    let sep = if cfg!(windows) { ";" } else { ":" };
    let classpath = classpath
        .iter()
        .map(|p| p.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(sep);

    let game_dir = crate::instances::existing(&dirs, id)?;

    Ok(Prepared { meta, classpath, game_dir, assets_root, natives_dir, libraries_dir, root: dirs.root.clone(), extra_jvm, extra_game })
}

/// Everything Java prints for this instance's last launch.
pub fn launch_log(root: &Path, id: &str) -> PathBuf {
    root.join("logs").join(format!("launch-{id}.log"))
}

/// Launches the game with a signed-in session, or an offline test profile when `session` is None.
pub async fn launch(
    http: &reqwest::Client,
    on: &Progress,
    id: &str,
    session: Option<crate::auth::Session>,
) -> Result<Child, String> {
    let dirs = Dirs::new()?;
    let cfg = crate::instance::load(&crate::instances::existing(&dirs, id)?);
    let settings = &crate::instance::effective(&cfg, &crate::settings::load(&dirs.root).defaults);
    let p = prepare(http, on, id, &cfg).await?;
    let version_id = cfg.game_version.as_str();

    // The instance's own Java, or one on this PC that fits this version, or one downloaded once.
    let major = p.meta.java_version.as_ref().map_or(8, |j| j.major_version);
    let java = if settings.java_path.trim().is_empty() {
        crate::java::ensure(major, http, on).await?
    } else {
        crate::java::check_java(&settings.java_path, major)?;
        settings.java_path.clone()
    };
    on("Starting game", 1, 1);

    // First launch of an instance: start from the user's in-game defaults (never overwrites).
    let game_opts = crate::settings::load(&p.root).game_options;
    let client_jar = p.root.join("versions").join(version_id).join(format!("{version_id}.jar"));
    let _ = crate::options::seed(&p.game_dir, &client_jar, &game_opts);

    let (player_name, player_uuid, player_token, user_type) = match &session {
        Some(s) => (s.name.clone(), s.uuid.clone(), s.access_token.clone(), "msa"),
        None => (
            "ResurgenceDev".to_string(),
            "00000000-0000-0000-0000-000000000000".to_string(),
            "0".to_string(),
            "legacy",
        ),
    };

    let s = |p: &Path| p.to_string_lossy().into_owned();
    let vars: HashMap<String, String> = [
        ("auth_player_name", player_name),
        ("auth_uuid", player_uuid),
        ("auth_access_token", player_token),
        ("auth_xuid", "0".to_string()),
        ("clientid", "0".to_string()),
        ("user_type", user_type.to_string()),
        ("version_name", p.meta.id.clone()),
        ("version_type", p.meta.version_type.clone()),
        ("game_directory", s(&p.game_dir)),
        ("assets_root", s(&p.assets_root)),
        ("assets_index_name", p.meta.asset_index.id.clone()),
        ("natives_directory", s(&p.natives_dir)),
        ("library_directory", s(&p.libraries_dir)),
        ("classpath_separator", if cfg!(windows) { ";" } else { ":" }.to_string()),
        ("classpath", p.classpath.clone()),
        ("launcher_name", "Resurgence Client".to_string()),
        ("launcher_version", env!("CARGO_PKG_VERSION").to_string()),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();

    // Loader arguments first, then the user's own settings.
    let mut extra_jvm = p.extra_jvm.clone();
    extra_jvm.extend(settings.jvm_args.split_whitespace().map(String::from));
    let mut extra_game = p.extra_game.clone();
    if settings.fullscreen {
        extra_game.push("--fullscreen".to_string());
    } else if let (Some(w), Some(h)) = (settings.width, settings.height) {
        extra_game.extend(["--width".to_string(), w.to_string(), "--height".to_string(), h.to_string()]);
    }
    extra_game.extend(settings.game_args.split_whitespace().map(String::from));
    let args = build_command_args(&p.meta, &vars, os_name(), arch_name(), settings.ram_mb, &extra_jvm, &extra_game);

    let logs = p.root.join("logs");
    fs::create_dir_all(&logs).map_err(es)?;
    let log = File::create(launch_log(&p.root, id)).map_err(es)?;
    let log_err = log.try_clone().map_err(es)?;

    let mut cmd = Command::new(java);
    cmd.args(args).current_dir(&p.game_dir).stdout(Stdio::from(log)).stderr(Stdio::from(log_err));
    crate::java::hide_console(&mut cmd);
    cmd.spawn().map_err(|e| format!("Could not start Java: {e}"))
}
