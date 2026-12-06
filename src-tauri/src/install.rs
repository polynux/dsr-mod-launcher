use crate::modengine::{ACTIVE_DLL_DIR, INACTIVE_DLL_DIR, MODS_DIR};
use crate::settings::expand_tilde;
use serde::Serialize;
use std::collections::HashSet;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};
use zip::read::ZipFile;
use zip::ZipArchive;

const MAX_ENTRIES: usize = 200_000;
const MAX_TOTAL_BYTES: u64 = 32 * 1024 * 1024 * 1024;
const MANAGED_ENGINE_DIRS: [&str; 3] = [MODS_DIR, ACTIVE_DLL_DIR, INACTIVE_DLL_DIR];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ModInstallKind {
    Folder,
    Dll,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModInstall {
    pub name: String,
    /// `mods/<name>` for folder mods, or `dllMods` for pure DLL archives.
    pub path: String,
    pub kind: ModInstallKind,
    pub files: usize,
    pub bytes: u64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineInstall {
    pub files: usize,
    pub bytes: u64,
    pub dinput8_present: bool,
    pub config_present: bool,
}

struct ArchiveEntry {
    rel: PathBuf,
}

struct ArchivePlan {
    entries: Vec<ArchiveEntry>,
    strip: Option<PathBuf>,
    name: String,
}

struct ExtractStats {
    files: usize,
    bytes: u64,
}

pub fn install_mod_zip(game_dir: &str, archive_path: &Path) -> Result<ModInstall, String> {
    let game = canonical_game_dir(game_dir)?;
    let plan = read_plan(archive_path)?;
    if looks_like_modengine(&plan) {
        return Err(
            "This looks like a Mod Engine archive. Use Install Mod Engine instead of Install .zip."
                .to_string(),
        );
    }
    let mods_dir = game.join(MODS_DIR);
    fs::create_dir_all(&mods_dir)
        .map_err(|error| format!("Could not create {}: {error}", mods_dir.display()))?;

    if !plan
        .entries
        .iter()
        .any(|entry| stripped_rel(&entry.rel, plan.strip.as_deref()).is_some())
    {
        return Err("The archive contains no installable files.".to_string());
    }

    let pure_dll = plan
        .entries
        .iter()
        .filter_map(|entry| stripped_rel(&entry.rel, plan.strip.as_deref()))
        .all(|rel| rel.components().count() == 1 && is_dll(&rel));

    if pure_dll {
        return install_dll_archive(&game, archive_path, &plan);
    }

    let name = sanitize_name(&plan.name);
    let destination = mods_dir.join(&name);
    if destination.exists() {
        return Err(format!(
            "A mod folder named `{name}` already exists at {}.",
            destination.display()
        ));
    }

    let staging = staging_dir(&mods_dir, &name);
    let result = (|| {
        fs::create_dir_all(&staging)
            .map_err(|error| format!("Could not create {}: {error}", staging.display()))?;
        let stats = extract(archive_path, &staging, plan.strip.as_deref(), false, false)?;
        if stats.files == 0 {
            return Err("The archive contains no installable files.".to_string());
        }
        fs::rename(&staging, &destination).map_err(|error| {
            format!(
                "Could not move the extracted mod into {}: {error}",
                destination.display()
            )
        })?;
        Ok(ModInstall {
            name: name.clone(),
            path: format!("{MODS_DIR}/{name}"),
            kind: ModInstallKind::Folder,
            files: stats.files,
            bytes: stats.bytes,
        })
    })();

    if result.is_err() {
        let _ = fs::remove_dir_all(&staging);
    }
    result
}

pub fn install_modengine_zip(
    game_dir: &str,
    archive_path: &Path,
    overwrite: bool,
) -> Result<EngineInstall, String> {
    let game = canonical_game_dir(game_dir)?;
    let plan = read_plan(archive_path)?;

    let has_marker = looks_like_modengine(&plan);
    if !has_marker {
        return Err(
            "This ZIP does not look like Simplified ModEngine 2. Expected dinput8.dll, modengine2_launcher.exe, or a modengine2/ folder."
                .to_string(),
        );
    }

    for entry in &plan.entries {
        let Some(rel) = stripped_rel(&entry.rel, plan.strip.as_deref()) else {
            continue;
        };
        if is_engine_managed_dir(&rel) || is_existing_config(&game, &rel) {
            continue;
        }
        if is_protected_game_file(&rel) {
            return Err(format!(
                "Refusing to overwrite the game executable with {}.",
                rel.display()
            ));
        }
        let target = game.join(&rel);
        if target.exists() && !overwrite {
            return Err(format!(
                "{} already exists. Enable overwrite to replace existing Mod Engine files.",
                target.display()
            ));
        }
    }

    let stats = extract(archive_path, &game, plan.strip.as_deref(), overwrite, true)?;

    for dir in MANAGED_ENGINE_DIRS {
        fs::create_dir_all(game.join(dir))
            .map_err(|error| format!("Could not create {dir}: {error}"))?;
    }

    Ok(EngineInstall {
        files: stats.files,
        bytes: stats.bytes,
        dinput8_present: game.join("dinput8.dll").is_file(),
        config_present: game.join("modengine.toml").is_file(),
    })
}

fn install_dll_archive(
    game: &Path,
    archive_path: &Path,
    plan: &ArchivePlan,
) -> Result<ModInstall, String> {
    let active = game.join(ACTIVE_DLL_DIR);
    fs::create_dir_all(&active)
        .map_err(|error| format!("Could not create {}: {error}", active.display()))?;

    let mut names = HashSet::new();
    for entry in &plan.entries {
        let Some(rel) = stripped_rel(&entry.rel, plan.strip.as_deref()) else {
            continue;
        };
        let Some(name) = rel.file_name() else {
            continue;
        };
        if !names.insert(name.to_string_lossy().to_ascii_lowercase()) {
            return Err(format!(
                "The archive contains two files named {}.",
                name.to_string_lossy()
            ));
        }
        let target = active.join(name);
        if target.exists() {
            return Err(format!(
                "{} already exists. Move or remove it before installing.",
                target.display()
            ));
        }
    }

    let stats = extract(archive_path, &active, plan.strip.as_deref(), false, false)?;
    if stats.files == 0 {
        return Err("The archive contains no installable files.".to_string());
    }

    Ok(ModInstall {
        name: archive_stem(archive_path),
        path: ACTIVE_DLL_DIR.to_string(),
        kind: ModInstallKind::Dll,
        files: stats.files,
        bytes: stats.bytes,
    })
}

fn read_plan(archive_path: &Path) -> Result<ArchivePlan, String> {
    validate_zip_path(archive_path)?;

    let file = File::open(archive_path)
        .map_err(|error| format!("Could not open {}: {error}", archive_path.display()))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|error| format!("Could not read the ZIP archive: {error}"))?;
    if archive.len() > MAX_ENTRIES {
        return Err(format!(
            "The archive contains too many entries ({}).",
            archive.len()
        ));
    }

    let fallback = archive_stem(archive_path);
    let mut entries = Vec::new();
    let mut total = 0u64;

    for index in 0..archive.len() {
        let entry = archive
            .by_index(index)
            .map_err(|error| format!("Could not read ZIP entry {index}: {error}"))?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry
            .name()
            .map_err(|error| format!("Could not read ZIP entry name: {error}"))?;
        let Some(rel) = safe_relative(&raw_name) else {
            return Err(format!("Unsafe path in archive: {raw_name}"));
        };
        if is_junk(&rel) {
            continue;
        }
        if is_symlink(&entry) {
            return Err(format!(
                "Refusing to extract symlink from archive: {raw_name}"
            ));
        }
        total = total
            .checked_add(entry.size())
            .ok_or_else(|| "Archive is too large.".to_string())?;
        if total > MAX_TOTAL_BYTES {
            return Err("Archive expands to more than 32 GiB; refusing to extract.".to_string());
        }
        entries.push(ArchiveEntry { rel });
    }

    if entries.is_empty() {
        return Err("The archive is empty.".to_string());
    }

    let (strip, name) = choose_root(&entries, &fallback);
    Ok(ArchivePlan {
        entries,
        strip,
        name,
    })
}

fn extract(
    archive_path: &Path,
    destination: &Path,
    strip: Option<&Path>,
    overwrite: bool,
    engine_mode: bool,
) -> Result<ExtractStats, String> {
    let file = File::open(archive_path)
        .map_err(|error| format!("Could not open {}: {error}", archive_path.display()))?;
    let mut archive = ZipArchive::new(file)
        .map_err(|error| format!("Could not read the ZIP archive: {error}"))?;

    let mut stats = ExtractStats { files: 0, bytes: 0 };

    for index in 0..archive.len() {
        let mut entry = archive
            .by_index(index)
            .map_err(|error| format!("Could not read ZIP entry {index}: {error}"))?;
        if entry.is_dir() {
            continue;
        }
        let raw_name = entry
            .name()
            .map_err(|error| format!("Could not read ZIP entry name: {error}"))?;
        let Some(rel) = safe_relative(&raw_name) else {
            return Err(format!("Unsafe path in archive: {raw_name}"));
        };
        if is_junk(&rel) || is_symlink(&entry) {
            continue;
        }
        let Some(rel) = stripped_rel(&rel, strip) else {
            continue;
        };
        if engine_mode && (is_engine_managed_dir(&rel) || is_existing_config(destination, &rel)) {
            continue;
        }

        let target = destination.join(&rel);
        if target.exists() && !overwrite {
            return Err(format!("{} already exists.", target.display()));
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)
                .map_err(|error| format!("Could not create {}: {error}", parent.display()))?;
        }

        let mut output = File::create(&target)
            .map_err(|error| format!("Could not write {}: {error}", target.display()))?;
        let copied = io::copy(&mut entry, &mut output)
            .map_err(|error| format!("Could not extract {}: {error}", target.display()))?;
        stats.files += 1;
        stats.bytes += copied;
    }

    Ok(stats)
}

