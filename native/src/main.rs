//! Prototype: Bonfire's window in Rune, on top of the Tauri app's own backend modules.

#![forbid(unsafe_code)]

mod fields;
mod parts;
mod scenes;
mod setup;
mod state;
mod view;

// Shared with the Tauri app, which stays the source of truth while this is a prototype.
#[allow(dead_code)]
#[path = "../../src-tauri/src/detect.rs"]
mod detect;
#[path = "../../src-tauri/src/host.rs"]
mod host;
#[allow(dead_code)]
#[path = "../../src-tauri/src/install.rs"]
mod install;
#[allow(dead_code)]
#[path = "../../src-tauri/src/launch.rs"]
mod launch;
#[allow(dead_code)]
#[path = "../../src-tauri/src/modengine.rs"]
mod modengine;
#[path = "../../src-tauri/src/open.rs"]
mod open;
#[allow(
    dead_code,
    clippy::derivable_impls,
    clippy::field_reassign_with_default
)]
#[path = "../../src-tauri/src/settings.rs"]
mod settings;

use rune::{App, AppSpec, CloseResponse, Key, KeyEvent, Tx};
use state::Bonfire;

const APP_ID: &str = "dev.polynux.bonfire";

/// The Tauri app's config folder: both read and write the same settings.
fn config_dir() -> std::path::PathBuf {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute())
        .unwrap_or_else(|| settings::home_dir().join(".config"))
        .join(APP_ID)
}

/// Ctrl+Enter launches from anywhere, text fields included.
fn on_key(state: &mut Bonfire, event: &KeyEvent, _: &mut Tx) -> bool {
    let launch = event.key == Key::Enter && event.mods.ctrl;
    if launch {
        state.launch();
    }
    launch
}

fn spec() -> AppSpec<Bonfire> {
    AppSpec {
        min_size: Some((360.0, 420.0)),
        fonts: &[include_bytes!("../fonts/public-sans.ttf")],
        families: ("Public Sans", "ui-monospace"),
        scenes: scenes::SCENES,
        ..AppSpec::without_init("Bonfire", (1180.0, 860.0), view::view)
    }
}

fn main() {
    let app = App::new(spec());
    let handle = app.handle();
    app.app_id(APP_ID)
        .init(move || {
            let mut state = Bonfire::load(config_dir());
            state.handle = Some(handle);
            state.find_runtimes();
            state
        })
        .on_key_capture(on_key)
        .on_close_request(|state, _| {
            state.save();
            CloseResponse::Close
        })
        .run();
}

#[cfg(test)]
mod tests;
