//! What the window shows, and everything a click can do to it.

use crate::detect::{self, Detections, RuntimeInstall};
use crate::fields::{Field, Fix, Issue, Pick, Row, runtime_name};
use crate::install::{self, EngineInstall, ModInstall, ModInstallKind};
use crate::launch::{self, Validation};
use crate::modengine::{self, DllMods, ModInfo};
use crate::open;
use crate::settings::{RuntimeKind, Settings, expand_tilde};
use rune::{AppHandle, FileDialogOptions, FileDialogResult, TextEdit, Tx};
use std::path::{Path, PathBuf};

pub const NEXUS_URL: &str = "https://www.nexusmods.com/darksoulsremastered/mods/766?tab=files";

pub struct Running {
    pub pid: u32,
    pub log: String,
}

pub struct Exit {
    pub code: Option<i32>,
    pub log: String,
}

/// Places that report how the last action there went.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spot {
    Mods,
    Setup,
    Engine,
    EngineConfig,
    Command,
}

const SPOTS: usize = 5;

#[derive(Clone, PartialEq, Debug)]
pub struct Message {
    pub text: String,
    pub failed: bool,
}

pub struct Bonfire {
    pub settings: Settings,
    /// What settings.json holds.
    saved: Settings,
    config_dir: PathBuf,
    pub mods: Vec<ModInfo>,
    pub dlls: DllMods,
    pub validation: Validation,
    /// Detected Proton and Wine installs.
    pub runtimes: Vec<RuntimeInstall>,
    /// The list of detected installs is showing.
    pub runtime_menu: bool,
    /// One editor per `Field`, in the order of `Field::ALL`.
    edits: Vec<TextEdit>,
    /// The Setup rows that are open.
    pub open: Vec<Row>,
    /// Whether installing Mod Engine may replace its existing files.
    pub overwrite_engine: bool,
    /// An install or a detection is under way.
    pub busy: bool,
    pub running: Option<Running>,
    pub last_exit: Option<Exit>,
    /// Closing was put off because saving failed, and nothing was saved since.
    close_warned: bool,
    /// Why the last launch or save failed.
    pub error: Option<String>,
    messages: [Option<Message>; SPOTS],
    /// Reaches the window from other threads. Without it, as in the tests, slow
    /// work runs in place.
    pub handle: Option<AppHandle<Bonfire>>,
}

impl Bonfire {
    /// Load the saved settings, or detect them on a first run.
    pub fn load(config_dir: PathBuf) -> Self {
        let first_run = !config_dir.join("settings.json").is_file();
        let loaded = Settings::load(&config_dir);
        let damaged = !first_run && loaded.is_none();
        let mut settings = loaded.unwrap_or_default();
        if first_run {
            detect::apply_defaults(&mut settings);
        }
        let mut state = Self {
            saved: settings.clone(),
            settings,
            config_dir,
            mods: Vec::new(),
            dlls: DllMods::default(),
            validation: Validation::default(),
            runtimes: Vec::new(),
            runtime_menu: false,
            edits: Vec::new(),
            open: Vec::new(),
            overwrite_engine: false,
            busy: false,
            running: None,
            last_exit: None,
            close_warned: false,
            error: None,
            messages: [const { None }; SPOTS],
            handle: None,
        };
        // The logs folder exists up front so "Open logs folder" works before a launch.
        let _ = std::fs::create_dir_all(state.config_dir.join("logs"));
        if first_run {
            state.save();
        }
        if damaged {
            state.keep_damaged_settings();
        }
        state.sync_edits();
        state.refresh();
        state
    }

