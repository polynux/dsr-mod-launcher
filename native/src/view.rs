//! The window. Follows DESIGN.md: state and Launch on top, mods left, setup right.

use crate::settings::{LaunchTarget, RuntimeKind, Settings};
use crate::state::{Bonfire, Issue, Row, browse_game_dir, browse_game_exe, edit_game};
use rune::{
    Color, Cursor, Cx, El, Family, LineCap, LiveRegion, ScrollSpec, Shape, TextEdit, TextStyle, Tx,
    col, el, row, text, text_input,
};

/// Below this width the two panes stack.
const STACKS_BELOW: f32 = 860.0;

struct Palette {
    stone_1: Color,
    stone_2: Color,
    stone_3: Color,
    stone_4: Color,
    edge: Color,
    moss: Color,
    ink: Color,
    flame: Color,
    flame_hover: Color,
    flame_press: Color,
    flame_ink: Color,
    error: Color,
}

fn palette() -> Palette {
    Palette {
        stone_1: Color::srgb(0x1a201e),
        stone_2: Color::srgb(0x242c29),
        stone_3: Color::srgb(0x303a36),
        stone_4: Color::srgb(0x414d48),
        edge: Color::srgb(0x7c8a83),
        moss: Color::srgb(0xb1beb6),
        ink: Color::srgb(0xeef2ed),
        flame: Color::srgb(0xf0a848),
        flame_hover: Color::srgb(0xf8bd6c),
        flame_press: Color::srgb(0xdd9434),
        flame_ink: Color::srgb(0x1d1509),
        error: Color::srgb(0xff9f8a),
    }
}

fn style(size: f32, weight: f32, line_height: f32) -> TextStyle {
    TextStyle {
        line_height,
        ..TextStyle::new(size, weight)
    }
}

fn mono(size: f32) -> TextStyle {
    TextStyle {
        family: Family::Mono,
        ..style(size, 400.0, size * 1.5)
    }
}

/// Text that wraps inside whatever width it gets.
fn paragraph(content: impl Into<String>, font: TextStyle, color: Color) -> El {
    text(content.into())
        .font(font)
        .color(color)
        .wrap_anywhere()
        .shrink()
        .min_w(0.0)
}

pub fn view(state: &Bonfire, cx: &mut Cx<Bonfire>) -> El {
    let p = palette();
    let (width, _) = cx.window_size();
    let issues = state.issues();
    let page = col().key("page").w_full().h_full().fill(p.stone_1);

    if width < STACKS_BELOW {
        return page.child(
            col()
                .key("scroll")
                .grow(1.0)
                .min_h(0.0)
                .scroll(ScrollSpec::default())
                // Focused fields must clear the pinned Launch bar.
                .scroll_padding_sides([80.0, 0.0, 24.0, 0.0])
                .child(status(state, &issues, 20.0, &p))
                .child(launch(state, 26.0, 20.0, &p).h(62.0).sticky_top(0.0))
                .child(mods(state, 20.0, &p))
                .child(setup(state, &issues, 20.0, &p).fill(p.stone_2)),
        );
    }

    let setup_width = (width * 0.44).clamp(430.0, 680.0);
    page.child(
        row()
            .min_h(158.0)
            .child(status(state, &issues, 32.0, &p).grow(1.0).min_w(0.0))
            .child(launch(state, 34.0, 32.0, &p).w(setup_width)),
    )
    .child(
        row()
            .grow(1.0)
            .min_h(0.0)
            .child(
                mods(state, 32.0, &p)
                    .key("mods-pane")
                    .grow(1.0)
                    .min_w(0.0)
                    .h_full()
                    .border_sides([1.0, 0.0, 0.0, 0.0], p.stone_3)
                    .scroll(ScrollSpec::default()),
            )
            .child(
                setup(state, &issues, 32.0, &p)
                    .key("setup-pane")
                    .w(setup_width)
                    .h_full()
                    .fill(p.stone_2)
                    .scroll(ScrollSpec::default()),
            ),
    )
}

/* ── State and Launch ──────────────────────────────────────── */

