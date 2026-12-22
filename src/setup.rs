//! The Setup pane: one-line answers that open in place to be edited.

use crate::fields::{Field, Fix, Issue, Row, file_name};
use crate::parts::{
    Look, Palette, button, button_face, heading, help, input, issue_line, label, labelled_field,
    mono, notes, paragraph, report, segments, style, switch, text_field,
};
use crate::settings::{DEFAULT_GAME_EXE, GamescopeScreen, LaunchTarget, RuntimeKind};
use crate::state::{Bonfire, Spot, copy_command, copy_steam_options, pick_engine_zip};
use rune::{
    Align, Color, Cursor, El, HasPopup, LineCap, LiveRegion, ScrollSpec, Shape, Side, col, el, row,
    text,
};

pub fn setup(state: &Bonfire, issues: &[Issue], gutter: f32, p: &Palette) -> El {
    let saved = if state.is_saved() {
        "All changes saved"
    } else {
        "Unsaved changes"
    };
    // With no game folder, detecting is the next thing to do.
    let look = if state.has_game() {
        Look::Plain
    } else {
        Look::Primary
    };
    let head = row()
        .flex_wrap()
        .items_center()
        .gaps(4.0, 12.0)
        .min_h(38.0)
        .child(heading("Setup", 2, p))
        .child(
            text(saved)
                .key("save-state")
                .live_region(LiveRegion::Polite)
                .font(style(14.0, 400.0, 21.0))
                .color(p.moss)
                .grow(1.0),
        )
        .child(button(
            "detect",
            "Detect installs",
            look,
            !state.busy,
            p,
            |state: &mut Bonfire| state.detect(),
        ));
    col()
        .px(gutter)
        .pt(24.0)
        .pb(32.0)
        .child(head)
        .children(report(state.message(Spot::Setup), p).map(|line| line.key("setup-report")))
        .child(
            col()
                .mt(16.0)
                .gap(2.0)
                .children(Row::ALL.map(|id| setup_row(id, state, issues, p))),
        )
}

fn or(value: &str, fallback: &str) -> String {
    if value.is_empty() { fallback } else { value }.to_string()
}

/// What a closed row says: the choice, then its details.
fn summary(id: Row, state: &Bonfire) -> (String, String) {
    let settings = &state.settings;
    let none = String::new;
    match id {
        Row::Game => (or(file_name(&settings.game_dir), "Not chosen"), none()),
        Row::Runtime => {
            let steam = match (settings.runtime, settings.steam_integration) {
                (RuntimeKind::Wine, _) => "",
                (RuntimeKind::Proton, true) => "Steam integration on",
                (RuntimeKind::Proton, false) => "Steam integration off",
            };
            match state.runtime_name() {
                name if name.is_empty() => ("Not chosen".into(), none()),
                name => (name, steam.into()),
            }
        }
        Row::ModEngine => {
            let validation = &state.validation;
            let value = match (settings.use_mod_engine, validation.dinput8_present) {
                (false, _) => "Off",
                (true, false) if validation.game_dir_exists => "On, but not installed",
                (true, _) => "On",
            };
            (value.into(), none())
        }
        Row::Display if settings.use_gamescope => {
            let size = |w: u32, h: u32| (w > 0 && h > 0).then(|| format!("{w}×{h}"));
            let details = [
                size(
                    settings.gamescope_output_width,
                    settings.gamescope_output_height,
                ),
                Some(format!("{:?}", settings.gamescope_screen).to_lowercase()),
                (settings.gamescope_fps > 0).then(|| format!("{} fps cap", settings.gamescope_fps)),
            ];
            let details: Vec<_> = details.into_iter().flatten().collect();
            ("Gamescope".into(), details.join(", "))
        }
        Row::Display => ("The game's own window".into(), none()),
        Row::Command => {
            let target = match settings.launch_target {
                LaunchTarget::Game => or(file_name(&settings.game_exe), DEFAULT_GAME_EXE),
                LaunchTarget::Bootstrap => or(file_name(&settings.bootstrap_exe), "Custom loader"),
            };
            (target, settings.args.clone())
        }
    }
}