fn looks_like_modengine(plan: &ArchivePlan) -> bool {
    plan.entries.iter().any(|entry| {
        let Some(rel) = stripped_rel(&entry.rel, plan.strip.as_deref()) else {
            return false;
        };
        let name = rel
            .file_name()
            .map(|name| name.to_string_lossy().to_ascii_lowercase())
            .unwrap_or_default();
        name == "dinput8.dll"
            || name == "modengine2_launcher.exe"
            || rel
                .components()
                .next()
                .map(|component| {
                    component
                        .as_os_str()
                        .to_string_lossy()
                        .eq_ignore_ascii_case("modengine2")
                })
                .unwrap_or(false)
    })
}

fn choose_root(entries: &[ArchiveEntry], fallback: &str) -> (Option<PathBuf>, String) {
    let firsts: HashSet<String> = entries
        .iter()
        .filter_map(|entry| first_component(&entry.rel))
        .collect();
    if firsts.len() != 1
        || !entries
            .iter()
            .any(|entry| entry.rel.components().count() > 1)
    {
        return (None, fallback.to_string());
    }

    let first = firsts
        .into_iter()
        .next()
        .unwrap_or_else(|| fallback.to_string());
    if first.eq_ignore_ascii_case(MODS_DIR) {
        let mut seconds = HashSet::new();
        let mut all_nested = true;
        for entry in entries {
            let parts: Vec<String> = entry
                .rel
                .components()
                .filter_map(|component| match component {
                    Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
                    _ => None,
                })
                .collect();
            if parts.len() < 2 {
                all_nested = false;
                break;
            }
            seconds.insert(parts[1].clone());
        }
        if all_nested && seconds.len() == 1 {
            let second = seconds
                .into_iter()
                .next()
                .unwrap_or_else(|| fallback.to_string());
            return (
                Some(PathBuf::from(MODS_DIR).join(&second)),
                sanitize_name(&second),
            );
        }
        return (Some(PathBuf::from(MODS_DIR)), fallback.to_string());
    }

    (Some(PathBuf::from(&first)), sanitize_name(&first))
}

