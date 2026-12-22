//! The window. Follows DESIGN.md: state and Launch on top, mods left, setup right.

use crate::fields::{Fix, Issue};
use crate::parts::{
    Look, Palette, button, check_row, heading, help, mono, palette, paragraph, report, style,
};
use crate::setup::{runtime_menu, setup};
use crate::state::{Bonfire, Spot, go_to, pick_mod_zip, plural};
use rune::{Cursor, Cx, El, LiveRegion, ScrollSpec, Shape, Tx, col, el, row, text};

/// Below this width the two panes stack.
const STACKS_BELOW: f32 = 860.0;

pub fn view(state: &Bonfire, cx: &mut Cx<Bonfire>) -> El {
    let p = palette();
    let (width, _) = cx.window_size();
    // Enter presses the focused button, as Space does.
    cx.press_on_return();
    let issues = state.issues();
    let page = col().key("page").w_full().h_full().fill(p.stone_1);

    if width < STACKS_BELOW {
        return page
            .child(
                col()
                    .key("scroll")
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    // Focused fields must clear the pinned Launch bar.
                    .scroll_padding_sides([80.0, 0.0, 24.0, 0.0])
                    .child(status(state, &issues, 20.0, &p))
                    .child(launch(state, 26.0, 20.0, &p).h(62.0).sticky_top(0.0))
                    .child(mods(state, 20.0, &p).key("mods-pane"))
                    .child(
                        setup(state, &issues, 20.0, &p)
                            .key("setup-pane")
                            .fill(p.stone_2),
                    ),
            )
            .children(runtime_menu(state, width - 40.0, &p));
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
                    .scroll(ScrollSpec::default())
                    .scroll_padding(24.0),
            ),
    )
    .children(runtime_menu(state, setup_width - 64.0, &p))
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

/// The controls the header sends you to: every blocking problem's, or Mod
/// Engine's when mods would silently not load.
fn fixes(state: &Bonfire, issues: &[Issue]) -> Vec<(Fix, &'static str)> {
    if state.running.is_some() {
        return Vec::new();
    }
    let blocked = issues.iter().any(|issue| issue.blocking);
    let mut fixes = Vec::new();
    for issue in issues {
        let shown = issue.blocking || (!blocked && issue.is_for(Fix::InstallEngine));
        if let Some(fix) = issue.fix.filter(|fix| shown && !fixes.contains(fix)) {
            fixes.push(fix);
        }
    }
    fixes
}