/// The app icon's sword and flame.
fn mark(lit: bool, p: &Palette) -> El {
    const BLADE: &str = "M76 8 L88 32 L88 252 L76 276 L64 252 L64 32 Z M69 264 H83 V316 H69 Z";
    const GUARD: &str = "M40 252 H112 V264 H40 Z M66 322 A10 10 0 1 0 86 322 A10 10 0 1 0 66 322 Z";
    const FLAME: &str = "M76 70 C104 112 142 130 142 186 C142 238 112 274 76 274 C40 274 10 238 10 186 C10 150 30 130 50 102 C54 130 64 142 76 146 C84 118 78 92 76 70 Z";
    const CORE: &str = "M76 128 C92 152 110 162 110 192 C110 222 94 240 76 240 C58 240 42 222 42 192 C42 172 54 160 64 146 C67 162 71 172 76 174 C80 158 78 142 76 128 Z";
    let (steel, guard, flame) = if lit {
        (p.edge, p.edge, p.flame)
    } else {
        (p.stone_3, p.stone_4, p.stone_4)
    };
    el().size(38.0, 85.0).shape(
        Shape::new()
            .view_box(152.0, 340.0)
            .fill_svg(BLADE, steel)
            .fill_svg(GUARD, guard)
            .fill_svg(FLAME, flame)
            .fill_svg(CORE, p.stone_1),
    )
}

fn plural(count: usize, one: &str) -> String {
    format!("{count} {one}{}", if count == 1 { "" } else { "s" })
}

fn ready_sentence(state: &Bonfire) -> String {
    if !state.settings.use_mod_engine {
        return "Ready to launch without mods.".into();
    }
    if !state.validation.dinput8_present {
        return "Ready to launch, but mods won't load until Mod Engine is installed.".into();
    }
    let mods = state.mods.iter().filter(|entry| entry.enabled).count();
    let dlls = state.dlls.active.len();
    match (mods, dlls) {
        (0, 0) => "Ready to launch. No mods are turned on.".into(),
        (_, 0) => format!("Ready to launch with {}.", plural(mods, "mod")),
        (0, _) => format!("Ready to launch with {}.", plural(dlls, "DLL")),
        _ => format!(
            "Ready to launch with {} and {}.",
            plural(mods, "mod"),
            plural(dlls, "DLL")
        ),
    }
}

fn status(state: &Bonfire, issues: &[Issue], gutter: f32, p: &Palette) -> El {
    let blocking = issues.iter().filter(|issue| issue.blocking).count();
    let (title, note) = if let Some(game) = &state.running {
        (
            "The game is running",
            format!("Process {}. Its log: {}", game.pid, game.log),
        )
    } else if blocking > 0 {
        let count = if blocking == 1 {
            "One thing".into()
        } else {
            plural(blocking, "thing")
        };
        (
            "Bonfire not lit",
            format!("{count} to fix before you can launch."),
        )
    } else {
        ("Bonfire lit", ready_sentence(state))
    };

    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(
            text(title)
                .key("state-title")
                .role("heading")
                .level(1)
                .font(style(30.0, 630.0, 36.0))
                .color(p.ink),
        )
        .child(
            paragraph(note, style(16.0, 400.0, 24.0), p.moss)
                .key("state-note")
                .live_region(LiveRegion::Polite),
        )
        .children(state.last_exit.as_ref().map(|exit| {
            let (line, color) = match exit.code {
                Some(0) => ("The last run exited normally.".into(), p.moss),
                Some(code) => (
                    format!(
                        "The last run exited with code {code}. Its log: {}",
                        exit.log
                    ),
                    p.error,
                ),
                None => ("The last run ended without an exit code.".into(), p.moss),
            };
            paragraph(line, style(16.0, 400.0, 24.0), color).key("last-run")
        }))
        .children(state.error.as_ref().map(|error| {
            paragraph(error.clone(), style(16.0, 400.0, 24.0), p.error)
                .key("error")
                .live_region(LiveRegion::Assertive)
        }))
        .children(
            issues
                .iter()
                .any(|issue| issue.blocking && issue.row == Row::Game)
                .then(|| {
                    button("fix-game", "Fix the game settings", 38.0, p)
                        .on_press(edit_game)
                        .self_start()
                        .mt(12.0)
                }),
        );

    row()
        .key("status")
        .items_center()
        .gap(24.0)
        .px(gutter)
        .py(24.0)
        .child(mark(state.running.is_some() || state.can_launch(), p))
        .child(words)
}

fn launch(state: &Bonfire, size: f32, gutter: f32, p: &Palette) -> El {
    let ready = state.can_launch();
    let label = if state.running.is_some() {
        "Running"
    } else {
        "Launch"
    };
    let (fill, ink) = if ready {
        (p.flame, p.flame_ink)
    } else {
        (p.stone_3, p.moss)
    };
    let slab = row()
        .key("launch")
        .role("button")
        .label(label)
        .described_by("state-note")
        .items_center()
        .justify_between()
        .px(gutter)
        .fill(fill)
        .focus_ring(3.0, -9.0, p.flame_ink)
        .child(text(label).font(style(size, 630.0, size * 1.1)).color(ink));
    if !ready {
        return slab.disabled(true).cursor(Cursor::NotAllowed);
    }
    slab.focusable(true)
        .cursor(Cursor::Pointer)
        .hover_fill(p.flame_hover)
        .press_fill(p.flame_press)
        .on_press(|state: &mut Bonfire| state.launch())
        .child(text("Ctrl+Enter").font(style(14.0, 500.0, 18.0)).color(ink))
}

