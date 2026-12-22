// Fake Tauri backend for previewing ui/ in a browser without building the app.
// Pick a state with ?s=ready|warn|noengine|unmodded|blocked|running|exited|many|empty (default: ready). Demo data is made up.
(() => {
  const params = new URLSearchParams(location.search);
  const scenario = params.get("s") || "ready";
  const settings = {
    gameDir: "/home/player/.local/share/Steam/steamapps/common/DARK SOULS REMASTERED",
    gameExe: "DarkSoulsRemastered.exe", runtime: "proton",
    protonPath: "/home/player/.local/share/Steam/compatibilitytools.d/GE-Proton9-20/proton",
    compatData: "/home/player/.local/share/Steam/steamapps/compatdata/570940",
    winePrefix: "/home/player/.local/share/bonfire/wineprefix", launchTarget: "game", bootstrapExe: "",
    args: "", dllOverrides: "", useModEngine: true, modengineConfig: "modengine.toml",
    enabledMods: ["mods/Daughters of Ash", "mods/Classic Bonfire"], steamIntegration: true,
    steamRoot: "/home/player/.local/share/Steam", steamAppId: "570940", useGamescope: scenario !== "blocked",
    gamescopePath: "/usr/bin/gamescope", gamescopeOutputWidth: 2560, gamescopeOutputHeight: 1440,
    gamescopeGameWidth: 0, gamescopeGameHeight: 0, gamescopeFps: 60, gamescopeScreen: "fullscreen",
    gamescopeGrabKeyboard: false, gamescopeGrabMouse: true, gamescopeExtraArgs: "",
  };
  if (scenario === "blocked") settings.protonPath = "";
  if (scenario === "unmodded") settings.useModEngine = false;
  if (scenario === "empty") Object.assign(settings, { gameDir: "", protonPath: "", useGamescope: false });
  const mods = scenario === "empty" ? [] : [
    { name: "Classic Bonfire", path: "mods/Classic Bonfire", enabled: true },
    { name: "Daughters of Ash", path: "mods/Daughters of Ash", enabled: true },
    { name: "Prepare to Die Again", path: "mods/Prepare to Die Again", enabled: false },
    { name: "Re-Remastered textures (4K, community pack v2.3 with a long folder name)", path: "mods/Re-Remastered textures (4K, community pack v2.3 with a long folder name)", enabled: false },
  ];
  if (scenario === "many") {
    for (let i = 1; i <= 30; i++) mods.push({ name: `Demo mod ${i}`, path: `mods/Demo mod ${i}`, enabled: i % 3 === 0 });
  }
  const errors = scenario === "blocked" ? ["Choose a Proton install (the `proton` script inside your Proton folder)."] :
    scenario === "empty" ? ["Choose the Dark Souls: Remastered game folder.", "Choose a Proton install (the `proton` script inside your Proton folder)."] : [];
  const warnings = scenario === "warn" || scenario === "blocked" ? ["The Proton prefix does not exist yet. Proton will create it on the first launch."] :
    scenario === "noengine" ? ["dinput8.dll was not found in the game folder. Install Simplified ModEngine 2 there, or mods will not load."] : [];
  const validation = {
    errors, warnings, effectiveDllOverrides: "dinput8=n,b",
    command: errors.length ? "" : "cd '/home/player/.local/share/Steam/steamapps/common/DARK SOULS REMASTERED' && WINEDLLOVERRIDES=dinput8=n,b STEAM_COMPAT_DATA_PATH=/home/player/.local/share/Steam/steamapps/compatdata/570940 STEAM_COMPAT_CLIENT_INSTALL_PATH=/home/player/.local/share/Steam SteamAppId=570940 SteamGameId=570940 SteamClientLaunch=1 SteamEnv=1 /usr/bin/gamescope -W 2560 -H 1440 -r 60 -f --force-grab-cursor -- /home/player/.local/share/Steam/compatibilitytools.d/GE-Proton9-20/proton run '/home/player/.local/share/Steam/steamapps/common/DARK SOULS REMASTERED/DarkSoulsRemastered.exe'",
    modengineConfig: "", gameExe: "", gameDirExists: scenario !== "empty", gameExeExists: scenario !== "empty",
    dinput8Present: scenario !== "noengine", prefixExists: scenario !== "warn", gamescopeAvailable: true,
  };
  const workspace = () => ({ settings, mods, dllMods: { active: scenario === "empty" ? [] : [{ name: "DSFix.dll", path: "/g/dllMods/DSFix.dll" }], inactive: scenario === "empty" ? [] : [{ name: "PvPWatchdog.dll", path: "/g/InactiveDLLs/PvPWatchdog.dll" }] }, validation });
  const running = scenario === "running" ? { pid: 48213, logPath: "/home/player/.config/dev.polynux.bonfire/logs/launch-1765000000-120.log", startedAt: Math.floor(Date.now()/1000) - 1800 } : null;
  window.__TAURI__ = {
    event: { listen: async (_name, handler) => {
      if (scenario === "exited") setTimeout(() => handler({ payload: { pid: 48213, code: 1, logPath: "/home/player/.config/dev.polynux.bonfire/logs/launch-1765000000-120.log" } }), 50);
      return () => {};
    } },
    core: { invoke: async (cmd, args) => {
      if (cmd === "bootstrap") return { workspace: workspace(), running, logDir: "/home/player/.config/dev.polynux.bonfire/logs",
        detections: { runtimes: [{ name: "GE-Proton9-20", path: settings.protonPath || "/x/GE-Proton9-20/proton", kind: "proton" }, { name: "Proton 9.0 (Beta)", path: "/p/Proton 9.0/proton", kind: "proton" }, { name: "System Wine", path: "/usr/bin/wine", kind: "wine" }], gameDirs: [], steamRoots: [] } };
      if (cmd === "save_settings") {
        Object.assign(settings, args.settings);
        for (const mod of mods) mod.enabled = settings.enabledMods.includes(mod.path);
        return workspace();
      }
      return workspace();
    } },
  };
})();