    /// Set the unreadable settings.json aside, so the next save doesn't destroy it.
    fn keep_damaged_settings(&mut self) {
        let file = self.config_dir.join("settings.json");
        // Never replace a file that was set aside before.
        let kept = (1..)
            .map(|n| self.config_dir.join(format!("settings.json.damaged-{n}")))
            .find(|path| !path.exists())
            .expect("a free name");
        self.error = Some(match std::fs::rename(&file, &kept) {
            Ok(()) => format!(
                "The settings file couldn't be read, so Bonfire started with the defaults. The old file is kept as {}.",
                kept.display()
            ),
            Err(error) => format!("The settings file couldn't be read or set aside: {error}"),
        });
    }

    /// Save what isn't saved yet before the window closes. When that fails, the
    /// window stays open once to say so; when it fails again, it closes.
    pub fn may_close(&mut self) -> bool {
        let done = self.is_saved() || self.save() || self.close_warned;
        self.close_warned = !done;
        done
    }

    /// Read the game folder again and check the settings.
    pub fn refresh(&mut self) {
        self.mods = modengine::scan_mods(&self.settings.game_dir, &self.settings.enabled_mods);
        self.dlls = modengine::scan_dlls(&self.settings.game_dir);
        self.validation = launch::validate(&self.settings);
    }

    pub fn save(&mut self) -> bool {
        self.error = self.settings.save(&self.config_dir).err();
        if self.error.is_none() {
            self.mark_saved();
            self.close_warned = false;
        }
        self.error.is_none()
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.settings.clone();
    }

    pub fn is_saved(&self) -> bool {
        self.saved == self.settings
    }

    /// Change a setting from a switch or a choice: saved and checked at once.
    pub fn change(&mut self, change: impl FnOnce(&mut Settings)) {
        change(&mut self.settings);
        self.save();
        self.refresh();
    }

    /* ── Text fields ───────────────────────────────────────── */

    pub fn edit(&self, field: Field) -> &TextEdit {
        &self.edits[field as usize]
    }

    pub fn edit_mut(&mut self, field: Field) -> &mut TextEdit {
        &mut self.edits[field as usize]
    }

    /// Fill the text fields from the settings.
    pub fn sync_edits(&mut self) {
        self.edits = Field::ALL
            .iter()
            .map(|field| TextEdit::new(field.read(&self.settings)))
            .collect();
    }

    /// Take over what was typed, and save it.
    pub fn typed(&mut self, field: Field) {
        let edit = &mut self.edits[field as usize];
        if field.is_number() && !edit.text.bytes().all(|c| c.is_ascii_digit()) {
            let digits: String = edit.text.chars().filter(char::is_ascii_digit).collect();
            edit.amend_text(digits);
        }
        let text = edit.text.clone();
        self.change(|settings| field.write(settings, &text));
    }

    /// The detected installs of the kind in use.
    pub fn installs(&self) -> impl Iterator<Item = &RuntimeInstall> {
        let kind = self.settings.runtime;
        self.runtimes
            .iter()
            .filter(move |install| install.kind == kind)
    }

    /// What to call the Proton or Wine in use; empty when none is chosen.
    pub fn runtime_name(&self) -> String {
        self.installs()
            .find(|install| install.path == self.settings.proton_path)
            .map_or_else(
                || runtime_name(&self.settings),
                |install| install.name.clone(),
            )
    }

    pub fn choose_runtime(&mut self, path: &str) {
        self.runtime_menu = false;
        self.set_field(Field::RuntimePath, path);
        self.save();
        self.refresh();
    }

    fn set_field(&mut self, field: Field, value: &str) {
        field.write(&mut self.settings, value);
        self.edits[field as usize] = TextEdit::new(value);
    }

    pub fn picked(&mut self, field: Field, picked: FileDialogResult) {
        let path = match picked {
            Ok(Some(path)) => path,
            Ok(None) => return,
            Err(error) => {
                self.error = Some(format!("The file picker didn't open: {}", error.0));
                return;
            }
        };
        // Kept relative when it sits in the game folder, so moving the game doesn't break it.
        let game = expand_tilde(&self.settings.game_dir);
        let shown: &Path = match field.pick() {
            Some(Pick::Exe) => path.strip_prefix(&game).unwrap_or(&path),
            _ => &path,
        };
        self.set_field(field, &shown.to_string_lossy());
        self.save();
        self.refresh();
    }

