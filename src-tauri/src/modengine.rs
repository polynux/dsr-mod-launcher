use crate::settings::{expand_tilde, Settings};
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct ModInfo {
    pub name: String,
    /// Path relative to the game folder, for example `mods/classic bonfire`.
    pub path: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DllFile {
    pub name: String,
    pub path: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct DllMods {
    pub active: Vec<DllFile>,
    pub inactive: Vec<DllFile>,
}

pub const MODS_DIR: &str = "mods";
pub const ACTIVE_DLL_DIR: &str = "dllMods";
pub const INACTIVE_DLL_DIR: &str = "InactiveDLLs";

pub fn config_path(settings: &Settings) -> PathBuf {
    let raw = if settings.modengine_config.trim().is_empty() {
        "modengine.toml"
    } else {
        settings.modengine_config.trim()
    };
    let path = expand_tilde(raw);
    if path.is_absolute() {
        path
    } else {
        expand_tilde(&settings.game_dir).join(path)
    }
}

pub fn scan_mods(game_dir: &str, enabled_mods: &[String]) -> Vec<ModInfo> {
    let root = expand_tilde(game_dir).join(MODS_DIR);
    let Ok(entries) = fs::read_dir(&root) else {
        return Vec::new();
    };

    let mut mods: Vec<ModInfo> = entries
        .flatten()
        .filter(|entry| entry.path().is_dir())
        // Hidden folders include Bonfire's own `.name.install-*` staging folders.
        .filter(|entry| !entry.file_name().to_string_lossy().starts_with('.'))
        .map(|entry| {
            let name = entry.file_name().to_string_lossy().into_owned();
            let relative = format!("{MODS_DIR}/{name}");
            let enabled = enabled_mods
                .iter()
                .any(|candidate| candidate.replace('\\', "/").trim_end_matches('/') == relative);
            ModInfo {
                name,
                path: relative,
                enabled,
            }
        })
        .collect();

    mods.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    mods
}

pub fn scan_dlls(game_dir: &str) -> DllMods {
    let game = expand_tilde(game_dir);
    DllMods {
        active: scan_dll_dir(&game.join(ACTIVE_DLL_DIR)),
        inactive: scan_dll_dir(&game.join(INACTIVE_DLL_DIR)),
    }
}

fn scan_dll_dir(dir: &Path) -> Vec<DllFile> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut files: Vec<DllFile> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .map(|extension| extension.eq_ignore_ascii_case("dll"))
                    .unwrap_or(false)
        })
        .map(|path| DllFile {
            name: path
                .file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.to_string_lossy().into_owned(),
        })
        .collect();

    files.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    files
}

pub fn set_dll_active(game_dir: &str, path: &str, active: bool) -> Result<(), String> {
    let game = fs::canonicalize(expand_tilde(game_dir))
        .map_err(|error| format!("Game folder is not accessible: {error}"))?;
    let source =
        fs::canonicalize(expand_tilde(path)).map_err(|error| format!("DLL not found: {error}"))?;

    if !source.starts_with(&game) {
        return Err("That DLL is not inside the game folder.".to_string());
    }
    if !source
        .extension()
        .map(|extension| extension.eq_ignore_ascii_case("dll"))
        .unwrap_or(false)
    {
        return Err("Only .dll files can be managed here.".to_string());
    }

    let active_dir = game.join(ACTIVE_DLL_DIR);
    let inactive_dir = game.join(INACTIVE_DLL_DIR);
    let parent = source
        .parent()
        .ok_or_else(|| "The DLL has no parent folder.".to_string())?;

    if parent != active_dir && parent != inactive_dir {
        return Err("That DLL is not in dllMods/ or InactiveDLLs/.".to_string());
    }

    let target_dir = if active { &active_dir } else { &inactive_dir };
    if parent == target_dir {
        return Ok(());
    }

    fs::create_dir_all(target_dir)
        .map_err(|error| format!("Could not create {}: {error}", target_dir.display()))?;
    let file_name = source
        .file_name()
        .ok_or_else(|| "The DLL has no file name.".to_string())?;
    let target = target_dir.join(file_name);
    if target.exists() {
        let folder = if active {
            ACTIVE_DLL_DIR
        } else {
            INACTIVE_DLL_DIR
        };
        return Err(format!(
            "{folder}/ already contains {}. Remove or rename one of them first.",
            file_name.to_string_lossy()
        ));
    }

    fs::rename(&source, &target)
        .map_err(|error| format!("Could not move {}: {error}", source.display()))
}

pub fn write_config(settings: &Settings) -> Result<String, String> {
    if settings.game_dir.trim().is_empty() {
        return Err("Choose the game folder before writing a Mod Engine config.".to_string());
    }

    let mods = scan_mods(&settings.game_dir, &settings.enabled_mods);
    let config = ModEngineConfig {
        modengine: GlobalConfig {
            debug: false,
            external_dlls: Vec::new(),
        },
        extension: Extensions {
            mod_loader: ModLoader {
                enabled: true,
                loose_params: false,
                mods: mods
                    .into_iter()
                    .map(|module| ConfigMod {
                        enabled: module.enabled,
                        name: module.name,
                        path: module.path,
                    })
                    .collect(),
            },
            scylla_hide: ScyllaHide { enabled: false },
        },
    };

    let serialized = toml::to_string_pretty(&config)
        .map_err(|error| format!("Could not serialize modengine.toml: {error}"))?;
    let target = config_path(settings);
    let parent = target
        .parent()
        .ok_or_else(|| "The Mod Engine config path has no parent folder.".to_string())?;
    if !parent.is_dir() {
        return Err(format!(
            "Config folder does not exist: {}",
            parent.display()
        ));
    }

    let temp = target.with_file_name(format!(
        ".{}.tmp",
        target
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| "modengine.toml".to_string())
    ));
    fs::write(&temp, format!("{serialized}\n"))
        .map_err(|error| format!("Could not write {}: {error}", temp.display()))?;
    fs::rename(&temp, &target)
        .map_err(|error| format!("Could not replace {}: {error}", target.display()))?;

    Ok(target.to_string_lossy().into_owned())
}

