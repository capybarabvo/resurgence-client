// No console window for the launcher (the dev server output still reaches the terminal).
#![windows_subsystem = "windows"]

mod auth;
mod client;
mod instance;
mod instances;
mod java;
mod loaders;
mod minecraft;
mod mods;
mod mrpack;
mod options;
mod packs;
mod paths;
mod perf;
mod settings;
mod skins;
mod target;
mod updates;

use std::path::PathBuf;
use std::sync::atomic::Ordering;
use tauri::{Emitter, Manager};

#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct AppInfo {
    name: &'static str,
    version: &'static str,
    minecraft: &'static str,
    java_major: u8,
}

#[derive(serde::Serialize, Clone)]
struct ProgressPayload {
    /// Instance id, or "" for work that has no instance yet (a modpack being installed).
    instance: String,
    stage: String,
    done: usize,
    total: usize,
}

#[derive(serde::Serialize, Clone)]
struct ExitPayload {
    instance: String,
    code: Option<i32>,
    /// The player pressed Stop, so a non-zero code is expected.
    stopped: bool,
}

/// Folder and configuration of one instance.
fn open_instance(id: &str) -> Result<(PathBuf, instance::InstanceConfig), String> {
    let dir = instances::existing(&paths::Dirs::new()?, id)?;
    let cfg = instance::load(&dir);
    Ok((dir, cfg))
}

/// One client for the whole app: connections and TLS setup are reused.
fn http() -> Result<reqwest::Client, String> {
    static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
    if let Some(c) = CLIENT.get() {
        return Ok(c.clone());
    }
    let c = reqwest::Client::builder()
        .user_agent("ResurgenceClient/0.1")
        .connect_timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| e.to_string())?;
    Ok(CLIENT.get_or_init(|| c).clone())
}

/// Forwards progress to the window, at most once per percent so it never floods it.
fn progress_to(app: &tauri::AppHandle, instance: &str) -> impl Fn(&str, usize, usize) + Send + Sync + 'static {
    let app = app.clone();
    let instance = instance.to_string();
    let last = std::sync::Mutex::new((String::new(), usize::MAX));
    move |stage: &str, done: usize, total: usize| {
        let pct = if total > 0 { done * 100 / total } else { 0 };
        if let Ok(mut l) = last.lock() {
            if l.0 == stage && l.1 == pct {
                return;
            }
            *l = (stage.to_string(), pct);
        }
        let _ = app.emit(
            "launch-progress",
            ProgressPayload { instance: instance.clone(), stage: stage.to_string(), done, total },
        );
    }
}

fn curseforge_key() -> Result<String, String> {
    settings::load(&paths::Dirs::new()?.root)
        .curseforge_key
        .filter(|k| !k.is_empty())
        .ok_or_else(|| "Add your CurseForge API key first".to_string())
}

fn require_loader(cfg: &instance::InstanceConfig) -> Result<(), String> {
    if cfg.loader == "vanilla" {
        Err("Choose a mod loader first (Fabric).".to_string())
    } else {
        Ok(())
    }
}

#[tauri::command]
fn app_info() -> AppInfo {
    AppInfo {
        name: "Resurgence Client",
        version: env!("CARGO_PKG_VERSION"),
        minecraft: target::MINECRAFT_VERSION,
        java_major: target::JAVA_MAJOR,
    }
}

// ---- mods ------------------------------------------------------------------

#[tauri::command]
fn list_mods(instance: String) -> Result<Vec<mods::InstalledMod>, String> {
    mods::list(&open_instance(&instance)?.0)
}

#[tauri::command]
async fn check_mod_updates(instance: String) -> Result<Vec<mods::Update>, String> {
    let (dir, cfg) = open_instance(&instance)?;
    if cfg.loader == "vanilla" {
        return Ok(vec![]);
    }
    mods::check_updates(&http()?, &dir, &cfg.game_version, &cfg.loader).await
}

#[tauri::command]
async fn update_mods(instance: String) -> Result<usize, String> {
    let (dir, cfg) = open_instance(&instance)?;
    require_loader(&cfg)?;
    mods::update_all(&http()?, &dir, &cfg.game_version, &cfg.loader).await
}

