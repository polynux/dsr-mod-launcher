"use strict";

const $ = (id) => document.getElementById(id);

const NEXUS_URL = "https://www.nexusmods.com/darksoulsremastered/mods/766?tab=files";

/** Inputs that map 1:1 to a settings field and auto-save on edit. */
const TEXT_FIELDS = [
  "gameDir",
  "gameExe",
  "protonPath",
  "compatData",
  "winePrefix",
  "steamRoot",
  "steamAppId",
  "bootstrapExe",
  "gameArgs",
  "dllOverrides",
  "modengineConfig",
  "gamescopePath",
  "gamescopeOutputWidth",
  "gamescopeOutputHeight",
  "gamescopeGameWidth",
  "gamescopeGameHeight",
  "gamescopeFps",
  "gamescopeExtraArgs",
];

const TOGGLES = [
  "useModEngine",
  "steamIntegration",
  "useGamescope",
  "gamescopeGrabKeyboard",
  "gamescopeGrabMouse",
];

/** Backend messages mapped to the field that fixes them and a short label. */
const FIXES = [
  [/dinput8\.dll/i, "installModEngine", "Install Mod Engine"],
  [/mod engine config/i, "modengineConfig", "Fix the config file path"],
  [/compat-data/i, "compatData", "Choose the Proton prefix folder"],
  [/proton install/i, "protonPath", "Choose a Proton install"],
  [/wine binary/i, "protonPath", "Choose a Wine binary"],
  [/gamescope binary/i, "gamescopePath", "Choose the gamescope binary"],
  [/output resolution/i, "gamescopeOutputWidth", "Fix the gamescope output size"],
  [/game resolution/i, "gamescopeGameWidth", "Fix the gamescope game size"],
  [/frame rate/i, "gamescopeFps", "Fix the frame cap"],
  [/extra gamescope/i, "gamescopeExtraArgs", "Fix the extra gamescope arguments"],
  [/parse arguments|%command%/i, "gameArgs", "Fix the arguments"],
  [/steam root|steam integration/i, "steamIntegration", "Check Steam integration"],
  [/launch target|executable to launch/i, "launchTarget", "Choose the executable"],
  [/game folder/i, "gameDir", "Choose the game folder"],
];

const state = {
  settings: null,
  detections: { runtimes: [], gameDirs: [], steamRoots: [] },
  mods: [],
  dllMods: { active: [], inactive: [] },
  validation: null,
  running: null,
  lastExit: null,
  logDir: "",
  launching: false,
  busy: false,
};

let saveTimer = null;
let saveSequence = 0;
let saveQueue = Promise.resolve();
let toastTimer = null;

const tauri = window.__TAURI__;

function invoke(command, args) {
  if (!tauri?.core?.invoke) {
    return Promise.reject(new Error("Bonfire's backend is unavailable. Open this window from the Bonfire app."));
  }
  return tauri.core.invoke(command, args);
}

/* ── Small helpers ─────────────────────────────────────────── */

function el(tag, props = {}, children = []) {
  const node = document.createElement(tag);
  for (const [key, value] of Object.entries(props)) {
    if (value === undefined || value === null || value === false) continue;
    if (key === "className") node.className = value;
    else if (key === "text") node.textContent = value;
    else if (key === "dataset") Object.assign(node.dataset, value);
    else if (key.startsWith("on")) node.addEventListener(key.slice(2), value);
    else if (key in node && typeof value !== "string") node[key] = value;
    else node.setAttribute(key, value === true ? "" : value);
  }
  for (const child of [].concat(children)) {
    if (child === null || child === undefined || child === false) continue;
    node.append(child instanceof Node ? child : document.createTextNode(String(child)));
  }
  return node;
}

function errText(error) {
  if (typeof error === "string") return error;
  if (error && typeof error.message === "string") return error.message;
  try {
    return JSON.stringify(error);
  } catch {
    return String(error);
  }
}

function plural(count, one, many = `${one}s`) {
  return `${count} ${count === 1 ? one : many}`;
}

function basename(path) {
  return String(path || "").replace(/[\\/]+$/, "").split(/[\\/]/).pop() || "";
}

function dirname(path) {
  const index = Math.max(path.lastIndexOf("/"), path.lastIndexOf("\\"));
  return index > 0 ? path.slice(0, index) : "";
}

function formatBytes(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  const units = ["KiB", "MiB", "GiB"];
  let value = bytes;
  let unit = "B";
  for (const next of units) {
    if (value < 1024) break;
    value /= 1024;
    unit = next;
  }
  return `${value.toFixed(value >= 10 ? 0 : 1)} ${unit}`;
}

function formatTime(seconds) {
  return new Date(seconds * 1000).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });
}

function value(id) {
  return $(id).value.trim();
}