#[derive(Serialize)]
struct ModEngineConfig {
    modengine: GlobalConfig,
    extension: Extensions,
}

#[derive(Serialize)]
struct GlobalConfig {
    debug: bool,
    external_dlls: Vec<String>,
}

#[derive(Serialize)]
struct Extensions {
    mod_loader: ModLoader,
    scylla_hide: ScyllaHide,
}

#[derive(Serialize)]
struct ModLoader {
    enabled: bool,
    loose_params: bool,
    mods: Vec<ConfigMod>,
}

#[derive(Serialize)]
struct ConfigMod {
    enabled: bool,
    name: String,
    path: String,
}

#[derive(Serialize)]
struct ScyllaHide {
    enabled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn game_with_mods() -> (TempDir, Settings) {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("DARK SOULS REMASTERED");
        fs::create_dir_all(game.join("mods/Classic Bonfire")).unwrap();
        fs::create_dir_all(game.join("mods/Mod \"One\"")).unwrap();
        fs::create_dir_all(game.join("mods/.Half.install-123-0")).unwrap();
        let settings = Settings {
            game_dir: game.to_string_lossy().into_owned(),
            ..Settings::default()
        };
        (temp, settings)
    }

    #[test]
    fn writes_mod_engine_config_with_enabled_flags() {
        let (temp, mut settings) = game_with_mods();
        settings.enabled_mods = vec!["mods/Mod \"One\"".to_string()];
        let path = write_config(&settings).unwrap();
        assert_eq!(
            path,
            temp.path()
                .join("DARK SOULS REMASTERED/modengine.toml")
                .to_string_lossy()
        );

        let value: toml::Table = fs::read_to_string(&path).unwrap().parse().unwrap();
        let mods = value["extension"]["mod_loader"]["mods"].as_array().unwrap();
        assert_eq!(mods.len(), 2);

        let one = mods
            .iter()
            .find(|module| module["name"].as_str() == Some("Mod \"One\""))
            .unwrap();
        assert_eq!(one["enabled"].as_bool(), Some(true));
        assert_eq!(one["path"].as_str(), Some("mods/Mod \"One\""));

        let bonfire = mods
            .iter()
            .find(|module| module["name"].as_str() == Some("Classic Bonfire"))
            .unwrap();
        assert_eq!(bonfire["enabled"].as_bool(), Some(false));
        assert_eq!(
            value["extension"]["mod_loader"]["enabled"].as_bool(),
            Some(true)
        );
    }

    #[test]
    fn scans_mods_and_dlls() {
        let (_temp, settings) = game_with_mods();
        let mods = scan_mods(&settings.game_dir, &[]);
        assert_eq!(mods.len(), 2);
        assert_eq!(mods[0].name, "Classic Bonfire");
        assert!(!mods[0].enabled);

        fs::create_dir_all(Path::new(&settings.game_dir).join(INACTIVE_DLL_DIR)).unwrap();
        fs::write(
            Path::new(&settings.game_dir)
                .join(INACTIVE_DLL_DIR)
                .join("PvP.dll"),
            b"not a real dll",
        )
        .unwrap();
        let dlls = scan_dlls(&settings.game_dir);
        assert_eq!(dlls.inactive.len(), 1);
        assert_eq!(dlls.inactive[0].name, "PvP.dll");
    }

    #[test]
    fn moves_dll_between_active_and_inactive() {
        let (_temp, settings) = game_with_mods();
        let game = Path::new(&settings.game_dir);
        let inactive = game.join(INACTIVE_DLL_DIR);
        fs::create_dir_all(&inactive).unwrap();
        let dll = inactive.join("mod.dll");
        fs::write(&dll, b"x").unwrap();

        set_dll_active(&settings.game_dir, dll.to_str().unwrap(), true).unwrap();
        assert!(game.join(ACTIVE_DLL_DIR).join("mod.dll").is_file());
        assert!(!dll.exists());

        let active = game.join(ACTIVE_DLL_DIR).join("mod.dll");
        set_dll_active(&settings.game_dir, active.to_str().unwrap(), false).unwrap();
        assert!(dll.is_file());
    }

    #[test]
    fn refuses_to_overwrite_a_dll_with_the_same_name() {
        let (_temp, settings) = game_with_mods();
        let game = Path::new(&settings.game_dir);
        for dir in [ACTIVE_DLL_DIR, INACTIVE_DLL_DIR] {
            fs::create_dir_all(game.join(dir)).unwrap();
            fs::write(game.join(dir).join("mod.dll"), dir).unwrap();
        }
        let inactive = game.join(INACTIVE_DLL_DIR).join("mod.dll");
        let error =
            set_dll_active(&settings.game_dir, inactive.to_str().unwrap(), true).unwrap_err();
        assert!(error.starts_with("dllMods/"), "{error}");
        assert_eq!(fs::read_to_string(&inactive).unwrap(), INACTIVE_DLL_DIR);
    }

    #[test]
    fn rejects_dlls_outside_managed_folders() {
        let (_temp, settings) = game_with_mods();
        let game = Path::new(&settings.game_dir);
        let dll = game.join("outside.dll");
        fs::write(&dll, b"x").unwrap();
        assert!(set_dll_active(&settings.game_dir, dll.to_str().unwrap(), true).is_err());
    }
}
