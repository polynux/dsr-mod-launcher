//! Made-up states for the README pictures, `--snap` and the tests. None of them
//! touches the disk or shows anything from this machine.

use crate::detect::RuntimeInstall;
use crate::fields::Row;
use crate::launch::Validation;
use crate::modengine::{DllFile, DllMods, ModInfo};
use crate::settings::{GamescopeScreen, RuntimeKind, Settings};
use crate::state::{Bonfire, Exit, Running, Spot};

pub type Scene = (&'static str, fn(&mut Bonfire));

pub const SCENES: &[Scene] = &[
    ("ready", ready),
    ("open", |state| {
        ready(state);
        state.open = Row::ALL.to_vec();
        state.validation.warnings = vec![
            "The Proton prefix does not exist yet. Proton will create it on the first launch."
                .into(),
        ];
    }),
    ("blocked", |state| {
        ready(state);
        state.validation.errors = vec![
            "Game folder not found: /home/player/.local/share/Steam/steamapps/common/DARK SOULS REMASTERED".into(),
            "Choose a Proton install (the `proton` script inside your Proton folder).".into(),
        ];
        state.validation.game_dir_exists = false;
        state.validation.game_exe_exists = false;
    }),
    ("blocked-open", |state| {
        ready(state);
        state.open = Row::ALL.to_vec();
        state.validation.errors = vec![
            "Choose a Proton install (the `proton` script inside your Proton folder).".into(),
            "Gamescope output resolution needs both width and height, or leave both at 0.".into(),
            "Could not parse arguments: missing closing quote".into(),
        ];
    }),
    ("wine", |state| {
        ready(state);
        state.settings.runtime = RuntimeKind::Wine;
        state.settings.proton_path = "/usr/bin/wine".into();
        state.settings.use_mod_engine = false;
        state.settings.use_gamescope = false;
        state.sync_edits();
        state.open = Row::ALL.to_vec();
    }),
    ("noengine", |state| {
        ready(state);
        state.validation.dinput8_present = false;
        state.validation.warnings = vec![
            "dinput8.dll was not found in the game folder. Install Simplified ModEngine 2 there, or mods will not load."
                .into(),
        ];
        state.open = vec![Row::ModEngine];
    }),
    ("runtimes", |state| {
        ready(state);
        state
            .runtimes
            .extend((1..=40).rev().map(|i| RuntimeInstall {
                name: format!("GE-Proton8-{i}"),
                path: format!(
                    "/home/player/.local/share/Steam/compatibilitytools.d/GE-Proton8-{i}/proton"
                ),
                kind: RuntimeKind::Proton,
            }));
        state.open = vec![Row::Runtime];
        state.runtime_menu = true;
    }),
    ("display", |state| {
        ready(state);
        state.open = vec![Row::Display];
    }),
    ("running", |state| {
        ready(state);
        state.running = Some(Running {
            pid: 48213,
            log: "/logs/launch.log".into(),
        });
    }),
    ("exited", |state| {
        ready(state);
        state.last_exit = Some(Exit {
            code: Some(1),
            log: "/logs/launch.log".into(),
        });
        state.say(
            Spot::Mods,
            "Installed Classic Bonfire into mods/Classic Bonfire/ (12 files, 3.4 MiB).",
        );
    }),
    ("empty", |state| {
        ready(state);
        state.settings = Settings::default();
        state.sync_edits();
        state.mods.clear();
        state.dlls = DllMods::default();
        state.validation = Validation {
            errors: vec![
                "Choose the Dark Souls: Remastered game folder.".into(),
                "Choose a Proton install (the `proton` script inside your Proton folder).".into(),
            ],
            ..Validation::default()
        };
    }),
    ("many", |state| {
        ready(state);
        state.mods.push(ModInfo {
            name: "A 4K community texture pack, v2.3, with a very long folder name".into(),
            path: "mods/A 4K community texture pack".into(),
            enabled: false,
        });
        state.mods.extend((1..=60).map(|i| ModInfo {
            name: format!("Demo mod {i}"),
            path: format!("mods/Demo mod {i}"),
            enabled: i % 3 == 0,
        }));
    }),
];

fn ready(state: &mut Bonfire) {
    let game = "/home/player/.local/share/Steam/steamapps/common/DARK SOULS REMASTERED";
    let proton = "/home/player/.local/share/Steam/compatibilitytools.d/GE-Proton9-20/proton";
    state.settings = Settings {
        game_dir: game.into(),
        proton_path: proton.into(),
        compat_data: "/home/player/.local/share/Steam/steamapps/compatdata/570940".into(),
        steam_root: "/home/player/.local/share/Steam".into(),
        wine_prefix: "/home/player/.local/share/bonfire/wineprefix".into(),
        use_gamescope: true,
        gamescope_output_width: 2560,
        gamescope_output_height: 1440,
        gamescope_fps: 60,
        gamescope_screen: GamescopeScreen::Fullscreen,
        ..Settings::default()
    };
    state.sync_edits();
    state.mark_saved();
    let entry = |name: &str, enabled| ModInfo {
        name: name.into(),
        path: format!("mods/{name}"),
        enabled,
    };
    state.mods = vec![
        entry("Classic Bonfire", true),
        entry("Daughters of Ash", true),
        entry("Prepare to Die Again", false),
        entry("Re-Remastered textures", false),
    ];
    let dll = |name: &str| DllFile {
        name: name.into(),
        path: format!("/games/{name}"),
    };
    state.dlls = DllMods {
        active: vec![dll("DSFix.dll")],
        inactive: vec![dll("PvPWatchdog.dll")],
    };
    let runtime = |name: &str, path: &str, kind| RuntimeInstall {
        name: name.into(),
        path: path.into(),
        kind,
    };
    state.runtimes = vec![
        runtime("GE-Proton9-20", proton, RuntimeKind::Proton),
        runtime(
            "Proton 9.0 (Beta)",
            "/home/player/.local/share/Steam/steamapps/common/Proton 9.0/proton",
            RuntimeKind::Proton,
        ),
        runtime("System Wine", "/usr/bin/wine", RuntimeKind::Wine),
    ];
    state.validation = Validation {
        effective_dll_overrides: "dinput8=n,b".into(),
        command: format!(
            "cd '{game}' && WINEDLLOVERRIDES=dinput8=n,b STEAM_COMPAT_DATA_PATH=/home/player/.local/share/Steam/steamapps/compatdata/570940 /usr/bin/gamescope -W 2560 -H 1440 -r 60 -f -- {proton} run '{game}/DarkSoulsRemastered.exe'"
        ),
        game_dir_exists: true,
        game_exe_exists: true,
        dinput8_present: true,
        gamescope_available: true,
        ..Validation::default()
    };
}