function numberValue(id) {
  const parsed = Number.parseInt($(id).value, 10);
  return Number.isFinite(parsed) && parsed > 0 ? parsed : 0;
}

function setNumber(id, raw) {
  const parsed = Number.parseInt(raw, 10);
  $(id).value = Number.isFinite(parsed) && parsed > 0 ? String(parsed) : "";
}

function checked(name, fallback) {
  return document.querySelector(`input[name="${name}"]:checked`)?.value || fallback;
}

function setRadio(name, current) {
  const input = document.querySelector(`input[name="${name}"][value="${CSS.escape(current || "")}"]`);
  if (input) input.checked = true;
}

function setStatus(id, text, kind = "") {
  const node = $(id);
  node.textContent = text || "";
  node.classList.remove("is-ok", "is-warn", "is-error", "is-busy");
  if (kind) node.classList.add(`is-${kind}`);
}

function toast(message, isError = false) {
  const node = $("toast");
  node.textContent = message;
  node.classList.toggle("is-error", Boolean(isError));
  node.classList.add("is-shown");
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => node.classList.remove("is-shown"), isError ? 6000 : 3200);
}

/* ── Form <-> settings ─────────────────────────────────────── */

function readForm() {
  return {
    ...state.settings,
    gameDir: value("gameDir"),
    gameExe: value("gameExe"),
    runtime: checked("runtime", "proton"),
    protonPath: value("protonPath"),
    compatData: value("compatData"),
    winePrefix: value("winePrefix"),
    launchTarget: checked("launchTarget", "game"),
    bootstrapExe: value("bootstrapExe"),
    args: value("gameArgs"),
    dllOverrides: value("dllOverrides"),
    useModEngine: $("useModEngine").checked,
    modengineConfig: value("modengineConfig"),
    enabledMods: Array.isArray(state.settings?.enabledMods) ? [...state.settings.enabledMods] : [],
    steamIntegration: $("steamIntegration").checked,
    steamRoot: value("steamRoot"),
    steamAppId: value("steamAppId"),
    useGamescope: $("useGamescope").checked,
    gamescopePath: value("gamescopePath"),
    gamescopeOutputWidth: numberValue("gamescopeOutputWidth"),
    gamescopeOutputHeight: numberValue("gamescopeOutputHeight"),
    gamescopeGameWidth: numberValue("gamescopeGameWidth"),
    gamescopeGameHeight: numberValue("gamescopeGameHeight"),
    gamescopeFps: numberValue("gamescopeFps"),
    gamescopeScreen: checked("gamescopeScreen", "windowed"),
    gamescopeGrabKeyboard: $("gamescopeGrabKeyboard").checked,
    gamescopeGrabMouse: $("gamescopeGrabMouse").checked,
    gamescopeExtraArgs: value("gamescopeExtraArgs"),
  };
}

function fillForm(source) {
  if (!source) return;
  $("gameDir").value = source.gameDir || "";
  $("gameExe").value = source.gameExe || "";
  $("protonPath").value = source.protonPath || "";
  $("compatData").value = source.compatData || "";
  $("winePrefix").value = source.winePrefix || "";
  $("steamRoot").value = source.steamRoot || "";
  $("steamAppId").value = source.steamAppId || "";
  $("bootstrapExe").value = source.bootstrapExe || "";
  $("gameArgs").value = source.args || "";
  $("dllOverrides").value = source.dllOverrides || "";
  $("modengineConfig").value = source.modengineConfig || "";
  $("useModEngine").checked = Boolean(source.useModEngine);
  $("steamIntegration").checked = source.steamIntegration !== false;
  $("useGamescope").checked = Boolean(source.useGamescope);
  $("gamescopePath").value = source.gamescopePath || "gamescope";
  setNumber("gamescopeOutputWidth", source.gamescopeOutputWidth);
  setNumber("gamescopeOutputHeight", source.gamescopeOutputHeight);
  setNumber("gamescopeGameWidth", source.gamescopeGameWidth);
  setNumber("gamescopeGameHeight", source.gamescopeGameHeight);
  setNumber("gamescopeFps", source.gamescopeFps);
  $("gamescopeGrabKeyboard").checked = Boolean(source.gamescopeGrabKeyboard);
  $("gamescopeGrabMouse").checked = Boolean(source.gamescopeGrabMouse);
  $("gamescopeExtraArgs").value = source.gamescopeExtraArgs || "";
  setRadio("runtime", source.runtime || "proton");
  setRadio("launchTarget", source.launchTarget || "game");
  setRadio("gamescopeScreen", source.gamescopeScreen || "windowed");
}

function applyWorkspace(workspace, fillInputs = false) {
  if (!workspace) return;
  state.settings = workspace.settings || state.settings;
  state.mods = workspace.mods || [];
  state.dllMods = workspace.dllMods || { active: [], inactive: [] };
  state.validation = workspace.validation || null;
  if (fillInputs) fillForm(state.settings);
  render();
}

