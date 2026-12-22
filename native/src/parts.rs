//! The pieces every part of the window is built from.

use crate::fields::{Field, Issue};
use crate::state::{Bonfire, Message, browse};
use rune::{
    Color, Cursor, El, Family, InputMode, LineCap, LiveRegion, Shape, TextStyle, Tx, col, el, row,
    text, text_input,
};

pub struct Palette {
    pub stone_1: Color,
    pub stone_2: Color,
    pub stone_3: Color,
    pub stone_4: Color,
    pub edge: Color,
    pub moss: Color,
    pub ink: Color,
    pub flame: Color,
    pub flame_hover: Color,
    pub flame_press: Color,
    pub flame_ink: Color,
    pub error: Color,
}

pub fn palette() -> Palette {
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

/* ── Text ──────────────────────────────────────────────────── */

pub fn style(size: f32, weight: f32, line_height: f32) -> TextStyle {
    TextStyle {
        line_height,
        ..TextStyle::new(size, weight)
    }
}

pub fn mono(size: f32) -> TextStyle {
    TextStyle {
        family: Family::Mono,
        ..style(size, 400.0, size * 1.5)
    }
}

/// Text that wraps inside whatever width it gets.
pub fn paragraph(content: impl Into<String>, font: TextStyle, color: Color) -> El {
    text(content.into())
        .font(font)
        .color(color)
        .wrap_anywhere()
        .shrink()
        .min_w(0.0)
}

pub fn help(content: impl Into<String>, p: &Palette) -> El {
    paragraph(content, style(14.0, 400.0, 21.0), p.moss)
}

pub fn heading(content: &'static str, level: u32, p: &Palette) -> El {
    let font = match level {
        1 => style(30.0, 630.0, 36.0),
        2 => style(21.0, 630.0, 27.0),
        3 => style(17.0, 630.0, 24.0),
        _ => style(16.0, 630.0, 24.0),
    };
    text(content)
        .role("heading")
        .level(level)
        .font(font)
        .color(p.ink)
}

pub fn label(content: &'static str, p: &Palette) -> El {
    text(content).font(style(16.0, 550.0, 24.0)).color(p.ink)
}

/// How the last action went, where it was started.
pub fn report(message: Option<&Message>, p: &Palette) -> Option<El> {
    message.map(|message| {
        let (color, live) = if message.failed {
            (p.error, LiveRegion::Assertive)
        } else {
            (p.ink, LiveRegion::Polite)
        };
        paragraph(message.text.clone(), style(14.0, 400.0, 21.0), color).live_region(live)
    })
}

pub fn issue_line(issue: &Issue, p: &Palette) -> El {
    let color = if issue.blocking { p.error } else { p.ink };
    paragraph(issue.text.clone(), style(14.0, 400.0, 21.0), color)
}

/* ── Buttons ───────────────────────────────────────────────── */

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Look {
    Plain,
    /// For side actions next to a label.
    Small,
    /// The next thing to do. Filled with ink, because only Launch is allowed to burn.
    Primary,
}

/// The look of a button, shared by real buttons and the Change chip in a Setup row.
pub fn button_face(name: &'static str, look: Look, on: bool, p: &Palette) -> El {
    let (height, padding) = match look {
        Look::Small => (30.0, 12.0),
        Look::Plain | Look::Primary => (38.0, 16.0),
    };
    let (fill, border, ink) = match (look, on) {
        (_, false) => (Color::TRANSPARENT, p.stone_4, p.edge),
        (Look::Primary, true) => (p.ink, p.ink, p.stone_1),
        (_, true) => (p.stone_3, p.edge, p.ink),
    };
    row()
        .center()
        .h(height)
        .px(padding)
        .radius(5.0)
        .fill(fill)
        .border(1.0, border)
        .child(text(name).font(style(15.0, 550.0, 18.0)).color(ink))
}

pub fn button<M>(
    key: impl Into<String>,
    name: &'static str,
    look: Look,
    on: bool,
    p: &Palette,
    press: impl rune::IntoPressHandler<M>,
) -> El {
    let face = button_face(name, look, on, p)
        .key(key.into())
        .role("button")
        .label(name);
    if !on {
        return face.disabled(true).cursor(Cursor::NotAllowed);
    }
    let (hover, pressed) = match look {
        Look::Primary => (Color::srgb(0xffffff), p.moss),
        Look::Plain | Look::Small => (p.stone_4, p.stone_2),
    };
    face.focusable(true)
        .focus_ring(2.0, 2.0, p.flame)
        .cursor(Cursor::Pointer)
        .hover_fill(hover)
        .hover_border(p.ink)
        .press_fill(pressed)
        .on_press(press)
}

/* ── Choices ───────────────────────────────────────────────── */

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

fn radio(on: bool, p: &Palette) -> El {
    let ring = el()
        .size(20.0, 20.0)
        .radius(10.0)
        .center()
        .border(1.5, if on { p.ink } else { p.edge })
        .group_border(p.ink);
    if on {
        ring.child(el().size(10.0, 10.0).radius(5.0).fill(p.ink))
    } else {
        ring
    }
}

/// A whole row that acts as one control: its mark, its name, and an optional note.
fn choice_row(mark: El, name: &str, size: f32, on: bool, p: &Palette) -> El {
    row()
        .label(name)
        .checked(on)
        .focusable(true)
        .focus_ring(2.0, 0.0, p.flame)
        .items_center()
        .gap(12.0)
        .px(12.0)
        .py(8.0)
        .mx(-12.0)
        .radius(5.0)
        .cursor(Cursor::Pointer)
        .hover_group()
        .hover_fill(p.stone_2)
        .press_fill(p.stone_3)
        .child(mark)
        .child(
            paragraph(
                name,
                style(size, if on { 550.0 } else { 400.0 }, size * 1.35),
                if on { p.ink } else { p.moss },
            )
            .grow(1.0),
        )
}

pub fn check_row(key: impl Into<String>, name: &str, on: bool, p: &Palette) -> El {
    choice_row(checkbox(on, p), name, 17.0, on, p)
        .key(key.into())
        .role("checkbox")
        .min_h(48.0)
}

/// A setting that is on or off, with a line about what it does.
pub fn switch(
    key: &'static str,
    name: &'static str,
    note: &'static str,
    on: bool,
    p: &Palette,
    flip: fn(&mut Bonfire),
) -> El {
    let control = choice_row(checkbox(on, p), name, 16.0, on, p)
        .key(key)
        .role("checkbox")
        .on_press(move |state: &mut Bonfire| flip(state));
    if note.is_empty() {
        return control;
    }
    let note_key = format!("{key}-note");
    col()
        .child(control.described_by(note_key.clone()))
        .child(help(note, p).key(note_key).ml(34.0))
}

/// A list where one entry is picked, such as the detected Proton installs.
pub fn radio_row(key: String, name: &str, on: bool, p: &Palette) -> El {
    choice_row(radio(on, p), name, 16.0, on, p)
        .key(key)
        .role("radio")
}

/// Two or three choices side by side.
pub fn segments<T: Copy + PartialEq + 'static>(
    key: &'static str,
    title: &'static str,
    options: &[(&'static str, T)],
    current: T,
    p: &Palette,
    pick: fn(&mut Bonfire, T),
) -> El {
    let last = options.len() - 1;
    let choices = options.iter().enumerate().map(|(index, &(name, value))| {
        let on = value == current;
        let left = if index == 0 { 5.0 } else { 0.0 };
        let right = if index == last { 5.0 } else { 0.0 };
        let segment = row()
            .key(format!("{key}-{index}"))
            .role("radio")
            .label(name)
            .checked(on)
            .focusable(true)
            .focus_ring(2.0, 2.0, p.flame)
            .cursor(Cursor::Pointer)
            .center()
            .h(38.0)
            .px(14.0)
            .ml(if index == 0 { 0.0 } else { -1.0 })
            .corners([left, right, right, left])
            .border(1.0, p.edge)
            .child(text(name).font(style(15.0, 550.0, 18.0)).color(if on {
                p.stone_1
            } else {
                p.ink
            }))
            .on_press(move |state: &mut Bonfire| pick(state, value));
        if on {
            segment.fill(p.ink)
        } else {
            segment.hover_fill(p.stone_3).press_fill(p.stone_4)
        }
    });
    let group = row()
        .key(key)
        .role("radiogroup")
        .label(title)
        .focus_group()
        .children(choices);
    col().gap(6.0).child(label(title, p)).child(group)
}

/* ── Text fields ───────────────────────────────────────────── */

/// The input box alone.
pub fn input(
    state: &Bonfire,
    issues: &[Issue],
    field: Field,
    name: &'static str,
    placeholder: &'static str,
    p: &Palette,
) -> El {
    let key = field.key();
    let invalid = issues
        .iter()
        .any(|issue| issue.blocking && issue.is_for(crate::fields::Fix::Field(field)));
    let font = if field.is_number() {
        style(16.0, 400.0, 22.0)
    } else {
        mono(13.5)
    };
    let edge = if invalid { p.error } else { p.edge };
    let input = text_input(state.edit(field), font)
        .key(key)
        .label(name)
        .single_line()
        .placeholder(placeholder, p.edge)
        .cursor(Cursor::Text)
        .on_edit(move |state: &mut Bonfire| state.edit_mut(field))
        .on_input_change(move |state: &mut Bonfire, _| state.typed(field))
        .on_focus_lost(|state: &mut Bonfire, _| {
            state.save();
        })
        .invalid(invalid)
        .described_by(format!("{key}-notes"))
        .color(p.ink)
        .fill(p.stone_2)
        .border(1.0, edge)
        .hover_border(if invalid { p.error } else { p.moss })
        // Clicking into a field shows no focus ring, only this.
        .focus_border(p.flame)
        .focus_ring(2.0, 2.0, p.flame)
        .radius(5.0)
        .px(12.0)
        .py(10.0)
        .w_full()
        .min_w(0.0);
    if field.is_number() {
        input.input_mode(InputMode::Numeric).max_len(5)
    } else {
        input
    }
}

/// The problems a field causes, under it.
pub fn problems(issues: &[Issue], field: Field, p: &Palette) -> Vec<El> {
    issues
        .iter()
        .filter(|issue| issue.is_for(crate::fields::Fix::Field(field)))
        .map(|issue| issue_line(issue, p))
        .collect()
}

/// A labelled input with its Browse button, an explanation and its problems.
pub fn text_field(
    state: &Bonfire,
    issues: &[Issue],
    field: Field,
    (name, placeholder): (&'static str, &'static str),
    note: &str,
    p: &Palette,
) -> El {
    let browse = field.pick().map(|_| {
        button(
            format!("{}-browse", field.key()),
            "Browse…",
            Look::Small,
            true,
            p,
            move |state: &mut Bonfire, tx: &mut Tx| browse(state, field, tx),
        )
        .label(format!("Browse for the {}", name.to_lowercase()))
    });
    labelled_field(state, issues, field, (name, placeholder), note, browse, p)
}

/// `text_field` with any button at the end of its label line.
pub fn labelled_field(
    state: &Bonfire,
    issues: &[Issue],
    field: Field,
    (name, placeholder): (&'static str, &'static str),
    note: &str,
    action: Option<El>,
    p: &Palette,
) -> El {
    col()
        .gap(6.0)
        .child(
            row()
                .items_center()
                .justify_between()
                .gap(12.0)
                .min_h(30.0)
                .child(label(name, p))
                .children(action),
        )
        .child(input(state, issues, field, name, placeholder, p))
        .child(
            col()
                .key(format!("{}-notes", field.key()))
                .gap(4.0)
                .children((!note.is_empty()).then(|| help(note, p)))
                .children(problems(issues, field, p)),
        )
}
