# Bonfire in Rune (trial)

A trial of Bonfire's window built with [Rune](https://github.com/anomalyco/rune) instead of a web view. The Tauri app in `src-tauri/` and `ui/` is still the real one.

It uses the Tauri app's own backend modules, included by path in `src/main.rs`, and **the same settings file**: a mod you turn on here is on there too. Don't run both at once: each keeps its own copy of the settings and the last one to save wins.

It does everything the Tauri app does. It differs in small ways: detected Proton and Wine installs are a list of choices instead of a menu, and results show next to the button you pressed instead of in a pop-up.

```sh
cd native
cargo run --release   # the app
cargo test
./package.sh          # the AppImage, in target/appimage/
```

The AppImage carries no system libraries. It needs a glibc at least as new as the one on the machine that built it, and a Vulkan driver (without one, Rune draws on the CPU).

To render a state to a PNG without opening a window (debug builds only; the states are in `SCENES` in `src/state.rs`):

```sh
cargo run -- --snap /tmp/bonfire.png --scene blocked --size 900x640
```

Rune has no releases. `Cargo.toml` pins one commit of its `dev` branch; update it on purpose, then look at the snapshots again.

The bundled font is Public Sans (SIL OFL, license alongside it).

## Layout

```
src/main.rs     window, shared backend modules, Ctrl+Enter
src/state.rs    everything the window shows, and every action
src/fields.rs   the typed-in settings, and which control fixes which problem
src/view.rs     header, Launch and the Mods pane
src/setup.rs    the Setup pane
src/parts.rs    colours, text styles, buttons, switches, fields
src/scenes.rs   made-up states for snapshots and tests
src/tests.rs    drives the real view without a window
```
