//! What the window shows, and everything a click can do to it.

use crate::detect;
use crate::launch::{self, Validation};
use crate::modengine::{self, DllMods, ModInfo};
use crate::settings::{Settings, expand_tilde};
use rune::{AppHandle, FileDialogOptions, FileDialogResult, TextEdit, Tx};
use std::path::{Path, PathBuf};

pub struct Running {
    pub pid: u32,
    pub log: String,
}

pub struct Exit {
    pub code: Option<i32>,
    pub log: String,
}

/// The Setup rows, in order. Only `Game` can be edited in this prototype.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row {
    Game,
    Runtime,
    ModEngine,
    Display,
    Command,
}

pub struct Issue {
    pub text: String,
    pub blocking: bool,
    pub row: Row,
}

pub struct Bonfire {
    pub settings: Settings,
    config_dir: PathBuf,
    pub mods: Vec<ModInfo>,
    pub dlls: DllMods,
    pub validation: Validation,
    pub game_dir: TextEdit,
    pub game_exe: TextEdit,
    pub game_open: bool,
    pub running: Option<Running>,
    pub last_exit: Option<Exit>,
    /// The last action that failed.
    pub error: Option<String>,
    /// Reaches the window from the thread that waits for the game.
    pub handle: Option<AppHandle<Bonfire>>,
}

impl Bonfire {
    /// Load the saved settings, or detect them on a first run as the Tauri app does.
    pub fn load(config_dir: PathBuf) -> Self {
        let first_run = !config_dir.join("settings.json").is_file();
        let mut settings = Settings::load(&config_dir).unwrap_or_default();
        if first_run {
            detect::apply_defaults(&mut settings);
        }
        let mut state = Self {
            game_dir: TextEdit::new(settings.game_dir.clone()),
            game_exe: TextEdit::new(settings.game_exe.clone()),
            settings,
            config_dir,
            mods: Vec::new(),
            dlls: DllMods::default(),
            validation: Validation::default(),
            game_open: false,
            running: None,
            last_exit: None,
            error: None,
            handle: None,
        };
        state.refresh();
        state
    }

    /// Read the game folder again and check the settings.
    pub fn refresh(&mut self) {
        self.mods = modengine::scan_mods(&self.settings.game_dir, &self.settings.enabled_mods);
        self.dlls = modengine::scan_dlls(&self.settings.game_dir);
        self.validation = launch::validate(&self.settings);
    }

    pub fn save(&mut self) {
        self.error = self.settings.save(&self.config_dir).err();
    }

    /// Take over what was typed in the Game row. Saving waits for the field to lose focus.
    pub fn fields_changed(&mut self) {
        self.settings.game_dir = self.game_dir.text.trim().to_string();
        self.settings.game_exe = self.game_exe.text.trim().to_string();
        self.refresh();
    }

    pub fn toggle_mod(&mut self, path: &str) {
        let enabled = &mut self.settings.enabled_mods;
        if let Some(index) = enabled.iter().position(|entry| entry == path) {
            enabled.remove(index);
        } else {
            enabled.push(path.to_string());
            enabled.sort();
        }
        self.save();
        self.refresh();
    }

    pub fn toggle_dll(&mut self, path: &str, active: bool) {
        self.error = modengine::set_dll_active(&self.settings.game_dir, path, active).err();
        self.refresh();
    }

    pub fn launch(&mut self) {
        if self.running.is_some() {
            return;
        }
        self.save();
        self.refresh();
        if self.error.is_some() || !self.validation.errors.is_empty() {
            return;
        }
        if self.settings.use_mod_engine
            && let Err(error) = modengine::write_config(&self.settings)
        {
            self.error = Some(error);
            return;
        }

        self.last_exit = None;
        let handle = self.handle.clone();
        let spawned = launch::spawn(&self.settings, &self.config_dir, move |code| {
            if let Some(handle) = handle {
                handle.update(move |state, _| state.game_exited(code));
            }
        });
        match spawned {
            Ok(game) => {
                self.running = Some(Running {
                    pid: game.pid,
                    log: game.log_path,
                });
            }
            Err(error) => self.error = Some(error),
        }
        self.refresh();
    }

    pub fn game_exited(&mut self, code: Option<i32>) {
        if let Some(game) = self.running.take() {
            self.last_exit = Some(Exit {
                code,
                log: game.log,
            });
        }
    }

    pub fn issues(&self) -> Vec<Issue> {
        let issue = |blocking| {
            move |text: &String| Issue {
                text: text.replace('`', ""),
                blocking,
                row: row_for(text),
            }
        };
        let errors = self.validation.errors.iter().map(issue(true));
        let warnings = self.validation.warnings.iter().map(issue(false));
        errors.chain(warnings).collect()
    }

    pub fn can_launch(&self) -> bool {
        self.running.is_none() && self.validation.errors.is_empty()
    }
}