fn setup_row(id: Row, state: &Bonfire, issues: &[Issue], p: &Palette) -> El {
    let open = state.is_open(id);
    let (value, details) = summary(id, state);
    // Once the row is open, its problems sit under the controls instead.
    let problems: Vec<_> = issues
        .iter()
        .filter(|issue| !open && issue.fix.is_some_and(|(fix, _)| fix.row() == id))
        .collect();
    let answer = col()
        .grow(1.0)
        .min_w(0.0)
        .child(paragraph(value, style(16.0, 550.0, 24.0), p.ink))
        .children(
            (!details.is_empty()).then(|| paragraph(details, style(14.0, 400.0, 21.0), p.moss)),
        )
        .children(problems.into_iter().map(|issue| issue_line(issue, p)));
    let head = row()
        .key(id.key())
        .role("button")
        .expanded(open)
        .focusable(true)
        .focus_ring(2.0, 0.0, p.flame)
        .cursor(Cursor::Pointer)
        .hover_group()
        // An open row's header is part of its card, so only its button lights up.
        .hover_fill(if open { p.stone_1 } else { p.stone_3 })
        .press_fill(p.stone_1)
        .on_press(move |state: &mut Bonfire| state.toggle_row(id))
        .items_start()
        .gap(12.0)
        .px(16.0)
        .py(14.0)
        .radius(5.0)
        .child(
            text(id.name())
                .font(style(16.0, 400.0, 24.0))
                .color(p.moss)
                .w(88.0),
        )
        .child(answer)
        .child(
            // The whole row is the button; this shows it and lights up with it.
            button_face(if open { "Close" } else { "Change" }, Look::Small, true, p)
                .my(-3.0)
                .group_fill(p.stone_4)
                .group_border(p.ink),
        );
    let card = col().mx(-16.0).radius(5.0).child(head);
    if !open {
        return card;
    }
    let fields = match id {
        Row::Game => game(state, issues, p),
        Row::Runtime => runtime(state, issues, p),
        Row::ModEngine => mod_engine(state, issues, p),
        Row::Display => display(state, issues, p),
        Row::Command => command(state, issues, p),
    };
    card.fill(p.stone_1)
        .child(fields.px(16.0).pt(12.0).pb(24.0).gap(24.0))
}

fn game(state: &Bonfire, issues: &[Issue], p: &Palette) -> El {
    let found = if state.validation.game_exe_exists {
        "Game found."
    } else {
        ""
    };
    col()
        .child(text_field(
            state,
            issues,
            Field::GameDir,
            (
                "Game folder",
                "~/.local/share/Steam/steamapps/common/DARK SOULS REMASTERED",
            ),
            found,
            p,
        ))
        .child(text_field(
            state,
            issues,
            Field::GameExe,
            ("Game executable", "DarkSoulsRemastered.exe"),
            "Relative to the game folder, or an absolute path.",
            p,
        ))
}

/// The current install, and the button that opens `runtime_menu`.
fn runtime_select(state: &Bonfire, p: &Palette) -> El {
    let current = state
        .installs()
        .find(|install| install.path == state.settings.proton_path);
    let any = state.installs().next().is_some();
    let (name, ink) = match current {
        Some(install) => (install.name.as_str(), p.ink),
        None if any => ("Choose a detected install…", p.moss),
        None => ("None found. Set the path below.", p.moss),
    };
    let arrow = el()
        .size(12.0, 8.0)
        .shape(Shape::new().view_box(12.0, 8.0).stroke_svg(
            "M1.5 1.5 L6 6 L10.5 1.5",
            1.5,
            LineCap::Round,
            p.moss,
        ));
    let select = row()
        .key("runtime-select")
        .role("button")
        .label(format!("Detected installs: {name}"))
        .has_popup(HasPopup::Listbox)
        .expanded(state.runtime_menu)
        .items_center()
        .gap(12.0)
        .h(42.0)
        .px(12.0)
        .radius(5.0)
        .border(1.0, if any { p.edge } else { p.stone_4 })
        .child(
            text(name.to_string())
                .font(style(16.0, 400.0, 22.0))
                .color(ink)
                .truncate()
                .grow(1.0),
        );
    if !any {
        return select.disabled(true).cursor(Cursor::NotAllowed);
    }
    select
        .fill(p.stone_2)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.flame)
        .cursor(Cursor::Pointer)
        .hover_fill(p.stone_3)
        .hover_border(p.moss)
        .press_fill(p.stone_4)
        .on_press(|state: &mut Bonfire| state.runtime_menu = true)
        .child(arrow)
}

