use crate::settings::{
    default_data_dir, default_wine_prefix, expand_tilde, home_dir, which, RuntimeKind, Settings,
};
use serde::Serialize;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeInstall {
    pub name: String,
    pub path: String,
    pub kind: RuntimeKind,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Detections {
    pub steam_roots: Vec<String>,
    pub game_dirs: Vec<String>,
    pub runtimes: Vec<RuntimeInstall>,
    pub compat_data: Vec<String>,
    pub suggested_compat_data: String,
    pub wine_prefix: String,
    pub mod_engine_installed: bool,
    pub dinput8_path: Option<String>,
    pub gamescope_path: Option<String>,
}

pub fn detect(settings: &Settings) -> Detections {
    let roots = steam_roots();
    let libraries = steam_libraries(&roots);
    let game_dirs = find_game_dirs(&libraries);
    let runtimes = find_runtimes(&roots, &libraries);
    let app_id = settings.app_id();

    let compat_data = find_compat_data(&libraries, app_id);
    let suggested_compat_data = compat_data.first().cloned().unwrap_or_else(|| {
        libraries
            .first()
            .or_else(|| roots.first())
            .map(|library| {
                library
                    .join("steamapps/compatdata")
                    .join(app_id)
                    .to_string_lossy()
                    .into_owned()
            })
            .unwrap_or_else(|| {
                default_data_dir()
                    .join("compatdata")
                    .join(app_id)
                    .to_string_lossy()
                    .into_owned()
            })
    });

    let game_dir = expand_tilde(&settings.game_dir);
    let dinput8 = game_dir.join("dinput8.dll");
    let dinput8_path = dinput8
        .is_file()
        .then(|| dinput8.to_string_lossy().into_owned());

    let wine_prefix = if settings.wine_prefix.trim().is_empty() {
        default_wine_prefix()
    } else {
        expand_tilde(&settings.wine_prefix)
    };
    let gamescope = which("gamescope").map(|path| canonical(&path).to_string_lossy().into_owned());

    Detections {
        steam_roots: strings(roots),
        game_dirs,
        runtimes,
        compat_data,
        suggested_compat_data,
        wine_prefix: wine_prefix.to_string_lossy().into_owned(),
        mod_engine_installed: dinput8_path.is_some(),
        dinput8_path,
        gamescope_path: gamescope,
    }
}

/// Fill empty settings with the first sensible detected values.
pub fn apply_defaults(settings: &mut Settings) {
    let detected = detect(settings);

    if settings.steam_root.trim().is_empty() {
        if let Some(root) = detected.steam_roots.first() {
            settings.steam_root = root.clone();
        }
    }
    if settings.game_dir.trim().is_empty() {
        if let Some(dir) = detected.game_dirs.first() {
            settings.game_dir = dir.clone();
        }
    }
    if settings.proton_path.trim().is_empty() {
        if let Some(proton) = detected
            .runtimes
            .iter()
            .find(|install| install.kind == RuntimeKind::Proton)
        {
            settings.proton_path = proton.path.clone();
        } else if let Some(wine) = detected
            .runtimes
            .iter()
            .find(|install| install.kind == RuntimeKind::Wine)
        {
            settings.runtime = RuntimeKind::Wine;
            settings.proton_path = wine.path.clone();
        }
    }
    if settings.compat_data.trim().is_empty() {
        settings.compat_data = detected.suggested_compat_data;
    }
    if settings.wine_prefix.trim().is_empty() {
        settings.wine_prefix = detected.wine_prefix;
    }
    if detected.steam_roots.is_empty() && settings.steam_root.trim().is_empty() {
        settings.steam_integration = false;
    }
    if settings.gamescope_path.trim().is_empty()
        || (settings.gamescope_path.trim() == "gamescope" && detected.gamescope_path.is_some())
    {
        if let Some(path) = detected.gamescope_path {
            settings.gamescope_path = path;
        }
    }
}

pub fn steam_roots() -> Vec<PathBuf> {
    let home = home_dir();
    let candidates = [
        home.join(".local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
        home.join(".steam/debian-installation"),
        home.join(".var/app/com.valvesoftware.Steam/data/Steam"),
        home.join("snap/steam/common/.local/share/Steam"),
    ];

    let mut roots: Vec<PathBuf> = Vec::new();
    for candidate in candidates {
        if !candidate.is_dir() {
            continue;
        }
        let resolved = canonical(&candidate);
        if !roots.iter().any(|existing| existing == &resolved) {
            roots.push(resolved);
        }
    }
    roots
}

pub fn steam_libraries(roots: &[PathBuf]) -> Vec<PathBuf> {
    let mut found: BTreeMap<String, PathBuf> = BTreeMap::new();

    for root in roots {
        found.insert(root.to_string_lossy().into_owned(), root.clone());

        for vdf in [
            root.join("steamapps/libraryfolders.vdf"),
            root.join("config/libraryfolders.vdf"),
        ] {
            let Ok(content) = fs::read_to_string(&vdf) else {
                continue;
            };
            for path in parse_library_paths(&content) {
                let candidate = PathBuf::from(path);
                if candidate.is_dir() {
                    let resolved = canonical(&candidate);
                    found.insert(resolved.to_string_lossy().into_owned(), resolved);
                }
            }
        }
    }

    found.into_values().collect()
}

/// Minimal VDF reader for the `"path"` keys Steam writes into `libraryfolders.vdf`.
pub fn parse_library_paths(content: &str) -> Vec<String> {
    let mut paths = Vec::new();
    for line in content.lines() {
        let Some(raw) = value_after_key(line, "\"path\"") else {
            continue;
        };
        let unescaped = raw.replace("\\\\", "\\").replace("\\\"", "\"");
        if !unescaped.is_empty() {
            paths.push(unescaped);
        }
    }
    paths
}

fn value_after_key(line: &str, key: &str) -> Option<String> {
    let rest = line.trim().strip_prefix(key)?;
    let rest = rest.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn find_game_dirs(libraries: &[PathBuf]) -> Vec<String> {
    let mut games = Vec::new();
    for library in libraries {
        let common = library.join("steamapps/common");
        let Ok(entries) = fs::read_dir(&common) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            if name.eq_ignore_ascii_case("dark souls remastered") && entry.path().is_dir() {
                games.push(entry.path().to_string_lossy().into_owned());
            }
        }
    }
    games.sort();
    games.dedup();
    games
}

fn find_runtimes(roots: &[PathBuf], libraries: &[PathBuf]) -> Vec<RuntimeInstall> {
    let mut found: BTreeMap<String, RuntimeInstall> = BTreeMap::new();

    let mut add = |install: RuntimeInstall| {
        let key = canonical(Path::new(&install.path))
            .to_string_lossy()
            .into_owned();
        found.entry(key).or_insert(install);
    };

    // Per-user Steam roots plus the system-wide folders that distro packages
    // (for example Arch's proton-ge-custom) install into.
    let tool_dirs = roots
        .iter()
        .map(|root| (root.join("compatibilitytools.d"), false))
        .chain(
            [
                "/usr/share/steam/compatibilitytools.d",
                "/usr/local/share/steam/compatibilitytools.d",
            ]
            .into_iter()
            .map(|dir| (PathBuf::from(dir), true)),
        );
    for (tools, system) in tool_dirs {
        for dir in child_dirs(&tools) {
            if let Some(script) = proton_script(&dir) {
                let name = dir_name(&dir);
                add(RuntimeInstall {
                    name: if system {
                        format!("{name} (system)")
                    } else {
                        name
                    },
                    path: script.to_string_lossy().into_owned(),
                    kind: RuntimeKind::Proton,
                });
            }
        }
    }

    for library in libraries {
        let common = library.join("steamapps/common");
        for dir in child_dirs(&common) {
            if !dir_name(&dir).to_lowercase().starts_with("proton") {
                continue;
            }
            if let Some(script) = proton_script(&dir) {
                add(RuntimeInstall {
                    name: dir_name(&dir),
                    path: script.to_string_lossy().into_owned(),
                    kind: RuntimeKind::Proton,
                });
            }
        }
    }

    if let Some(wine) = which("wine") {
        add(RuntimeInstall {
            name: "System Wine".to_string(),
            path: canonical(&wine).to_string_lossy().into_owned(),
            kind: RuntimeKind::Wine,
        });
    }

    let mut runtimes: Vec<RuntimeInstall> = found.into_values().collect();
    runtimes.sort_by(|a, b| {
        a.name
            .to_lowercase()
            .cmp(&b.name.to_lowercase())
            .then_with(|| a.path.cmp(&b.path))
    });
    runtimes
}

fn find_compat_data(libraries: &[PathBuf], app_id: &str) -> Vec<String> {
    let mut found = Vec::new();
    for library in libraries {
        let compat = library.join("steamapps/compatdata").join(app_id);
        if compat.is_dir() {
            let path = compat.to_string_lossy().into_owned();
            if !found.contains(&path) {
                found.push(path);
            }
        }
    }
    found
}

fn proton_script(dir: &Path) -> Option<PathBuf> {
    [dir.join("proton"), dir.join("files/bin/proton")]
        .into_iter()
        .find(|candidate| candidate.is_file())
}

fn child_dirs(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_dir())
        .collect()
}

fn dir_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

fn strings(paths: Vec<PathBuf>) -> Vec<String> {
    paths
        .into_iter()
        .map(|path| path.to_string_lossy().into_owned())
        .collect()
}

fn canonical(path: &Path) -> PathBuf {
    fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::parse_library_paths;

    #[test]
    fn parses_steam_library_paths() {
        let vdf = r#"
"libraryfolders"
{
    "0"
    {
        "path"        "/home/player/.local/share/Steam"
        "label"        ""
    }
    "1"
    {
        "path"        "/run/media/player/Ext. HDD/Steam"
    }
}
"#;
        assert_eq!(
            parse_library_paths(vdf),
            vec![
                "/home/player/.local/share/Steam",
                "/run/media/player/Ext. HDD/Steam"
            ]
        );
    }

    #[test]
    fn unescapes_windows_style_paths() {
        let vdf = "\"path\"\t\t\"/mnt/My\\\\ Drive/Steam\"";
        assert_eq!(parse_library_paths(vdf), vec!["/mnt/My\\ Drive/Steam"]);
    }
}
