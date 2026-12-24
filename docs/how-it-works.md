# How Bonfire works

The details behind the [README](../README.md): what each setting does, what Bonfire writes, and how it starts the game.

## How mods are loaded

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

## Settings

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

**Detect installs** fills in what is missing or broken, and leaves settings that work alone.

### Steam is optional

Turn off **Steam integration** for copies without Steam. Proton still launches, but without Steamworks, so achievements and online play don't work, and a Steam copy may refuse to start.

## Files

Settings are saved as you make each change:

```
~/.config/dev.polynux.bonfire/settings.json
```

If that file can't be read, Bonfire keeps it as `settings.json.damaged-1` and starts with the defaults.

Each launch writes a log with the output of Proton or Wine and the game. It ends with the exit code. Bonfire keeps the 30 most recent ones:

```
~/.config/dev.polynux.bonfire/logs/launch-<unix-time>-<ms>.log
```

## What Bonfire writes in the game folder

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

## Installing from a ZIP

- Folder mods go to `mods/<name>` and are turned on. Archives that hold only DLLs go to `dllMods/`.
- Only `.zip` files are accepted. Unsafe paths and links are refused, and so are archives over 32 GiB.
- `DarkSoulsRemastered.exe` and `start_protected_game.exe` are never replaced.
- An existing mod folder or DLL is never replaced. Remove the old one first.
- Every file is checked against its checksum. When something goes wrong, the new files are removed again.
- Installing Mod Engine leaves `mods/`, `dllMods/`, `InactiveDLLs/` and an existing `modengine.toml` alone. Its other files are only replaced when **Replace existing engine files** is ticked.
- The official [ModEngine2](https://github.com/soulsmods/ModEngine2) doesn't support this game. The [Simplified](https://www.nexusmods.com/darksoulsremastered/mods/766) version does.

## Limits

- Detection expects a normal `proton` script (official or GE-Proton). For tools that hide Proton behind another launcher, set the path by hand.
- The gamescope options are written for gamescope 3.x. Older versions may not know all of them.
- If the prefix doesn't exist yet, Proton or Wine creates it on the first launch, so its parent folder must be writable.
- `WINEDLLOVERRIDES` entries are separated by `;`. With Mod Engine on, Bonfire replaces any `dinput8` entry with `dinput8=n,b`.
- Bonfire follows the process it started. With Proton, that is the `proton` script, which normally lives as long as the game. If the game outlives it, **Launch** becomes available again.
- Bonfire never changes Steam's launch options or the anti-cheat.
- Blood's `ui` package has no screen reader support on Linux yet, and no input methods (for example for Japanese) under Wayland.
