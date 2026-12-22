# Bonfire

A small Dark Souls: Remastered mod launcher for Linux. A native Rust app whose window is drawn by [Rune](https://github.com/anomalyco/rune). Ships as a 15 MB AppImage.

![Bonfire ready to launch: mods on the left, setup on the right, Launch in the top-right corner](assets/screenshots/launcher.png)

## Features

- Auto-detects DSR (Steam app `570940`) across Steam library folders, including external drives. Detection is optional; any game folder can be set manually.
- Detects Proton, GE-Proton, custom `compatibilitytools.d` installs (per-user and system-wide), and system Wine.
- Launches through Proton with the correct environment:
  - `STEAM_COMPAT_CLIENT_INSTALL_PATH` (a neutral Proton path is used when Steam is absent)
  - `STEAM_COMPAT_DATA_PATH` (configurable Proton compat-data / prefix folder)
  - `SteamAppId` / `SteamGameId` / `SteamClientLaunch` / `SteamEnv` only when Steam integration is on
- Launches through Wine with a configurable `WINEPREFIX`.
- **Steam is optional.** Turn off Steam integration for standalone copies; Proton still runs, just without Steamworks.
- **Gamescope wrapper**: output/game resolutions, frame cap, windowed/borderless/fullscreen, keyboard grab, forced mouse grab, and arbitrary extra gamescope flags.
- Configurable game folder, executable, extra arguments, and `WINEDLLOVERRIDES`.
- Installs **Simplified ModEngine 2** from a downloaded ZIP directly into the game folder, with optional overwrite for updates.
- Installs mod ZIPs directly:
  - folder mods are unpacked into `mods/<name>` and enabled automatically
  - archives containing only DLLs are installed into `dllMods/`
  - `modengine.toml` is regenerated after installation
- Simplified ModEngine 2 integration:
  - lists `mods/` folders and writes `modengine.toml`
  - automatically adds `dinput8=n,b` when Mod Engine is enabled
  - moves DLL mods between `dllMods/` (active) and `InactiveDLLs/`
- Optional custom loader target for ModEngine forks that ship their own launcher.
- Validation with a direct link to the field that fixes each problem, a copyable command preview, and per-launch logs with the exit code.
- Knows when the game it launched is running, so you can't launch it twice, and shows how it exited.
- Steam launch-options helper for people who prefer launching from Steam.

## What is actually required

1. **Linux and a Dark Souls: Remastered install** (Steam or standalone).
2. **A runtime**: Proton (official, GE-Proton, or another build) or Wine.
3. **[Simplified ModEngine 2](https://www.nexusmods.com/darksoulsremastered/mods/766)** if you want mods. Bonfire can extract its ZIP into the game folder for you.
   - Official [ModEngine2](https://github.com/soulsmods/ModEngine2) does **not** support DSR. The Simplified fork does.
   - Nexus does not expose a public direct-download API for this mod, so Bonfire opens the Nexus page and then installs the ZIP you downloaded. It does not bypass Nexus.

**Steam is not required by Bonfire.** If Steam is not installed, leave the Steam root empty and turn off Steam integration; Proton still receives a valid neutral `STEAM_COMPAT_CLIENT_INSTALL_PATH` so its script runs. Steamworks saves, achievements, and online play naturally require Steam, so a legitimate Steam copy will normally want Steam running.

Bonfire does not download the game, ModEngine, or mods. It configures and launches what you installed.

## How DSR modding works on Linux

The Simplified ModEngine 2 approach is a DLL override, not a launcher-side injection:

1. `dinput8.dll` sits next to `DarkSoulsRemastered.exe`.
2. `WINEDLLOVERRIDES="dinput8=n,b"` forces Wine to load that DLL as native first.
3. ModEngine reads `modengine.toml` and redirects/loads `mods/` and `dllMods/`.
4. The game is launched normally.

Steam's own launch option for this is:

```
WINEDLLOVERRIDES="dinput8=n,b" %command%
```

Bonfire instead invokes Proton directly, which lets it apply the override and all prefix variables without editing Steam's config. The effective command is shown in the UI. Example with Steam integration:

```sh
STEAM_COMPAT_CLIENT_INSTALL_PATH="$HOME/.local/share/Steam" \
STEAM_COMPAT_DATA_PATH="$HOME/.local/share/Steam/steamapps/compatdata/570940" \
SteamAppId=570940 SteamGameId=570940 SteamClientLaunch=1 SteamEnv=1 \
WINEDLLOVERRIDES="dinput8=n,b" \
"$HOME/.local/share/Steam/steamapps/common/Proton 11.0/proton" \
  run "$HOME/Games/DARK SOULS REMASTERED/DarkSoulsRemastered.exe"
```

With Steam integration off, the `Steam*` variables are omitted and `STEAM_COMPAT_CLIENT_INSTALL_PATH` falls back to the Proton install folder. Proton only uses that path to look for optional Steam client DLLs, so Steam does not need to exist.

`steam -applaunch 570940` is deliberately not used: environment variables given to that command do not reliably reach the already-running Steam client's game process. If you want to launch from Steam, copy the Steam launch options from **Command** in Setup.

## Using Bonfire

Everything is in one window: the launch state and the Launch button on top, mods on the left, setup on the right.

### Launching

- The header says whether the game can launch and what will load. The flame and the **Launch** button are lit when it can, and grey when something blocks it. Each blocking problem gets a button that opens the setting to fix.
- **Launch** (or `Ctrl+Enter`) is disabled while the game launched by Bonfire is still running. When it exits, the exit code and an **Open log** link appear in the header.

![Two problems block the launch: the header has a button for each, and the text sits on the row that fixes it](assets/screenshots/problems.png)

### Mods

- **Mods** lists the folders in `<game>/mods/`. Tick the ones to load. **Install ZIP…** unpacks a downloaded mod: folder mods go to `mods/<name>` and are turned on; archives that hold only DLLs go to `dllMods/`.
- **DLL mods** checkboxes move each DLL between `dllMods/` (loaded) and `InactiveDLLs/` (parked).

### Setup

Each row shows its current value. Press **Change** to edit it in place. **Detect installs** looks through your Steam libraries and fills in what is missing or broken; it leaves settings that work alone.

| Choosing a Proton version | Gamescope settings |
| --- | --- |
| ![The Runtime row open, with a dropdown of Proton versions](assets/screenshots/proton-versions.png) | ![The Display row open, with the gamescope options](assets/screenshots/display-settings.png) |

1. **Game** — pick the DSR folder. The executable defaults to `DarkSoulsRemastered.exe` and may stay relative.
2. **Runtime** — Proton or Wine. Pick a detected install, or browse to the `proton` script (or its install folder) or a Wine binary. Detection covers Steam libraries, `compatibilitytools.d` in each Steam root, and the system-wide `/usr/share/steam/compatibilitytools.d` used by distro packages such as Arch's `proton-ge-custom`.
   - **Proton prefix folder** is the `compatdata/570940` folder, not its `pfx` child. Proton creates `pfx` there on first launch. Any writable folder works for a custom prefix.
   - **Wine prefix folder** maps to `WINEPREFIX` in Wine mode. The default is `~/.local/share/bonfire/wineprefix`.
   - **Steam integration** is optional. When off, the Steam folder and app id are ignored and no `Steam*` variables are set. Proton still launches.
3. **Mod Engine** — turn on **Load Simplified ModEngine 2** for the `dinput8=n,b` override and config generation. To install or update it, open the Nexus page, download the ZIP, then **Choose ZIP and install…**. Tick **Replace existing engine files** for updates. An existing `modengine.toml` is never replaced by the archive's copy; Bonfire regenerates it.
4. **Display** — optional gamescope wrapper around Proton or Wine:
   - **Output size** maps to `-W`/`-H`, **Game size** to `-w`/`-h`; leave both empty for gamescope's defaults.
   - **Frame cap** maps to `-r`; empty means off.
   - **Window** is windowed (no flag), borderless (`-b`) or fullscreen (`-f`).
   - **Keep the mouse inside the game** maps to `--force-grab-cursor`; **Grab the keyboard** to `-g`.
   - **Extra gamescope arguments** go before `--`, for example `--adaptive-sync --scaler fit`.
5. **Command** — a custom loader for ME2 forks (it runs from its own folder), arguments, extra `WINEDLLOVERRIDES`, the full launch command, the Steam launch-options string, and buttons to open the logs and game folders.

Every change is saved as you make it, to:

```
~/.config/dev.polynux.bonfire/settings.json
```

Launch logs go to:

```
~/.config/dev.polynux.bonfire/logs/launch-<unix-time>-<ms>.log
```

The log captures Proton/Wine and game stdout/stderr, and ends with the exit code. Bonfire keeps the 30 most recent logs.

## Mod Engine config ownership

When **Load Simplified ModEngine 2** is on, Bonfire writes the configured `modengine.toml` (default: game root) on launch, after installing a mod or Mod Engine, and on **Write now** in Setup. This intentionally overwrites that file. The generated config contains:

```toml
[modengine]
debug = false
external_dlls = []

[extension.mod_loader]
enabled = true
loose_params = false

[[extension.mod_loader.mods]]
enabled = true
name = "Classic Bonfire"
path = "mods/Classic Bonfire"

[extension.scylla_hide]
enabled = false
```

Mod paths are relative to the game folder. Disabled mods are written with `enabled = false`, so toggles survive.

DLL management moves files:

- `dllMods/` — loaded by Simplified ModEngine 2
- `InactiveDLLs/` — parked DLLs

Only `.dll` files inside those two folders are touched. If a file with the same name already exists in the destination, the move is refused.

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
assets/screenshots/render.sh   # the pictures in this README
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
assets/fonts/      Public Sans (SIL OFL, license alongside)
```

## Caveats

- **Back up your saves** before switching mods. DSR saves live inside the Proton prefix; modded saves and vanilla saves can collide.
- **Play offline.** Modding online can get you banned.
- The app does not modify Steam launch options, anti-cheat, or game files.
- Proton path detection requires a normal `proton` script (official or GE-Proton). Runtime managers that only expose UMU wrappers may need a manual path.
- Gamescope options map to gamescope 3.x flags: `-W/-H`, `-w/-h`, `-r`, `-b/-f`, `-g`, `--force-grab-cursor`, then extra arguments, then `-- runtime`. Older gamescope builds may not understand newer flags.
- `gamescope` is an optional runtime dependency; install it with your distro package manager (for example `sudo pacman -S gamescope`).
- If the prefix does not exist yet, the first launch lets Proton/Wine create it; the prefix path's parent must be writable.
- `WINEDLLOVERRIDES` entries are `;`-separated. When Mod Engine is enabled, Bonfire removes any existing `dinput8`/`dinput8.dll` entry and inserts `dinput8=n,b` at the front.
- With Steam integration off, a legitimate Steam copy may not initialize Steamworks (achievements/online/saves). Use Steam integration or Wine for standalone copies as appropriate.
- **ZIP installers accept `.zip` only.** 7z/RAR are not supported.
- ZIP extraction rejects traversal paths and symlinks, caps the archive at 32 GiB, and refuses to overwrite `DarkSoulsRemastered.exe` or `start_protected_game.exe`. Installing Mod Engine skips `mods/`, `dllMods/`, and `InactiveDLLs/` from the archive so user mods are untouched; existing engine files require **Overwrite existing files**.
- Mod installation refuses to replace an existing mod folder or DLL. Rename/remove the old one first.
- Bonfire tracks the process it launched. With Proton, that is the `proton` script, which normally lives as long as the game. If the game keeps running after that process exits, Launch becomes available again.

## References

- [Simplified ModEngine 2 (Nexus 766)](https://www.nexusmods.com/darksoulsremastered/mods/766)
- [ModEngine2 upstream](https://github.com/soulsmods/ModEngine2)
- [Dark Souls Remastered Mod Launcher (Nexus 1517)](https://www.nexusmods.com/darksoulsremastered/mods/1517) — GUI reference for profiles/DLL handling
- [Mod-Engine-GUI-DSR (Nexus 1300)](https://www.nexusmods.com/darksoulsremastered/mods/1300) — config GUI reference

## Licence

Bonfire is free software under the [GNU General Public License, version 3](LICENSE): you may use, study, share and change it, and what you distribute from it has to stay under the same licence, with its source.

The bundled font, Public Sans, is under the [SIL Open Font License](assets/fonts/OFL-PublicSans.txt). The AppImage carries the licences of the libraries compiled into it, in `usr/share/licenses/bonfire/`.