    /* ── Setup rows, problems and messages ─────────────────── */

    pub fn is_open(&self, row: Row) -> bool {
        self.open.contains(&row)
    }

    pub fn toggle_row(&mut self, row: Row) {
        if self.is_open(row) {
            self.open.retain(|open| *open != row);
        } else {
            self.open.push(row);
        }
    }

    pub fn issues(&self) -> Vec<Issue> {
        let issue = |blocking| move |text: &String| Issue::new(text, blocking, &self.settings);
        let errors = self.validation.errors.iter().map(issue(true));
        let warnings = self.validation.warnings.iter().map(issue(false));
        errors.chain(warnings).collect()
    }

    pub fn message(&self, spot: Spot) -> Option<&Message> {
        self.messages[spot as usize].as_ref()
    }

    pub fn say(&mut self, spot: Spot, text: impl Into<String>) {
        self.report(spot, Ok(text.into()));
    }

    fn report(&mut self, spot: Spot, result: Result<String, String>) {
        let failed = result.is_err();
        let (Ok(text) | Err(text)) = result;
        self.messages[spot as usize] = Some(Message { text, failed });
    }

    /* ── Mods ──────────────────────────────────────────────── */

    pub fn has_game(&self) -> bool {
        !self.settings.game_dir.is_empty()
    }

    pub fn toggle_mod(&mut self, path: &str) {
        self.change(|settings| {
            let enabled = &mut settings.enabled_mods;
            if let Some(index) = enabled.iter().position(|entry| entry == path) {
                enabled.remove(index);
            } else {
                enabled.push(path.to_string());
                enabled.sort();
            }
        });
    }

    pub fn toggle_dll(&mut self, path: &str, active: bool) {
        let name = crate::fields::file_name(path).to_string();
        let folder = if active { "dllMods/" } else { "InactiveDLLs/" };
        let moved = modengine::set_dll_active(&self.settings.game_dir, path, active)
            .map(|()| format!("{name} moved to {folder}."));
        self.report(Spot::Mods, moved);
        self.refresh();
    }

    pub fn refresh_mods(&mut self) {
        if self.save() {
            self.refresh();
            self.say(Spot::Mods, "Mod list refreshed.");
        }
    }

    /* ── Slow work ─────────────────────────────────────────── */