/* ── Saving ────────────────────────────────────────────────── */

function setSaveState(text, isError = false) {
  const node = $("saveState");
  node.textContent = text;
  node.classList.toggle("is-error", isError);
}

function scheduleSave() {
  if (!state.settings) return;
  setSaveState("Unsaved changes");
  renderVisibility();
  clearTimeout(saveTimer);
  saveTimer = setTimeout(saveNow, 350);
}

function saveNow() {
  if (!state.settings) return Promise.resolve(null);
  clearTimeout(saveTimer);
  saveTimer = null;
  const sequence = ++saveSequence;
  const payload = readForm();
  setSaveState("Saving…");

  const task = saveQueue.then(async () => {
    try {
      const workspace = await invoke("save_settings", { settings: payload });
      if (sequence === saveSequence) {
        applyWorkspace(workspace);
        setSaveState("All changes saved");
      }
      return workspace;
    } catch (error) {
      if (sequence === saveSequence) {
        setSaveState("Couldn't save", true);
        toast(`Settings were not saved: ${errText(error)}`, true);
      }
      return null;
    }
  });

  saveQueue = task.catch(() => null);
  return task;
}

/* ── Rendering ─────────────────────────────────────────────── */

function render() {
  renderVisibility();
  renderHearth();
  renderMods();
  renderDlls();
  renderSetupStatus();
  renderAdvanced();
}

function isProton() {
  return checked("runtime", "proton") === "proton";
}

function renderVisibility() {
  const proton = isProton();
  $("protonFields").hidden = !proton;
  $("wineFields").hidden = proton;
  $("steamFields").hidden = !proton || !$("steamIntegration").checked;
  $("gamescopeFields").hidden = !$("useGamescope").checked;
  $("bootstrapField").hidden = checked("launchTarget", "game") !== "bootstrap";

  $("runtimePathLabel").textContent = proton ? "Proton script or folder" : "Wine binary";
  $("protonPath").placeholder = proton
    ? "~/.local/share/Steam/compatibilitytools.d/GE-Proton9-20/proton"
    : "/usr/bin/wine";
  const help = $("runtimePathHelp");
  help.replaceChildren(
    ...(proton
      ? ["The ", el("code", { text: "proton" }), " script inside a Proton install, or the install folder itself."]
      : ["A ", el("code", { text: "wine" }), " binary on your system or from a Wine build."])
  );
}

function fixFor(message) {
  // Ignore the path that follows "...: /home/...", so a folder name can't pick the fix.
  const text = String(message).split(/: [~/]/)[0];
  for (const [pattern, field, label] of FIXES) {
    if (!pattern.test(text)) continue;
    if (field === "launchTarget") {
      return { field: checked("launchTarget", "game") === "bootstrap" ? "bootstrapExe" : "gameExe", label };
    }
    return { field, label };
  }
  return { field: null, label: null };
}

function runtimeName(settings) {
  const install = (state.detections.runtimes || []).find((item) => item.path === settings.protonPath);
  if (install) return install.name;
  if (!settings.protonPath) return null;
  const name = basename(settings.protonPath);
  return name === "proton" ? basename(dirname(settings.protonPath)) || name : name;
}

function loadoutRows(settings) {
  const proton = settings.runtime !== "wine";
  const runtime = runtimeName(settings);
  const rows = [
    ["Runtime", runtime ? `${proton ? "Proton" : "Wine"}: ${runtime}` : "Not chosen", !runtime],
  ];

  if (settings.useModEngine) {
    const enabled = state.mods.filter((mod) => mod.enabled).length;
    const dlls = state.dllMods.active?.length || 0;
    let text = state.mods.length
      ? `${enabled} of ${plural(state.mods.length, "mod")} on`
      : "Mod Engine on, no mods yet";
    if (dlls) text += `, ${plural(dlls, "DLL")}`;
    rows.push(["Mods", text, false]);
  } else {
    rows.push(["Mods", "Off, game runs unmodded", true]);
  }

  if (settings.useGamescope) {
    const size =
      settings.gamescopeOutputWidth && settings.gamescopeOutputHeight
        ? `${settings.gamescopeOutputWidth}×${settings.gamescopeOutputHeight}`
        : "default size";
    rows.push(["Display", `Gamescope, ${size}, ${settings.gamescopeScreen}`, false]);
  } else {
    rows.push(["Display", "Game window", true]);
  }

  if (proton) {
    rows.push(["Steam", settings.steamIntegration ? "Integration on" : "Integration off", !settings.steamIntegration]);
  }
  return rows;
}