/// The list under `runtime_select`. It scrolls, so any number of installs fits.
/// Mounted on the page, where no pane can cut it off.
pub fn runtime_menu(state: &Bonfire, width: f32, p: &Palette) -> Option<El> {
    if !state.runtime_menu || state.installs().next().is_none() {
        return None;
    }
    let current = &state.settings.proton_path;
    let known = state.installs().any(|install| install.path == *current);
    let options = state.installs().enumerate().map(|(index, install)| {
        let path = install.path.clone();
        let on = install.path == *current;
        let option = row()
            .key(format!("install-{path}"))
            .role("option")
            .label(install.name.clone())
            .a11y_selected(on)
            .focusable(true)
            .focus_ring(2.0, -2.0, p.flame)
            .cursor(Cursor::Pointer)
            .items_center()
            .min_h(38.0)
            .px(12.0)
            .py(6.0)
            .radius(3.0)
            .hover_fill(p.stone_4)
            .press_fill(p.stone_2)
            .child(paragraph(
                install.name.clone(),
                style(16.0, if on { 550.0 } else { 400.0 }, 22.0),
                p.ink,
            ))
            .on_press(move |state: &mut Bonfire| state.choose_runtime(&path));
        let option = if on { option.fill(p.stone_4) } else { option };
        // The keyboard starts on the install in use.
        if on || (!known && index == 0) {
            option.autofocus()
        } else {
            option
        }
    });
    let list = col()
        .key("runtime-options")
        .shrink()
        .min_h(0.0)
        // Six and a half rows: the cut-off one shows that there are more.
        .max_h(250.0)
        .padding(4.0)
        .scroll(ScrollSpec::default())
        .children(options);
    Some(
        col()
            .key("runtime-menu")
            .role("listbox")
            .label("Detected installs")
            .focus_group()
            .modal(true, |state: &mut Bonfire| state.runtime_menu = false)
            .focus_return("runtime-select")
            .anchored_fit("runtime-select", Side::Bottom, Align::Start, 4.0)
            .w(width)
            .radius(5.0)
            .fill(p.stone_3)
            .border(1.0, p.edge)
            .shadow(8.0, 24.0, Color::srgba(0x00000080))
            .child(list),
    )
}

fn runtime(state: &Bonfire, issues: &[Issue], p: &Palette) -> El {
    let settings = &state.settings;
    let proton = settings.runtime == RuntimeKind::Proton;
    let kind = segments(
        "runtime-kind",
        "Run the game with",
        &[("Proton", RuntimeKind::Proton), ("Wine", RuntimeKind::Wine)],
        settings.runtime,
        p,
        |state, kind| state.change(|settings| settings.runtime = kind),
    );
    let detected = col()
        .gap(6.0)
        .child(label("Detected installs", p))
        .child(runtime_select(state, p));
    let body = col().child(kind).child(detected);
    if !proton {
        return body
            .child(text_field(
                state,
                issues,
                Field::RuntimePath,
                ("Wine binary", "/usr/bin/wine"),
                "A wine binary on your system or from a Wine build.",
                p,
            ))
            .child(text_field(
                state,
                issues,
                Field::WinePrefix,
                ("Wine prefix folder", "~/.local/share/bonfire/wineprefix"),
                "Passed as WINEPREFIX. Wine creates it on first launch.",
                p,
            ));
    }

    let body = body
        .child(text_field(
            state,
            issues,
            Field::RuntimePath,
            (
                "Proton script or folder",
                "~/.local/share/Steam/compatibilitytools.d/GE-Proton9-20/proton",
            ),
            "The proton script inside a Proton install, or the install folder itself.",
            p,
        ))
        .child(text_field(
            state,
            issues,
            Field::CompatData,
            ("Proton prefix folder", "~/.local/share/Steam/steamapps/compatdata/570940"),
            "Passed as STEAM_COMPAT_DATA_PATH. Pick the 570940 folder, not its pfx child. Proton creates the prefix on first launch.",
            p,
        ))
        .child(switch(
            "steam-integration",
            "Steam integration",
            "Sets the Steamworks variables so saves, achievements and online play work. Steam must be running. Turn it off for copies without Steam; Proton still launches.",
            settings.steam_integration,
            p,
            |state| state.change(|settings| settings.steam_integration = !settings.steam_integration),
        ));
    if !settings.steam_integration {
        return body;
    }
    body.child(text_field(
        state,
        issues,
        Field::SteamRoot,
        ("Steam folder", "~/.local/share/Steam"),
        "",
        p,
    ))
    .child(
        text_field(
            state,
            issues,
            Field::SteamAppId,
            ("Steam app ID", "570940"),
            "",
            p,
        )
        .w(200.0),
    )
}

