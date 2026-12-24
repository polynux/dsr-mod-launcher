# Bonfire

**Play Dark Souls: Remastered with mods on Linux.** Bonfire finds your game, installs your mods, and starts everything with the right Proton settings.

![Bonfire ready to launch: mods on the left, setup on the right, and the Launch button in the top-right corner](assets/screenshots/launcher.png)

- Turn mods on and off with one click, and install them from their ZIP file.
- Choose your Proton or Wine version from a list.
- See at a glance whether the game can start, and what to fix if it can't.
- Use gamescope for resolution, frame cap and fullscreen, if you want to.

**[Download Bonfire](https://github.com/polynux/dsr-mod-launcher/releases/latest)** (also on [Forgejo](https://git.grossebeut.eu/polynux/dsr-mod-launcher/releases/latest))

> [!WARNING]
> **Before you play with mods:** [back up your saves](#back-up-your-saves), and play offline. Playing online with mods can get you banned.

## What you need

- **Dark Souls: Remastered**, already installed.
- **Proton or Wine.** If you play through Steam, you already have Proton.
- **A recent 64-bit Linux system**, with glibc 2.38 or newer (to see yours, run `ldd --version`) and a Vulkan driver.

Bonfire doesn't include the game or any mods.

## Get started

### 1. Start Bonfire

Download the file that ends in `.AppImage`. Then right-click it, open its properties and allow it to run as a program. Double-click it to start.

Or in a terminal:

```sh
chmod +x Bonfire-*.AppImage
./Bonfire-*.AppImage
```

There is nothing to install. On its first start, Bonfire looks for your game and for Proton by itself.

### 2. Check that the game is found

Look at the top of the window:

- **Bonfire lit** and an orange **Launch** button: everything is ready.
- **Bonfire not lit** and a grey button: something is missing. Click the buttons under the message, and each one takes you to the setting to fix.

![Bonfire showing two problems, with a button for each one](assets/screenshots/problems.png)

If your game wasn't found, click **Detect installs**. If that doesn't help, click **Change** on the **Game** row, then **Browse…**, and choose the folder that contains `DarkSoulsRemastered.exe`.

### 3. Install Mod Engine

Mods need a small free add-on called **Simplified ModEngine 2**. You only do this once.

1. On the **Mod Engine** row, click **Change**. If there is an **Install Mod Engine** button at the top, it takes you to the same place.
2. Click **Open the Nexus page** and download the ZIP file. Nexus Mods asks you to log in.
3. Back in Bonfire, click **Choose ZIP and install…** and pick that file.

![The Mod Engine row, open, with the button to the Nexus page and the install button](assets/screenshots/mod-engine.png)

### 4. Add your mods

1. Download a mod for Dark Souls: Remastered as a ZIP file.
2. In Bonfire, click **Install ZIP…** and pick it. The mod appears in the list, already turned on.
3. Tick or untick mods to choose which ones to use.

**Is your mod a `.7z` or `.rar` file?** Extract it yourself, click **Open folder**, copy the mod's folder into `mods`, then click **Refresh**.

### 5. Play

Click **Launch**, or press `Ctrl+Enter`.

If you own the game on Steam, keep Steam running. Your saves and achievements need it.

## Everyday tasks

| I want to… | Do this |
| --- | --- |
| Play without mods | Open **Mod Engine**, untick **Load Simplified ModEngine 2** |
| Remove a mod | Click **Open folder**, delete its folder in `mods`, then click **Refresh** |
| Update a mod | Remove it first, then install the new ZIP |
| Update Mod Engine | Open **Mod Engine**, tick **Replace existing engine files**, then choose the new ZIP |
| Change the Proton version | Open **Runtime** and pick one from the list |
| Set the resolution or a frame cap | Open **Display** and tick **Run inside gamescope** (gamescope has to be installed) |
| Start from Steam instead | Open **Command** and copy the **Steam launch options** |
| Update Bonfire | Download the new AppImage and delete the old one. Your settings are kept |

![Choosing a Proton version from the list](assets/screenshots/proton-versions.png)

## Back up your saves

Your saves are in this folder:

```
~/.local/share/Steam/steamapps/compatdata/570940/pfx/drive_c/users/steamuser/Documents/NBGI/DARK SOULS REMASTERED
```

Copy it somewhere safe before you add or change mods. Saves made with a mod may not work without it.

If you changed the **Proton prefix folder** in Bonfire, look in that folder instead of `compatdata/570940`.

## If something goes wrong

**The Launch button is grey.**
Click the buttons under "Bonfire not lit". Each one opens the setting that needs your attention.

**The game starts, but without my mods.**
Check that the mod is ticked, and that the **Mod Engine** row says **On**. If it says **On, but not installed**, follow [step 3](#3-install-mod-engine).

**The game closes right away.**
Click **Open log** at the top of the window. Try turning all mods off, then on again one by one, or pick another Proton version.

**Bonfire says it couldn't install my mod.**
The message gives the reason. Usually the mod is already installed (remove it first), or the file isn't a ZIP.

**Browse… or Install ZIP… does nothing, or says the file picker didn't open.**
Install `xdg-desktop-portal` with the backend for your desktop, or `zenity`, or `kdialog`.

**Bonfire doesn't start.**
Start it from a terminal to see the message:
- `version 'GLIBC_2.38' not found`: your Linux system is too old for this version.
- `Bonfire couldn't open its window`: install the Vulkan driver of your graphics card. Without one for it, `mesa-vulkan-drivers` (`vulkan-swrast` on Arch) draws the window on the processor.
- `error while loading shared libraries`: install the library it names. Every desktop normally has them.
- A message about FUSE: start it with `./Bonfire-*.AppImage --appimage-extract-and-run`.

**Still stuck?** [Open an issue](https://github.com/polynux/dsr-mod-launcher/issues) and attach the log. The logs are in `~/.config/dev.polynux.bonfire/logs`. They contain folder paths with your user name, so check them before you share them.

## Learn more

- [How it works](docs/how-it-works.md): every setting, what Bonfire changes in your game folder, and the exact launch command.
- [Development](docs/development.md): build Bonfire yourself and find your way around the code.

## Licence

Bonfire is free software under the [GNU GPL, version 3](LICENSE). You may use, share and change it. If you share a changed version, share its source under the same licence.

The bundled font, Public Sans, is under the [SIL Open Font License](assets/fonts/OFL-PublicSans.txt). The AppImage also carries the licences of the libraries it is built from.
