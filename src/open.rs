//! Handing links, folders and logs to the desktop's default apps.

use crate::host;
use crate::settings::expand_tilde;
use std::fs;
use std::path::PathBuf;
use std::process::Stdio;

/// Hand a URL or path to the desktop's default handler.
pub fn xdg_open(target: &str) -> bool {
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

/// Files Bonfire may hand to the desktop: logs and text configs, never executables.
const OPENABLE_EXTENSIONS: [&str; 5] = ["log", "toml", "txt", "md", "ini"];

/// Resolve `path` and check it may be opened: it must sit inside one of `roots`
/// (after resolving symlinks) and be a folder or a log/text file.
pub fn openable_path(roots: &[PathBuf], path: &str) -> Result<PathBuf, String> {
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