/* ── Shared pieces ─────────────────────────────────────────── */

/// The look of a button, shared by real buttons and the Change chip in a Setup row.
fn button_face(label: &'static str, height: f32, p: &Palette) -> El {
    row()
        .center()
        .h(height)
        .px(if height < 38.0 { 12.0 } else { 16.0 })
        .radius(5.0)
        .fill(p.stone_3)
        .border(1.0, p.edge)
        .child(text(label).font(style(15.0, 550.0, 18.0)).color(p.ink))
}

fn button(key: impl Into<String>, label: &'static str, height: f32, p: &Palette) -> El {
    button_face(label, height, p)
        .key(key.into())
        .role("button")
        .label(label)
        .focusable(true)
        .focus_ring(2.0, 2.0, p.flame)
        .cursor(Cursor::Pointer)
        .hover_fill(p.stone_4)
        .hover_border(p.ink)
        .press_fill(p.stone_2)
}

fn pane_head(title: &'static str, note: String, p: &Palette) -> El {
    row()
        .items_center()
        .gap(12.0)
        .min_h(38.0)
        .mb(16.0)
        .child(
            text(title)
                .role("heading")
                .level(2)
                .font(style(21.0, 630.0, 27.0))
                .color(p.ink),
        )
        .child(text(note).font(style(14.0, 400.0, 21.0)).color(p.moss))
}

fn checkbox(on: bool, p: &Palette) -> El {
    let square = el().size(22.0, 22.0).radius(4.0);
    if on {
        square
            .fill(p.ink)
            .shape(Shape::new().view_box(22.0, 22.0).stroke_svg(
                "M6 11.5 L9.7 15 L16 7.5",
                2.5,
                LineCap::Butt,
                p.stone_1,
            ))
    } else {
        square.border(1.5, p.edge).group_border(p.ink)
    }
}

/// A whole row that acts as one checkbox.
fn check_row(key: String, name: &str, on: bool, place: Option<&'static str>, p: &Palette) -> El {
    row()
        .key(key)
        .role("checkbox")
        .label(name)
        .checked(on)
        .focusable(true)
        .focus_ring(2.0, 0.0, p.flame)
        .items_center()
        .gap(12.0)
        .min_h(48.0)
        .px(12.0)
        .py(8.0)
        .mx(-12.0)
        .radius(5.0)
        .cursor(Cursor::Pointer)
        .hover_group()
        .hover_fill(p.stone_2)
        .press_fill(p.stone_3)
        .child(checkbox(on, p))
        .child(
            paragraph(
                name,
                style(17.0, if on { 550.0 } else { 400.0 }, 23.0),
                if on { p.ink } else { p.moss },
            )
            .grow(1.0),
        )
        .children(place.map(|place| text(place).font(mono(13.0)).color(p.moss)))
}

/* ── Mods ──────────────────────────────────────────────────── */

fn mods(state: &Bonfire, gutter: f32, p: &Palette) -> El {
    let on = state.mods.iter().filter(|entry| entry.enabled).count();
    let count = if state.mods.is_empty() {
        String::new()
    } else {
        format!("{on} of {} on", state.mods.len())
    };
    let help = |line: &str| paragraph(line, style(14.0, 400.0, 21.0), p.moss);

    let pane = col()
        .key("mods")
        .px(gutter)
        .pt(24.0)
        .pb(32.0)
        .child(pane_head("Mods", count, p));
    if state.settings.game_dir.is_empty() {
        return pane.child(help(
            "Your mods show up here once Bonfire knows where the game is.",
        ));
    }

    let mut dlls: Vec<_> = state
        .dlls
        .active
        .iter()
        .map(|dll| (dll, true))
        .chain(state.dlls.inactive.iter().map(|dll| (dll, false)))
        .collect();
    dlls.sort_by_key(|(dll, _)| dll.name.to_lowercase());

    pane.children(
        state
            .mods
            .is_empty()
            .then(|| help("No mod folders yet. Put one in the game's mods/ folder.")),
    )
    .children(state.mods.iter().map(|entry| {
        let path = entry.path.clone();
        check_row(entry.path.clone(), &entry.name, entry.enabled, None, p)
            .on_press(move |state: &mut Bonfire| state.toggle_mod(&path))
    }))
    .child(
        text("DLL mods")
            .role("heading")
            .level(3)
            .font(style(17.0, 630.0, 24.0))
            .color(p.ink)
            .mt(32.0),
    )
    .child(
        help(if dlls.is_empty() {
            "No DLL mods."
        } else {
            "Turning one off moves it to InactiveDLLs/."
        })
        .mb(8.0),
    )
    .children(dlls.into_iter().map(|(dll, active)| {
        let path = dll.path.clone();
        let place = if active { "dllMods/" } else { "InactiveDLLs/" };
        check_row(
            format!("dll-{}", dll.name),
            &dll.name,
            active,
            Some(place),
            p,
        )
        .on_press(move |state: &mut Bonfire| state.toggle_dll(&path, !active))
    }))
}