function renderHearth() {
  const hearth = $("hearth");
  const settings = state.settings;
  const validation = state.validation || { errors: [], warnings: [] };
  const errors = validation.errors || [];
  const warnings = validation.warnings || [];

  let heat = "cold";
  let title = "Loading…";
  let note = "";

  if (!settings) {
    title = "Loading…";
  } else if (state.running) {
    heat = "burning";
    title = "The game is running";
    note = `Started at ${formatTime(state.running.startedAt)}`;
  } else if (state.launching) {
    heat = "lit";
    title = "Launching…";
  } else if (errors.length) {
    title = "Not ready yet";
    note = errors.length === 1 ? "One thing to fix before launching." : `${errors.length} things to fix before launching.`;
  } else if (warnings.length) {
    heat = "smoulder";
    title = "Ready, with warnings";
  } else {
    heat = "lit";
    title = "Ready to launch";
  }

  hearth.dataset.heat = heat;
  $("hearthState").textContent = title;
  $("hearthNote").textContent = note;

  const loadout = $("loadout");
  loadout.replaceChildren(
    ...(settings ? loadoutRows(settings) : []).flatMap(([term, detail, off]) => [
      el("dt", { text: term }),
      el("dd", { text: detail, className: off ? "is-off" : "" }),
    ])
  );

  const button = $("launchButton");
  button.disabled =
    !settings || state.launching || state.busy || Boolean(state.running) || errors.length > 0;
  $("launchLabel").textContent = state.running ? "Running" : state.launching ? "Launching…" : "Launch";
  button.classList.toggle("is-busy", state.launching);

  const issues = $("issues");
  issues.replaceChildren(
    ...errors.map((text) => issueRow(text, "error")),
    ...warnings.map((text) => issueRow(text, "warn"))
  );

  renderSession();

  const badge = $("setupBadge");
  badge.hidden = errors.length === 0;
  badge.textContent = String(errors.length);
  badge.setAttribute("aria-label", `${plural(errors.length, "problem")} to fix`);
}

/** Backend messages mark code with backticks; render those spans as <code>. */
function withCode(text) {
  return String(text)
    .split("`")
    .map((part, index) => (index % 2 ? el("code", { text: part }) : part));
}

function issueRow(text, kind) {
  const { field, label } = fixFor(text);
  return el("div", { className: `issue is-${kind}` }, [
    el("p", {}, withCode(text)),
    field
      ? el("button", {
          type: "button",
          className: "btn btn-link",
          text: kind === "error" ? "Fix" : "Show",
          "aria-label": label || "Show in Setup",
          onclick: () => goToField(field),
        })
      : null,
  ]);
}

function renderSession() {
  const session = $("session");
  const text = $("sessionText");
  if (state.running) {
    session.hidden = false;
    text.replaceChildren("Process ", el("strong", { text: String(state.running.pid) }), " is writing to its log.");
    $("openLog").dataset.path = state.running.logPath;
  } else if (state.lastExit) {
    session.hidden = false;
    const { code, logPath } = state.lastExit;
    const failed = code !== null && code !== 0;
    text.replaceChildren(
      code === null
        ? "Last run ended without an exit code."
        : el("span", { className: failed ? "is-bad" : "", text: `Last run exited with code ${code}.` })
    );
    $("openLog").dataset.path = logPath;
  } else {
    session.hidden = true;
  }
}

/** Re-render a list, then put focus back on the control with the same key. */
function keepFocus(list, attribute, renderList) {
  const focused = document.activeElement;
  const key = list.contains(focused) ? focused.getAttribute(attribute) : null;
  renderList();
  if (key === null) return;
  const match = [...list.querySelectorAll(`[${attribute}]`)].find((node) => node.getAttribute(attribute) === key);
  match?.focus();
}

function renderMods() {
  keepFocus($("modList"), "data-mod", renderModList);
}

function renderDlls() {
  keepFocus($("dllList"), "data-dll", renderDllList);
}

function renderModList() {
  const settings = state.settings;
  const list = $("modList");
  const hasGame = Boolean(settings?.gameDir);
  const enabled = state.mods.filter((mod) => mod.enabled).length;

  $("modCount").textContent = state.mods.length ? `${enabled} of ${state.mods.length} on` : "";
  $("installModZip").disabled = !hasGame || state.busy;
  $("refreshMods").disabled = !hasGame || state.busy;
  $("openModsFolder").disabled = !state.validation?.gameDirExists;
  $("engineOffNote").hidden = !settings || settings.useModEngine || !state.mods.length;

  if (!hasGame) {
    list.replaceChildren(
      el("li", { className: "empty" }, [
        el("p", { text: "Choose the game folder to see your mods." }),
        el("button", { type: "button", className: "btn", text: "Open Setup", onclick: () => goToField("gameDir") }),
      ])
    );
    return;
  }

  if (!state.mods.length) {
    list.replaceChildren(
      el("li", { className: "empty" }, [
        el("p", {}, [
          "No mod folders yet. Install a mod ZIP downloaded from Nexus, or put a folder in ",
          el("code", { text: "mods/" }),
          " and refresh.",
        ]),
        el("button", { type: "button", className: "btn", text: "Install ZIP…", onclick: installModFromZip, disabled: state.busy }),
      ])
    );
    return;
  }

  list.replaceChildren(
    ...state.mods.map((mod) =>
      el("li", {}, [
        el("label", { className: "mod" }, [
          el("input", {
            type: "checkbox",
            checked: mod.enabled,
            dataset: { mod: mod.path },
            onchange: (event) => toggleMod(mod.path, event.target.checked),
          }),
          el("span", { className: "mod-name", text: mod.name }),
          el("span", { className: "mod-path", text: mod.path }),
        ]),
      ])
    )
  );
}