#[tauri::command]
fn has_curseforge_key() -> Result<bool, String> {
    Ok(curseforge_key().is_ok())
}

#[tauri::command]
fn set_curseforge_key(key: String) -> Result<(), String> {
    let root = paths::Dirs::new()?.root;
    let mut s = settings::load(&root);
    s.curseforge_key = Some(key.trim().to_string());
    settings::save(&root, &s)
}

#[tauri::command]
async fn search_mods(instance: String, source: String, query: String, offset: u32) -> Result<Vec<mods::ModHit>, String> {
    let (_, cfg) = open_instance(&instance)?;
    require_loader(&cfg)?;
    let http = http()?;
    match source.as_str() {
        "modrinth" => {
            mods::modrinth::search(&http, "mod", &query, Some(&cfg.game_version), Some(&cfg.loader), offset).await
        }
        "curseforge" => {
            let key = curseforge_key()?;
            mods::curseforge::search(&http, &key, &query, &cfg.game_version, &cfg.loader, offset).await
        }
        _ => Err("Unknown source".to_string()),
    }
}

#[tauri::command]
async fn install_mod(instance: String, source: String, id: String) -> Result<Vec<String>, String> {
    let (dir, cfg) = open_instance(&instance)?;
    require_loader(&cfg)?;
    let key = if source == "curseforge" { Some(curseforge_key()?) } else { None };
    mods::install(&http()?, &dir, &source, &id, &cfg.game_version, &cfg.loader, key.as_deref()).await
}

#[tauri::command]
async fn install_from_url(instance: String, url: String) -> Result<String, String> {
    mods::install_from_url(&http()?, &open_instance(&instance)?.0, url.trim()).await
}

#[tauri::command(async)]
fn install_from_paths(instance: String, paths: Vec<String>) -> Result<Vec<String>, String> {
    let (dir, _) = open_instance(&instance)?;
    paths.iter().map(|p| mods::add_local(&dir, std::path::Path::new(p))).collect()
}

#[tauri::command]
fn toggle_mod(instance: String, file: String, enabled: bool) -> Result<(), String> {
    mods::set_enabled(&open_instance(&instance)?.0, &file, enabled)
}

#[tauri::command]
fn remove_mod(instance: String, file: String) -> Result<(), String> {
    mods::remove(&open_instance(&instance)?.0, &file)
}

// ---- updates ------------------------------------------------------------------

#[tauri::command]
async fn check_updates() -> Result<updates::Updates, String> {
    updates::check(&http()?, &paths::Dirs::new()?).await
}

/// The in-game client. It would also update itself at the next launch.
#[tauri::command]
async fn update_client() -> Result<(), String> {
    client::update(&http()?, &paths::Dirs::new()?).await
}

// ---- modpacks ----------------------------------------------------------------

#[tauri::command]
async fn search_modpacks(query: String, offset: u32) -> Result<Vec<mods::ModHit>, String> {
    mods::modrinth::search(&http()?, "modpack", &query, None, Some("fabric"), offset).await
}

/// Creates a new instance from a Modrinth modpack and returns its id.
#[tauri::command]
async fn install_modpack(app: tauri::AppHandle, id: String) -> Result<String, String> {
    mrpack::install(&http()?, &paths::Dirs::new()?, &id, &progress_to(&app, "")).await
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    const ALLOWED: [&str; 6] = [
        updates::PAGES,
        "https://modrinth.com/",
        "https://www.curseforge.com/",
        "https://curseforge.com/",
        "https://www.microsoft.com/link",
        "https://login.microsoftonline.com/",
    ];
    if !ALLOWED.iter().any(|p| url.starts_with(p)) || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("That link is not allowed".to_string());
    }
    open_with_system(url.as_ref())
}

/// Opens a link or folder. Callers must have checked what they pass.
fn open_with_system(target: &std::ffi::OsStr) -> Result<(), String> {
    #[cfg(target_os = "windows")]
    let mut cmd = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(target).spawn().map(|_| ()).map_err(|e| e.to_string())
}

// ---- accounts ----------------------------------------------------------------

