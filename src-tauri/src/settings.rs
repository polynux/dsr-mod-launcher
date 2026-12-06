use serde::{Deserialize, Serialize};
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const DEFAULT_APP_ID: &str = "570940";
pub const DEFAULT_GAME_EXE: &str = "DarkSoulsRemastered.exe";
const SETTINGS_FILE: &str = "settings.json";

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum RuntimeKind {
    Proton,
    Wine,
}

impl Default for RuntimeKind {
    fn default() -> Self {
        Self::Proton
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum LaunchTarget {
    Game,
    Bootstrap,
}

impl Default for LaunchTarget {
    fn default() -> Self {
        Self::Game
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GamescopeScreen {
    Windowed,
    Borderless,
    Fullscreen,
}

impl Default for GamescopeScreen {
    fn default() -> Self {
        Self::Windowed
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
#[serde(default, rename_all = "camelCase")]
pub struct Settings {
    /// Root of the DARK SOULS REMASTERED install.
    pub game_dir: String,
    /// Relative to `game_dir`, or an absolute path.
    pub game_exe: String,
    pub runtime: RuntimeKind,
    /// Proton script (`proton`) or a Wine binary, depending on `runtime`.
    pub proton_path: String,
    /// Proton's `STEAM_COMPAT_DATA_PATH` (the `compatdata/570940` folder).
    pub compat_data: String,
    /// Wine's `WINEPREFIX`.
    pub wine_prefix: String,
    pub launch_target: LaunchTarget,
    /// Optional loader such as `modengine2_launcher.exe`. Relative paths resolve against `game_dir`.
    pub bootstrap_exe: String,
    /// Extra arguments passed to the target executable.
    pub args: String,
    /// Raw `WINEDLLOVERRIDES`. The launcher adds `dinput8=n,b` when Mod Engine is enabled.
    pub dll_overrides: String,
    pub use_mod_engine: bool,
    /// Relative to `game_dir` unless absolute.
    pub modengine_config: String,
    /// Paths relative to `game_dir` (for example `mods/classic bonfire`).
    pub enabled_mods: Vec<String>,
    /// Set Steamworks-related environment variables and use `steam_root`.
    /// Steam is not required: when this is off, Proton still runs with a neutral client path.
    #[serde(default = "default_true")]
    pub steam_integration: bool,
    pub steam_root: String,
    pub steam_app_id: String,
    /// Wrap the Proton/Wine process in gamescope.
    pub use_gamescope: bool,
    /// Gamescope binary path or command name.
    pub gamescope_path: String,
    /// Gamescope output resolution (`-W`/`-H`). 0 disables the flag.
    pub gamescope_output_width: u32,
    pub gamescope_output_height: u32,
    /// Nested/game resolution (`-w`/`-h`). 0 disables the flag.
    pub gamescope_game_width: u32,
    pub gamescope_game_height: u32,
    /// Nested refresh/frame cap (`-r`). 0 disables the flag.
    pub gamescope_fps: u32,
    pub gamescope_screen: GamescopeScreen,
    /// `-g`: grab the keyboard.
    pub gamescope_grab_keyboard: bool,
    /// `--force-grab-cursor`: always use relative mouse mode.
    pub gamescope_grab_mouse: bool,
    /// Extra raw arguments inserted before `--`.
    pub gamescope_extra_args: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            game_dir: String::new(),
            game_exe: DEFAULT_GAME_EXE.to_string(),
            runtime: RuntimeKind::Proton,
            proton_path: String::new(),
            compat_data: String::new(),
            wine_prefix: default_wine_prefix().to_string_lossy().into_owned(),
            launch_target: LaunchTarget::Game,
            bootstrap_exe: String::new(),
            args: String::new(),
            dll_overrides: String::new(),
            use_mod_engine: true,
            modengine_config: "modengine.toml".to_string(),
            enabled_mods: Vec::new(),
            steam_integration: true,
            steam_root: String::new(),
            steam_app_id: DEFAULT_APP_ID.to_string(),
            use_gamescope: false,
            gamescope_path: "gamescope".to_string(),
            gamescope_output_width: 1920,
            gamescope_output_height: 1080,
            gamescope_game_width: 0,
            gamescope_game_height: 0,
            gamescope_fps: 0,
            gamescope_screen: GamescopeScreen::Windowed,
            gamescope_grab_keyboard: false,
            gamescope_grab_mouse: false,
            gamescope_extra_args: String::new(),
        }
    }
}

fn default_true() -> bool {
    true
}

impl Settings {
    pub fn load(config_dir: &Path) -> Option<Self> {
        let raw = fs::read_to_string(config_dir.join(SETTINGS_FILE)).ok()?;
        serde_json::from_str(&raw).ok()
    }

    pub fn save(&self, config_dir: &Path) -> Result<(), String> {
        fs::create_dir_all(config_dir)
            .map_err(|e| format!("Could not create {}: {e}", config_dir.display()))?;
        let json = serde_json::to_vec_pretty(self)
            .map_err(|e| format!("Could not serialize settings: {e}"))?;
        let target = config_dir.join(SETTINGS_FILE);
        let temp = config_dir.join(format!("{SETTINGS_FILE}.tmp"));
        fs::write(&temp, json).map_err(|e| format!("Could not write {}: {e}", temp.display()))?;
        fs::rename(&temp, &target).map_err(|e| format!("Could not save {}: {e}", target.display()))
    }

    /// The configured app id, falling back to DSR's Steam app id.
    pub fn app_id(&self) -> &str {
        let trimmed = self.steam_app_id.trim();
        if trimmed.is_empty() {
            DEFAULT_APP_ID
        } else {
            trimmed
        }
    }
}

pub fn home_dir() -> PathBuf {
    env::var_os("HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("/"))
}

pub fn default_wine_prefix() -> PathBuf {
    home_dir().join(".local/share/bonfire/wineprefix")
}

pub fn default_data_dir() -> PathBuf {
    home_dir().join(".local/share/bonfire")
}

/// Trim the input and expand a leading `~` or `~/` to the home folder.
pub fn expand_tilde(input: &str) -> PathBuf {
    let trimmed = input.trim();
    if trimmed == "~" {
        return home_dir();
    }
    if let Some(rest) = trimmed.strip_prefix("~/") {
        return home_dir().join(rest);
    }
    PathBuf::from(trimmed)
}

/// Look up an executable by bare name in `PATH`.
pub fn which(binary: &str) -> Option<PathBuf> {
    let path = env::var_os("PATH")?;
    env::split_paths(&path)
        .map(|dir| dir.join(binary))
        .find(|candidate| is_executable(candidate))
}

pub fn is_executable(path: &Path) -> bool {
    let Ok(metadata) = fs::metadata(path) else {
        return false;
    };
    if !metadata.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        metadata.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_settings_files_default_to_steam_integration() {
        let settings: Settings = serde_json::from_str(r#"{"gameDir":"/games/DSR"}"#).unwrap();
        assert!(settings.steam_integration);
        assert_eq!(settings.runtime, RuntimeKind::Proton);
        assert_eq!(settings.game_exe, DEFAULT_GAME_EXE);
        assert!(!settings.use_gamescope);
        assert_eq!(settings.gamescope_screen, GamescopeScreen::Windowed);
        assert_eq!(settings.gamescope_output_width, 1920);
    }

    #[test]
    fn saves_and_loads_settings() {
        let temp = tempfile::TempDir::new().unwrap();
        let mut settings = Settings::default();
        settings.game_dir = "/games/DSR".to_string();
        settings.wine_prefix = "/prefixes/DSR".to_string();
        settings.steam_integration = false;
        settings.save(temp.path()).unwrap();

        let loaded = Settings::load(temp.path()).unwrap();
        assert_eq!(loaded.game_dir, "/games/DSR");
        assert_eq!(loaded.wine_prefix, "/prefixes/DSR");
        assert!(!loaded.steam_integration);
    }
}