function renderDllList() {
  const list = $("dllList");
  const all = [
    ...(state.dllMods.active || []).map((file) => ({ ...file, active: true })),
    ...(state.dllMods.inactive || []).map((file) => ({ ...file, active: false })),
  ].sort((a, b) => a.name.localeCompare(b.name));

  if (!all.length) {
    list.replaceChildren(
      el("li", { className: "empty is-small", text: "No DLL mods. ZIPs that contain only DLLs are installed here." })
    );
    return;
  }

  list.replaceChildren(
    ...all.map((file) =>
      el("li", { className: `dll${file.active ? "" : " is-inactive"}` }, [
        el("span", { className: "dll-name", title: file.path, text: file.name }),
        el("label", { className: "switch" }, [
          el("input", {
            type: "checkbox",
            role: "switch",
            checked: file.active,
            // The path changes when the file moves; the name doesn't.
            dataset: { dll: file.name },
            "aria-label": `${file.name} active`,
            onchange: (event) => toggleDll(file.path, event.target.checked),
          }),
          el("span", { className: "switch-track", "aria-hidden": "true" }),
          el("span", { text: file.active ? "Active" : "Inactive" }),
        ]),
      ])
    )
  );
}

function renderSetupStatus() {
  const validation = state.validation || {};
  const settings = state.settings;

  if (!settings?.gameDir) setStatus("gameDirStatus", "");
  else if (validation.gameExeExists) setStatus("gameDirStatus", "Game found.", "ok");
  else if (validation.gameDirExists) setStatus("gameDirStatus", "Folder found, but the game executable isn't in it.", "warn");
  else setStatus("gameDirStatus", "This folder doesn't exist.", "error");

  if (!settings?.useModEngine) setStatus("engineStatus", "Off. The game launches without mods.");
  else if (validation.dinput8Present) setStatus("engineStatus", "dinput8.dll is in the game folder. Mod Engine is installed.", "ok");
  else if (validation.gameDirExists) setStatus("engineStatus", "dinput8.dll isn't in the game folder. Install Mod Engine below.", "warn");
  else setStatus("engineStatus", "Choose the game folder to check for Mod Engine.");

  if (!settings?.useGamescope) setStatus("gamescopeStatus", "");
  else if (validation.gamescopeAvailable) setStatus("gamescopeStatus", "Gamescope found.", "ok");
  else setStatus("gamescopeStatus", "Gamescope not found. Install it, or set the binary path.", "error");

  const hasGame = Boolean(settings?.gameDir);
  $("installModEngine").disabled = !hasGame || state.busy;
  $("installModEngine").textContent = validation.dinput8Present ? "Choose ZIP and reinstall…" : "Choose ZIP and install…";
  $("writeConfig").disabled = !hasGame;
  $("openGameFolder").disabled = !validation.gameDirExists;
  $("openLogsFolder").disabled = !state.logDir;

  const errors = validation.errors || [];
  for (const id of TEXT_FIELDS) {
    const invalid = errors.some((message) => fixFor(message).field === id);
    $(id).setAttribute("aria-invalid", invalid ? "true" : "false");
  }
}

function renderAdvanced() {
  const validation = state.validation || {};
  $("commandPreview").textContent = validation.command || "Fill in the setup to see the command.";
  $("effectiveOverride").textContent = validation.effectiveDllOverrides || "none";
  const overrides = String(validation.effectiveDllOverrides || "").trim();
  $("steamOptions").textContent = overrides ? `WINEDLLOVERRIDES="${overrides}" %command%` : "%command%";
}

function populateRuntimeSelect() {
  const select = $("runtimeSelect");
  const current = value("protonPath");
  const runtimes = state.detections.runtimes || [];
  const group = (label, installs) =>
    installs.length
      ? el(
          "optgroup",
          { label },
          installs.map((install) => el("option", { value: install.path, text: install.name }))
        )
      : null;

  select.replaceChildren(
    el("option", {
      value: "",
      text: runtimes.length ? "Choose a detected install…" : "No Proton or Wine installs found",
    }),
    ...[
      group("Proton", runtimes.filter((item) => item.kind === "proton")),
      group("Wine", runtimes.filter((item) => item.kind === "wine")),
    ].filter(Boolean)
  );
  select.value = runtimes.some((item) => item.path === current) ? current : "";
}

