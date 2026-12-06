use crate::host;
use crate::settings::{
    expand_tilde, which, GamescopeScreen, LaunchTarget, RuntimeKind, Settings, DEFAULT_GAME_EXE,
};
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{SystemTime, UNIX_EPOCH};

/// Launch logs kept in the log folder; older ones are deleted on each launch.
const KEPT_LOGS: usize = 30;

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct LaunchPlan {
    pub program: String,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    pub cwd: String,
    pub target: String,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Validation {
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
    pub effective_dll_overrides: String,
    pub command: String,
    pub modengine_config: String,
    pub game_exe: String,
    pub game_dir_exists: bool,
    pub game_exe_exists: bool,
    pub dinput8_present: bool,
    pub prefix_exists: bool,
    pub gamescope_available: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LaunchResult {
    pub pid: u32,
    pub log_path: String,
    pub command: String,
}

pub fn validate(settings: &Settings) -> Validation {
    let game_dir = expand_tilde(&settings.game_dir);
    let game_exe = resolve_game_exe(settings);
    let config = crate::modengine::config_path(settings);

    let mut validation = Validation {
        effective_dll_overrides: effective_overrides(settings),
        modengine_config: config.to_string_lossy().into_owned(),
        game_exe: game_exe.to_string_lossy().into_owned(),
        game_dir_exists: game_dir.is_dir(),
        game_exe_exists: game_exe.is_file(),
        dinput8_present: game_dir.join("dinput8.dll").is_file(),
        prefix_exists: match settings.runtime {
            RuntimeKind::Proton => expand_tilde(&settings.compat_data).join("pfx").is_dir(),
            RuntimeKind::Wine => expand_tilde(&settings.wine_prefix).is_dir(),
        },
        gamescope_available: resolve_executable(&settings.gamescope_path).is_some(),
        ..Validation::default()
    };

    match plan(settings) {
        Ok(plan) => validation.command = render_command(&plan),
        Err(errors) => validation.errors = errors,
    }

    if validation.game_dir_exists && settings.use_mod_engine && !validation.dinput8_present {
        validation.warnings.push(
            "dinput8.dll was not found in the game folder. Install Simplified ModEngine 2 there, or mods will not load."
                .to_string(),
        );
    }

    if settings.runtime == RuntimeKind::Proton
        && validation.game_dir_exists
        && !validation.prefix_exists
    {
        validation.warnings.push(
            "The Proton prefix does not exist yet. Proton will create it on the first launch."
                .to_string(),
        );
    }

    if settings.runtime == RuntimeKind::Proton
        && settings.steam_integration
        && (settings.steam_root.trim().is_empty() || !expand_tilde(&settings.steam_root).is_dir())
    {
        validation.warnings.push(
            "Steam integration is on, but no Steam root was found. The game will launch without Steamworks environment variables."
                .to_string(),
        );
    }

    if settings.args.contains("%command%") {
        validation.warnings.push(
            "Arguments are passed directly to the game executable, not to a shell. Remove `%command%`."
                .to_string(),
        );
    }

    validation
}

pub fn plan(settings: &Settings) -> Result<LaunchPlan, Vec<String>> {
    let mut errors = Vec::new();

    let game_dir = expand_tilde(&settings.game_dir);
    if settings.game_dir.trim().is_empty() {
        errors.push("Choose the Dark Souls: Remastered game folder.".to_string());
    } else if !game_dir.is_dir() {
        errors.push(format!("Game folder not found: {}", game_dir.display()));
    }

    let target = match settings.launch_target {
        LaunchTarget::Game => resolve_game_exe(settings),
        LaunchTarget::Bootstrap => resolve_bootstrap(settings),
    };

    if target.as_os_str().is_empty() {
        errors.push("Choose the executable to launch.".to_string());
    } else if !target.is_file() {
        errors.push(format!("Launch target not found: {}", target.display()));
    }

    let extra_args = match shell_words::split(&settings.args) {
        Ok(args) => args,
        Err(error) => {
            errors.push(format!("Could not parse arguments: {error}"));
            Vec::new()
        }
    };

    let target_str = target.to_string_lossy().into_owned();
    let mut env: Vec<(String, String)> = Vec::new();
    let overrides = effective_overrides(settings);
    if !overrides.is_empty() {
        env.push(("WINEDLLOVERRIDES".to_string(), overrides));
    }

    let (mut program, mut args) = match settings.runtime {
        RuntimeKind::Proton => {
            let program = resolve_proton(&settings.proton_path);
            if program.is_none() {
                errors.push(
                    "Choose a Proton install (the `proton` script inside your Proton folder)."
                        .to_string(),
                );
            }

            if settings.compat_data.trim().is_empty() {
                errors.push(
                    "Choose a Proton compat-data folder (usually steamapps/compatdata/570940)."
                        .to_string(),
                );
            } else {
                env.push((
                    "STEAM_COMPAT_DATA_PATH".to_string(),
                    expand_tilde(&settings.compat_data)
                        .to_string_lossy()
                        .into_owned(),
                ));
            }

            let steam_root = expand_tilde(&settings.steam_root);
            let steam_ready = settings.steam_integration
                && !settings.steam_root.trim().is_empty()
                && steam_root.is_dir();

            // Proton's script always reads STEAM_COMPAT_CLIENT_INSTALL_PATH, even
            // when no Steamworks environment is wanted. Point it at a harmless
            // existing directory so Steam itself is not a requirement.
            let client_path = if steam_ready {
                steam_root
            } else {
                program
                    .as_ref()
                    .and_then(|path| path.parent())
                    .map(Path::to_path_buf)
                    .filter(|path| path.is_dir())
                    .unwrap_or_else(|| expand_tilde(&settings.compat_data))
            };
            env.push((
                "STEAM_COMPAT_CLIENT_INSTALL_PATH".to_string(),
                client_path.to_string_lossy().into_owned(),
            ));

            if steam_ready {
                let app_id = settings.app_id().to_string();
                env.push(("SteamAppId".to_string(), app_id.clone()));
                env.push(("SteamGameId".to_string(), app_id));
                env.push(("SteamClientLaunch".to_string(), "1".to_string()));
                env.push(("SteamEnv".to_string(), "1".to_string()));
            }

            let mut args = vec!["run".to_string(), target_str.clone()];
            args.extend(extra_args);
            (program, args)
        }
        RuntimeKind::Wine => {
            let program = resolve_executable(&settings.proton_path);
            if program.is_none() {
                errors.push("Choose a Wine binary.".to_string());
            }

            if !settings.wine_prefix.trim().is_empty() {
                env.push((
                    "WINEPREFIX".to_string(),
                    expand_tilde(&settings.wine_prefix)
                        .to_string_lossy()
                        .into_owned(),
                ));
            }

            let mut args = vec![target_str.clone()];
            args.extend(extra_args);
            (program, args)
        }
    };

    if settings.use_mod_engine {
        let config = crate::modengine::config_path(settings);
        match config.parent() {
            Some(parent) if parent.is_dir() => {}
            _ => errors.push(format!(
                "The Mod Engine config folder does not exist: {}",
                config
                    .parent()
                    .map(|path| path.display().to_string())
                    .unwrap_or_else(|| config.display().to_string())
            )),
        }
    }

    let cwd = match settings.launch_target {
        LaunchTarget::Game => game_dir,
        LaunchTarget::Bootstrap => target
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty() && parent.is_dir())
            .map(Path::to_path_buf)
            .unwrap_or(game_dir),
    };

    if settings.use_gamescope {
        let gamescope = resolve_executable(&settings.gamescope_path);
        if gamescope.is_none() {
            errors.push(
                "Choose the gamescope binary (install gamescope or set its path).".to_string(),
            );
        }

        match gamescope_arguments(settings) {
            Ok(mut wrapper) => {
                if let (Some(gamescope), Some(runtime_program)) = (gamescope, program.take()) {
                    wrapper.push("--".to_string());
                    wrapper.push(runtime_program.to_string_lossy().into_owned());
                    wrapper.extend(args);
                    program = Some(gamescope);
                    args = wrapper;
                }
            }
            Err(mut gamescope_errors) => errors.append(&mut gamescope_errors),
        }
    }

    if !errors.is_empty() {
        return Err(errors);
    }

    let Some(program) = program else {
        return Err(vec!["Could not resolve the runtime executable.".to_string()]);
    };

    Ok(LaunchPlan {
        program: program.to_string_lossy().into_owned(),
        args,
        env,
        cwd: cwd.to_string_lossy().into_owned(),
        target: target_str,
    })
}

/// Start the planned process with stdout/stderr going to a fresh log file.
/// `on_exit` runs on a background thread with the exit code once the process ends
/// (`None` when it was killed by a signal or could not be waited on).
pub fn spawn(
    settings: &Settings,
    config_dir: &Path,
    on_exit: impl FnOnce(Option<i32>) + Send + 'static,
) -> Result<LaunchResult, String> {
    let plan = plan(settings).map_err(|errors| errors.join("\n"))?;

    if let Some((_, compat)) = plan
        .env
        .iter()
        .find(|(key, _)| key == "STEAM_COMPAT_DATA_PATH")
    {
        fs::create_dir_all(compat)
            .map_err(|error| format!("Could not create the Proton prefix folder: {error}"))?;
    }

    let log_dir = config_dir.join("logs");
    fs::create_dir_all(&log_dir)
        .map_err(|error| format!("Could not create the log folder: {error}"))?;
    prune_logs(&log_dir, KEPT_LOGS.saturating_sub(1));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?;
    let log_path = log_dir.join(format!(
        "launch-{}-{:03}.log",
        now.as_secs(),
        now.subsec_millis()
    ));

    let command = render_command(&plan);
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_path)
        .map_err(|error| format!("Could not open {}: {error}", log_path.display()))?;
    writeln!(log, "# Bonfire launch, unix time {}", now.as_secs())
        .and_then(|_| writeln!(log, "# {command}"))
        .and_then(|_| writeln!(log, "# cwd: {}\n# target: {}\n", plan.cwd, plan.target))
        .map_err(|error| format!("Could not write {}: {error}", log_path.display()))?;

    let stdout = log
        .try_clone()
        .map_err(|error| format!("Could not duplicate the log handle: {error}"))?;

    let mut process = command_for(&plan, settings.runtime);
    process
        .stdin(Stdio::null())
        .stdout(Stdio::from(stdout))
        .stderr(Stdio::from(log));

    let mut child = process.spawn().map_err(|error| {
        format!(
            "Could not start {}: {error}\nThe command was: {command}",
            plan.program
        )
    })?;
    let pid = child.id();
    let exit_log = log_path.clone();
    std::thread::spawn(move || {
        let code = child.wait().ok().and_then(|status| status.code());
        if let Ok(mut log) = OpenOptions::new().append(true).open(&exit_log) {
            let _ = match code {
                Some(code) => writeln!(log, "\n# Process exited with code {code}"),
                None => writeln!(log, "\n# Process ended without an exit code"),
            };
        }
        on_exit(code);
    });

    Ok(LaunchResult {
        pid,
        log_path: log_path.to_string_lossy().into_owned(),
        command,
    })
}

