# Development

Bonfire is written in [Blood](https://github.com/anomalyco/blood), and its window is drawn by Blood's `ui` package. [DESIGN.md](../DESIGN.md) holds the rules for how it looks and behaves.

Blood is a pre-alpha language: every release may change it. `workspace.blood` pins the version Bonfire is built with, and `blood` downloads that version by itself.

## Set up

1. Install Blood. Read the script first if you like: it only writes to `~/.blood`.

   ```sh
   curl -fsSLO https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.sh && sh install.sh
   ```

2. Install Clang 19 or newer, the headers `ui` needs, and `mksquashfs` for the AppImage.

   ```sh
   # Arch
   sudo pacman -S --needed clang wayland libxkbcommon libxcb freetype2 harfbuzz fontconfig squashfs-tools
   # Ubuntu 24.04
   sudo apt install clang-20 libwayland-dev libxkbcommon-dev libxcb1-dev libxcb-randr0-dev libfreetype-dev libharfbuzz-dev libfontconfig-dev squashfs-tools
   ```

3. Install [wgpu-native v29.0.1.1](https://github.com/gfx-rs/wgpu-native/releases/tag/v29.0.1.1) into `/usr/local`. Blood accepts headers only from system folders. `package.sh` checks that it is this exact build.

   ```sh
   curl -fLO https://github.com/gfx-rs/wgpu-native/releases/download/v29.0.1.1/wgpu-linux-x86_64-release.zip
   echo "95a4d90c071005a98d03eab348beaa6b07e16eb00d1dcdb9f8348f75eb97ec5a  wgpu-linux-x86_64-release.zip" | sha256sum -c &&
     unzip wgpu-linux-x86_64-release.zip -d wgpu &&
     sudo install -Dm644 -t /usr/local/include/webgpu wgpu/include/webgpu/*.h &&
     sudo install -m755 wgpu/lib/libwgpu_native.so /usr/local/lib/ && sudo ldconfig
   ```

## Everyday commands

```sh
./dev           # check and test everything
./dev run       # run it
./dev build     # target/bonfire
./dev package   # target/appimage/Bonfire-<version>-x86_64.AppImage
./dev picture blocked 900x640 /tmp/bonfire.png   # a made-up state from app/scenes.blood
assets/screenshots/render.sh                     # the pictures in the README
```

The tests click and type in the real window without opening one, against throwaway game folders. `blood test core` runs the ones that need no native libraries.

`package.sh` downloads the AppImage runtime once, from a pinned release, and checks its SHA-256 on every build. The AppImage carries `wgpu-native`; everything else, such as FreeType and the Wayland library, comes from the system. It needs a glibc at least as new as the one on the machine that built it. Bonfire removes the AppImage's own variables from the environment of every program it starts, so Proton, Wine, gamescope and your browser run as if started from your desktop.

## Project layout

```
workspace.blood      the two packages, and the compiler version
core/                everything without a window, and without native libraries
  settings.blood     persisted settings, and path helpers
  detect.blood       Steam libraries, DSR, Proton/GE-Proton/Wine, compatdata
  launch.blood       validation, launch plans, Proton/Wine env, gamescope wrapper, logs
  modengine.blood    modengine.toml generation, mods + DLL management
  archive.blood      reading ZIP files of any size in small steps
  install.blood      Mod Engine + mod installers
  portal.blood       file dialogs: the desktop portal over D-Bus, zenity or kdialog
  open.blood         opening folders, logs and links with the desktop's default apps
  host.blood         clean environment for child processes when running as an AppImage
  words.blood        splitting and quoting command lines
app/                 the window
  main.blood         the main loop, the worker threads, keyboard focus and scrolling
  state.blood        everything the window shows, and every action
  view.blood         header, Launch and the Mods pane
  setup.blood        the Setup pane
  parts.blood        colours, text styles, buttons, switches, fields
  fields.blood       the typed-in settings, and which control fixes which problem
  scenes.blood       made-up states for pictures and tests
  snap.blood         renders a scene to a PNG; not part of the app
tools/cc             Clang with the flags `ui` needs
licences/            licences that travel with the AppImage
assets/fonts/        Public Sans (SIL OFL, licence alongside), cut to three weights
```

## Good to know about `ui` 0.0.22 on Linux

- It uses inline assembly that Blood itself refuses in downloaded packages. `tools/cc` makes it leave that out.
- It has no file dialogs, which is why `core/portal.blood` exists.
- It only gives the keyboard to controls that are in view. `reveal` in `app/main.blood` scrolls to them first, and Tab goes through there too.
- It ignores the weight axis of variable fonts. The three font files were cut from the variable one with `fonttools varLib.instancer --static public-sans.ttf wght=400` (550, 630).
- When it renders without a window, it starts to click and type by itself after a few frames.

## References

- [Simplified ModEngine 2](https://www.nexusmods.com/darksoulsremastered/mods/766)
- [ModEngine2](https://github.com/soulsmods/ModEngine2)
- [Dark Souls Remastered Mod Launcher](https://www.nexusmods.com/darksoulsremastered/mods/1517) and [Mod-Engine-GUI-DSR](https://www.nexusmods.com/darksoulsremastered/mods/1300), which informed how profiles and DLLs are handled