/* ── Navigation ────────────────────────────────────────────── */

function showView(name, { focus = false } = {}) {
  const play = name === "play";
  $("tabPlay").setAttribute("aria-selected", String(play));
  $("tabSetup").setAttribute("aria-selected", String(!play));
  $("tabPlay").tabIndex = play ? 0 : -1;
  $("tabSetup").tabIndex = play ? -1 : 0;
  $("viewPlay").hidden = !play;
  $("viewSetup").hidden = play;
  if (focus) (play ? $("tabPlay") : $("tabSetup")).focus();
  window.scrollTo({ top: 0 });
}

function goToField(id) {
  showView("setup");
  const field = $(id);
  if (!field) return;
  requestAnimationFrame(() => {
    (field.closest(".field") || field).scrollIntoView({ block: "center" });
    field.focus({ preventScroll: true });
  });
}

function watchSetupSections() {
  const links = [...document.querySelectorAll(".setup-nav a")];
  const observer = new IntersectionObserver(
    (entries) => {
      const visible = entries.filter((entry) => entry.isIntersecting);
      if (!visible.length) return;
      const top = visible.sort((a, b) => a.boundingClientRect.top - b.boundingClientRect.top)[0];
      for (const link of links) {
        link.setAttribute("aria-current", String(link.hash === `#${top.target.id}`));
      }
    },
    { rootMargin: "-80px 0px -55% 0px" }
  );
  document.querySelectorAll(".setup-section").forEach((section) => observer.observe(section));
}

/* ── Actions ───────────────────────────────────────────────── */

async function toggleMod(path, on) {
  const next = new Set(state.settings?.enabledMods || []);
  if (on) next.add(path);
  else next.delete(path);
  state.settings.enabledMods = [...next].sort();
  await saveNow();
}

async function toggleDll(path, active) {
  try {
    if (!(await saveNow())) {
      renderDlls();
      return;
    }
    const workspace = await invoke("set_dll_active", { path, active });
    applyWorkspace(workspace);
    setStatus("modStatus", `${basename(path)} ${active ? "moved to dllMods/" : "moved to InactiveDLLs/"}.`, "ok");
  } catch (error) {
    renderDlls();
    setStatus("modStatus", errText(error), "error");
  }
}

async function withBusy(task) {
  if (state.busy || state.launching) return;
  state.busy = true;
  render();
  try {
    await task();
  } finally {
    state.busy = false;
    render();
  }
}

function installModFromZip() {
  return withBusy(async () => {
    const saved = await saveNow();
    if (!saved) return;

    let archive;
    try {
      archive = await invoke("pick_archive", { start: null });
    } catch (error) {
      setStatus("modStatus", errText(error), "error");
      return;
    }
    if (!archive) return;

    setStatus("modStatus", `Installing ${basename(archive)}…`, "busy");
    try {
      const result = await invoke("install_mod_from_zip", { path: archive });
      applyWorkspace(result.workspace);
      const installed = result.install;
      const where = installed.kind === "dll" ? "dllMods/" : `${installed.path}/`;
      const summary = `Installed ${installed.name} into ${where} (${plural(installed.files, "file")}, ${formatBytes(installed.bytes)}).`;
      setStatus("modStatus", result.warning ? `${summary} ${result.warning}` : summary, result.warning ? "error" : "ok");
    } catch (error) {
      setStatus("modStatus", `Couldn't install ${basename(archive)}: ${errText(error)}`, "error");
    }
  });
}

function installModEngine() {
  return withBusy(async () => {
    setStatus("configStatus", "");
    const saved = await saveNow();
    if (!saved) {
      setStatus("modengineInstallStatus", "Settings couldn't be saved, so nothing was installed.", "error");
      return;
    }

    let archive;
    try {
      archive = await invoke("pick_archive", { start: null });
    } catch (error) {
      setStatus("modengineInstallStatus", errText(error), "error");
      return;
    }
    if (!archive) return;

    setStatus("modengineInstallStatus", `Extracting ${basename(archive)}…`, "busy");
    try {
      const result = await invoke("install_modengine_zip", {
        path: archive,
        overwrite: $("modengineOverwrite").checked,
      });
      applyWorkspace(result.workspace);
      $("useModEngine").checked = Boolean(result.workspace.settings.useModEngine);
      const installed = result.install;
      let message = `Installed ${plural(installed.files, "file")} (${formatBytes(installed.bytes)}).`;
      if (result.warning) message += ` ${result.warning}`;
      setStatus("modengineInstallStatus", message, result.warning ? "error" : "ok");
    } catch (error) {
      setStatus("modengineInstallStatus", errText(error), "error");
    }
  });
}

