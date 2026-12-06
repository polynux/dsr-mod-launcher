mod detect;
mod host;
mod install;
mod launch;
mod modengine;
mod settings;

use modengine::{DllMods, ModInfo};
use serde::Serialize;
use settings::{expand_tilde, Settings};
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{Emitter, Manager};
use tauri_plugin_dialog::DialogExt;

struct AppState {
    settings: Mutex<Settings>,
    config_dir: PathBuf,
    /// The process Bonfire last launched, while it is still running.
    running: Arc<Mutex<Option<RunningGame>>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct RunningGame {
    pid: u32,
    log_path: String,
    /// Unix time in seconds.
    started_at: u64,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct GameExit {
    pid: u32,
    code: Option<i32>,
    log_path: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Workspace {
    settings: Settings,
    mods: Vec<ModInfo>,
    dll_mods: DllMods,
    validation: launch::Validation,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Bootstrap {
    workspace: Workspace,
    detections: detect::Detections,
    running: Option<RunningGame>,
    log_dir: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ConfigWriteResult {
    path: String,
    workspace: Workspace,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModInstallResult {
    install: install::ModInstall,
    warning: Option<String>,
    workspace: Workspace,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct EngineInstallResult {
    install: install::EngineInstall,
    warning: Option<String>,
    workspace: Workspace,
}

const STATE_UNAVAILABLE: &str = "The settings state is unavailable. Restart Bonfire.";

fn current_settings(state: &AppState) -> Result<Settings, String> {
    state
        .settings
        .lock()
        .map(|settings| settings.clone())
        .map_err(|_| STATE_UNAVAILABLE.to_string())
}

/// Persist `settings` and make them the in-memory state.
fn commit_settings(state: &AppState, settings: &Settings) -> Result<(), String> {
    // Held across the write so two commits never share settings.json.tmp.
    let mut current = state
        .settings
        .lock()
        .map_err(|_| STATE_UNAVAILABLE.to_string())?;
    settings.save(&state.config_dir)?;
    *current = settings.clone();
    Ok(())
}

fn running_game(state: &AppState) -> Option<RunningGame> {
    state
        .running
        .lock()
        .ok()
        .and_then(|running| running.clone())
}

fn require_game_dir(settings: &Settings) -> Result<(), String> {
    if settings.game_dir.trim().is_empty() {
        Err("Choose the game folder first.".to_string())
    } else {
        Ok(())
    }
}

fn build_workspace(settings: &Settings) -> Workspace {
    Workspace {
        settings: settings.clone(),
        mods: modengine::scan_mods(&settings.game_dir, &settings.enabled_mods),
        dll_mods: modengine::scan_dlls(&settings.game_dir),
        validation: launch::validate(settings),
    }
}

#[tauri::command]
fn bootstrap(state: tauri::State<AppState>) -> Result<Bootstrap, String> {
    let settings = current_settings(&state)?;
    Ok(Bootstrap {
        detections: detect::detect(&settings),
        workspace: build_workspace(&settings),
        running: running_game(&state),
        log_dir: state.config_dir.join("logs").to_string_lossy().into_owned(),
    })
}

#[tauri::command]
fn save_settings(state: tauri::State<AppState>, settings: Settings) -> Result<Workspace, String> {
    commit_settings(&state, &settings)?;
    Ok(build_workspace(&settings))
}

#[tauri::command]
fn rescan(state: tauri::State<AppState>) -> Result<Workspace, String> {
    let settings = current_settings(&state)?;
    Ok(build_workspace(&settings))
}

#[tauri::command]
fn detect_runtimes(state: tauri::State<AppState>) -> Result<detect::Detections, String> {
    let settings = current_settings(&state)?;
    Ok(detect::detect(&settings))
}

#[tauri::command]
fn write_mod_engine_config(
    state: tauri::State<AppState>,
    settings: Settings,
) -> Result<ConfigWriteResult, String> {
    let path = modengine::write_config(&settings)?;
    commit_settings(&state, &settings)?;
    Ok(ConfigWriteResult {
        path,
        workspace: build_workspace(&settings),
    })
}

#[tauri::command]
fn set_dll_active(
    state: tauri::State<AppState>,
    path: String,
    active: bool,
) -> Result<Workspace, String> {
    let settings = current_settings(&state)?;
    require_game_dir(&settings)?;
    modengine::set_dll_active(&settings.game_dir, &path, active)?;
    Ok(build_workspace(&settings))
}

#[tauri::command]
async fn install_mod_from_zip(
    state: tauri::State<'_, AppState>,
    path: String,
) -> Result<ModInstallResult, String> {
    let settings = current_settings(&state)?;
    require_game_dir(&settings)?;

    let game_dir = settings.game_dir.clone();
    let archive = PathBuf::from(path);
    let installed =
        tauri::async_runtime::spawn_blocking(move || install::install_mod_zip(&game_dir, &archive))
            .await
            .map_err(|error| error.to_string())??;

    let mut settings = current_settings(&state)?;
    if installed.kind == install::ModInstallKind::Folder
        && !settings
            .enabled_mods
            .iter()
            .any(|entry| entry == &installed.path)
    {
        settings.enabled_mods.push(installed.path.clone());
        settings.enabled_mods.sort();
    }
    commit_settings(&state, &settings)?;

    let warning = if installed.kind == install::ModInstallKind::Folder {
        if settings.use_mod_engine {
            modengine::write_config(&settings).err()
        } else {
            Some(
                "Mod installed, but Mod Engine is off, so it won't load. Turn on Mod Engine to use it."
                    .to_string(),
            )
        }
    } else {
        None
    };

    Ok(ModInstallResult {
        install: installed,
        warning,
        workspace: build_workspace(&settings),
    })
}

#[tauri::command]
async fn install_modengine_zip(
    state: tauri::State<'_, AppState>,
    path: String,
    overwrite: bool,
) -> Result<EngineInstallResult, String> {
    let settings = current_settings(&state)?;
    require_game_dir(&settings)?;

    let game_dir = settings.game_dir.clone();
    let archive = PathBuf::from(path);
    let mut installed = tauri::async_runtime::spawn_blocking(move || {
        install::install_modengine_zip(&game_dir, &archive, overwrite)
    })
    .await
    .map_err(|error| error.to_string())??;

    let mut settings = current_settings(&state)?;
    settings.use_mod_engine = true;
    commit_settings(&state, &settings)?;

    let mut warnings = Vec::new();
    if !installed.dinput8_present {
        warnings.push(
            "The archive did not contain dinput8.dll, so Mod Engine will not load.".to_string(),
        );
    }
    // Bonfire owns modengine.toml: regenerate it so it lists the mods/ folders.
    match modengine::write_config(&settings) {
        Ok(_) => installed.config_present = true,
        Err(error) => warnings.push(format!("The Mod Engine config was not written: {error}")),
    }
    let warning = (!warnings.is_empty()).then(|| warnings.join(" "));

    Ok(EngineInstallResult {
        install: installed,
        warning,
        workspace: build_workspace(&settings),
    })
}

/// Hand a URL or path to the desktop's default handler.
fn xdg_open(target: &str) -> bool {
    let start = |mut command: std::process::Command| {
        command
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        match command.spawn() {
            Ok(mut child) => {
                // Reap the opener so it doesn't linger as a zombie.
                std::thread::spawn(move || {
                    let _ = child.wait();
                });
                true
            }
            Err(_) => false,
        }
    };

    let mut xdg = host::command("xdg-open");
    xdg.arg(target);
    let mut gio = host::command("gio");
    gio.args(["open", target]);
    start(xdg) || start(gio)
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    let url = url.trim();
    if !(url.starts_with("https://") || url.starts_with("http://")) {
        return Err("Only http(s) links can be opened.".to_string());
    }
    if xdg_open(url) {
        Ok(())
    } else {
        Err(format!("Could not open a browser. Open {url} manually."))
    }
}

/// Files Bonfire may hand to the desktop: logs and text configs, never executables.
const OPENABLE_EXTENSIONS: [&str; 5] = ["log", "toml", "txt", "md", "ini"];

/// Resolve `path` and check it may be opened: it must sit inside one of `roots`
/// (after resolving symlinks) and be a folder or a log/text file.
fn openable_path(roots: &[PathBuf], path: &str) -> Result<PathBuf, String> {
    let target = fs::canonicalize(expand_tilde(path))
        .map_err(|error| format!("{path} is not accessible: {error}"))?;

    let allowed = roots
        .iter()
        .filter_map(|root| fs::canonicalize(root).ok())
        .any(|root| target.starts_with(root));
    if !allowed {
        return Err(
            "Bonfire only opens folders inside the game folder or its own config folder."
                .to_string(),
        );
    }

    let openable = target.is_dir()
        || target
            .extension()
            .map(|extension| {
                OPENABLE_EXTENSIONS
                    .iter()
                    .any(|allowed| extension.eq_ignore_ascii_case(allowed))
            })
            .unwrap_or(false);
    if !openable {
        return Err("Only folders, logs and text configs can be opened from Bonfire.".to_string());
    }
    Ok(target)
}

/// Open a folder or a log/config file inside the game folder or Bonfire's config folder.
#[tauri::command]
fn open_path(state: tauri::State<AppState>, path: String) -> Result<(), String> {
    let settings = current_settings(&state)?;
    let mut roots = vec![state.config_dir.clone()];
    if !settings.game_dir.trim().is_empty() {
        roots.push(expand_tilde(&settings.game_dir));
    }
    let target = openable_path(&roots, &path)?;

    if xdg_open(&target.to_string_lossy()) {
        Ok(())
    } else {
        Err(format!("Could not open {}.", target.display()))
    }
}

#[tauri::command]
fn game_status(state: tauri::State<AppState>) -> Option<RunningGame> {
    running_game(&state)
}

#[tauri::command]
fn launch_game(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    settings: Settings,
) -> Result<launch::LaunchResult, String> {
    // Held across the spawn so a process that exits instantly cannot clear the
    // slot before it is filled.
    let mut running = state
        .running
        .lock()
        .map_err(|_| STATE_UNAVAILABLE.to_string())?;
    if let Some(game) = running.as_ref() {
        return Err(format!(
            "The game is already running (PID {}). Close it before launching again.",
            game.pid
        ));
    }

    let validation = launch::validate(&settings);
    if !validation.errors.is_empty() {
        return Err(validation.errors.join("\n"));
    }
    if settings.use_mod_engine {
        modengine::write_config(&settings)?;
    }
    commit_settings(&state, &settings)?;

    let slot = Arc::clone(&state.running);
    let pid_slot = Arc::new(Mutex::new(None::<(u32, String)>));
    let exit_info = Arc::clone(&pid_slot);
    let result = launch::spawn(&settings, &state.config_dir, move |code| {
        if let Ok(mut running) = slot.lock() {
            *running = None;
        }
        let (pid, log_path) = exit_info
            .lock()
            .ok()
            .and_then(|info| info.clone())
            .unwrap_or_default();
        let _ = app.emit(
            "game-exited",
            GameExit {
                pid,
                code,
                log_path,
            },
        );
    })?;

    if let Ok(mut info) = pid_slot.lock() {
        *info = Some((result.pid, result.log_path.clone()));
    }
    *running = Some(RunningGame {
        pid: result.pid,
        log_path: result.log_path.clone(),
        started_at: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|duration| duration.as_secs())
            .unwrap_or(0),
    });
    Ok(result)
}

#[tauri::command]
async fn pick_folder(
    app: tauri::AppHandle,
    start: Option<String>,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file().set_title("Choose a folder");
        if let Some(dir) = start
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            dialog = dialog.set_directory(expand_tilde(dir));
        }
        dialog.blocking_pick_folder().map(|path| path.to_string())
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
async fn pick_file(app: tauri::AppHandle, start: Option<String>) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app.dialog().file().set_title("Choose a file");
        if let Some(dir) = start
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            dialog = dialog.set_directory(expand_tilde(dir));
        }
        dialog.blocking_pick_file().map(|path| path.to_string())
    })
    .await
    .map_err(|error| error.to_string())
}

#[tauri::command]
async fn pick_archive(
    app: tauri::AppHandle,
    start: Option<String>,
) -> Result<Option<String>, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mut dialog = app
            .dialog()
            .file()
            .set_title("Choose a .zip archive")
            .add_filter("ZIP archives", &["zip"]);
        if let Some(dir) = start
            .as_deref()
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            dialog = dialog.set_directory(expand_tilde(dir));
        }
        dialog.blocking_pick_file().map(|path| path.to_string())
    })
    .await
    .map_err(|error| error.to_string())
}

pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let config_dir = app.path().app_config_dir().map_err(std::io::Error::other)?;
            // The logs folder exists up front so "Open logs folder" works before a launch.
            fs::create_dir_all(config_dir.join("logs"))?;

            let first_run = !config_dir.join("settings.json").is_file();
            let mut settings = Settings::load(&config_dir).unwrap_or_default();
            if first_run {
                detect::apply_defaults(&mut settings);
                settings.save(&config_dir).map_err(std::io::Error::other)?;
            }

            app.manage(AppState {
                settings: Mutex::new(settings),
                config_dir,
                running: Arc::new(Mutex::new(None)),
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            bootstrap,
            save_settings,
            rescan,
            detect_runtimes,
            write_mod_engine_config,
            set_dll_active,
            install_mod_from_zip,
            install_modengine_zip,
            open_url,
            open_path,
            game_status,
            launch_game,
            pick_folder,
            pick_file,
            pick_archive
        ])
        .run(tauri::generate_context!())
        .expect("error while running Bonfire");
}

#[cfg(test)]
mod tests {
    use super::openable_path;
    use std::fs;
    use std::path::PathBuf;
    use tempfile::TempDir;

    fn tree() -> (TempDir, Vec<PathBuf>) {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("DSR");
        fs::create_dir_all(game.join("mods")).unwrap();
        fs::create_dir_all(temp.path().join("DSR-evil")).unwrap();
        fs::write(game.join("modengine.toml"), "").unwrap();
        fs::write(game.join("DarkSoulsRemastered.exe"), "").unwrap();
        (temp, vec![game])
    }

