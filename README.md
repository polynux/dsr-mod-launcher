# Bonfire

A small Dark Souls: Remastered mod launcher for Linux. Tauri 2 + Rust backend, static vanilla HTML/CSS/JS frontend, no JS build step. Ships as an AppImage.

![Bonfire icon](assets/icon.png)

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

### Mods

- **Mods** lists the folders in `<game>/mods/`. Tick the ones to load. **Install ZIP…** unpacks a downloaded mod: folder mods go to `mods/<name>` and are turned on; archives that hold only DLLs go to `dllMods/`.
- **DLL mods** checkboxes move each DLL between `dllMods/` (loaded) and `InactiveDLLs/` (parked).

### Setup

Each row shows its current value. Press **Change** to edit it in place. **Detect installs** fills in what it finds in your Steam libraries.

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

Settings auto-save to:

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

Tauri 2 prerequisites on Arch Linux:

```sh
sudo pacman -S --needed base-devel webkit2gtk-4.1 libappindicator-gtk3 librsvg pkgconf
```

Then, with pnpm:

```sh
pnpm install
pnpm dev      # development (tauri dev)
pnpm build    # release binary + AppImage
```

Or with npm:

```sh
npm install
npm run dev
npm run build
```

The only bundle target is an AppImage, written to `src-tauri/target/release/bundle/appimage/`. The release binary also lands at `src-tauri/target/release/bonfire`.

`pnpm build` sets `NO_STRIP=true`: on rolling distros such as Arch, the `strip` bundled with linuxdeploy cannot read newer system libraries and the AppImage step fails. The Bonfire binary itself is still stripped by Cargo's release profile.

When running from the AppImage, Bonfire removes the AppImage's own library and data paths (`LD_LIBRARY_PATH`, `XDG_DATA_DIRS`, GTK/GIO/GStreamer module paths, and similar) from the environment of every program it starts, so Proton, Wine, gamescope and your browser load the system libraries.

The frontend is plain files in `ui/` and is embedded via `frontendDist`; there is no Vite/React/npm frontend dependency and no dev server. `tauri dev` watches the Rust side; restart it after UI-only edits. `@tauri-apps/cli` is the only npm package.

### Previewing the UI without building

```sh
tools/preview/preview.sh            # ready
tools/preview/preview.sh blocked    # also: ready, warn, noengine, unmodded, running, exited, many, empty
```

This copies `ui/` to a temporary folder with a fake backend (`tools/preview/mock.js`) and opens it in your browser. Buttons that need the real backend (file pickers, installs, launch) do nothing there. Browsers render slightly differently from the app's WebKitGTK window, so check the real app with `pnpm dev` before a release.

## Project layout

```
ui/                        static UI (index.html, styles.css, app.js)
ui/fonts/                  bundled Public Sans (SIL OFL, license alongside)
src-tauri/src/settings.rs  persisted settings model
src-tauri/src/detect.rs    Steam libraries, DSR, Proton/GE-Proton/Wine, compatdata
src-tauri/src/launch.rs    validation, launch plans, Proton/Wine env, gamescope wrapper, spawn + logs
src-tauri/src/modengine.rs modengine.toml generation, mods + DLL management
src-tauri/src/install.rs   secure ZIP extraction, Mod Engine + mod installers
src-tauri/src/host.rs      clean environment for child processes when running as an AppImage
src-tauri/src/lib.rs       Tauri commands, running-game tracking and app setup
assets/icon.svg            source icon
tools/preview/             browser preview of ui/ with a fake backend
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
- A real DSR install was not present on the development machine, so end-to-end game launch is not claimed as tested here.

## References

- [Simplified ModEngine 2 (Nexus 766)](https://www.nexusmods.com/darksoulsremastered/mods/766)
- [ModEngine2 upstream](https://github.com/soulsmods/ModEngine2)
- [Dark Souls Remastered Mod Launcher (Nexus 1517)](https://www.nexusmods.com/darksoulsremastered/mods/1517) — GUI reference for profiles/DLL handling
- [Mod-Engine-GUI-DSR (Nexus 1300)](https://www.nexusmods.com/darksoulsremastered/mods/1300) — config GUI reference