async function openNexusPage() {
  try {
    await invoke("open_url", { url: NEXUS_URL });
  } catch (error) {
    setStatus("modengineInstallStatus", errText(error), "error");
  }
}

async function openPath(path) {
  if (!path) return;
  try {
    await invoke("open_path", { path });
  } catch (error) {
    toast(errText(error), true);
  }
}

async function detectAll() {
  const button = $("detectButton");
  button.disabled = true;
  button.textContent = "Detecting…";
  try {
    state.detections = await invoke("detect_runtimes");
    populateRuntimeSelect();

    const detected = state.detections;
    const filled = [];
    const fill = (id, next, label) => {
      if (!next) return;
      $(id).value = next;
      filled.push(label);
    };

    if (!value("gameDir") || !state.validation?.gameDirExists) fill("gameDir", detected.gameDirs?.[0], "game folder");
    if (!value("protonPath")) {
      const install = detected.runtimes?.find((item) => item.kind === "proton") || detected.runtimes?.[0];
      if (install) {
        fill("protonPath", install.path, install.kind === "proton" ? "Proton" : "Wine");
        setRadio("runtime", install.kind);
      }
    }
    if (!value("compatData")) fill("compatData", detected.suggestedCompatData, "Proton prefix");
    if (!value("steamRoot")) fill("steamRoot", detected.steamRoots?.[0], "Steam folder");
    if (!detected.steamRoots?.length && !value("steamRoot") && $("steamIntegration").checked) {
      $("steamIntegration").checked = false;
      filled.push("Steam integration off");
    }
    if (!value("winePrefix")) fill("winePrefix", detected.winePrefix, "Wine prefix");
    if (
      detected.gamescopePath &&
      (!value("gamescopePath") || value("gamescopePath") === "gamescope" || !state.validation?.gamescopeAvailable)
    ) {
      if (value("gamescopePath") !== detected.gamescopePath) fill("gamescopePath", detected.gamescopePath, "gamescope");
    }

    renderVisibility();
    if (filled.length) await saveNow();

    const found = detected.gameDirs?.length
      ? `Found ${plural(detected.gameDirs.length, "game install")} and ${plural(detected.runtimes?.length || 0, "runtime")}.`
      : "No Steam install of the game found. Set the game folder by hand.";
    toast(filled.length ? `${found} Filled in: ${filled.join(", ")}.` : found, !detected.gameDirs?.length);
  } catch (error) {
    toast(`Detection failed: ${errText(error)}`, true);
  } finally {
    button.disabled = false;
    button.textContent = "Detect installs";
  }
}

async function writeConfig() {
  setStatus("configStatus", "Writing…", "busy");
  try {
    const result = await invoke("write_mod_engine_config", { settings: readForm() });
    applyWorkspace(result.workspace);
    setStatus("configStatus", `Wrote ${result.path}`, "ok");
  } catch (error) {
    setStatus("configStatus", errText(error), "error");
  }
}

async function launchGame() {
  if (state.launching || state.running || state.busy || !state.settings) return;
  // Claimed before any await so a second Ctrl+Enter can't start another launch.
  state.launching = true;
  renderHearth();
  try {
    // Ctrl+Enter can arrive before the debounced save; validate the current form.
    if (saveTimer && !(await saveNow())) return;
    const errors = state.validation?.errors || [];
    if (errors.length) {
      toast(errors[0], true);
      return;
    }

    state.lastExit = null;
    const result = await invoke("launch_game", { settings: readForm() });
    // The exit event can beat this reply for a process that dies at once.
    const exited = (pid) => state.lastExit?.pid === pid;
    if (!exited(result.pid)) {
      state.running = { pid: result.pid, logPath: result.logPath, startedAt: Math.floor(Date.now() / 1000) };
    }
    try {
      const status = await invoke("game_status");
      state.running = status && !exited(status.pid) ? status : null;
    } catch {
      // Status is a refinement; the process already started.
    }
    try {
      applyWorkspace(await invoke("rescan"));
    } catch {
      // A refresh failure is not a launch failure.
    }
  } catch (error) {
    toast(`Launch failed: ${errText(error)}`, true);
  } finally {
    state.launching = false;
    renderHearth();
  }
}

function onGameExited(payload) {
  state.running = null;
  state.lastExit = {
    pid: payload?.pid,
    code: payload?.code ?? null,
    logPath: payload?.logPath || "",
  };
  renderHearth();
  const code = state.lastExit.code;
  if (code !== null && code !== 0) toast(`The game exited with code ${code}. Check the log.`, true);
}

