//! The settings that are typed in, and which of them fixes a backend message.

use crate::settings::{LaunchTarget, RuntimeKind, Settings};

/// The Setup rows, in order.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Row {
    Game,
    Runtime,
    ModEngine,
    Display,
    Command,
}

impl Row {
    pub const ALL: [Row; 5] = [
        Row::Game,
        Row::Runtime,
        Row::ModEngine,
        Row::Display,
        Row::Command,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Row::Game => "Game",
            Row::Runtime => "Runtime",
            Row::ModEngine => "Mod Engine",
            Row::Display => "Display",
            Row::Command => "Command",
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Row::Game => "game-row",
            Row::Runtime => "runtime-row",
            Row::ModEngine => "engine-row",
            Row::Display => "display-row",
            Row::Command => "command-row",
        }
    }
}

/// What a Browse button lets you choose.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pick {
    Folder,
    /// Any file.
    File,
    /// A Windows program, kept relative when it sits in the game folder.
    Exe,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Field {
    GameDir,
    GameExe,
    RuntimePath,
    CompatData,
    WinePrefix,
    SteamRoot,
    SteamAppId,
    EngineConfig,
    GamescopePath,
    OutputWidth,
    OutputHeight,
    GameWidth,
    GameHeight,
    FrameCap,
    GamescopeArgs,
    LoaderExe,
    Args,
    DllOverrides,
}

/// Where a field's value lives in the settings.
enum Slot<'a> {
    Text(&'a mut String),
    /// 0 means "not set" and shows as an empty field.
    Number(&'a mut u32),
}

impl Field {
    pub const ALL: [Field; 18] = [
        Field::GameDir,
        Field::GameExe,
        Field::RuntimePath,
        Field::CompatData,
        Field::WinePrefix,
        Field::SteamRoot,
        Field::SteamAppId,
        Field::EngineConfig,
        Field::GamescopePath,
        Field::OutputWidth,
        Field::OutputHeight,
        Field::GameWidth,
        Field::GameHeight,
        Field::FrameCap,
        Field::GamescopeArgs,
        Field::LoaderExe,
        Field::Args,
        Field::DllOverrides,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Field::GameDir => "game-dir",
            Field::GameExe => "game-exe",
            Field::RuntimePath => "runtime-path",
            Field::CompatData => "compat-data",
            Field::WinePrefix => "wine-prefix",
            Field::SteamRoot => "steam-root",
            Field::SteamAppId => "steam-app-id",
            Field::EngineConfig => "engine-config",
            Field::GamescopePath => "gamescope-path",
            Field::OutputWidth => "output-width",
            Field::OutputHeight => "output-height",
            Field::GameWidth => "game-width",
            Field::GameHeight => "game-height",
            Field::FrameCap => "frame-cap",
            Field::GamescopeArgs => "gamescope-args",
            Field::LoaderExe => "loader-exe",
            Field::Args => "args",
            Field::DllOverrides => "dll-overrides",
        }
    }

    pub fn row(self) -> Row {
        match self {
            Field::GameDir | Field::GameExe => Row::Game,
            Field::RuntimePath
            | Field::CompatData
            | Field::WinePrefix
            | Field::SteamRoot
            | Field::SteamAppId => Row::Runtime,
            Field::EngineConfig => Row::ModEngine,
            Field::GamescopePath
            | Field::OutputWidth
            | Field::OutputHeight
            | Field::GameWidth
            | Field::GameHeight
            | Field::FrameCap
            | Field::GamescopeArgs => Row::Display,
            Field::LoaderExe | Field::Args | Field::DllOverrides => Row::Command,
        }
    }

    pub fn pick(self) -> Option<Pick> {
        match self {
            Field::GameDir | Field::CompatData | Field::WinePrefix | Field::SteamRoot => {
                Some(Pick::Folder)
            }
            Field::RuntimePath | Field::GamescopePath => Some(Pick::File),
            Field::GameExe | Field::LoaderExe => Some(Pick::Exe),
            _ => None,
        }
    }

    pub fn is_number(self) -> bool {
        matches!(
            self,
            Field::OutputWidth
                | Field::OutputHeight
                | Field::GameWidth
                | Field::GameHeight
                | Field::FrameCap
        )
    }

    fn slot(self, s: &mut Settings) -> Slot<'_> {
        match self {
            Field::GameDir => Slot::Text(&mut s.game_dir),
            Field::GameExe => Slot::Text(&mut s.game_exe),
            Field::RuntimePath => Slot::Text(&mut s.proton_path),
            Field::CompatData => Slot::Text(&mut s.compat_data),
            Field::WinePrefix => Slot::Text(&mut s.wine_prefix),
            Field::SteamRoot => Slot::Text(&mut s.steam_root),
            Field::SteamAppId => Slot::Text(&mut s.steam_app_id),
            Field::EngineConfig => Slot::Text(&mut s.modengine_config),
            Field::GamescopePath => Slot::Text(&mut s.gamescope_path),
            Field::OutputWidth => Slot::Number(&mut s.gamescope_output_width),
            Field::OutputHeight => Slot::Number(&mut s.gamescope_output_height),
            Field::GameWidth => Slot::Number(&mut s.gamescope_game_width),
            Field::GameHeight => Slot::Number(&mut s.gamescope_game_height),
            Field::FrameCap => Slot::Number(&mut s.gamescope_fps),
            Field::GamescopeArgs => Slot::Text(&mut s.gamescope_extra_args),
            Field::LoaderExe => Slot::Text(&mut s.bootstrap_exe),
            Field::Args => Slot::Text(&mut s.args),
            Field::DllOverrides => Slot::Text(&mut s.dll_overrides),
        }
    }

    pub fn read(self, settings: &Settings) -> String {
        match self.slot(&mut settings.clone()) {
            Slot::Text(text) => text.clone(),
            Slot::Number(0) => String::new(),
            Slot::Number(number) => number.to_string(),
        }
    }

    pub fn write(self, settings: &mut Settings, value: &str) {
        match self.slot(settings) {
            Slot::Text(text) => *text = value.trim().to_string(),
            Slot::Number(number) => *number = value.parse().unwrap_or(0),
        }
    }
}

