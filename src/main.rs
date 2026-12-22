//! Bonfire: a Dark Souls: Remastered mod launcher for Linux.

#![forbid(unsafe_code)]

mod detect;
mod fields;
mod host;
mod install;
mod launch;
mod modengine;
mod open;
mod parts;
mod scenes;
mod settings;
mod setup;
mod state;
mod view;

use rune::{App, AppSpec, CloseResponse, Key, KeyEvent, Tx};
use state::Bonfire;

const APP_ID: &str = "dev.polynux.bonfire";

/// Where the settings and logs live.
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
        fonts: &[include_bytes!("../assets/fonts/public-sans.ttf")],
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
            if state.may_close() {
                CloseResponse::Close
            } else {
                CloseResponse::Defer
            }
        })
        .run();
}

#[cfg(test)]
mod tests;
