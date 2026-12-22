//! Spawning host programs (Proton, Wine, gamescope, xdg-open) from inside an AppImage.
//!
//! The AppImage runtime points `LD_LIBRARY_PATH`, `XDG_DATA_DIRS`, GTK/GIO/GStreamer
//! module paths and friends at the bundled libraries under `$APPDIR`. Children that
//! inherit those variables load the wrong libraries: Proton's Python, Wine, gamescope
//! and the user's browser can crash or misbehave. Every child process therefore gets
//! an environment with the AppImage entries removed.

use std::env;
use std::ffi::OsStr;
use std::process::Command;

/// Variables the AppImage runtime adds that mean nothing to child processes.
const APPIMAGE_MARKERS: [&str; 4] = ["APPDIR", "APPIMAGE", "ARGV0", "OWD"];

/// A `Command` whose environment is safe for host programs.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    let mut command = Command::new(program);
    let appdir = env::var("APPDIR").unwrap_or_default();
    // `env::vars()` panics on non-UTF-8 entries; those cannot name APPDIR
    // paths we know how to rewrite, so they are passed through untouched.
    let vars = env::vars_os()
        .filter_map(|(key, value)| Some((key.into_string().ok()?, value.into_string().ok()?)));
    for (key, value) in env_fixups(vars, &appdir) {
        match value {
            Some(value) => command.env(key, value),
            None => command.env_remove(key),
        };
    }
    command
}

/// Changes needed to strip `appdir` from an environment: `Some(value)` replaces a
/// variable, `None` removes it. Returns nothing when not running from an AppImage.
pub fn env_fixups(
    vars: impl IntoIterator<Item = (String, String)>,
    appdir: &str,
) -> Vec<(String, Option<String>)> {
    let appdir = appdir.trim_end_matches('/');
    if appdir.is_empty() {
        return Vec::new();
    }

    let inside = |entry: &str| entry == appdir || entry.starts_with(&format!("{appdir}/"));
    let mut fixups = Vec::new();

    for (key, value) in vars {
        if APPIMAGE_MARKERS.contains(&key.as_str()) {
            fixups.push((key, None));
            continue;
        }
        if !value.contains(appdir) {
            continue;
        }

        let kept: Vec<&str> = value
            .split(':')
            .filter(|entry| !entry.is_empty() && !inside(entry))
            .collect();
        if kept.is_empty() {
            fixups.push((key, None));
        } else {
            let joined = kept.join(":");
            if joined != value {
                fixups.push((key, Some(joined)));
            }
        }
    }

    fixups
}

#[cfg(test)]
mod tests {
    use super::env_fixups;

    fn vars(pairs: &[(&str, &str)]) -> Vec<(String, String)> {
        pairs
            .iter()
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .collect()
    }

    #[test]
    fn does_nothing_outside_an_appimage() {
        let env = vars(&[("LD_LIBRARY_PATH", "/tmp/.mount_x/usr/lib")]);
        assert!(env_fixups(env, "").is_empty());
    }

    #[test]
    fn strips_appdir_entries_and_markers() {
        let appdir = "/tmp/.mount_BonfiX";
        let env = vars(&[
            ("APPDIR", appdir),
            ("APPIMAGE", "/home/me/Bonfire.AppImage"),
            ("PATH", "/tmp/.mount_BonfiX/usr/bin:/usr/local/bin:/usr/bin"),
            ("LD_LIBRARY_PATH", "/tmp/.mount_BonfiX/usr/lib"),
            ("XDG_DATA_DIRS", "/tmp/.mount_BonfiX/usr/share:/usr/share"),
            (
                "GDK_PIXBUF_MODULE_FILE",
                "/tmp/.mount_BonfiX/usr/lib/loaders.cache",
            ),
            ("HOME", "/home/me"),
            ("SIMILAR", "/tmp/.mount_BonfiXYZ/other"),
        ]);
        let mut fixups = env_fixups(env, appdir);
        fixups.sort();
        assert_eq!(
            fixups,
            vec![
                ("APPDIR".to_string(), None),
                ("APPIMAGE".to_string(), None),
                ("GDK_PIXBUF_MODULE_FILE".to_string(), None),
                ("LD_LIBRARY_PATH".to_string(), None),
                (
                    "PATH".to_string(),
                    Some("/usr/local/bin:/usr/bin".to_string())
                ),
                ("XDG_DATA_DIRS".to_string(), Some("/usr/share".to_string())),
            ]
        );
    }
}