    /// Run `work` off the window's thread, then `done` on it.
    fn background<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Bonfire, T) + Send + 'static,
    ) {
        let Some(handle) = self.handle.clone() else {
            return done(self, work());
        };
        let started = rune::task::spawn("bonfire", move || {
            let result = work();
            handle.update(move |state, _| done(state, result));
        });
        if let Err(error) = started {
            self.busy = false;
            self.error = Some(format!("Could not start the work: {error}"));
        }
    }

    /// `background` work that blocks launching and other such work meanwhile.
    fn exclusive<T: Send + 'static>(
        &mut self,
        work: impl FnOnce() -> T + Send + 'static,
        done: impl FnOnce(&mut Bonfire, T) + Send + 'static,
    ) {
        self.busy = true;
        self.background(work, |state, result| {
            state.busy = false;
            done(state, result);
        });
    }

    pub fn install_mod(&mut self, archive: PathBuf) {
        if self.busy || !self.has_game() || !self.save() {
            return;
        }
        let name = file_label(&archive);
        self.say(Spot::Mods, format!("Installing {name}…"));
        let game = self.settings.game_dir.clone();
        let folder = game.clone();
        self.exclusive(
            move || install::install_mod_zip(&folder, &archive),
            move |state, result| {
                let report = result
                    .map(|installed| state.mod_installed(&installed, &game))
                    .map_err(|error| format!("Couldn't install {name}: {error}"));
                state.report(Spot::Mods, report);
            },
        );
    }

    pub fn mod_installed(&mut self, installed: &ModInstall, game: &str) -> String {
        if self.settings.game_dir != game {
            return moved_on(&installed.name, game);
        }
        let folder = installed.kind == ModInstallKind::Folder;
        if folder && !self.settings.enabled_mods.contains(&installed.path) {
            self.settings.enabled_mods.push(installed.path.clone());
            self.settings.enabled_mods.sort();
        }
        self.save();
        self.refresh();

        let place = if folder { &installed.path } else { "dllMods" };
        let done = format!(
            "Installed {} into {place}/ ({}).",
            installed.name,
            size_label(installed.files, installed.bytes)
        );
        if !self.settings.use_mod_engine {
            format!("{done} Mod Engine is off, so it won't load.")
        } else if folder && let Err(error) = modengine::write_config(&self.settings) {
            format!("{done} The Mod Engine config was not written: {error}")
        } else {
            done
        }
    }

    pub fn install_engine(&mut self, archive: PathBuf) {
        if self.busy || !self.has_game() || !self.save() {
            return;
        }
        let name = file_label(&archive);
        self.say(Spot::Engine, format!("Extracting {name}…"));
        let game = self.settings.game_dir.clone();
        let overwrite = self.overwrite_engine;
        let folder = game.clone();
        self.exclusive(
            move || install::install_modengine_zip(&folder, &archive, overwrite),
            move |state, result| {
                let report = result.map(|installed| state.engine_installed(&installed, &game));
                state.report(Spot::Engine, report);
            },
        );
    }

    pub fn engine_installed(&mut self, installed: &EngineInstall, game: &str) -> String {
        if self.settings.game_dir != game {
            return moved_on("Mod Engine", game);
        }
        self.change(|settings| settings.use_mod_engine = true);
        let mut done = format!(
            "Installed {}.",
            size_label(installed.files, installed.bytes)
        );
        if !installed.dinput8_present {
            done += " The archive did not contain dinput8.dll, so Mod Engine will not load.";
        }
        // Bonfire owns modengine.toml: regenerate it so it lists the mods/ folders.
        if let Err(error) = modengine::write_config(&self.settings) {
            done += &format!(" The Mod Engine config was not written: {error}");
        }
        done
    }

    pub fn write_engine_config(&mut self) {
        if !self.save() {
            return;
        }
        let written = modengine::write_config(&self.settings).map(|path| format!("Wrote {path}"));
        self.report(Spot::EngineConfig, written);
    }

    /// List the Proton and Wine installs without changing any setting.
    pub fn find_runtimes(&mut self) {
        let settings = self.settings.clone();
        self.background(
            move || detect::detect(&settings).runtimes,
            |state, runtimes| {
                // Detect installs may have been faster.
                if state.runtimes.is_empty() {
                    state.runtimes = runtimes;
                }
            },
        );
    }

    pub fn detect(&mut self) {
        if self.busy {
            return;
        }
        self.say(Spot::Setup, "Detecting…");
        let settings = self.settings.clone();
        self.exclusive(move || detect::detect(&settings), Self::detected);
    }

    /// Fill in what is missing or broken; never replace a value that works.
    pub fn detected(&mut self, found: Detections) {
        let mut filled = Vec::new();
        let mut fill = |state: &mut Bonfire, field: Field, value: Option<&String>, name| {
            if let Some(value) = value.filter(|value| !value.is_empty()) {
                state.set_field(field, value);
                filled.push(name);
            }
        };

        if !self.validation.game_dir_exists {
            fill(self, Field::GameDir, found.game_dirs.first(), "game folder");
        }
        if self.settings.proton_path.is_empty() {
            let best = found
                .runtimes
                .iter()
                .find(|install| install.kind == RuntimeKind::Proton)
                .or(found.runtimes.first());
            if let Some(install) = best {
                self.settings.runtime = install.kind;
                fill(self, Field::RuntimePath, Some(&install.path), "runtime");
            }
        }
        if self.settings.compat_data.is_empty() {
            let value = Some(&found.suggested_compat_data);
            fill(self, Field::CompatData, value, "Proton prefix");
        }
        if self.settings.steam_root.is_empty() {
            let value = found.steam_roots.first();
            fill(self, Field::SteamRoot, value, "Steam folder");
        }
        if self.settings.wine_prefix.is_empty() {
            let value = Some(&found.wine_prefix);
            fill(self, Field::WinePrefix, value, "Wine prefix");
        }
        let gamescope = &self.settings.gamescope_path;
        if (gamescope.is_empty()
            || gamescope == "gamescope"
            || (self.settings.use_gamescope && !self.validation.gamescope_available))
            && found.gamescope_path.as_ref() != Some(gamescope)
        {
            let value = found.gamescope_path.as_ref();
            fill(self, Field::GamescopePath, value, "gamescope");
        }
        if self.settings.steam_root.is_empty() && self.settings.steam_integration {
            self.settings.steam_integration = false;
            filled.push("Steam integration off");
        }

        let mut report = match found.game_dirs.len() {
            0 => "No Steam install of the game found. Set the game folder by hand.".to_string(),
            games => format!(
                "Found {} and {}.",
                plural(games, "game install"),
                plural(found.runtimes.len(), "runtime")
            ),
        };
        if !filled.is_empty() {
            report += &format!(" Filled in: {}.", filled.join(", "));
        }
        self.runtimes = found.runtimes;
        self.save();
        self.refresh();
        self.say(Spot::Setup, report);
    }

    /* ── Launching ─────────────────────────────────────────── */

    pub fn can_launch(&self) -> bool {
        self.running.is_none() && !self.busy && self.validation.errors.is_empty()
    }

    pub fn launch(&mut self) {
        if self.running.is_some() || self.busy || !self.save() {
            return;
        }
        self.refresh();
        if !self.validation.errors.is_empty() {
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

    /* ── Opening things outside Bonfire ────────────────────── */

    pub fn open_path(&mut self, path: &str) {
        let mut roots = vec![self.config_dir.clone()];
        if self.has_game() {
            roots.push(expand_tilde(&self.settings.game_dir));
        }
        self.error = open::openable_path(&roots, path)
            .and_then(|target| {
                if open::xdg_open(&target.to_string_lossy()) {
                    Ok(())
                } else {
                    Err(format!("Could not open {}.", target.display()))
                }
            })
            .err();
    }

    pub fn open_game_folder(&mut self) {
        self.open_path(&self.settings.game_dir.clone());
    }

    pub fn open_mods_folder(&mut self) {
        let game = expand_tilde(&self.settings.game_dir);
        let mods = game.join(modengine::MODS_DIR);
        let folder = if mods.is_dir() { mods } else { game };
        self.open_path(&folder.to_string_lossy());
    }

    pub fn open_logs_folder(&mut self) {
        self.open_path(&self.config_dir.join("logs").to_string_lossy());
    }

    pub fn open_nexus(&mut self) {
        if !open::xdg_open(NEXUS_URL) {
            let help = format!("Could not open a browser. Open {NEXUS_URL} yourself.");
            self.report(Spot::Engine, Err(help));
        }
    }

    /// The Steam launch options that load Mod Engine.
    pub fn steam_options(&self) -> String {
        match self.validation.effective_dll_overrides.trim() {
            "" => "%command%".into(),
            overrides => format!("WINEDLLOVERRIDES=\"{overrides}\" %command%"),
        }
    }
}

pub fn plural(count: usize, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

/// For an install that ends after the game folder was changed: the files are in
/// the old folder, so nothing may be turned on or written for the new one.
fn moved_on(name: &str, game: &str) -> String {
    format!(
        "Installed {name} into {game}. The game folder has changed since, so it was not turned on."
    )
}

fn file_label(path: &Path) -> String {
    path.file_name()
        .unwrap_or(path.as_os_str())
        .to_string_lossy()
        .into_owned()
}

fn size_label(files: usize, bytes: u64) -> String {
    let size = match bytes {
        0..1024 => format!("{bytes} B"),
        1024..1_048_576 => format!("{:.1} KiB", bytes as f64 / 1024.0),
        1_048_576..1_073_741_824 => format!("{:.1} MiB", bytes as f64 / 1_048_576.0),
        _ => format!("{:.1} GiB", bytes as f64 / 1_073_741_824.0),
    };
    format!("{}, {size}", plural(files, "file"))
}

/* ── Handlers that need the window ─────────────────────────── */

/// Open the row that fixes a problem and focus its control.
pub fn go_to(state: &mut Bonfire, fix: Fix, tx: &mut Tx) {
    if !state.is_open(fix.row()) {
        state.toggle_row(fix.row());
    }
    tx.focus(fix.key(), true);
    tx.scroll_into_view(fix.key());
}

pub fn browse(state: &mut Bonfire, field: Field, tx: &mut Tx) {
    let Some(pick) = field.pick() else { return };
    // Start next to the current value, or in the game folder for its programs.
    let current = expand_tilde(&field.read(&state.settings));
    let game = expand_tilde(&state.settings.game_dir);
    let directory = current
        .ancestors()
        .find(|folder| folder.is_absolute() && folder.is_dir())
        .map(Path::to_path_buf)
        .or_else(|| (pick == Pick::Exe && game.is_dir()).then_some(game));
    let options = FileDialogOptions {
        title: match pick {
            Pick::Folder => "Choose a folder".into(),
            Pick::File | Pick::Exe => "Choose a file".into(),
        },
        directory,
        ..FileDialogOptions::default()
    };
    let answer = move |state: &mut Bonfire, picked, _: &mut Tx| state.picked(field, picked);
    match pick {
        Pick::Folder => tx.open_folder(options, answer),
        Pick::File => tx.open_file(options, answer),
        Pick::Exe => tx.open_file(options.filter("Windows programs", &["exe"]), answer),
    }
}

/// Ask for a ZIP and hand it to `install`.
fn pick_zip(spot: Spot, install: fn(&mut Bonfire, PathBuf), tx: &mut Tx) {
    let options = FileDialogOptions {
        title: "Choose a .zip archive".into(),
        ..FileDialogOptions::default()
    }
    .filter("ZIP archives", &["zip"]);
    tx.open_file(
        options,
        move |state: &mut Bonfire, picked, _| match picked {
            Ok(Some(archive)) => install(state, archive),
            Ok(None) => {}
            Err(error) => {
                let text = format!("The file picker didn't open: {}", error.0);
                state.report(spot, Err(text));
            }
        },
    );
}

pub fn pick_mod_zip(_: &mut Bonfire, tx: &mut Tx) {
    pick_zip(Spot::Mods, Bonfire::install_mod, tx);
}

pub fn pick_engine_zip(_: &mut Bonfire, tx: &mut Tx) {
    pick_zip(Spot::Engine, Bonfire::install_engine, tx);
}

/// Copy `text`, then say whether the desktop took it.
fn copy(text: String, name: &'static str, tx: &mut Tx) {
    tx.copy_then(text, move |state: &mut Bonfire, result, _| {
        let report = result
            .map(|()| format!("{name} copied."))
            .map_err(|_| "Couldn't copy. Select the text and copy it by hand.".to_string());
        state.report(Spot::Command, report);
    });
}

pub fn copy_command(state: &mut Bonfire, tx: &mut Tx) {
    copy(state.validation.command.clone(), "Launch command", tx);
}

pub fn copy_steam_options(state: &mut Bonfire, tx: &mut Tx) {
    copy(state.steam_options(), "Steam launch options", tx);
}