/// The Setup row that fixes a backend message. The paths after ": " are left out
/// so a folder name can't pick the row.
fn row_for(message: &str) -> Row {
    let text = message
        .split(": /")
        .next()
        .unwrap_or(message)
        .to_lowercase();
    let has = |words: &[&str]| words.iter().any(|word| text.contains(word));
    if has(&["dinput8.dll", "mod engine config"]) {
        Row::ModEngine
    } else if has(&["proton", "wine binary", "steam root"]) {
        Row::Runtime
    } else if has(&["gamescope", "resolution"]) {
        Row::Display
    } else if has(&["parse arguments", "%command%"]) {
        Row::Command
    } else {
        Row::Game
    }
}

/// Open the Game row with the cursor in its first field.
pub fn edit_game(state: &mut Bonfire, tx: &mut Tx) {
    state.game_open = true;
    tx.focus("game-dir", true);
    tx.scroll_into_view("game-dir");
}

pub fn browse_game_dir(_: &mut Bonfire, tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Choose the game folder".into(),
        ..FileDialogOptions::default()
    };
    tx.open_folder(options, |state: &mut Bonfire, picked, _| {
        state.picked_game_dir(picked);
    });
}

pub fn browse_game_exe(state: &mut Bonfire, tx: &mut Tx) {
    let folder = expand_tilde(&state.settings.game_dir);
    let options = FileDialogOptions {
        title: "Choose the game executable".into(),
        directory: folder.is_dir().then_some(folder),
        ..FileDialogOptions::default()
    }
    .filter("Windows programs", &["exe"]);
    tx.open_file(options, |state: &mut Bonfire, picked, _| {
        state.picked_game_exe(picked);
    });
}

impl Bonfire {
    fn picked(&mut self, picked: FileDialogResult) -> Option<PathBuf> {
        match picked {
            Ok(path) => path,
            Err(error) => {
                self.error = Some(format!("The file picker didn't open: {}", error.0));
                None
            }
        }
    }

    pub fn picked_game_dir(&mut self, picked: FileDialogResult) {
        if let Some(path) = self.picked(picked) {
            self.game_dir = TextEdit::new(path.to_string_lossy());
            self.fields_changed();
            self.save();
        }
    }

    pub fn picked_game_exe(&mut self, picked: FileDialogResult) {
        if let Some(path) = self.picked(picked) {
            // Kept relative when it sits in the game folder, so moving the game doesn't break it.
            let game = expand_tilde(&self.settings.game_dir);
            let shown: &Path = path.strip_prefix(&game).unwrap_or(&path);
            self.game_exe = TextEdit::new(shown.to_string_lossy());
            self.fields_changed();
            self.save();
        }
    }
}

/// Made-up states for `--snap` and the tests. None of them touches the disk.
pub const SCENES: &[(&str, fn(&mut Bonfire))] = &[
    ("ready", demo),
    ("open", |state| {
        demo(state);
        state.game_open = true;
    }),
    ("blocked", |state| {
        demo(state);
        state.validation.errors = vec![
            "Game folder not found: /games/DARK SOULS REMASTERED".into(),
            "Choose a Proton install (the `proton` script inside your Proton folder).".into(),
        ];
    }),
    ("running", |state| {
        demo(state);
        state.running = Some(Running {
            pid: 48213,
            log: String::new(),
        });
    }),
    ("exited", |state| {
        demo(state);
        state.last_exit = Some(Exit {
            code: Some(1),
            log: String::new(),
        });
    }),
    ("many", |state| {
        demo(state);
        state.mods.extend((1..=60).map(|i| ModInfo {
            name: format!("Demo mod {i}"),
            path: format!("mods/Demo mod {i}"),
            enabled: i % 3 == 0,
        }));
    }),
];

fn demo(state: &mut Bonfire) {
    use crate::modengine::DllFile;
    use crate::settings::GamescopeScreen;

    let game = "/games/DARK SOULS REMASTERED";
    state.settings = Settings {
        game_dir: game.into(),
        proton_path: "/steam/compatibilitytools.d/GE-Proton9-20/proton".into(),
        use_gamescope: true,
        gamescope_output_width: 2560,
        gamescope_output_height: 1440,
        gamescope_fps: 60,
        gamescope_screen: GamescopeScreen::Fullscreen,
        ..Settings::default()
    };
    state.game_dir = TextEdit::new(game);
    state.game_exe = TextEdit::new(state.settings.game_exe.clone());
    let entry = |name: &str, enabled| ModInfo {
        name: name.into(),
        path: format!("mods/{name}"),
        enabled,
    };
    state.mods = vec![
        entry("Classic Bonfire", true),
        entry("Daughters of Ash", true),
        entry("Prepare to Die Again", false),
        entry(
            "Re-Remastered textures (4K, community pack v2.3 with a long folder name)",
            false,
        ),
    ];
    let dll = |name: &str| DllFile {
        name: name.into(),
        path: format!("/games/{name}"),
    };
    state.dlls = DllMods {
        active: vec![dll("DSFix.dll")],
        inactive: vec![dll("PvPWatchdog.dll")],
    };
    state.validation = Validation {
        warnings: vec![
            "The Proton prefix does not exist yet. Proton will create it on the first launch."
                .into(),
        ],
        game_dir_exists: true,
        game_exe_exists: true,
        dinput8_present: true,
        gamescope_available: true,
        ..Validation::default()
    };
    state.running = None;
    state.last_exit = None;
    state.error = None;
}