fn stripped_rel(rel: &Path, strip: Option<&Path>) -> Option<PathBuf> {
    let stripped = match strip {
        Some(prefix) => rel.strip_prefix(prefix).ok()?.to_path_buf(),
        None => rel.to_path_buf(),
    };
    (!stripped.as_os_str().is_empty()).then_some(stripped)
}

fn first_component(path: &Path) -> Option<String> {
    path.components().find_map(|component| match component {
        Component::Normal(value) => Some(value.to_string_lossy().into_owned()),
        _ => None,
    })
}

fn is_engine_managed_dir(rel: &Path) -> bool {
    first_component(rel)
        .map(|first| {
            MANAGED_ENGINE_DIRS
                .iter()
                .any(|dir| first.eq_ignore_ascii_case(dir))
        })
        .unwrap_or(false)
}

/// Bonfire owns `modengine.toml` and rewrites it on launch, so an engine archive
/// never replaces one that already exists in the game folder.
fn is_existing_config(game: &Path, rel: &Path) -> bool {
    rel.components().count() == 1
        && rel
            .file_name()
            .map(|name| {
                name.to_string_lossy()
                    .eq_ignore_ascii_case("modengine.toml")
            })
            .unwrap_or(false)
        && game.join(rel).is_file()
}

fn is_protected_game_file(rel: &Path) -> bool {
    rel.file_name()
        .map(|name| {
            let name = name.to_string_lossy().to_ascii_lowercase();
            name == "darksoulsremastered.exe" || name == "start_protected_game.exe"
        })
        .unwrap_or(false)
}