fn mod_engine(state: &Bonfire, issues: &[Issue], p: &Palette) -> El {
    let settings = &state.settings;
    let installed = state.validation.dinput8_present;
    let status = match (settings.use_mod_engine, installed) {
        (false, _) => "Off. The game launches without mods.",
        (true, true) => "dinput8.dll is in the game folder. Mod Engine is installed.",
        (true, false) if state.validation.game_dir_exists => "",
        (true, false) => "Choose the game folder to check for Mod Engine.",
    };
    let missing = issues
        .iter()
        .filter(|issue| issue.is_for(Fix::InstallEngine));

    let install = col()
        .gap(8.0)
        .child(heading("Install or update", 4, p))
        .children(missing.map(|issue| issue_line(issue, p)))
        .child(help("First download Simplified ModEngine 2 from Nexus Mods.", p))
        .child(
            button("nexus", "Open the Nexus page", Look::Small, true, p, |state: &mut Bonfire| {
                state.open_nexus()
            })
            .self_start(),
        )
        .child(help(
            "Then choose the ZIP. Bonfire extracts it into the game folder and leaves mods/ and your config alone.",
            p,
        ))
        .child(switch(
            "overwrite-engine",
            "Replace existing engine files (for updates)",
            "",
            state.overwrite_engine,
            p,
            |state| state.overwrite_engine = !state.overwrite_engine,
        ))
        .child(
            button(
                Fix::InstallEngine.key(),
                if installed { "Choose ZIP and reinstall…" } else { "Choose ZIP and install…" },
                if installed { Look::Plain } else { Look::Primary },
                state.has_game() && !state.busy,
                p,
                pick_engine_zip,
            )
            .self_start(),
        )
        .children(report(state.message(Spot::Engine), p).map(|line| line.key("engine-report")));

    let write = button(
        "write-config",
        "Write now",
        Look::Small,
        state.has_game(),
        p,
        |state: &mut Bonfire| state.write_engine_config(),
    );
    let config = labelled_field(
        state,
        issues,
        Field::EngineConfig,
        ("Config file", "modengine.toml"),
        "Relative to the game folder. Bonfire owns this file and rewrites it from the Mods list.",
        Some(write),
        p,
    )
    .children(report(state.message(Spot::EngineConfig), p).map(|line| line.key("config-report")));

    col()
        .child(switch(
            "use-mod-engine",
            "Load Simplified ModEngine 2",
            "Adds the dinput8=n,b DLL override and rewrites modengine.toml before each launch.",
            settings.use_mod_engine,
            p,
            |state| state.change(|settings| settings.use_mod_engine = !settings.use_mod_engine),
        ))
        .children((!status.is_empty()).then(|| help(status, p)))
        .child(install)
        .child(config)
}

fn display(state: &Bonfire, issues: &[Issue], p: &Palette) -> El {
    let settings = &state.settings;
    let body = col().child(switch(
        "use-gamescope",
        "Run inside gamescope",
        "Wraps Proton or Wine in Valve's compositor for scaling, frame limiting and mouse capture.",
        settings.use_gamescope,
        p,
        |state| state.change(|settings| settings.use_gamescope = !settings.use_gamescope),
    ));
    if !settings.use_gamescope {
        return body;
    }

    // Both numbers of a size share one problem, so both point at the width's notes.
    let pair = |title, (width, width_name), (height, height_name): (Field, _)| {
        let shared = format!("{}-notes", Field::key(width));
        col().gap(6.0).child(label(title, p)).child(
            row()
                .items_center()
                .gap(8.0)
                .child(input(state, issues, width, width_name, "Width", p).w(96.0))
                .child(text("×").font(style(16.0, 400.0, 24.0)).color(p.moss))
                .child(
                    input(state, issues, height, height_name, "Height", p)
                        .described_by(shared)
                        .w(96.0),
                ),
        )
    };
    let sizes = row()
        .flex_wrap()
        .gaps(16.0, 32.0)
        .child(pair(
            "Output size",
            (Field::OutputWidth, "Output width"),
            (Field::OutputHeight, "Output height"),
        ))
        .child(pair(
            "Game size",
            (Field::GameWidth, "Game width"),
            (Field::GameHeight, "Game height"),
        ));
    let frame_cap = col()
        .gap(6.0)
        .child(label("Frame cap", p))
        .child(input(state, issues, Field::FrameCap, "Frame cap", "Off", p).w(96.0))
        .child(notes("", issues, Field::FrameCap, p));

    let available = if state.validation.gamescope_available {
        "Gamescope found."
    } else {
        ""
    };
    body.child(text_field(
        state,
        issues,
        Field::GamescopePath,
        ("Gamescope binary", "gamescope"),
        available,
        p,
    ))
    .child(col().gap(8.0).child(sizes)
.child(notes("", issues, Field::OutputWidth, p))
.child(notes("", issues, Field::GameWidth, p)).child(help(
        "Leave a size empty for gamescope's default. Set both width and height, or neither.",
        p,
    )))
    .child(frame_cap)
    .child(segments(
        "gamescope-window",
        "Window",
        &[
            ("Windowed", GamescopeScreen::Windowed),
            ("Borderless", GamescopeScreen::Borderless),
            ("Fullscreen", GamescopeScreen::Fullscreen),
        ],
        settings.gamescope_screen,
        p,
        |state, screen| state.change(|settings| settings.gamescope_screen = screen),
    ))
    .child(
        col()
            .child(switch(
                "grab-mouse",
                "Keep the mouse inside the game",
                "",
                settings.gamescope_grab_mouse,
                p,
                |state| {
                    state.change(|settings| {
                        settings.gamescope_grab_mouse = !settings.gamescope_grab_mouse;
                    });
                },
            ))
            .child(switch(
                "grab-keyboard",
                "Grab the keyboard",
                "",
                settings.gamescope_grab_keyboard,
                p,
                |state| {
                    state.change(|settings| {
                        settings.gamescope_grab_keyboard = !settings.gamescope_grab_keyboard;
                    });
                },
            )),
    )
    .child(text_field(
        state,
        issues,
        Field::GamescopeArgs,
        ("Extra gamescope arguments", "--adaptive-sync --scaler fit"),
        "Added after the options above.",
        p,
    ))
}