#[tauri::command]
fn list_accounts() -> auth::AccountList {
    auth::list()
}

#[tauri::command]
fn set_active_account(uuid: String) -> Result<(), String> {
    auth::set_active(&uuid)
}

#[tauri::command]
fn remove_account(uuid: String) -> Result<(), String> {
    auth::remove(&uuid)
}

#[tauri::command]
async fn begin_login() -> Result<auth::DeviceCode, String> {
    auth::begin(&http()?).await
}

#[tauri::command]
async fn finish_login(
    state: tauri::State<'_, auth::LoginCancel>,
    device_code: String,
    expires_in: u64,
    interval: u64,
) -> Result<auth::Account, String> {
    auth::finish(&http()?, &state, device_code, expires_in, interval).await
}

#[tauri::command]
fn cancel_login(state: tauri::State<'_, auth::LoginCancel>) {
    state.0.store(true, Ordering::SeqCst);
}

/// Skin of one of the signed-in accounts, used to draw its face.
#[tauri::command]
async fn account_skin(uuid: String) -> Result<String, String> {
    if !auth::list().accounts.iter().any(|a| a.uuid == uuid) {
        return Err("Unknown account".to_string());
    }
    skins::account_skin(&http()?, &uuid).await
}

// ---- skins -------------------------------------------------------------------

#[tauri::command]
fn list_skins() -> Result<skins::SkinList, String> {
    skins::list()
}

#[tauri::command]
fn add_skin_data(name: String, data: String) -> Result<(), String> {
    skins::add_data(&name, &data)
}

#[tauri::command]
fn add_skin_path(path: String) -> Result<(), String> {
    skins::add_path(std::path::Path::new(&path))
}

#[tauri::command]
async fn add_skin_username(name: String) -> Result<(), String> {
    skins::add_username(&http()?, &name).await
}

#[tauri::command]
fn select_skin(id: String) -> Result<(), String> {
    skins::select(&id)
}

#[tauri::command]
fn set_skin_variant(id: String, variant: String) -> Result<(), String> {
    skins::set_variant(&id, &variant)
}

#[tauri::command]
fn remove_skin(id: String) -> Result<(), String> {
    skins::remove(&id)
}

#[tauri::command]
async fn apply_skin(id: String) -> Result<(), String> {
    skins::apply(&http()?, &id).await
}

// ---- resource packs -------------------------------------------------------------

#[tauri::command]
fn list_packs(instance: String) -> Result<Vec<mods::InstalledMod>, String> {
    packs::list(&open_instance(&instance)?.0)
}

#[tauri::command]
async fn search_packs(instance: String, source: String, query: String, offset: u32) -> Result<Vec<mods::ModHit>, String> {
    let (_, cfg) = open_instance(&instance)?;
    let http = http()?;
    match source.as_str() {
        "modrinth" => mods::modrinth::search(&http, "resourcepack", &query, Some(&cfg.game_version), None, offset).await,
        "curseforge" => {
            let key = curseforge_key()?;
            mods::curseforge::search_packs(&http, &key, &query, &cfg.game_version, offset).await
        }
        _ => Err("Unknown source".to_string()),
    }
}

#[tauri::command]
async fn install_pack(instance: String, source: String, id: String) -> Result<String, String> {
    let (dir, cfg) = open_instance(&instance)?;
    let key = if source == "curseforge" { Some(curseforge_key()?) } else { None };
    packs::install(&http()?, &dir, &source, &id, &cfg.game_version, key.as_deref()).await
}

#[tauri::command]
async fn install_pack_url(instance: String, url: String) -> Result<String, String> {
    packs::install_from_url(&http()?, &open_instance(&instance)?.0, url.trim()).await
}

#[tauri::command(async)]
fn install_pack_paths(instance: String, paths: Vec<String>) -> Result<Vec<String>, String> {
    let (dir, _) = open_instance(&instance)?;
    paths.iter().map(|p| packs::add_local(&dir, std::path::Path::new(p))).collect()
}

#[tauri::command]
fn remove_pack(instance: String, file: String) -> Result<(), String> {
    packs::remove(&open_instance(&instance)?.0, &file)
}

