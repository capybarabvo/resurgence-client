// No console window for the launcher (the dev server output still reaches the terminal).
#![windows_subsystem = "windows"]

mod auth;
mod instance;
mod instances;
mod java;
mod loaders;
mod minecraft;
mod mods;
mod options;
mod packs;
mod paths;
mod perf;
mod settings;
mod skins;
mod target;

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
    stage: String,
    done: usize,
    total: usize,
}

fn game_dir() -> Result<PathBuf, String> {
    let dirs = paths::Dirs::new()?;
    instances::ensure_default(&dirs)?;
    Ok(dirs.instance(&instances::active_id(&dirs)))
}

fn http() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent("ResurgenceClient/0.1")
        .build()
        .map_err(|e| e.to_string())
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

// ---- instance & loader ----------------------------------------------------

#[tauri::command]
fn get_instance() -> Result<instance::InstanceConfig, String> {
    Ok(instance::load(&game_dir()?))
}

#[tauri::command]
fn set_loader(loader: String) -> Result<(), String> {
    if loader != "vanilla" && loader != "fabric" {
        return Err("That loader is not supported yet".to_string());
    }
    let dir = game_dir()?;
    let mut cfg = instance::load(&dir);
    cfg.loader = loader;
    cfg.loader_version = None;
    instance::save(&dir, &cfg)
}

// ---- mods ------------------------------------------------------------------