fn command(state: &Bonfire, issues: &[Issue], p: &Palette) -> El {
    let settings = &state.settings;
    let mut body = col().child(segments(
        "launch-target",
        "Launch",
        &[
            ("Game executable", LaunchTarget::Game),
            ("Custom loader", LaunchTarget::Bootstrap),
        ],
        settings.launch_target,
        p,
        |state, target| state.change(|settings| settings.launch_target = target),
    ));
    if settings.launch_target == LaunchTarget::Bootstrap {
        body = body.child(text_field(
            state,
            issues,
            Field::LoaderExe,
            ("Loader executable", "modengine2_launcher.exe"),
            "For Mod Engine forks that ship their own launcher. It runs from its own folder.",
            p,
        ));
    }

    let code = |content: String| {
        paragraph(content, mono(13.0), p.ink)
            .selectable(true)
            .padding(12.0)
            .radius(5.0)
            .fill(p.stone_2)
    };
    let block = |title, key: &'static str, content: String, copy: El| {
        col()
            .gap(6.0)
            .child(
                row()
                    .items_center()
                    .justify_between()
                    .child(heading(title, 4, p))
                    .child(copy),
            )
            .child(code(content).key(key))
    };
    let has_command = !state.validation.command.is_empty();
    let preview = if has_command {
        state.validation.command.clone()
    } else {
        "Fix the problems above to see the command.".into()
    };
    let overrides = or(&state.validation.effective_dll_overrides, "none");

    body.child(text_field(
        state,
        issues,
        Field::Args,
        ("Arguments", "None"),
        "Passed to the executable as-is, with shell-style quoting. No %command%.",
        p,
    ))
    .child(text_field(
        state,
        issues,
        Field::DllOverrides,
        ("DLL overrides", "winmm=n,b"),
        &format!("Semicolon separated, passed as WINEDLLOVERRIDES. In effect: {overrides}"),
        p,
    ))
    .child(block(
        "Launch command",
        "launch-command",
        preview,
        button(
            "copy-command",
            "Copy",
            Look::Small,
            has_command,
            p,
            copy_command,
        ),
    ))
    .child(
        block(
            "Steam launch options",
            "steam-options",
            state.steam_options(),
            button("copy-steam", "Copy", Look::Small, true, p, copy_steam_options),
        )
        .child(help(
            "To launch from Steam instead, paste this into the game's Properties, Launch Options. Bonfire never edits Steam.",
            p,
        )),
    )
    .children(report(state.message(Spot::Command), p).map(|line| line.key("command-report")))
    .child(
        row()
            .flex_wrap()
            .gap(12.0)
            .child(button(
                "open-logs",
                "Open logs folder",
                Look::Plain,
                true,
                p,
                |state: &mut Bonfire| state.open_logs_folder(),
            ))
            .child(button(
                "open-game",
                "Open game folder",
                Look::Plain,
                state.validation.game_dir_exists,
                p,
                |state: &mut Bonfire| state.open_game_folder(),
            )),
    )
    .child(help(
        "Back up your saves before switching mods, and play offline while modded.",
        p,
    ))
}