/// The command for `plan`: its program, arguments, folder and environment, with
/// inherited copies of the variables Bonfire manages removed when the plan leaves
/// them out (for example `Steam*` with Steam integration off).
fn command_for(plan: &LaunchPlan, runtime: RuntimeKind) -> std::process::Command {
    let mut process = host::command(&plan.program);
    process
        .args(&plan.args)
        .current_dir(&plan.cwd)
        .envs(plan.env.iter().map(|(key, value)| (key, value)));

    let managed: &[&str] = match runtime {
        RuntimeKind::Proton => &[
            "WINEDLLOVERRIDES",
            "SteamAppId",
            "SteamGameId",
            "SteamClientLaunch",
            "SteamEnv",
            "WINEPREFIX",
        ],
        RuntimeKind::Wine => &[
            "WINEDLLOVERRIDES",
            "SteamAppId",
            "SteamGameId",
            "SteamClientLaunch",
            "SteamEnv",
            "STEAM_COMPAT_DATA_PATH",
            "STEAM_COMPAT_CLIENT_INSTALL_PATH",
        ],
    };
    for key in managed {
        if !plan.env.iter().any(|(name, _)| name == key) {
            process.env_remove(key);
        }
    }
    process
}

/// Delete the oldest `launch-*.log` files so at most `keep` remain.
fn prune_logs(log_dir: &Path, keep: usize) {
    let Ok(entries) = fs::read_dir(log_dir) else {
        return;
    };
    let mut logs: Vec<(SystemTime, PathBuf)> = entries
        .flatten()
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name.starts_with("launch-") && name.ends_with(".log")
        })
        .filter_map(|entry| {
            let modified = entry.metadata().and_then(|meta| meta.modified()).ok()?;
            Some((modified, entry.path()))
        })
        .collect();
    if logs.len() <= keep {
        return;
    }
    logs.sort();
    let excess = logs.len() - keep;
    for (_, path) in logs.into_iter().take(excess) {
        let _ = fs::remove_file(path);
    }
}