// ---- default instance settings ----------------------------------------------------

#[derive(serde::Serialize)]
struct JavaInfo {
    path: String,
    major: u32,
}

#[tauri::command]
fn get_defaults() -> Result<instance::InstanceSettings, String> {
    Ok(settings::load(&paths::Dirs::new()?.root).defaults)
}

#[tauri::command(async)]
fn set_defaults(values: instance::InstanceSettings) -> Result<(), String> {
    let root = paths::Dirs::new()?.root;
    let mut s = settings::load(&root);
    let clean = values.sanitized()?;
    if !clean.java_path.is_empty() {
        java::check_java(&clean.java_path, 8)?;
    }
    s.defaults = clean;
    settings::save(&root, &s)
}

#[tauri::command]
fn get_minimize_on_play() -> Result<bool, String> {
    Ok(settings::load(&paths::Dirs::new()?.root).minimize_on_play)
}

#[tauri::command]
fn set_minimize_on_play(value: bool) -> Result<(), String> {
    let root = paths::Dirs::new()?.root;
    let mut s = settings::load(&root);
    s.minimize_on_play = value;
    settings::save(&root, &s)
}

#[tauri::command(async)]
fn detect_java() -> Option<JavaInfo> {
    java::detect(target::JAVA_MAJOR as u32).map(|(path, major)| JavaInfo { path, major })
}

// ---- in-game options (options.txt defaults) ----------------------------------------

#[tauri::command]
fn get_game_options() -> Result<std::collections::BTreeMap<String, String>, String> {
    Ok(settings::load(&paths::Dirs::new()?.root).game_options)
}

#[tauri::command]
fn set_game_options(values: std::collections::BTreeMap<String, String>) -> Result<(), String> {
    options::validate(&values)?;
    let root = paths::Dirs::new()?.root;
    let mut s = settings::load(&root);
    s.game_options = values;
    settings::save(&root, &s)
}

/// Writes the saved in-game defaults into instances that already have an options file.
#[tauri::command(async)]
fn apply_game_options() -> Result<usize, String> {
    let dirs = paths::Dirs::new()?;
    let map = settings::load(&dirs.root).game_options;
    options::validate(&map)?;
    let mut updated = 0;
    if let Ok(entries) = std::fs::read_dir(dirs.instances()) {
        for entry in entries.flatten() {
            let file = entry.path().join("options.txt");
            if file.is_file() {
                options::merge_into(&file, &map)?;
                updated += 1;
            }
        }
    }
    Ok(updated)
}

// ---- instances ---------------------------------------------------------------------

/// Minecraft releases an instance can use, newest first.
#[tauri::command]
async fn list_game_versions() -> Result<Vec<String>, String> {
    minecraft::launch::releases(&http()?).await
}

/// Minecraft versions Resurgence Client is out for, newest first.
#[tauri::command]
async fn list_client_versions() -> Result<Vec<String>, String> {
    client::versions(&http()?, &paths::Dirs::new()?).await
}

#[tauri::command(async)]
fn list_instances() -> Result<Vec<instances::InstanceInfo>, String> {
    instances::list(&paths::Dirs::new()?)
}

#[tauri::command]
fn create_instance(name: String, loader: String, version: String) -> Result<String, String> {
    instances::create(&paths::Dirs::new()?, &name, &loader, &version)
}

#[tauri::command(async)]
fn duplicate_instance(id: String) -> Result<String, String> {
    instances::duplicate(&paths::Dirs::new()?, &id)
}

#[tauri::command]
fn rename_instance(id: String, name: String) -> Result<(), String> {
    instances::rename(&paths::Dirs::new()?, &id, &name)
}

#[tauri::command(async)]
fn delete_instance(app: tauri::AppHandle, id: String) -> Result<(), String> {
    if app.state::<perf::GameState>().0.lock().map_or(false, |g| g.contains_key(&id)) {
        return Err("Stop the game before deleting this instance.".to_string());
    }
    instances::delete(&paths::Dirs::new()?, &id)
}