    fn path(temp: &TempDir, rel: &str) -> String {
        temp.path().join(rel).to_string_lossy().into_owned()
    }

    #[test]
    fn opens_folders_and_text_files_inside_a_root() {
        let (temp, roots) = tree();
        assert!(openable_path(&roots, &path(&temp, "DSR")).is_ok());
        assert!(openable_path(&roots, &path(&temp, "DSR/mods")).is_ok());
        assert!(openable_path(&roots, &path(&temp, "DSR/modengine.toml")).is_ok());
    }

    #[test]
    fn refuses_executables_missing_paths_and_other_folders() {
        let (temp, roots) = tree();
        let refused = [
            "DSR/DarkSoulsRemastered.exe",
            "DSR/missing",
            "DSR-evil",
            "DSR/mods/../../DSR-evil",
        ];
        for rel in refused {
            assert!(openable_path(&roots, &path(&temp, rel)).is_err(), "{rel}");
        }
    }

    #[test]
    fn refuses_symlinks_that_leave_the_root() {
        let (temp, roots) = tree();
        std::os::unix::fs::symlink(temp.path().join("DSR-evil"), temp.path().join("DSR/escape"))
            .unwrap();
        assert!(openable_path(&roots, &path(&temp, "DSR/escape")).is_err());
    }
}
