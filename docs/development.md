# Development

Bonfire is a native Rust app. Its window is drawn by [Rune](https://github.com/anomalyco/rune). [DESIGN.md](../DESIGN.md) holds the rules for how it looks and behaves.

## Build

You need Rust (built and tested with 1.100) and, for the AppImage, `mksquashfs` and `jq`:

```sh
sudo pacman -S --needed base-devel squashfs-tools jq
```

Then:

```sh
cargo run --release   # run it
./package.sh          # build target/appimage/Bonfire-<version>-x86_64.AppImage
```

An optimised build takes a few minutes. `package.sh` downloads the AppImage runtime once, from a pinned release, and checks its SHA-256 on every build.

The AppImage carries no system libraries. It needs a glibc at least as new as the one on the machine that built it, and it draws with Vulkan (without a driver, on the CPU). Bonfire removes the AppImage's own variables from the environment of every program it starts, so Proton, Wine, gamescope and your browser run as if started from your desktop.

Rune has no releases yet. `Cargo.toml` pins one commit of its `dev` branch: change it on purpose, then run the checks and look at the pictures again.

### Checks

```sh
cargo fmt --check && cargo clippy --locked --all-targets -- -D warnings && cargo test --locked
```

The tests click and type in the real window without opening one, against throwaway game folders.

To look at a state without opening a window, render it to a PNG. The states are made up and listed in `src/scenes.rs`. This works in debug builds only:

```sh
cargo run -- --snap /tmp/bonfire.png --scene blocked --size 900x640
assets/screenshots/render.sh   # the pictures in the README
```

## Project layout

```
src/main.rs        the window, and Ctrl+Enter
src/state.rs       everything the window shows, and every action
src/view.rs        header, Launch and the Mods pane
src/setup.rs       the Setup pane
src/parts.rs       colours, text styles, buttons, switches, fields
src/fields.rs      the typed-in settings, and which control fixes which problem
src/scenes.rs      made-up states for pictures and tests
src/tests.rs       drives the window without opening it
src/settings.rs    persisted settings
src/detect.rs      Steam libraries, DSR, Proton/GE-Proton/Wine, compatdata
src/launch.rs      validation, launch plans, Proton/Wine env, gamescope wrapper, spawn + logs
src/modengine.rs   modengine.toml generation, mods + DLL management
src/install.rs     secure ZIP extraction, Mod Engine + mod installers
src/open.rs        opening folders, logs and links with the desktop's default apps
src/host.rs        clean environment for child processes when running as an AppImage
assets/fonts/      Public Sans (SIL OFL, licence alongside)
assets/screenshots/ README pictures, and the script that renders them
docs/              this page, and how-it-works.md
```

## References

- [Simplified ModEngine 2](https://www.nexusmods.com/darksoulsremastered/mods/766)
- [ModEngine2](https://github.com/soulsmods/ModEngine2)
- [Dark Souls Remastered Mod Launcher](https://www.nexusmods.com/darksoulsremastered/mods/1517) and [Mod-Engine-GUI-DSR](https://www.nexusmods.com/darksoulsremastered/mods/1300), which informed how profiles and DLLs are handled