#[tauri::command]
fn set_active_instance(id: String) -> Result<(), String> {
    instances::set_active(&paths::Dirs::new()?, &id)
}

#[tauri::command]
fn get_instance_config(id: String) -> Result<instance::InstanceConfig, String> {
    instances::get_config(&paths::Dirs::new()?, &id)
}

#[tauri::command]
fn set_instance_target(id: String, loader: String, version: String) -> Result<(), String> {
    instances::set_target(&paths::Dirs::new()?, &id, &loader, &version)
}

#[tauri::command]
fn set_instance_account(id: String, account: Option<String>) -> Result<(), String> {
    instances::set_account(&paths::Dirs::new()?, &id, account)
}

#[tauri::command]
fn open_instance_folder(id: String) -> Result<(), String> {
    open_with_system(open_instance(&id)?.0.as_os_str())
}

/// The end of a log: the game's own, or everything Java printed (useful when it never started).
#[tauri::command(async)]
fn read_instance_log(id: String, kind: String) -> Result<String, String> {
    use std::io::{Read, Seek, SeekFrom};
    const MAX: u64 = 200 * 1024;
    let (dir, _) = open_instance(&id)?;
    let path = if kind == "game" {
        dir.join("logs").join("latest.log")
    } else {
        minecraft::launch::launch_log(&paths::Dirs::new()?.root, &id)
    };
    let Ok(mut file) = std::fs::File::open(path) else {
        return Ok(String::new());
    };
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    file.seek(SeekFrom::Start(len.saturating_sub(MAX))).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    file.take(MAX).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

#[tauri::command(async)]
fn set_instance_settings(id: String, values: Option<instance::InstanceSettings>) -> Result<(), String> {
    instances::set_settings(&paths::Dirs::new()?, &id, values)
}

#[tauri::command(async)]
fn export_instance(id: String) -> Result<String, String> {
    instances::export(&paths::Dirs::new()?, &id)
}

/// Accepts a Resurgence export (.zip) or a Modrinth modpack (.mrpack).
#[tauri::command]
async fn import_instance(app: tauri::AppHandle, path: String) -> Result<String, String> {
    let path = PathBuf::from(path);
    let dirs = paths::Dirs::new()?;
    if mrpack::is_pack(&path) {
        return mrpack::import(&http()?, &dirs, &path, None, &progress_to(&app, "")).await;
    }
    tokio::task::spawn_blocking(move || instances::import(&dirs, &path)).await.map_err(|e| e.to_string())?
}

// ---- performance ---------------------------------------------------------------------

#[tauri::command(async)]
fn get_performance(app: tauri::AppHandle) -> Result<perf::Perf, String> {
    let games: Vec<(String, u32)> = app
        .state::<perf::GameState>()
        .0
        .lock()
        .map_err(|_| "busy".to_string())?
        .iter()
        .filter_map(|(id, g)| g.pid.map(|p| (id.clone(), p)))
        .collect();
    let sys = app.state::<perf::PerfState>();
    let mut system = sys.0.lock().map_err(|_| "busy".to_string())?;
    Ok(perf::sample(&mut system, &games))
}

// ---- launching ---------------------------------------------------------------

/// Instance id -> is it already running (true) or still preparing (false)?
#[tauri::command]
fn running_games(games: tauri::State<'_, perf::GameState>) -> std::collections::HashMap<String, bool> {
    games
        .0
        .lock()
        .map(|g| g.iter().map(|(id, x)| (id.clone(), x.pid.is_some())).collect())
        .unwrap_or_default()
}

#[tauri::command]
fn stop_game(games: tauri::State<'_, perf::GameState>, id: String) {
    if let Some(g) = games.0.lock().ok().as_ref().and_then(|g| g.get(&id)) {
        g.stop.store(true, Ordering::SeqCst);
    }
}

async fn start(app: &tauri::AppHandle, id: &str) -> Result<std::process::Child, String> {
    let (_, cfg) = open_instance(id)?;
    let http = http()?;
    // Signed-in account if there is one; development builds fall back to an offline test profile.
    let session = auth::session(&http, cfg.account.as_deref()).await?;
    if session.is_none() && !cfg!(debug_assertions) {
        return Err("Sign in with Microsoft to play.".to_string());
    }
    minecraft::launch::launch(&http, &progress_to(app, id), id, session).await
}

async fn wait_for_stop(stop: &std::sync::atomic::AtomicBool) {
    while !stop.load(Ordering::SeqCst) {
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
    }
}

#[tauri::command]
async fn launch_game(app: tauri::AppHandle, id: String) -> Result<(), String> {
    let stop = {
        let state = app.state::<perf::GameState>();
        let mut games = state.0.lock().map_err(|_| "busy".to_string())?;
        if games.contains_key(&id) {
            return Err("This instance is already running.".to_string());
        }
        games.entry(id.clone()).or_default().stop.clone()
    };
    let started = tokio::select! {
        r = start(&app, &id) => r,
        _ = wait_for_stop(&stop) => Err("Launch cancelled.".to_string()),
    };
    let mut child = match started {
        Ok(c) => c,
        Err(e) => {
            if let Ok(mut g) = app.state::<perf::GameState>().0.lock() {
                g.remove(&id);
            }
            return Err(e);
        }
    };
    if let Ok(mut g) = app.state::<perf::GameState>().0.lock() {
        g.entry(id.clone()).or_default().pid = Some(child.id());
    }

    let (dir, _) = open_instance(&id)?;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let _ = instance::update(&dir, |c| c.last_played = Some(now));
    let minimized = settings::load(&paths::Dirs::new()?.root).minimize_on_play;
    if let (true, Some(w)) = (minimized, app.get_webview_window("main")) {
        let _ = w.minimize();
    }

    std::thread::spawn(move || {
        let began = std::time::Instant::now();
        let mut killed = false;
        let code = loop {
            match child.try_wait() {
                Ok(Some(status)) => break status.code(),
                Ok(None) => {}
                Err(_) => break None,
            }
            if !killed && stop.load(Ordering::SeqCst) {
                killed = child.kill().is_ok();
            }
            std::thread::sleep(std::time::Duration::from_millis(500));
        };
        let _ = instance::update(&dir, |c| c.play_secs += began.elapsed().as_secs());
        let last = app.state::<perf::GameState>().0.lock().map_or(true, |mut g| {
            g.remove(&id);
            g.is_empty()
        });
        if let (true, true, Some(w)) = (minimized, last, app.get_webview_window("main")) {
            let _ = w.unminimize();
        }
        let _ = app.emit("game-exited", ExitPayload { instance: id, code, stopped: killed });
    });
    Ok(())
}

fn main() {
    tauri::Builder::default()
        .manage(auth::LoginCancel::default())
        .manage(perf::GameState::default())
        .manage(perf::PerfState::new())
        .invoke_handler(tauri::generate_handler![
            app_info,
            list_mods,
            check_mod_updates,
            update_mods,
            check_updates,
            update_client,
            search_modpacks,
            install_modpack,
            has_curseforge_key,
            set_curseforge_key,
            search_mods,
            install_mod,
            install_from_url,
            install_from_paths,
            toggle_mod,
            remove_mod,
            open_url,
            list_accounts,
            account_skin,
            set_active_account,
            remove_account,
            begin_login,
            finish_login,
            cancel_login,
            list_skins,
            add_skin_data,
            add_skin_path,
            add_skin_username,
            select_skin,
            set_skin_variant,
            remove_skin,
            apply_skin,
            list_packs,
            search_packs,
            install_pack,
            install_pack_url,
            install_pack_paths,
            remove_pack,
            get_defaults,
            set_defaults,
            detect_java,
            get_minimize_on_play,
            set_minimize_on_play,
            get_game_options,
            set_game_options,
            apply_game_options,
            list_instances,
            list_game_versions,
            list_client_versions,
            create_instance,
            duplicate_instance,
            rename_instance,
            delete_instance,
            set_active_instance,
            get_instance_config,
            set_instance_target,
            set_instance_account,
            open_instance_folder,
            read_instance_log,
            set_instance_settings,
            export_instance,
            import_instance,
            get_performance,
            running_games,
            stop_game,
            launch_game
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Resurgence Client");
}