async function browseFor(button) {
  const target = $(button.dataset.pick);
  const kind = button.dataset.kind;
  let start = kind === "folder" ? target.value.trim() : dirname(target.value.trim());
  if (kind === "file" && !start.startsWith("/") && !start.startsWith("~")) start = value("gameDir");

  try {
    const picked = await invoke(kind === "folder" ? "pick_folder" : "pick_file", { start: start || null });
    if (!picked) return;
    target.value = picked;
    if (target.id === "protonPath") populateRuntimeSelect();
    await saveNow();
  } catch (error) {
    toast(errText(error), true);
  }
}

async function copyText(text, done) {
  if (!text) return;
  try {
    await navigator.clipboard.writeText(text);
    toast(done);
  } catch {
    const area = el("textarea", { readonly: true });
    area.value = text;
    area.className = "sprite";
    document.body.append(area);
    area.select();
    let copied = false;
    try {
      copied = document.execCommand("copy");
    } finally {
      area.remove();
    }
    toast(copied ? done : "Couldn't copy. Select the text and copy it by hand.", !copied);
  }
}

/* ── Wiring ────────────────────────────────────────────────── */

function bindTabs() {
  const tabs = [$("tabPlay"), $("tabSetup")];
  tabs.forEach((tab, index) => {
    tab.addEventListener("click", () => showView(index === 0 ? "play" : "setup"));
    tab.addEventListener("keydown", (event) => {
      if (event.key !== "ArrowLeft" && event.key !== "ArrowRight") return;
      event.preventDefault();
      showView(index === 0 ? "setup" : "play", { focus: true });
    });
  });
}

function bindEvents() {
  bindTabs();

  TEXT_FIELDS.forEach((id) => $(id).addEventListener("input", scheduleSave));
  TOGGLES.forEach((id) => $(id).addEventListener("change", scheduleSave));
  document
    .querySelectorAll('input[name="runtime"], input[name="launchTarget"], input[name="gamescopeScreen"]')
    .forEach((input) => input.addEventListener("change", scheduleSave));

  $("runtimeSelect").addEventListener("change", () => {
    const install = (state.detections.runtimes || []).find((item) => item.path === $("runtimeSelect").value);
    if (!install) return;
    $("protonPath").value = install.path;
    setRadio("runtime", install.kind);
    scheduleSave();
  });

  document.querySelectorAll("[data-pick]").forEach((button) => {
    button.addEventListener("click", () => browseFor(button));
  });

  $("detectButton").addEventListener("click", detectAll);
  $("launchButton").addEventListener("click", launchGame);
  $("installModZip").addEventListener("click", installModFromZip);
  $("refreshMods").addEventListener("click", async () => {
    setStatus("modStatus", "");
    if (await saveNow()) setStatus("modStatus", "Mod list refreshed.", "ok");
  });
  $("openModsFolder").addEventListener("click", async () => {
    if (saveTimer && !(await saveNow())) return;
    const game = value("gameDir").replace(/\/+$/, "");
    openPath(state.mods.length ? `${game}/mods` : game);
  });
  $("turnOnEngine").addEventListener("click", () => {
    $("useModEngine").checked = true;
    saveNow();
  });
  $("openLog").addEventListener("click", (event) => openPath(event.currentTarget.dataset.path));
  $("openLogsFolder").addEventListener("click", () => openPath(state.logDir));
  $("openGameFolder").addEventListener("click", async () => {
    if (saveTimer && !(await saveNow())) return;
    openPath(value("gameDir"));
  });
  $("writeConfig").addEventListener("click", writeConfig);
  $("installModEngine").addEventListener("click", installModEngine);
  $("openNexus").addEventListener("click", openNexusPage);
  $("copyCommand").addEventListener("click", () => copyText(state.validation?.command, "Launch command copied."));
  $("copySteam").addEventListener("click", () => copyText($("steamOptions").textContent, "Steam launch options copied."));

  document.addEventListener("keydown", (event) => {
    if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
      event.preventDefault();
      launchGame();
    }
  });

  window.addEventListener("beforeunload", () => {
    if (saveTimer) saveNow();
  });
}

async function boot() {
  bindEvents();
  watchSetupSections();

  if (!tauri?.core?.invoke) {
    setSaveState("Backend unavailable", true);
    $("hearthState").textContent = "Open Bonfire from the app";
    return;
  }

  tauri.event?.listen("game-exited", (event) => onGameExited(event.payload)).catch(() => {});

  try {
    const payload = await invoke("bootstrap");
    state.detections = payload.detections || state.detections;
    state.running = payload.running || null;
    state.logDir = payload.logDir || "";
    applyWorkspace(payload.workspace, true);
    populateRuntimeSelect();
    setSaveState("All changes saved");
    if (!state.settings?.gameDir) showView("setup");
  } catch (error) {
    setSaveState("Couldn't load settings", true);
    $("hearthState").textContent = "Settings didn't load";
    $("hearthNote").textContent = errText(error);
  }
}

boot();