fn status(state: &Bonfire, issues: &[Issue], gutter: f32, p: &Palette) -> El {
    let blocking = issues.iter().filter(|issue| issue.blocking).count();
    let (title, note) = if let Some(game) = &state.running {
        ("The game is running", format!("Process {}.", game.pid))
    } else if blocking > 0 {
        let count = if blocking == 1 {
            "One thing".into()
        } else {
            plural(blocking, "thing")
        };
        // A problem no control fixes has no row either, so its text goes here.
        let stuck = issues
            .iter()
            .filter(|issue| issue.blocking && issue.fix.is_none())
            .map(|issue| format!(" {}", issue.text));
        (
            "Bonfire not lit",
            format!(
                "{count} to fix before you can launch.{}",
                stuck.collect::<String>()
            ),
        )
    } else {
        ("Bonfire lit", ready_sentence(state))
    };
    let line = |content: String, color| paragraph(content, style(16.0, 400.0, 24.0), color);
    let log = state
        .running
        .as_ref()
        .map(|game| &game.log)
        .or(state.last_exit.as_ref().map(|exit| &exit.log))
        .cloned();
    let fixes = fixes(state, issues);

    let words = col()
        .grow(1.0)
        .min_w(0.0)
        .child(heading(title, 1, p).key("state-title"))
        .child(
            line(note, p.moss)
                .key("state-note")
                .live_region(LiveRegion::Polite),
        )
        .children(state.last_exit.as_ref().map(|exit| {
            let (words, color) = match exit.code {
                None => ("The last run ended without an exit code.".into(), p.moss),
                Some(0) => ("The last run exited with code 0.".into(), p.moss),
                Some(code) => (format!("The last run exited with code {code}."), p.error),
            };
            line(words, color)
                .key("last-run")
                .live_region(LiveRegion::Polite)
        }))
        .children(state.error.as_ref().map(|error| {
            line(error.clone(), p.error)
                .key("error")
                .live_region(LiveRegion::Assertive)
        }))
        .children((log.is_some() || !fixes.is_empty()).then(|| {
            row()
                .flex_wrap()
                .gaps(8.0, 12.0)
                .mt(12.0)
                .children(fixes.into_iter().map(|(fix, name)| {
                    button(
                        format!("fix-{}", fix.key()),
                        name,
                        Look::Plain,
                        true,
                        p,
                        move |state: &mut Bonfire, tx: &mut Tx| go_to(state, fix, tx),
                    )
                }))
                .children(log.map(|log| {
                    button(
                        "open-log",
                        "Open log",
                        Look::Small,
                        true,
                        p,
                        move |state: &mut Bonfire| state.open_path(&log),
                    )
                    .self_center()
                }))
        }));

    row()
        .key("status")
        .items_center()
        .gap(24.0)
        .px(gutter)
        .py(24.0)
        .child(mark(state.running.is_some() || blocking == 0, p))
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

/* ── Mods ──────────────────────────────────────────────────── */

fn mods(state: &Bonfire, gutter: f32, p: &Palette) -> El {
    let on = state.mods.iter().filter(|entry| entry.enabled).count();
    let count = if state.mods.is_empty() {
        String::new()
    } else {
        format!("{on} of {} on", state.mods.len())
    };
    let usable = state.has_game() && !state.busy;
    let head = row()
        .flex_wrap()
        .items_center()
        .gaps(8.0, 12.0)
        .min_h(38.0)
        .mb(16.0)
        .child(heading("Mods", 2, p))
        .child(
            text(count)
                .font(style(14.0, 400.0, 21.0))
                .color(p.moss)
                .grow(1.0),
        )
        .child(
            row()
                .items_center()
                .gap(8.0)
                .child(button(
                    "refresh",
                    "Refresh",
                    Look::Small,
                    usable,
                    p,
                    |state: &mut Bonfire| state.refresh_mods(),
                ))
                .child(button(
                    "open-mods",
                    "Open folder",
                    Look::Small,
                    state.validation.game_dir_exists,
                    p,
                    |state: &mut Bonfire| state.open_mods_folder(),
                ))
                .child(button(
                    "install-mod",
                    "Install ZIP…",
                    Look::Plain,
                    usable,
                    p,
                    pick_mod_zip,
                )),
        );
    let pane = col().px(gutter).pt(24.0).pb(32.0).child(head);
    if !state.has_game() {
        return pane.child(help(
            "Your mods show up here once Bonfire knows where the game is.",
            p,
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
    let engine_off = !state.settings.use_mod_engine && !(state.mods.is_empty() && dlls.is_empty());

    pane.children(engine_off.then(|| {
        row()
            .flex_wrap()
            .items_center()
            .gaps(8.0, 12.0)
            .mb(12.0)
            .child(paragraph(
                "Mod Engine is off, so none of these will load.",
                style(16.0, 400.0, 24.0),
                p.ink,
            ))
            .child(button(
                "turn-on-engine",
                "Turn on Mod Engine",
                Look::Small,
                true,
                p,
                |state: &mut Bonfire| state.change(|settings| settings.use_mod_engine = true),
            ))
    }))
    .children(report(state.message(Spot::Mods), p).map(|line| line.key("mods-report").mb(12.0)))
    .children(state.mods.is_empty().then(|| {
        help(
            "No mod folders yet. Install a mod ZIP downloaded from Nexus, or put a folder in mods/ and refresh.",
            p,
        )
    }))
    .children(state.mods.iter().map(|entry| {
        let path = entry.path.clone();
        check_row(entry.path.clone(), &entry.name, entry.enabled, p)
            .on_press(move |state: &mut Bonfire| state.toggle_mod(&path))
    }))
    .child(heading("DLL mods", 3, p).mt(32.0))
    .child(
        help(
            if dlls.is_empty() {
                "No DLL mods. ZIPs that contain only DLLs are installed here."
            } else {
                "Turning one off moves it to InactiveDLLs/."
            },
            p,
        )
        .mb(8.0),
    )
    .children(dlls.into_iter().map(|(dll, active)| {
        let path = dll.path.clone();
        let place = if active { "dllMods/" } else { "InactiveDLLs/" };
        check_row(format!("dll-{}", dll.name), &dll.name, active, p)
            .on_press(move |state: &mut Bonfire| state.toggle_dll(&path, !active))
            .child(text(place).font(mono(13.0)).color(p.moss))
    }))
}
