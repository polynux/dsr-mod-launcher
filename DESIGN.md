---
name: Bonfire
description: "A hearth for launching Dark Souls: Remastered on Linux — readiness rendered as heat."
colors:
  soot: "#141210"
  ash-1: "#1c1916"
  ash-2: "#25211d"
  ash-3: "#332e29"
  ash-4: "#4a443d"
  cinder: "#a0978b"
  bone: "#ece5d9"
  ember: "#e2763a"
  ember-bright: "#f6a65e"
  ember-deep: "#9e4519"
  ember-ink: "#1d0f06"
  ok: "#a9bd8a"
  warn: "#dcaa4e"
  error: "#ea7a64"
typography:
  display:
    fontFamily: "Alegreya, Noto Serif, Georgia, serif"
    fontSize: "32px"
    fontWeight: 700
    lineHeight: 1.15
    letterSpacing: "-0.015em"
  wordmark:
    fontFamily: "Alegreya, Noto Serif, Georgia, serif"
    fontSize: "22px"
    fontWeight: 700
    lineHeight: 1.2
    letterSpacing: "-0.01em"
  headline:
    fontFamily: "Alegreya Sans, Source Sans 3, Noto Sans, system-ui, sans-serif"
    fontSize: "20px"
    fontWeight: 700
    lineHeight: 1.3
  title:
    fontFamily: "Alegreya Sans, Source Sans 3, Noto Sans, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 700
    lineHeight: 1.4
  body:
    fontFamily: "Alegreya Sans, Source Sans 3, Noto Sans, system-ui, sans-serif"
    fontSize: "16px"
    fontWeight: 400
    lineHeight: 1.5
  label:
    fontFamily: "Alegreya Sans, Source Sans 3, Noto Sans, system-ui, sans-serif"
    fontSize: "14px"
    fontWeight: 400
    lineHeight: 1.5
  code:
    fontFamily: "ui-monospace, JetBrains Mono, DejaVu Sans Mono, Noto Sans Mono, monospace"
    fontSize: "12.5px"
    fontWeight: 400
    lineHeight: 1.7
rounded:
  control: "6px"
  row: "8px"
  inset: "10px"
  panel: "12px"
  pill: "999px"
spacing:
  space-1: "4px"
  space-2: "8px"
  space-3: "12px"
  space-4: "16px"
  space-5: "24px"
  space-6: "32px"
  space-7: "48px"
  topbar: "56px"
components:
  launch:
    backgroundColor: "{colors.ember}"
    textColor: "{colors.ember-ink}"
    typography: "{typography.headline}"
    rounded: "{rounded.inset}"
    padding: "12px 24px"
    height: "52px"
  launch-hover:
    backgroundColor: "{colors.ember-bright}"
  launch-disabled:
    backgroundColor: "{colors.ash-3}"
    textColor: "{colors.cinder}"
  button-primary:
    backgroundColor: "{colors.ember}"
    textColor: "{colors.ember-ink}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-primary-hover:
    backgroundColor: "{colors.ember-bright}"
  button:
    backgroundColor: "{colors.ash-2}"
    textColor: "{colors.bone}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-quiet:
    backgroundColor: "transparent"
    textColor: "{colors.cinder}"
    rounded: "{rounded.control}"
    padding: "0 16px"
    height: "36px"
  button-link:
    backgroundColor: "transparent"
    textColor: "{colors.ember-bright}"
    padding: "0"
  input:
    backgroundColor: "{colors.soot}"
    textColor: "{colors.bone}"
    typography: "{typography.code}"
    rounded: "{rounded.control}"
    padding: "6px 12px"
    height: "36px"
  tab-selected:
    backgroundColor: "{colors.ash-3}"
    textColor: "{colors.bone}"
    rounded: "{rounded.control}"
    padding: "5px 16px"
  panel:
    backgroundColor: "{colors.ash-1}"
    textColor: "{colors.bone}"
    rounded: "{rounded.panel}"
    padding: "24px"
  switch-on:
    backgroundColor: "{colors.ember-deep}"
    rounded: "{rounded.pill}"
    width: "40px"
    height: "22px"