fn is_dll(path: &Path) -> bool {
    path.extension()
        .map(|extension| extension.eq_ignore_ascii_case("dll"))
        .unwrap_or(false)
}

fn is_junk(path: &Path) -> bool {
    let first = first_component(path).unwrap_or_default();
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase())
        .unwrap_or_default();
    first.eq_ignore_ascii_case("__MACOSX") || name == ".ds_store" || name == "thumbs.db"
}

fn safe_relative(raw: &str) -> Option<PathBuf> {
    let normalized = raw.replace('\\', "/");
    if normalized.starts_with('/') {
        return None;
    }
    let mut path = PathBuf::new();
    for part in normalized.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains('\0') {
            return None;
        }
        if path.as_os_str().is_empty() && part.ends_with(':') {
            return None;
        }
        path.push(part);
    }
    (!path.as_os_str().is_empty()).then_some(path)
}

fn is_symlink<R: std::io::Read + ?Sized>(entry: &ZipFile<'_, R>) -> bool {
    #[cfg(unix)]
    {
        entry
            .unix_mode()
            .map(|mode| mode & 0o170000 == 0o120000)
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = entry;
        false
    }
}

fn validate_zip_path(path: &Path) -> Result<(), String> {
    if !path.is_file() {
        return Err(format!("Archive not found: {}", path.display()));
    }
    if path
        .extension()
        .map(|extension| extension.eq_ignore_ascii_case("zip"))
        != Some(true)
    {
        return Err("Choose a .zip archive. 7z and RAR are not supported.".to_string());
    }
    Ok(())
}

fn canonical_game_dir(game_dir: &str) -> Result<PathBuf, String> {
    if game_dir.trim().is_empty() {
        return Err("Choose the game folder first.".to_string());
    }
    let game = fs::canonicalize(expand_tilde(game_dir))
        .map_err(|error| format!("Game folder is not accessible: {error}"))?;
    if !game.is_dir() {
        return Err(format!("Game folder not found: {}", game.display()));
    }
    Ok(game)
}

fn archive_stem(path: &Path) -> String {
    let raw = path
        .file_stem()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| "mod".to_string());
    sanitize_name(&raw)
}