/// The control that solves a problem.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Fix {
    Field(Field),
    InstallEngine,
}

impl Fix {
    pub fn row(self) -> Row {
        match self {
            Fix::Field(field) => field.row(),
            Fix::InstallEngine => Row::ModEngine,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            Fix::Field(field) => field.key(),
            Fix::InstallEngine => "install-engine",
        }
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct Issue {
    pub text: String,
    /// The game can't be launched until this is fixed.
    pub blocking: bool,
    /// The control that fixes it, and what its button says.
    pub fix: Option<(Fix, &'static str)>,
}

impl Issue {
    pub fn new(message: &str, blocking: bool, settings: &Settings) -> Self {
        Issue {
            text: message.replace('`', ""),
            blocking,
            fix: fix_for(message, settings),
        }
    }

    pub fn is_for(&self, target: Fix) -> bool {
        self.fix.is_some_and(|(fix, _)| fix == target)
    }
}

/// Match a backend message to the control that fixes it. The path after ": " is
/// left out, so a folder name can't pick the control.
fn fix_for(message: &str, settings: &Settings) -> Option<(Fix, &'static str)> {
    let end = [": /", ": ~"]
        .iter()
        .filter_map(|mark| message.find(mark))
        .min()
        .unwrap_or(message.len());
    let text = message[..end].to_lowercase();
    let executable = match settings.launch_target {
        LaunchTarget::Game => Field::GameExe,
        LaunchTarget::Bootstrap => Field::LoaderExe,
    };
    // The first words that match win, so the narrow ones come first.
    let fixes = [
        ("dinput8.dll", None, "Install Mod Engine"),
        (
            "mod engine config",
            Some(Field::EngineConfig),
            "Fix the config file path",
        ),
        (
            "compat-data",
            Some(Field::CompatData),
            "Choose the Proton prefix folder",
        ),
        (
            "proton prefix",
            Some(Field::CompatData),
            "Show the Proton prefix",
        ),
        (
            "proton install",
            Some(Field::RuntimePath),
            "Choose a Proton install",
        ),
        (
            "wine binary",
            Some(Field::RuntimePath),
            "Choose a Wine binary",
        ),
        (
            "gamescope binary",
            Some(Field::GamescopePath),
            "Choose the gamescope binary",
        ),
        (
            "output resolution",
            Some(Field::OutputWidth),
            "Fix the gamescope output size",
        ),
        (
            "game resolution",
            Some(Field::GameWidth),
            "Fix the gamescope game size",
        ),
        ("frame rate", Some(Field::FrameCap), "Fix the frame cap"),
        (
            "extra gamescope",
            Some(Field::GamescopeArgs),
            "Fix the extra gamescope arguments",
        ),
        ("parse arguments", Some(Field::Args), "Fix the arguments"),
        ("%command%", Some(Field::Args), "Fix the arguments"),
        (
            "steam root",
            Some(Field::SteamRoot),
            "Choose the Steam folder",
        ),
        ("launch target", Some(executable), "Choose the executable"),
        (
            "executable to launch",
            Some(executable),
            "Choose the executable",
        ),
        (
            "game folder",
            Some(Field::GameDir),
            "Choose the game folder",
        ),
    ];
    fixes
        .into_iter()
        .find(|(words, _, _)| text.contains(words))
        .map(|(_, field, label)| (field.map_or(Fix::InstallEngine, Fix::Field), label))
}

/// "GE-Proton9-20" for ".../GE-Proton9-20/proton", "wine" for "/usr/bin/wine".
pub fn runtime_name(settings: &Settings) -> String {
    let path = settings.proton_path.trim_end_matches('/');
    let path = match settings.runtime {
        RuntimeKind::Proton => path.strip_suffix("/proton").unwrap_or(path),
        RuntimeKind::Wine => path,
    };
    file_name(path).to_string()
}

pub fn file_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}
