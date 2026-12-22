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
  [/proton prefix/i, "compatData", "Show the Proton prefix"],
  [/proton install/i, "protonPath", "Choose a Proton install"],
  [/wine binary/i, "protonPath", "Choose a Wine binary"],
  [/gamescope binary/i, "gamescopePath", "Choose the gamescope binary"],
  [/output resolution/i, "gamescopeOutputWidth", "Fix the gamescope output size"],
  [/game resolution/i, "gamescopeGameWidth", "Fix the gamescope game size"],
  [/frame rate/i, "gamescopeFps", "Fix the frame cap"],
  [/extra gamescope/i, "gamescopeExtraArgs", "Fix the extra gamescope arguments"],
  [/parse arguments|%command%/i, "gameArgs", "Fix the arguments"],
  [/steam root/i, "steamRoot", "Choose the Steam folder"],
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
  renderState();
  renderMods();
  renderDlls();
  renderSummaries();
  renderSetupStatus();
  renderCommand();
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

/** What each closed Setup row says about itself: the choice, then its details. */
function summaries(settings) {
  const validation = state.validation || {};
  const runtime = runtimeName(settings);
  const steam = settings.runtime === "wine" ? "" : settings.steamIntegration ? "Steam integration on" : "Steam integration off";

  let engine = "Off";
  if (settings.useModEngine) engine = validation.gameDirExists && !validation.dinput8Present ? "On, but not installed" : "On";

  let display = ["The game's own window", ""];
  if (settings.useGamescope) {
    const { gamescopeOutputWidth: width, gamescopeOutputHeight: height, gamescopeFps: fps } = settings;
    const details = [width && height && `${width}×${height}`, settings.gamescopeScreen, fps && `${fps} fps cap`];
    display = ["Gamescope", details.filter(Boolean).join(", ")];
  }

  const target =
    settings.launchTarget === "bootstrap"
      ? basename(settings.bootstrapExe) || "Custom loader"
      : basename(settings.gameExe) || "DarkSoulsRemastered.exe";

  return {
    setGame: [basename(settings.gameDir) || "Not chosen", ""],
    setRuntime: runtime ? [runtime, steam] : ["Not chosen", ""],
    setEngine: [engine, ""],
    setDisplay: display,
    setCommand: [target, settings.args],
  };
}

function currentIssues() {
  const { errors = [], warnings = [] } = state.validation || {};
  return [
    ...errors.map((text) => ({ text, kind: "error", ...fixFor(text) })),
    ...warnings.map((text) => ({ text, kind: "warn", ...fixFor(text) })),
  ];
}

/**
 * Each problem is written where it gets fixed: on the closed Setup row, and
 * under the field itself once the row is open (CSS hides the row's copy).
 */
function renderSummaries() {
  if (!state.settings) return;
  const values = summaries(state.settings);
  for (const [id, [choice, details]] of Object.entries(values)) {
    $(`${id}Value`).replaceChildren(choice, details ? el("small", { text: details }) : "");
    $(`${id}Issues`).replaceChildren();
  }

  document.querySelectorAll(".field-issue").forEach((node) => {
    const target = $(node.dataset.for);
    const ids = (target.getAttribute("aria-describedby") || "").split(" ").filter((id) => id && id !== node.id);
    if (ids.length) target.setAttribute("aria-describedby", ids.join(" "));
    else target.removeAttribute("aria-describedby");
    node.remove();
  });
  for (const [index, { text, kind, field }] of currentIssues().entries()) {
    const target = field && $(field);
    if (!target) continue;
    const row = target.closest(".setting");
    $(`${row.id}Issues`).append(el("span", { className: `issue is-${kind}` }, withCode(text)));
    const id = `fieldIssue${index}`;
    target
      .closest(".field, .install-box")
      .append(el("p", { id, className: `issue field-issue is-${kind}`, dataset: { for: field } }, withCode(text)));
    target.setAttribute("aria-describedby", `${target.getAttribute("aria-describedby") || ""} ${id}`.trim());
  }
}

function modsSentence() {
  if (!state.settings.useModEngine) return "Ready to launch without mods.";
  const mods = state.mods.filter((mod) => mod.enabled).length;
  const dlls = state.dllMods.active?.length || 0;
  const loaded = [mods && plural(mods, "mod"), dlls && plural(dlls, "DLL")].filter(Boolean).join(" and ");
  return loaded ? `Ready to launch with ${loaded}.` : "Ready to launch. No mods are turned on.";
}

function setText(id, children) {
  const next = el("div", {}, children);
  // Rewriting identical text would make screen readers announce it again.
  if ($(id).textContent !== next.textContent) $(id).replaceChildren(...next.childNodes);
}

function fixButton({ field, label }) {
  return el("button", { type: "button", className: "btn", text: label, onclick: () => goToField(field) });
}

function logButton(path) {
  return el("button", { type: "button", className: "btn btn-link", text: "Open log", onclick: () => openPath(path) });
}

