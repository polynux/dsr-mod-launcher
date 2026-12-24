# Product

<!-- impeccable:product-schema 1 -->

## Platform

Linux desktop, native window

## Users

Primarily the author: a Linux player of Dark Souls: Remastered who mods the game. They set Bonfire up once (game folder, Proton or Wine runtime, optional gamescope, Simplified ModEngine 2), then open it mostly to press Launch and sometimes to switch which mods are on.

## Product Purpose

Bonfire configures and launches Dark Souls: Remastered on Linux through Proton or Wine, with Simplified ModEngine 2 mod loading, without editing Steam's launch options. Success is: open the app, see that everything is ready and which mods are active, press Launch.

## Positioning

A small, Linux-native launcher that invokes Proton or Wine directly with the right environment (DLL override, prefix, optional Steam integration, gamescope wrapper), installs ModEngine and mod ZIPs into the game folder, and writes `modengine.toml` itself. Steam is optional.

## Operating Context

- Desktop window (default 1180×860; it stacks when tiled narrower than 860) on a Linux desktop, used right before playing.
- Typical session: open, check status, maybe toggle a mod or install a ZIP downloaded from Nexus, launch, close.
- Setup (game folder, runtime, prefix, Steam root, gamescope, overrides, custom loader) happens rarely and should not crowd the everyday screen.

## Capabilities and Constraints

- One Blood program: `core/` does the work, `app/` is the window, drawn by Blood's `ui` package. The compiler version is pinned.
- Must work fully offline: nothing is loaded from the internet at runtime; everything is bundled.
- Distributed as an AppImage only.
- Does not download the game, ModEngine, or mods; opens the Nexus page and installs the ZIP the user downloaded.

## Brand Commitments

- The name "Bonfire" and the flame icon in `assets/icon.svg` / `assets/icon.png` stay.

## Evidence on Hand

- README.md describes features and caveats. The pictures in `assets/screenshots/` show made-up data. No testimonials or user counts exist; do not invent them.

## Product Principles

1. The everyday path is: see readiness, see active mods, launch. Everything else is one step away.
2. Say exactly what is wrong and how to fix it; never hide the effective command.
3. Never touch game files or Steam config beyond what the user asked for.