#[tauri::command]
fn list_mods() -> Result<Vec<mods::InstalledMod>, String> {
    mods::list(&game_dir()?)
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
async fn search_mods(source: String, query: String) -> Result<Vec<mods::ModHit>, String> {
    let cfg = instance::load(&game_dir()?);
    require_loader(&cfg)?;
    let http = http()?;
    match source.as_str() {
        "modrinth" => mods::modrinth::search(&http, &query, target::MINECRAFT_VERSION, &cfg.loader).await,
        "curseforge" => {
            let key = curseforge_key()?;
            mods::curseforge::search(&http, &key, &query, target::MINECRAFT_VERSION, &cfg.loader).await
        }
        _ => Err("Unknown source".to_string()),
    }
}

#[tauri::command]
async fn install_mod(source: String, id: String) -> Result<Vec<String>, String> {
    let dir = game_dir()?;
    let cfg = instance::load(&dir);
    require_loader(&cfg)?;
    let key = if source == "curseforge" { Some(curseforge_key()?) } else { None };
    mods::install(&http()?, &dir, &source, &id, target::MINECRAFT_VERSION, &cfg.loader, key.as_deref()).await
}

#[tauri::command]
async fn install_from_url(url: String) -> Result<String, String> {
    mods::install_from_url(&http()?, &game_dir()?, url.trim()).await
}

#[tauri::command]
fn install_from_paths(paths: Vec<String>) -> Result<Vec<String>, String> {
    let dir = game_dir()?;
    paths.iter().map(|p| mods::add_local(&dir, std::path::Path::new(p))).collect()
}

#[tauri::command]
fn toggle_mod(file: String, enabled: bool) -> Result<(), String> {
    mods::set_enabled(&game_dir()?, &file, enabled)
}

#[tauri::command]
fn remove_mod(file: String) -> Result<(), String> {
    mods::remove(&game_dir()?, &file)
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    const ALLOWED: [&str; 5] = [
        "https://modrinth.com/",
        "https://www.curseforge.com/",
        "https://curseforge.com/",
        "https://www.microsoft.com/link",
        "https://login.microsoftonline.com/",
    ];
    if !ALLOWED.iter().any(|p| url.starts_with(p)) || url.chars().any(|c| c.is_whitespace() || c.is_control()) {
        return Err("That link is not allowed".to_string());
    }
    #[cfg(target_os = "windows")]
    let mut cmd = std::process::Command::new("explorer");
    #[cfg(target_os = "macos")]
    let mut cmd = std::process::Command::new("open");
    #[cfg(all(unix, not(target_os = "macos")))]
    let mut cmd = std::process::Command::new("xdg-open");
    cmd.arg(&url).spawn().map(|_| ()).map_err(|e| e.to_string())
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
fn has_client_id() -> Result<bool, String> {
    Ok(settings::load(&paths::Dirs::new()?.root)
        .ms_client_id
        .map_or(false, |s| !s.is_empty()))
}

#[tauri::command]
fn set_client_id(id: String) -> Result<(), String> {
    let id = id.trim().to_string();
    let valid = id.len() == 36 && id.chars().all(|c| c.is_ascii_hexdigit() || c == '-');
    if !valid {
        return Err("That doesn't look like an application ID (it should look like 1234abcd-...).".to_string());
    }
    let root = paths::Dirs::new()?.root;
    let mut s = settings::load(&root);
    s.ms_client_id = Some(id);
    settings::save(&root, &s)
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
fn list_packs() -> Result<Vec<mods::InstalledMod>, String> {
    packs::list(&game_dir()?)
}

#[tauri::command]
async fn search_packs(source: String, query: String) -> Result<Vec<mods::ModHit>, String> {
    let http = http()?;
    match source.as_str() {
        "modrinth" => mods::modrinth::search_packs(&http, &query, target::MINECRAFT_VERSION).await,
        "curseforge" => {
            let key = curseforge_key()?;
            mods::curseforge::search_packs(&http, &key, &query, target::MINECRAFT_VERSION).await
        }
        _ => Err("Unknown source".to_string()),
    }
}

#[tauri::command]
async fn install_pack(source: String, id: String) -> Result<String, String> {
    let key = if source == "curseforge" { Some(curseforge_key()?) } else { None };
    packs::install(&http()?, &game_dir()?, &source, &id, target::MINECRAFT_VERSION, key.as_deref()).await
}

#[tauri::command]
async fn install_pack_url(url: String) -> Result<String, String> {
    packs::install_from_url(&http()?, &game_dir()?, url.trim()).await
}

#[tauri::command]
fn install_pack_paths(paths: Vec<String>) -> Result<Vec<String>, String> {
    let dir = game_dir()?;
    paths.iter().map(|p| packs::add_local(&dir, std::path::Path::new(p))).collect()
}

#[tauri::command]
fn remove_pack(file: String) -> Result<(), String> {
    packs::remove(&game_dir()?, &file)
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

#[tauri::command]
fn set_defaults(values: instance::InstanceSettings) -> Result<(), String> {
    let root = paths::Dirs::new()?.root;
    let mut s = settings::load(&root);
    let clean = values.sanitized()?;
    if !clean.java_path.is_empty() {
        java::check_java(&clean.java_path, target::JAVA_MAJOR as u32)?;
    }
    s.defaults = clean;
    settings::save(&root, &s)
}

#[tauri::command]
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
#[tauri::command]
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

#[tauri::command]
fn list_instances() -> Result<Vec<instances::InstanceInfo>, String> {
    instances::list(&paths::Dirs::new()?)
}

#[tauri::command]
fn get_active_instance() -> Result<Option<instances::InstanceInfo>, String> {
    Ok(instances::list(&paths::Dirs::new()?)?.into_iter().find(|i| i.active))
}

#[tauri::command]
fn create_instance(name: String, loader: String) -> Result<String, String> {
    instances::create(&paths::Dirs::new()?, &name, &loader)
}

#[tauri::command]
fn duplicate_instance(id: String) -> Result<String, String> {
    instances::duplicate(&paths::Dirs::new()?, &id)
}

#[tauri::command]
fn rename_instance(id: String, name: String) -> Result<(), String> {
    instances::rename(&paths::Dirs::new()?, &id, &name)
}

#[tauri::command]
fn delete_instance(id: String) -> Result<(), String> {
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
fn set_instance_loader(id: String, loader: String) -> Result<(), String> {
    instances::set_loader(&paths::Dirs::new()?, &id, &loader)
}

#[tauri::command]
fn set_instance_settings(id: String, values: Option<instance::InstanceSettings>) -> Result<(), String> {
    instances::set_settings(&paths::Dirs::new()?, &id, values)
}

#[tauri::command]
fn export_instance(id: String) -> Result<String, String> {
    instances::export(&paths::Dirs::new()?, &id)
}

#[tauri::command]
fn import_instance(path: String) -> Result<String, String> {
    instances::import(&paths::Dirs::new()?, std::path::Path::new(&path))
}

// ---- performance ---------------------------------------------------------------------

#[tauri::command]
fn get_performance(
    game: tauri::State<'_, perf::GameState>,
    sys: tauri::State<'_, perf::PerfState>,
) -> Result<perf::Perf, String> {
    let pid = game.0.lock().map_err(|_| "busy".to_string())?.clone();
    let mut system = sys.0.lock().map_err(|_| "busy".to_string())?;
    Ok(perf::sample(&mut system, pid))
}

// ---- launching ---------------------------------------------------------------

#[tauri::command]
async fn launch_game(app: tauri::AppHandle, state: tauri::State<'_, perf::GameState>) -> Result<(), String> {
    let cfg = instance::load(&game_dir()?);
    let defaults = settings::load(&paths::Dirs::new()?.root).defaults;
    let inst = instance::effective(&cfg, &defaults);
    // Signed-in account if there is one; development builds fall back to an offline test profile.
    let session = auth::active_session(&http()?).await?;
    if session.is_none() && !cfg!(debug_assertions) {
        return Err("Sign in with Microsoft to play.".to_string());
    }
    let emitter = app.clone();
    let progress = move |stage: &str, done: usize, total: usize| {
        let _ = emitter.emit(
            "launch-progress",
            ProgressPayload { stage: stage.to_string(), done, total },
        );
    };
    // Your own Java setting, or the Java on this PC, or a Java 21 the launcher downloads once.
    let java = if inst.java_path.trim().is_empty() {
        java::ensure(target::JAVA_MAJOR as u32, &http()?, &progress).await?
    } else {
        java::check_java(&inst.java_path, target::JAVA_MAJOR as u32)?;
        inst.java_path.clone()
    };
    let mut child = minecraft::launch::launch(&progress, target::MINECRAFT_VERSION, &java, session, &inst).await?;
    if let Ok(mut g) = state.0.lock() {
        *g = Some(child.id());
    }
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        if let Ok(mut g) = app.state::<perf::GameState>().0.lock() {
            *g = None;
        }
        let _ = app.emit("game-exited", code);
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
            get_instance,
            set_loader,
            list_mods,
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
            set_active_account,
            remove_account,
            has_client_id,
            set_client_id,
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
            get_game_options,
            set_game_options,
            apply_game_options,
            list_instances,
            get_active_instance,
            create_instance,
            duplicate_instance,
            rename_instance,
            delete_instance,
            set_active_instance,
            get_instance_config,
            set_instance_loader,
            set_instance_settings,
            export_instance,
            import_instance,
            get_performance,
            launch_game
        ])
        .run(tauri::generate_context!())
        .expect("failed to start Resurgence Client");
}