fn gamescope_arguments(settings: &Settings) -> Result<Vec<String>, Vec<String>> {
    let mut errors = Vec::new();
    let mut args = Vec::new();

    match resolution_pair(
        settings.gamescope_output_width,
        settings.gamescope_output_height,
        "Gamescope output resolution",
    ) {
        Ok(Some((width, height))) => {
            args.push("-W".to_string());
            args.push(width.to_string());
            args.push("-H".to_string());
            args.push(height.to_string());
        }
        Ok(None) => {}
        Err(error) => errors.push(error),
    }

    match resolution_pair(
        settings.gamescope_game_width,
        settings.gamescope_game_height,
        "Gamescope game resolution",
    ) {
        Ok(Some((width, height))) => {
            args.push("-w".to_string());
            args.push(width.to_string());
            args.push("-h".to_string());
            args.push(height.to_string());
        }
        Ok(None) => {}
        Err(error) => errors.push(error),
    }

    if settings.gamescope_fps > 0 {
        if settings.gamescope_fps > 1000 {
            errors.push("Gamescope frame rate must be between 1 and 1000.".to_string());
        } else {
            args.push("-r".to_string());
            args.push(settings.gamescope_fps.to_string());
        }
    }

    match settings.gamescope_screen {
        GamescopeScreen::Windowed => {}
        GamescopeScreen::Borderless => args.push("-b".to_string()),
        GamescopeScreen::Fullscreen => args.push("-f".to_string()),
    }

    if settings.gamescope_grab_keyboard {
        args.push("-g".to_string());
    }
    if settings.gamescope_grab_mouse {
        args.push("--force-grab-cursor".to_string());
    }

    if !settings.gamescope_extra_args.trim().is_empty() {
        match shell_words::split(&settings.gamescope_extra_args) {
            Ok(extra) => {
                if extra.iter().any(|argument| argument == "--") {
                    errors.push(
                        "Extra gamescope arguments must not contain `--`; Bonfire adds the separator itself."
                            .to_string(),
                    );
                } else {
                    args.extend(extra);
                }
            }
            Err(error) => errors.push(format!(
                "Could not parse extra gamescope arguments: {error}"
            )),
        }
    }

    if errors.is_empty() {
        Ok(args)
    } else {
        Err(errors)
    }
}

