# Bonfire in Rune (prototype)

A trial of Bonfire's window built with [Rune](https://github.com/anomalyco/rune) instead of a web view. The Tauri app in `src-tauri/` and `ui/` is still the real one.

It uses the Tauri app's own backend modules, included by path in `src/main.rs`, and **the same settings file**: a mod you turn on here is on there too. Don't run both at once: each keeps its own copy of the settings and the last one to save wins.

**Works:** launch state, Launch and Ctrl+Enter, last exit code, turning mods and DLLs on and off, the Game row with its file pickers, stacked layout in narrow windows.

**Missing:** installing ZIPs, Detect installs, Refresh, opening folders and logs, and editing the other Setup rows.

```sh
cd native
cargo run --release
cargo test
```

To render a state to a PNG without opening a window (debug builds only; the states are in `SCENES` in `src/state.rs`):

```sh
cargo run -- --snap /tmp/bonfire.png --scene blocked --size 900x640
```

Rune has no releases. `Cargo.toml` pins one commit of its `dev` branch; update it on purpose, then look at the snapshots again.

The bundled font is Public Sans (SIL OFL, license alongside it).