---

# Design System: Bonfire

## Overview

**Creative North Star: "Ash and Ember"**

Bonfire is a hearth, not a dashboard. The screen is built from ash — five near-neutral browns soot-dark enough to sit in a dim room before play — and a single fire that is lit only when it matters: the hearth's mark, the Launch button, and controls in their "on" position. Readiness is not a badge or a coloured dot; it is heat. The hearth carries a `--heat` value from 0 (cold, something blocks the launch) through smoulder and lit to burning (the game is running), and that number alone drives the firelight pooled under the mark and the glow beneath the Launch button. When nothing is wrong and nothing is running, the fire settles at lit and breathes once every 3.6 seconds; when the game is running it doubles the tempo. It never moves otherwise.

The interface is dense in the way a tool used for thirty seconds should be: two panels on one screen, a sticky top bar with three facts, and no decoration that does not report state. Depth comes from tone, not shadow — ash-1 panels on soot background, ash-3 hairlines inside them. Type is one humanist sans at four sizes, with Alegreya bold reserved for the wordmark and the hearth's verdict, and monospace reserved for paths, commands and flags.

**Key Characteristics:**
- Readiness expressed as heat on a single signature surface (the hearth), never duplicated as a second indicator.
- Ember orange is a reserved resource: the lit hearth, the primary action, and "on" states only.
- Flat tonal layering: panels are separated by fill value, not borders or shadows.
- One breathing motion, only while lit; fully static under reduced motion.
- Truthful text: state names say exactly what is wrong and what to do; the launch command is always legible.

## Colors

A warm near-black interface with one fire and three quiet state pigments.