fn resolution_pair(width: u32, height: u32, label: &str) -> Result<Option<(u32, u32)>, String> {
    match (width, height) {
        (0, 0) => Ok(None),
        (width, height) if width > 0 && height > 0 => {
            if width > 16384 || height > 16384 {
                Err(format!("{label} is too large (maximum 16384x16384)."))
            } else {
                Ok(Some((width, height)))
            }
        }
        _ => Err(format!(
            "{label} needs both width and height, or leave both at 0."
        )),
    }
}

pub fn effective_overrides(settings: &Settings) -> String {
    merge_overrides(&settings.dll_overrides, settings.use_mod_engine)
}

pub fn merge_overrides(raw: &str, add_dinput8: bool) -> String {
    if !add_dinput8 {
        return raw.trim().to_string();
    }

    let mut entries: Vec<String> = raw
        .split(';')
        .map(str::trim)
        .filter(|entry| !entry.is_empty())
        .map(str::to_string)
        .collect();

    entries.retain(|entry| {
        let name = entry.split('=').next().unwrap_or("").trim();
        !name.eq_ignore_ascii_case("dinput8") && !name.eq_ignore_ascii_case("dinput8.dll")
    });
    entries.insert(0, "dinput8=n,b".to_string());
    entries.join(";")
}

pub fn render_command(plan: &LaunchPlan) -> String {
    let mut command = String::new();
    if !plan.cwd.is_empty() {
        command.push_str("cd ");
        command.push_str(&shell_quote(&plan.cwd));
        command.push_str(" && ");
    }
    for (key, value) in &plan.env {
        command.push_str(key);
        command.push('=');
        command.push_str(&shell_quote(value));
        command.push(' ');
    }
    command.push_str(&shell_quote(&plan.program));
    for arg in &plan.args {
        command.push(' ');
        command.push_str(&shell_quote(arg));
    }
    command
}