function renderState() {
  const settings = state.settings;
  if (!settings) return;

  const issues = currentIssues();
  const errors = issues.filter((issue) => issue.kind === "error");
  const engineMissing = settings.useModEngine && issues.find((issue) => issue.field === "installModEngine");

  let title = "Bonfire lit";
  let note = modsSentence();
  let actions = [];

  if (state.running) {
    title = "The game is running";
    note = `Started at ${formatTime(state.running.startedAt)}, process ${state.running.pid}.`;
    actions = [logButton(state.running.logPath)];
  } else if (state.launching) {
    title = "Launching…";
    note = "Starting the game.";
  } else if (errors.length) {
    title = "Bonfire not lit";
    // An error no field can fix has no button or row, so its text goes here.
    const stuck = errors.filter((issue) => !issue.field).map((issue) => issue.text);
    const count = errors.length === 1 ? "One thing" : `${errors.length} things`;
    note = [`${count} to fix before you can launch.`, ...stuck].join(" ");
    actions = errors.filter((issue) => issue.field).map(fixButton);
  } else if (engineMissing) {
    note = "Ready to launch, but mods won't load until Mod Engine is installed.";
    actions = [fixButton(engineMissing)];
  }

  if (!state.running && !state.launching && state.lastExit) {
    const { code, logPath } = state.lastExit;
    const failed = code !== null && code !== 0;
    actions.push(
      el("p", { className: failed ? "last-run is-bad" : "last-run" }, [
        code === null ? "The last run ended without an exit code. " : `The last run exited with code ${code}. `,
        logButton(logPath),
      ])
    );
  }

  const blocked = errors.length > 0;
  document.body.dataset.fire = state.running || !blocked ? "lit" : "cold";
  setText("stateTitle", title);
  setText("stateNote", withCode(note));
  $("stateActions").replaceChildren(...actions);

  const button = $("launchButton");
  button.disabled = state.launching || state.busy || Boolean(state.running) || blocked;
  $("launchLabel").textContent = state.running ? "Running" : state.launching ? "Launching…" : "Launch";
}

/** Backend messages mark code with backticks; render those spans as <code>. */
function withCode(text) {
  return String(text)
    .split("`")
    .map((part, index) => (index % 2 ? el("code", { text: part }) : part));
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
  $("dllSection").hidden = !hasGame;
  $("installModZip").disabled = !hasGame || state.busy;
  $("refreshMods").disabled = !hasGame || state.busy;
  $("openModsFolder").disabled = !state.validation?.gameDirExists;
  $("engineOffNote").hidden = !settings || settings.useModEngine || !state.mods.length;

  if (!hasGame) {
    list.replaceChildren(
      el("li", { className: "empty" }, [
        el("p", { text: "Your mods show up here once Bonfire knows where the game is." }),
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
      ])
    );
    return;
  }

  list.replaceChildren(
    ...state.mods.map((mod) =>
      el("li", {}, [
        el("label", { className: "item" }, [
          el("input", {
            type: "checkbox",
            checked: mod.enabled,
            dataset: { mod: mod.path },
            onchange: (event) => toggleMod(mod.path, event.target.checked),
          }),
          el("span", { className: "item-name", text: mod.name }),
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
      el("li", { className: "empty", text: "No DLL mods. ZIPs that contain only DLLs are installed here." })
    );
    return;
  }

  list.replaceChildren(
    ...all.map((file) =>
      el("li", {}, [
        el("label", { className: "item" }, [
          el("input", {
            type: "checkbox",
            checked: file.active,
            // The path changes when the file moves; the name doesn't.
            dataset: { dll: file.name },
            onchange: (event) => toggleDll(file.path, event.target.checked),
          }),
          el("span", { className: "item-name", text: file.name }),
          el("span", { className: "item-place", text: file.active ? "dllMods/" : "InactiveDLLs/" }),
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

  // The problem itself is already written under the field.
  const issues = currentIssues();
  const reported = new Set(issues.map((issue) => issue.field));
  if (reported.has("gameDir")) setStatus("gameDirStatus", "");
  if (reported.has("installModEngine")) setStatus("engineStatus", "");
  if (reported.has("gamescopePath")) setStatus("gamescopeStatus", "");

  const hasGame = Boolean(settings?.gameDir);
  $("detectButton").classList.toggle("btn-primary", !hasGame);
  $("installModEngine").disabled = !hasGame || state.busy;
  $("installModEngine").classList.toggle("btn-primary", !validation.dinput8Present);
  $("installModEngine").textContent = validation.dinput8Present ? "Choose ZIP and reinstall…" : "Choose ZIP and install…";
  $("writeConfig").disabled = !hasGame;
  $("openGameFolder").disabled = !validation.gameDirExists;
  $("openLogsFolder").disabled = !state.logDir;

  for (const id of TEXT_FIELDS) {
    const invalid = issues.some((issue) => issue.kind === "error" && issue.field === id);
    $(id).setAttribute("aria-invalid", invalid ? "true" : "false");
  }
}

function renderCommand() {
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

function goToField(id) {
  const field = $(id);
  const row = field?.closest(".setting");
  if (!row) return;
  row.open = true;
  requestAnimationFrame(() => {
    (field.closest(".field") || field).scrollIntoView({ block: "center" });
    field.focus({ preventScroll: true });
  });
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
      setStatus("modStatus", result.warning ? `${summary} ${result.warning}` : summary, result.warning ? "warn" : "ok");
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
      setStatus("modengineInstallStatus", message, result.warning ? "warn" : "ok");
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
  renderState();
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
    renderState();
  }
}

function onGameExited(payload) {
  state.running = null;
  state.lastExit = {
    pid: payload?.pid,
    code: payload?.code ?? null,
    logPath: payload?.logPath || "",
  };
  renderState();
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

function bindEvents() {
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

  if (!tauri?.core?.invoke) {
    setSaveState("Backend unavailable", true);
    setText("stateNote", "Open this window from the Bonfire app.");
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
  } catch (error) {
    setSaveState("Couldn't load settings", true);
    setText("stateTitle", "Settings didn't load");
    setText("stateNote", errText(error));
  }
}

boot();