### Primary
- **Ember** (#e2763a): the lit state of the hearth mark, the Launch and primary buttons, checked checkboxes (`accent-color`), the focused input border, the checked-switch track border, and the selection highlight. Every use of it means "this is live or this acts".
- **Ember Bright** (#f6a65e): hover on any ember surface, link text at rest, and the focus outline. Never a resting fill.
- **Ember Deep** (#9e4519): the only ember that may sit as a fill before the hearth is fully lit — the smoulder flame and the track of a checked switch. It reads as heat banked under ash.
- **Ember Ink** (#1d0f06): the text colour on every ember fill — Launch, primary button, selection highlight, the tab count badge. Contrast is why ember is never used as a text colour on ash.

**The Ember Reserve Rule.** Ember appears on at most one primary surface per view (the hearth's Launch, or a setup section's install button) plus small "on" marks. If a screen has two ember blocks competing for the click, one is wrong. Status never gets ember: warnings are amber, errors are the dull red, success is the muted sage.

### Tertiary
- **Warn** (#dcaa4e): warning dots on issue rows, warning field status, the Mod-Engine-off note block (as a 10% wash).
- **Error** (#ea7a64): error dots, invalid field borders, the Setup tab's count badge background, failed session text.
- **Ok** (#a9bd8a): verified field status only ("Game found.", "dinput8.dll is in the game folder."). It is a confirmation pigment, not a success state for the whole app; the whole app's success is heat.

### Neutral
- **Soot** (#141210): window ground, input fill, code blocks, tab-inactive pill content.
- **Ash 1** (#1c1916): panel fill. The single depth step above soot.
- **Ash 2** (#25211d): hover fill for rows and secondary buttons; the active Setup nav item.
- **Ash 3** (#332e29): interior hairlines (loadout divider, session divider, top bar rule), borders on tabs/segmented pills/inputs at rest, and the fill of a disabled primary action.
- **Ash 4** (#4a443d): the unlit mark's flame, guard and edge (its blade sits a step darker at ash-3), secondary button borders, empty-state dashed outline, scrollbar thumb.
- **Cinder** (#a0978b): all secondary text — labels, help copy, paths, inactive mod names, quiet buttons, notes.
- **Bone** (#ece5d9): primary text, active mod names, headings, values in the loadout, code text.

**The Cold Ash Rule.** Blocked is cold, never red. When validation errors exist the hearth drops to `--heat: 0` (flame and pool in ash tones, Launch disabled in ash-3) and only the issue rows carry error pigment. A launcher that paints "not ready" red turns a fixable setup gap into a failure.

## Typography

**Display Font:** Alegreya (with Noto Serif, Georgia)
**Body Font:** Alegreya Sans (with Source Sans 3, Noto Sans, system-ui)
**Label/Mono Font:** system monospace stack (with JetBrains Mono, DejaVu Sans Mono)

**Character:** Alegreya's calligraphic weight gives the wordmark and the hearth's one-sentence verdict a hand-set bookishness, while Alegreya Sans at 400/500/700 keeps every control and paragraph neutral and legible. The pairing is used once each, so neither face becomes wallpaper. Monospace is a functional signal, not a style: if it is monospace, it is a path, a command, a key, or a flag.

### Hierarchy
- **Display** (700, 32px, 1.15, −0.015em tracking, balance): the hearth state line only — "Ready to launch", "The game is running".
- **Wordmark** (700, 22px, −0.01em): "Bonfire" beside the flame mark; never used for any other heading.
- **Headline** (700, 20px, 1.3): panel and setup-section titles ("Mods", "Runtime"); also the Launch button's label at 700/20.
- **Title** (700, 16px, 1.4): sub-heads inside panels ("DLL mods", "Install or update", "Launch command").
- **Body** (400, 16px, 1.5): controls, loadout values, mod names, field text. Long help copy runs to the panel width and is expected to wrap; nothing is capped narrower.
- **Label** (400, 14px, 1.5): help copy, field status, session line, count subtitle — always cinder unless the status is coloured.
- **Code** (400, 12.5px, 1.7): file paths, `modengine.toml`, commands, `kbd` shortcuts, and the gamescope flag hints (0.86em when inline). Text inputs render in the code face because their content is usually a path; number inputs and selects switch to the UI face.

**The One Face Rule.** Any surface that is not the wordmark, the hearth state line, a path, a command, or a key hint uses Alegreya Sans. Nothing gets uppercase tracking, small-caps labels, or an eyebrow line above a heading; headings carry their own weight.

## Layout

A 56px sticky top bar in three columns (`1fr auto 1fr`: brand, centred Play/Setup tabs, save state on the right), with a 1px ash-3 rule under it. Below, `main` pads 24px.

**Play** is a two-column grid, `minmax(320px, 400px) minmax(0, 1fr)`, 24px gap, capped at 1320px and centred: the hearth on the left (sticky at `top: 56px + 24px`, so the Launch button stays in reach while the mod list scrolls), and the Mods panel filling the rest. The hearth stacks with a 16px rhythm: 132px fire frame, state, note, loadout table, Launch, issues, session row.

**Setup** is a 168px sticky section nav plus a `minmax(0, 720px)` body, 32px gap, centred. Each section is its own ash-1 panel with 24px padding and 24px between them; sections scroll under the top bar with `scroll-margin-top: 80px`.

Spacing runs on a 4px-based seven-step scale (4/8/12/16/24/32/48). Panels pad 24px, control rows 12px, related text 8px, section separation 32px. Fields stack at 24px; fields inside a grid tighten to 12px. Forms use `auto-fit, minmax(190px, 1fr)` grids for paired numeric fields; the narrow single-field case caps at 220px.

Below 1000px Setup collapses to one column and its nav becomes a sticky horizontal strip under the top bar. Below 760px Play collapses to one column (hearth first, no longer sticky), the top bar becomes two columns with the save state hidden, panel padding drops to 16px, and input rows wrap their Browse buttons beneath the field.

## Elevation & Depth

Flat by default and tonal by construction. There are no panel borders and no panel shadows; an ash-1 panel on the soot ground is the entire depth system, and interior structure is a 1px ash-3 hairline. Light is reserved for heat: a single radial firelight behind the hearth mark whose opacity is `--heat × 0.85`, and a heat-scaled ember glow under the Launch button (`0 10px 28px -12px` ember at `--heat × 0.9` alpha). Both are state, not decoration — at cold the pool disappears and the disabled Launch loses its shadow entirely.

### Shadow Vocabulary
- **Hearth firelight** (`box-shadow: none; background: radial-gradient(closest-side, rgb(226 118 58 / 0.55), rgb(158 69 25 / 0.18) 55%, transparent)`): a 420×320 pool behind the mark, opacity driven by heat, never a drop shadow.
- **Launch glow** (`box-shadow: 0 10px 28px -12px rgb(226 118 58 / calc(var(--heat) * 0.9))`): the only coloured shadow in the app; grows as the hearth heats.
- **Floating toast** (`box-shadow: 0 16px 40px -12px rgb(0 0 0 / 0.6)`): the single black shadow, for the one surface that floats above the window.

**The Tone-Not-Shadow Rule.** If two surfaces need separating, change their fill one step along the ash ramp. Do not add a border, an outline, or a shadow to a panel, card, or row at rest; hover may lift a row's fill to ash-2 and nothing more.

## Shapes

Soft rectangles with two clear registers: 12px for panels and setup sections, 10px for the inset surfaces that carry their own border or fill (the Launch button, install boxes, empty states, toast), 8px for list rows, code blocks, and segmented-control ends, 6px for controls (buttons, inputs, tabs, nav items). Pills are fully round (999px) only for switch tracks, count badges, and scrollbar thumbs.

Borders are 1px, ash-3 on inputs/tabs/segmented pills/code blocks, ash-4 on secondary buttons, empty states (dashed), and switch tracks. A 2px ash-3 left rule nests dependent fields without a box. The mark itself is the only complex silhouette: a sword whose blade forms a flame, drawn once as a `<symbol>` and cloned through `<use>`.

**The Two-Radius Rule.** A surface either belongs to the 12/10 panel family or the 8/6 control family. Never mix: a control at 10px, or a panel at 6px, reads as a different product.

## Components

### Hearth (signature)
The readout that replaces a status dashboard: the mark, a verdict line, a note, the loadout table (Runtime, Mods, Display, Steam), the Launch button, the issue list, and the session row, all in one 24px-padded panel. Heat is set as `data-heat` on the section (`cold | smoulder | lit | burning` → `--heat: 0 | 0.4 | 0.8 | 1`), animated with `transition: --heat 900ms cubic-bezier(0.16, 1, 0.3, 1)` via a registered `@property`, so the pool, glow and 900ms flame colour shift together. The flame and its dark core scale `1 1 → 0.97 1.05` on a 3.6s ease-in-out loop when lit and 1.8s when burning: one motion, no other animation on the view. Verdict text tracks the state exactly ("Loading…", "Not ready yet", "Ready, with warnings", "Ready to launch", "Launching…", "The game is running") with the note carrying the human next step ("One thing to fix before launching."). The loadout is a `dl` of term/value pairs (Runtime, Mods, Display, Steam) with off values in cinder, divided by ash-3 rules above and below.

### Buttons
- **Shape:** 6px radius, 36px minimum height, 16px horizontal padding; the Launch button is its own scale — 10px radius, 52px tall, 20px/700 label, full width, with a `kbd` chip for `Ctrl+Enter`.
- **Primary:** ember fill with ember-ink text. Hover lightens to ember-bright; active translates 1px down; disabled swaps to ash-3 fill with cinder text and no glow.
- **Secondary:** ash-2 fill, ash-4 border, bone text; hover ash-3 with a cinder border.
- **Quiet:** transparent with cinder text for tertiary actions ("Refresh", "Open folder", "Copy"); hover fills ash-2 and takes bone text.
- **Link:** no fill, ember-bright text, 1px underline at 3px offset; hover goes bone. Used for "Fix", "Show", "Open the Nexus page", "Turn on Mod Engine".
- **Motion:** 140ms on background/border/colour, `cubic-bezier(0.16, 1, 0.3, 1)`.

### Tabs
A 3px-padded ash-1 pill (9px radius) holding two 6px-radius tabs, 96px minimum width, 16px centre padding, 500 weight. Unselected is cinder; hover takes bone; selected is ash-3 fill with bone text. The Setup tab carries an error badge only when errors exist: a 999px ember-ink-on-error chip, 12px/700, minimum 20px wide.

### Cards / Containers
- **Corner Style:** 12px (panels and setup sections), 10px (install boxes).
- **Background:** ash-1 on soot, always.
- **Shadow Strategy:** none at rest; see Elevation & Depth.
- **Border:** none on panels; 1px ash-3 on install boxes, which sit inside a panel and need their own edge.
- **Internal Padding:** 24px (sections close at 8px bottom because the last field carries its own 24px margin).

### Mods list
Rows are 8px-radius, 12px padded, hover to ash-2, with a 16px checkbox at ember accent, the mod name at 500 weight (cinder when off, bone when on, 300ms colour transition), and the path beneath in 12.5px mono, ellipsised to one line. DLL rows are the same shape but one line: mono name plus a 40×22px switch with an "Active"/"Inactive" label; inactive names drop to cinder. Both lists close with an empty state: a dashed ash-4 10px-radius box, cinder text, and one action button, at full 24px padding or a 12/16px compact variant for the DLL list.

### Inputs / Fields
- **Style:** soot fill, 1px ash-3 border, 6px radius, 36px min height, 6/12px padding, 13.5px mono (number fields and selects use 16px Alegreya Sans). Placeholders are muted stone and always visible.
- **Focus:** border goes ember and a 3px `rgb(226 118 58 / 0.22)` halo replaces the outline; the global `:focus-visible` is a 2px ember-bright outline at 2px offset for everything else.
- **Status:** a dot-plus-sentence line under the field — 8px dot, 14px text — in ok/warn/error, or cinder at rest.
- **Error:** `aria-invalid="true"` turns the border error-red.
- **Selects:** native appearance removed, with two 5px CSS triangles drawn from cinder as the chevron.

### Switches and segmented controls
Switches are real checkboxes with `role="switch"` behind a 40×22px track: ash-4 border on soot when off, ember-deep fill with an ember border when on, and a 14px knob (cinder → bone) travelling 18px in 200ms. Segmented controls are a row of adjoining 8px-ended pills sharing 1px ash-3 borders, 7/16px padded, cinder at rest, ash-3 fill with bone text when checked; the radio itself is invisible over the label.

### Issue rows, session row, toast
Issues are a 3-column grid (8px dot, sentence, action link) at 14px, warn by default, error-red for blocking items, with backtick spans rendered as inline code. The session row is a 1px ash-3-topped line at 14px that names the running PID (bone, 500) or the last exit code (error when non-zero) and offers "Open log". The toast is the only floating surface: ash-3 fill, 10px radius, 12/16px padding, bottom-right at 24px, entering with an 8px rise over 180ms; errors use the soft red wash.

## Do's and Don'ts

### Do:
- **Do** drive every heat-derived pixel — pool opacity, Launch glow, flame colour, breathing tempo — from the one `--heat` value; add a state by adding a `data-heat` step, not a new rule.
- **Do** keep ember for the lit state, the primary action, and "on" controls; leave status to warn/error/ok.
- **Do** separate surfaces by one ash step (soot → ash-1 → ash-2 → ash-3) before reaching for a border.
- **Do** render blocked as cold ash with a disabled Launch and specific, fixable sentences in the issue list.
- **Do** use the four-step type ramp (14/16/20/32) and the 4px spacing scale; 12.5–13px is the only size below the ramp, and only for mono.
- **Do** keep the mark as the single custom silhouette, cloned via `<use>` and coloured only through inherited custom properties.
- **Do** disable the breathing loop entirely under `prefers-reduced-motion` and keep transitions at 1ms.

### Don't:
- **Don't** paint the hearth gold, gradient the text, or add a second glow colour; the fire is ember and the only light in the window.
- **Don't** add uppercase tracked labels, eyebrow lines, or letterspaced kickers above headings.
- **Don't** put ember on two competing primary surfaces in one view, or use ember text on ash.
- **Don't** animate anything except the lit flame; hover and state transitions stay in the 140–300ms range and ease-out.
- **Don't** add shadows or borders to panels, cards, or list rows at rest.
- **Don't** end an action label with an arrow glyph or decorate buttons with iconography; the label is the affordance, and the only ornament is the shortcut chip.