pub fn shell_quote(value: &str) -> String {
    if !value.is_empty()
        && value
            .chars()
            .all(|ch| ch.is_ascii_alphanumeric() || "/._-:+@%=,".contains(ch))
    {
        return value.to_string();
    }
    format!("'{}'", value.replace('\'', "'\\''"))
}

pub fn resolve_game_exe(settings: &Settings) -> PathBuf {
    let raw = if settings.game_exe.trim().is_empty() {
        DEFAULT_GAME_EXE
    } else {
        settings.game_exe.trim()
    };
    let path = expand_tilde(raw);
    if path.is_absolute() {
        path
    } else {
        expand_tilde(&settings.game_dir).join(path)
    }
}

fn resolve_bootstrap(settings: &Settings) -> PathBuf {
    let path = expand_tilde(&settings.bootstrap_exe);
    if path.is_absolute() {
        path
    } else {
        expand_tilde(&settings.game_dir).join(path)
    }
}

fn resolve_proton(raw: &str) -> Option<PathBuf> {
    let path = expand_tilde(raw);
    if path.as_os_str().is_empty() {
        return None;
    }
    if path.is_dir() {
        return [path.join("proton"), path.join("files/bin/proton")]
            .into_iter()
            .find(|candidate| candidate.is_file());
    }
    if path.is_file() {
        return Some(path);
    }
    resolve_executable(raw)
}