/* ── Setup ─────────────────────────────────────────────────── */

fn file_name(path: &str) -> &str {
    path.trim_end_matches('/').rsplit('/').next().unwrap_or("")
}

fn or<'a>(value: &'a str, fallback: &'a str) -> &'a str {
    if value.is_empty() { fallback } else { value }
}

/// What a closed row says: the choice, then its details.
fn summary(row: Row, state: &Bonfire) -> (String, String) {
    let settings: &Settings = &state.settings;
    match row {
        Row::Game => (
            or(file_name(&settings.game_dir), "Not chosen").into(),
            String::new(),
        ),
        Row::Runtime => {
            let path = &settings.proton_path;
            // ".../GE-Proton9-20/proton" is known by its folder.
            let name = file_name(path.strip_suffix("/proton").unwrap_or(path));
            let steam = match (settings.runtime, settings.steam_integration) {
                (RuntimeKind::Wine, _) => "",
                (RuntimeKind::Proton, true) => "Steam integration on",
                (RuntimeKind::Proton, false) => "Steam integration off",
            };
            (or(name, "Not chosen").into(), steam.into())
        }
        Row::ModEngine => {
            let value = match (settings.use_mod_engine, state.validation.dinput8_present) {
                (false, _) => "Off",
                (true, false) if state.validation.game_dir_exists => "On, but not installed",
                (true, _) => "On",
            };
            (value.into(), String::new())
        }
        Row::Display if settings.use_gamescope => {
            let (w, h) = (
                settings.gamescope_output_width,
                settings.gamescope_output_height,
            );
            let screen = format!("{:?}", settings.gamescope_screen).to_lowercase();
            let details = [
                (w > 0 && h > 0).then(|| format!("{w}×{h}")),
                Some(screen),
                (settings.gamescope_fps > 0).then(|| format!("{} fps cap", settings.gamescope_fps)),
            ];
            let details: Vec<_> = details.into_iter().flatten().collect();
            ("Gamescope".into(), details.join(", "))
        }
        Row::Display => ("The game's own window".into(), String::new()),
        Row::Command => {
            let target = match settings.launch_target {
                LaunchTarget::Game => &settings.game_exe,
                LaunchTarget::Bootstrap => &settings.bootstrap_exe,
            };
            (
                or(file_name(target), "Not chosen").into(),
                settings.args.clone(),
            )
        }
    }
}

fn issue_line(issue: &Issue, p: &Palette) -> El {
    let color = if issue.blocking { p.error } else { p.ink };
    paragraph(issue.text.clone(), style(14.0, 400.0, 21.0), color)
}

fn setup_row(
    row_id: Row,
    name: &'static str,
    state: &Bonfire,
    issues: &[Issue],
    p: &Palette,
) -> El {
    let open = row_id == Row::Game && state.game_open;
    let (value, details) = summary(row_id, state);
    let answer = col()
        .grow(1.0)
        .min_w(0.0)
        .child(paragraph(value, style(16.0, 550.0, 24.0), p.ink))
        .children(
            (!details.is_empty()).then(|| paragraph(details, style(14.0, 400.0, 21.0), p.moss)),
        )
        // Once the row is open, its problems sit under the fields instead.
        .children(
            issues
                .iter()
                .filter(|issue| issue.row == row_id && !open)
                .map(|issue| issue_line(issue, p)),
        );
    row()
        .items_start()
        .gap(12.0)
        .px(16.0)
        .py(14.0)
        .radius(5.0)
        .child(
            text(name)
                .font(style(16.0, 400.0, 24.0))
                .color(p.moss)
                .w(96.0),
        )
        .child(answer)
}