fn sanitize_name(raw: &str) -> String {
    let mut cleaned = String::new();
    for character in raw.chars() {
        if character.is_control()
            || matches!(
                character,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|'
            )
        {
            cleaned.push('-');
        } else {
            cleaned.push(character);
        }
    }
    let trimmed = cleaned.trim().trim_matches('.').trim();
    let name = if trimmed.is_empty() {
        "mod".to_string()
    } else {
        trimmed.to_string()
    };
    name.chars().take(80).collect()
}

fn staging_dir(parent: &Path, name: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_nanos())
        .unwrap_or(0);
    for attempt in 0..100 {
        let candidate = parent.join(format!(".{name}.install-{stamp}-{attempt}"));
        if !candidate.exists() {
            return candidate;
        }
    }
    parent.join(format!(".{name}.install-{stamp}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::TempDir;
    use zip::write::SimpleFileOptions;
    use zip::{CompressionMethod, ZipWriter};

    fn zip_with(path: &Path, files: &[(&str, &[u8])]) {
        let file = File::create(path).unwrap();
        let mut archive = ZipWriter::new(file);
        let options = SimpleFileOptions::default().compression_method(CompressionMethod::Stored);
        for (name, data) in files {
            archive.start_file(*name, options).unwrap();
            archive.write_all(data).unwrap();
        }
        archive.finish().unwrap();
    }

    fn game() -> (TempDir, String) {
        let temp = TempDir::new().unwrap();
        let game = temp.path().join("DARK SOULS REMASTERED");
        fs::create_dir_all(&game).unwrap();
        let game_str = game.to_string_lossy().into_owned();
        (temp, game_str)
    }

    #[test]
    fn installs_folder_mod_with_single_root() {
        let (temp, game) = game();
        let archive = temp.path().join("Classic Bonfire.zip");
        zip_with(
            &archive,
            &[
                ("Classic Bonfire/chr/c0000.anibnd.dcx", b"one"),
                ("Classic Bonfire/readme.txt", b"two"),
            ],
        );

        let installed = install_mod_zip(&game, &archive).unwrap();
        assert_eq!(installed.kind, ModInstallKind::Folder);
        assert_eq!(installed.name, "Classic Bonfire");
        assert_eq!(installed.path, "mods/Classic Bonfire");
        assert_eq!(installed.files, 2);
        assert!(Path::new(&game)
            .join("mods/Classic Bonfire/chr/c0000.anibnd.dcx")
            .is_file());
        assert!(Path::new(&game)
            .join("mods/Classic Bonfire/readme.txt")
            .is_file());
    }

    #[test]
    fn installs_mods_prefix_archive() {
        let (temp, game) = game();
        let archive = temp.path().join("Re-Remastered.zip");
        zip_with(
            &archive,
            &[
                ("mods/Re-Remastered/chr/c0000.anibnd.dcx", b"one"),
                ("mods/Re-Remastered/readme.txt", b"two"),
            ],
        );

        let installed = install_mod_zip(&game, &archive).unwrap();
        assert_eq!(installed.name, "Re-Remastered");
        assert_eq!(installed.path, "mods/Re-Remastered");
        assert!(Path::new(&game)
            .join("mods/Re-Remastered/chr/c0000.anibnd.dcx")
            .is_file());
    }

    #[test]
    fn installs_pure_dll_archive_into_dll_mods() {
        let (temp, game) = game();
        let archive = temp.path().join("SeamlessCoop.zip");
        zip_with(
            &archive,
            &[("SeamlessCoop.dll", b"dll"), ("extra.dll", b"dll2")],
        );

        let installed = install_mod_zip(&game, &archive).unwrap();
        assert_eq!(installed.kind, ModInstallKind::Dll);
        assert_eq!(installed.path, ACTIVE_DLL_DIR);
        assert!(Path::new(&game)
            .join(ACTIVE_DLL_DIR)
            .join("SeamlessCoop.dll")
            .is_file());
        assert!(Path::new(&game)
            .join(ACTIVE_DLL_DIR)
            .join("extra.dll")
            .is_file());
    }

    #[test]
    fn refuses_zip_slip_paths() {
        let (temp, game) = game();
        let archive = temp.path().join("evil.zip");
        zip_with(&archive, &[("../escape.dll", b"bad")]);

        let error = install_mod_zip(&game, &archive).unwrap_err();
        assert!(error.contains("Unsafe path"), "{error}");
        assert!(!temp.path().join("escape.dll").exists());
    }

    #[test]
    fn installs_modengine_archive_and_skips_mod_dirs() {
        let (temp, game) = game();
        let archive = temp.path().join("SimplifiedModEngine2.zip");
        zip_with(
            &archive,
            &[
                ("Simplified ModEngine 2/dinput8.dll", b"engine"),
                ("Simplified ModEngine 2/modengine.toml", b"config"),
                ("Simplified ModEngine 2/mods/README.txt", b"readme"),
                ("Simplified ModEngine 2/modengine2/modengine2.dll", b"core"),
            ],
        );

        let installed = install_modengine_zip(&game, &archive, false).unwrap();
        assert_eq!(installed.files, 3);
        assert!(installed.dinput8_present);
        assert!(installed.config_present);
        assert!(Path::new(&game).join("dinput8.dll").is_file());
        assert!(Path::new(&game).join("modengine2/modengine2.dll").is_file());
        assert!(!Path::new(&game).join("mods/README.txt").exists());
        assert!(Path::new(&game).join("mods").is_dir());
        assert!(Path::new(&game).join(ACTIVE_DLL_DIR).is_dir());
        assert!(Path::new(&game).join(INACTIVE_DLL_DIR).is_dir());
    }

    #[test]
    fn modengine_install_requires_marker_and_overwrite() {
        let (temp, game) = game();
        let wrong = temp.path().join("not-engine.zip");
        zip_with(&wrong, &[("readme.txt", b"no")]);
        assert!(install_modengine_zip(&game, &wrong, false).is_err());

        let engine = temp.path().join("engine.zip");
        zip_with(&engine, &[("dinput8.dll", b"one")]);
        install_modengine_zip(&game, &engine, false).unwrap();
        assert!(install_modengine_zip(&game, &engine, false).is_err());

        zip_with(&engine, &[("dinput8.dll", b"two")]);
        install_modengine_zip(&game, &engine, true).unwrap();
        assert_eq!(
            fs::read(Path::new(&game).join("dinput8.dll")).unwrap(),
            b"two"
        );
    }

    #[test]
    fn modengine_install_keeps_an_existing_config() {
        let (temp, game) = game();
        fs::write(Path::new(&game).join("modengine.toml"), b"bonfire").unwrap();
        let archive = temp.path().join("engine.zip");
        zip_with(
            &archive,
            &[("dinput8.dll", b"engine"), ("modengine.toml", b"archive")],
        );

        let installed = install_modengine_zip(&game, &archive, false).unwrap();
        assert_eq!(installed.files, 1);
        assert!(installed.config_present);
        assert_eq!(
            fs::read(Path::new(&game).join("modengine.toml")).unwrap(),
            b"bonfire"
        );
    }

    #[test]
    fn mod_installer_rejects_engine_archives() {
        let (temp, game) = game();
        let archive = temp.path().join("engine.zip");
        zip_with(
            &archive,
            &[
                ("dinput8.dll", b"engine"),
                ("modengine.toml", b"config"),
                ("modengine2/modengine2.dll", b"core"),
            ],
        );
        let error = install_mod_zip(&game, &archive).unwrap_err();
        assert!(error.contains("Install Mod Engine"), "{error}");
    }

    #[test]
    fn refuses_to_overwrite_the_game_executable() {
        let (temp, game) = game();
        let archive = temp.path().join("malicious.zip");
        zip_with(
            &archive,
            &[
                ("dinput8.dll", b"engine"),
                ("DarkSoulsRemastered.exe", b"replaced"),
            ],
        );
        let error = install_modengine_zip(&game, &archive, true).unwrap_err();
        assert!(error.contains("game executable"), "{error}");
    }
}