fn resolve_executable(raw: &str) -> Option<PathBuf> {
    let path = expand_tilde(raw);
    if path.as_os_str().is_empty() {
        return None;
    }
    if path.is_file() {
        return Some(path);
    }
    if path.components().count() == 1 {
        return which(&path.to_string_lossy());
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use tempfile::TempDir;

    fn executable(path: &Path) {
        fs::write(path, "#!/bin/sh\n").unwrap();
        let mut permissions = fs::metadata(path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(path, permissions).unwrap();
    }

    fn fixture() -> (TempDir, Settings) {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("DARK SOULS REMASTERED");
        fs::create_dir_all(&game).unwrap();
        executable(&game.join("DarkSoulsRemastered.exe"));

        let proton = temp.path().join("GE-Proton/proton");
        fs::create_dir_all(proton.parent().unwrap()).unwrap();
        executable(&proton);

        let compat = temp.path().join("steamapps/compatdata/570940");
        fs::create_dir_all(&compat).unwrap();

        let steam = temp.path().join("Steam");
        fs::create_dir_all(&steam).unwrap();

        let settings = Settings {
            game_dir: game.to_string_lossy().into_owned(),
            game_exe: "DarkSoulsRemastered.exe".to_string(),
            runtime: RuntimeKind::Proton,
            proton_path: proton.to_string_lossy().into_owned(),
            compat_data: compat.to_string_lossy().into_owned(),
            steam_root: steam.to_string_lossy().into_owned(),
            args: "--foo 'arg with space'".to_string(),
            ..Settings::default()
        };
        (temp, settings)
    }

    #[test]
    fn builds_proton_plan_with_expected_environment() {
        let (temp, settings) = fixture();
        let plan = plan(&settings).unwrap();
        let game_exe = temp
            .path()
            .join("DARK SOULS REMASTERED/DarkSoulsRemastered.exe");

        assert_eq!(plan.args[0], "run");
        assert_eq!(plan.args[1], game_exe.to_string_lossy());
        assert_eq!(plan.args[2], "--foo");
        assert_eq!(plan.args[3], "arg with space");
        assert_eq!(plan.cwd, settings.game_dir);

        let env = |key: &str| {
            plan.env
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(
            env("STEAM_COMPAT_DATA_PATH"),
            Some(settings.compat_data.as_str())
        );
        assert_eq!(
            env("STEAM_COMPAT_CLIENT_INSTALL_PATH"),
            Some(settings.steam_root.as_str())
        );
        assert_eq!(env("SteamAppId"), Some("570940"));
        assert_eq!(env("SteamEnv"), Some("1"));
        assert_eq!(env("WINEDLLOVERRIDES"), Some("dinput8=n,b"));
    }

    #[test]
    fn builds_wine_plan_with_prefix() {
        let (temp, mut settings) = fixture();
        settings.runtime = RuntimeKind::Wine;
        let wine = temp.path().join("wine");
        executable(&wine);
        settings.proton_path = wine.to_string_lossy().into_owned();
        settings.wine_prefix = temp
            .path()
            .join("wineprefix")
            .to_string_lossy()
            .into_owned();

        let plan = plan(&settings).unwrap();
        assert_eq!(plan.program, settings.proton_path);
        assert_eq!(plan.args[0], settings.game_dir + "/DarkSoulsRemastered.exe");
        let env = |key: &str| {
            plan.env
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        assert_eq!(env("WINEPREFIX"), Some(settings.wine_prefix.as_str()));
        assert_eq!(env("STEAM_COMPAT_DATA_PATH"), None);
    }

    #[test]
    fn wraps_runtime_in_gamescope_with_options() {
        let (temp, mut settings) = fixture();
        let gamescope = temp.path().join("gamescope");
        executable(&gamescope);
        settings.use_gamescope = true;
        settings.gamescope_path = gamescope.to_string_lossy().into_owned();
        settings.gamescope_output_width = 1920;
        settings.gamescope_output_height = 1080;
        settings.gamescope_game_width = 1280;
        settings.gamescope_game_height = 720;
        settings.gamescope_fps = 60;
        settings.gamescope_screen = GamescopeScreen::Fullscreen;
        settings.gamescope_grab_keyboard = true;
        settings.gamescope_grab_mouse = true;
        settings.gamescope_extra_args = "--adaptive-sync --scaler fit".to_string();

        let plan = plan(&settings).unwrap();
        assert_eq!(plan.program, settings.gamescope_path);

        let game_exe = temp
            .path()
            .join("DARK SOULS REMASTERED/DarkSoulsRemastered.exe")
            .to_string_lossy()
            .into_owned();
        let expected: Vec<String> = vec![
            "-W".to_string(),
            "1920".to_string(),
            "-H".to_string(),
            "1080".to_string(),
            "-w".to_string(),
            "1280".to_string(),
            "-h".to_string(),
            "720".to_string(),
            "-r".to_string(),
            "60".to_string(),
            "-f".to_string(),
            "-g".to_string(),
            "--force-grab-cursor".to_string(),
            "--adaptive-sync".to_string(),
            "--scaler".to_string(),
            "fit".to_string(),
            "--".to_string(),
            settings.proton_path.clone(),
            "run".to_string(),
            game_exe,
            "--foo".to_string(),
            "arg with space".to_string(),
        ];
        assert_eq!(plan.args, expected);
        assert!(render_command(&plan).contains("gamescope"));
    }

    #[test]
    fn rejects_incomplete_gamescope_resolution() {
        let (temp, mut settings) = fixture();
        let gamescope = temp.path().join("gamescope");
        executable(&gamescope);
        settings.use_gamescope = true;
        settings.gamescope_path = gamescope.to_string_lossy().into_owned();
        settings.gamescope_output_width = 1920;
        settings.gamescope_output_height = 0;

        let validation = validate(&settings);
        assert!(
            validation
                .errors
                .iter()
                .any(|error| error.contains("both width and height")),
            "{:?}",
            validation.errors
        );
    }

    #[test]
    fn rejects_missing_gamescope_binary() {
        let (_temp, mut settings) = fixture();
        settings.use_gamescope = true;
        settings.gamescope_path = "/definitely/not/gamescope".to_string();
        let validation = validate(&settings);
        assert!(
            validation
                .errors
                .iter()
                .any(|error| error.contains("gamescope")),
            "{:?}",
            validation.errors
        );
    }

    #[test]
    fn merges_and_replaces_dll_overrides() {
        assert_eq!(merge_overrides("", true), "dinput8=n,b");
        assert_eq!(
            merge_overrides("winmm=n,b; dinput8.dll=n,b", true),
            "dinput8=n,b;winmm=n,b"
        );
        assert_eq!(merge_overrides("foo=n,b", false), "foo=n,b");
        assert_eq!(merge_overrides("", false), "");
    }

    #[test]
    fn resolves_proton_directory_and_rejects_missing_paths() {
        let (_temp, settings) = fixture();
        let proton_dir = Path::new(&settings.proton_path).parent().unwrap();
        let mut with_dir = settings.clone();
        with_dir.proton_path = proton_dir.to_string_lossy().into_owned();
        assert!(plan(&with_dir).is_ok());

        let mut broken = settings;
        broken.proton_path = "/definitely/not/here/proton".to_string();
        assert!(plan(&broken).is_err());
    }

    #[test]
    fn validates_missing_game_folder() {
        let settings = Settings::default();
        let validation = validate(&settings);
        assert!(!validation.game_dir_exists);
        assert!(validation
            .errors
            .iter()
            .any(|error| error.contains("game folder")));
    }

    #[test]
    fn launches_proton_without_steam() {
        let (_temp, mut settings) = fixture();
        settings.steam_root.clear();
        settings.steam_integration = false;

        settings.dll_overrides = "winmm=n,b".to_string();
        let plan = plan(&settings).unwrap();
        let env = |key: &str| {
            plan.env
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        let proton_dir = Path::new(&settings.proton_path).parent().unwrap();
        assert_eq!(
            env("STEAM_COMPAT_CLIENT_INSTALL_PATH"),
            Some(proton_dir.to_string_lossy().as_ref())
        );
        assert_eq!(env("SteamAppId"), None);
        assert_eq!(env("SteamGameId"), None);
        assert_eq!(env("SteamEnv"), None);
        assert_eq!(env("SteamClientLaunch"), None);

        let command = render_command(&plan);
        assert!(
            command.contains("WINEDLLOVERRIDES='dinput8=n,b;winmm=n,b'"),
            "{command}"
        );

        let validation = validate(&settings);
        assert!(validation.errors.is_empty(), "{:?}", validation.errors);
        assert!(
            !validation
                .warnings
                .iter()
                .any(|warning| warning.contains("Steam integration is on")),
            "{:?}",
            validation.warnings
        );
    }

    #[test]
    fn warns_but_still_launches_when_steam_is_missing() {
        let (_temp, mut settings) = fixture();
        settings.steam_root.clear();
        settings.steam_integration = true;

        let plan = plan(&settings).unwrap();
        let env = |key: &str| {
            plan.env
                .iter()
                .find(|(name, _)| name == key)
                .map(|(_, value)| value.as_str())
        };
        assert!(env("STEAM_COMPAT_CLIENT_INSTALL_PATH").is_some());
        assert_eq!(env("SteamAppId"), None);

        let validation = validate(&settings);
        assert!(validation.errors.is_empty(), "{:?}", validation.errors);
        assert!(
            validation
                .warnings
                .iter()
                .any(|warning| warning.contains("Steam integration is on")),
            "{:?}",
            validation.warnings
        );
    }

    #[test]
    fn quotes_shell_arguments() {
        assert_eq!(shell_quote("/tmp/a b"), "'/tmp/a b'");
        assert_eq!(shell_quote("it's"), "'it'\\''s'");
        assert_eq!(
            shell_quote("dinput8=n,b;winmm=n,b"),
            "'dinput8=n,b;winmm=n,b'"
        );
    }

    #[test]
    fn quotes_environment_values_in_the_command_preview() {
        let plan = LaunchPlan {
            program: "/opt/proton".to_string(),
            args: vec!["run".to_string(), "/games/DSR.exe".to_string()],
            env: vec![(
                "WINEDLLOVERRIDES".to_string(),
                "dinput8=n,b;winmm=n,b".to_string(),
            )],
            cwd: "/games/DSR".to_string(),
            target: "/games/DSR/DSR.exe".to_string(),
        };
        assert_eq!(
            render_command(&plan),
            "cd /games/DSR && WINEDLLOVERRIDES='dinput8=n,b;winmm=n,b' /opt/proton run /games/DSR.exe"
        );
    }

    #[test]
    fn spawns_the_runtime_with_the_planned_environment() {
        let (temp, settings) = fixture();
        let observed = temp.path().join("observed.txt");
        let proton = Path::new(&settings.proton_path);
        let script = format!(
            "#!/bin/sh\nprintf '%s\\n' \"$STEAM_COMPAT_DATA_PATH\" \"$SteamEnv\" \"$WINEDLLOVERRIDES\" \"$@\" > '{}'\n",
            observed.display()
        );
        fs::write(proton, script).unwrap();

        let config_dir = temp.path().join("config");
        fs::create_dir_all(&config_dir).unwrap();
        let (sender, receiver) = std::sync::mpsc::channel();
        let result = spawn(&settings, &config_dir, move |code| {
            let _ = sender.send(code);
        })
        .unwrap();
        assert!(result.pid > 0);
        assert!(Path::new(&result.log_path).is_file());

        let mut observed_text = String::new();
        for _ in 0..100 {
            if let Ok(text) = fs::read_to_string(&observed) {
                if !text.is_empty() {
                    observed_text = text;
                    break;
                }
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }

        let log = fs::read_to_string(&result.log_path).unwrap_or_default();
        assert!(
            observed_text.contains(&settings.compat_data),
            "observed={observed_text:?} log={log:?}"
        );
        assert!(
            observed_text.contains("\n1\n"),
            "observed={observed_text:?}"
        );
        assert!(
            observed_text.contains("dinput8=n,b"),
            "observed={observed_text:?}"
        );
        assert!(
            observed_text.contains("\nrun\n"),
            "observed={observed_text:?}"
        );
        assert!(
            observed_text.contains("DarkSoulsRemastered.exe"),
            "observed={observed_text:?}"
        );

        let code = receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("exit callback");
        assert_eq!(code, Some(0));
        let log = fs::read_to_string(&result.log_path).unwrap();
        assert!(log.contains("exited with code 0"), "{log}");
    }

    #[test]
    fn removes_inherited_variables_the_plan_leaves_out() {
        let (_temp, mut settings) = fixture();
        settings.steam_root.clear();
        settings.steam_integration = false;
        let plan = plan(&settings).unwrap();

        let command = command_for(&plan, RuntimeKind::Proton);
        let envs: Vec<(String, Option<String>)> = command
            .get_envs()
            .map(|(key, value)| {
                (
                    key.to_string_lossy().into_owned(),
                    value.map(|value| value.to_string_lossy().into_owned()),
                )
            })
            .collect();
        for removed in [
            "SteamAppId",
            "SteamGameId",
            "SteamClientLaunch",
            "SteamEnv",
            "WINEPREFIX",
        ] {
            assert!(
                envs.contains(&(removed.to_string(), None)),
                "{removed}: {envs:?}"
            );
        }
        assert!(envs.contains(&(
            "WINEDLLOVERRIDES".to_string(),
            Some("dinput8=n,b".to_string())
        )));
    }

    #[test]
    fn prunes_old_launch_logs() {
        let temp = TempDir::new().unwrap();
        for index in 0..5 {
            fs::write(temp.path().join(format!("launch-{index}.log")), "x").unwrap();
            std::thread::sleep(std::time::Duration::from_millis(15));
        }
        fs::write(temp.path().join("notes.txt"), "keep").unwrap();
        prune_logs(temp.path(), 2);

        let mut left: Vec<String> = fs::read_dir(temp.path())
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(left, vec!["launch-3.log", "launch-4.log", "notes.txt"]);
    }
}