fn setup(state: &Bonfire, issues: &[Issue], gutter: f32, p: &Palette) -> El {
    let game = setup_row(Row::Game, "Game", state, issues, p)
        .key("game-row")
        .role("button")
        .expanded(state.game_open)
        .focusable(true)
        .focus_ring(2.0, 0.0, p.flame)
        .cursor(Cursor::Pointer)
        .hover_group()
        .hover_fill(if state.game_open {
            p.stone_2
        } else {
            p.stone_3
        })
        .press_fill(p.stone_1)
        .on_press(|state: &mut Bonfire| state.game_open = !state.game_open)
        .child(
            // The whole row is the button; this shows it and lights up with it.
            button_face(if state.game_open { "Close" } else { "Change" }, 30.0, p)
                .my(-3.0)
                .group_fill(p.stone_4)
                .group_border(p.ink),
        );
    let mut card = col().key("game").mx(-16.0).radius(5.0).child(game);
    if state.game_open {
        card = card.fill(p.stone_1).child(game_fields(state, issues, p));
    }

    let read_only = [
        (Row::Runtime, "Runtime"),
        (Row::ModEngine, "Mod Engine"),
        (Row::Display, "Display"),
        (Row::Command, "Command"),
    ];
    col()
        .key("setup")
        .px(gutter)
        .pt(24.0)
        .pb(32.0)
        .child(pane_head("Setup", String::new(), p))
        .child(card)
        .children(read_only.into_iter().map(|(id, name)| {
            setup_row(id, name, state, issues, p)
                .key(format!("{name}-row"))
                .mx(-16.0)
        }))
        .child(
            paragraph(
                "Only the Game row can be edited in this prototype.",
                style(14.0, 400.0, 21.0),
                p.moss,
            )
            .mt(12.0),
        )
}

fn game_fields(state: &Bonfire, issues: &[Issue], p: &Palette) -> El {
    let problems: Vec<_> = issues
        .iter()
        .filter(|issue| issue.row == Row::Game)
        .collect();
    // Without a game folder the executable can't be found either: only blame the first.
    let folder_wrong = !state.validation.game_dir_exists;
    let folder_problems = if folder_wrong { &problems[..] } else { &[] };
    let exe_problems = if folder_wrong { &[] } else { &problems[..] };

    col()
        .px(16.0)
        .pt(12.0)
        .pb(24.0)
        .gap(24.0)
        .child(field(
            ("game-dir", "Game folder"),
            &state.game_dir,
            |state| &mut state.game_dir,
            browse_game_dir,
            folder_problems,
            p,
        ))
        .child(field(
            ("game-exe", "Game executable"),
            &state.game_exe,
            |state| &mut state.game_exe,
            browse_game_exe,
            exe_problems,
            p,
        ))
}

fn field(
    (key, label): (&'static str, &'static str),
    edit: &TextEdit,
    lens: fn(&mut Bonfire) -> &mut TextEdit,
    browse: fn(&mut Bonfire, &mut Tx),
    problems: &[&Issue],
    p: &Palette,
) -> El {
    let invalid = problems.iter().any(|issue| issue.blocking);
    let problem_key = format!("{key}-problem");
    let input = text_input(edit, mono(13.5))
        .key(key)
        .label(label)
        .single_line()
        .cursor(Cursor::Text)
        .hover_border(if invalid { p.error } else { p.moss })
        .on_edit(lens)
        .on_input_change(|state: &mut Bonfire, _| state.fields_changed())
        .on_focus_lost(|state: &mut Bonfire, _| state.save())
        .invalid(invalid)
        .described_by(problem_key.clone())
        .color(p.ink)
        .fill(p.stone_2)
        .border(1.0, if invalid { p.error } else { p.edge })
        // Clicking into a field shows no focus ring, only this.
        .focus_border(p.flame)
        .focus_ring(2.0, 2.0, p.flame)
        .radius(5.0)
        .px(12.0)
        .py(10.0)
        .w_full();
    col()
        .gap(6.0)
        .child(
            row()
                .items_center()
                .justify_between()
                .child(text(label).font(style(16.0, 550.0, 24.0)).color(p.ink))
                .child(
                    button(format!("{key}-browse"), "Browse…", 30.0, p)
                        .label(format!("Browse for the {}", label.to_lowercase()))
                        .on_press(browse),
                ),
        )
        .child(input)
        .child(
            col()
                .key(problem_key)
                .children(problems.iter().map(|issue| issue_line(issue, p))),
        )
}
