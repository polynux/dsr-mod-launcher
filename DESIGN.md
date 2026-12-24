# Design system: Bonfire

One window that answers three questions in reading order: can the game launch, which mods will load, and how is it set up. There are no tabs. Setup is a column of one-line answers, and each one opens in place to be edited.

## Rules

1. **The flame colour belongs to the mark and the Launch button.** Focused borders and the text caret borrow it as thin lines. Everything else that is "on" or primary is filled with ink. If a second flame-coloured block appears, it is wrong.
2. **The Launch button is the readiness light.** Flame when a click will start the game, stone when it won't. Warnings don't dim it, because the game can still launch.
3. **A problem is written where it gets fixed.** The header counts the blocking problems and offers one button for each. A warning stays on its row, except a missing Mod Engine, which the header also names. The sentence itself sits on the closed Setup row, and moves under the field once the row is open. It is never shown in both places at once.
4. **Every closed row states its current value.** Opening a row is for changing it, never for finding out.
5. **Separate with tone.** Mods sit on `stone_1` and Setup on `stone_2`, both running to the window edge. No cards, and no shadows. The only line sits under the header, where the lists scroll away.
6. **Red text means the launch is blocked, or something failed.** Warnings use plain ink.

## Colour

Wet stone, slightly green, plus the flame from the app icon. The values live at the top of `app/parts.blood`.

| Token | Value | Use |
|---|---|---|
| `stone_1` | `#1a201e` | window, mods, an opened Setup row |
| `stone_2` | `#242c29` | Setup pane, inputs, mod row hover |
| `stone_3` | `#303a36` | Launch when it can't act, hover, header line |
| `stone_4` | `#414d48` | unlit flame, pressed buttons, scrollbar |
| `edge` | `#7c8a83` | control borders, disabled text |
| `moss` | `#b1beb6` | secondary text |
| `ink` | `#eef2ed` | primary text, checked boxes, primary buttons |
| `flame` | `#f0a848` | lit mark, Launch, focused borders |
| `flame_ink` | `#1d1509` | text on flame |
| `error` | `#ff9f8a` | blocking problems and failures |

## Type

Public Sans, in three files, for everything except paths and commands, which use the system monospace. Sizes: 34px Launch, 30px state, 21px pane titles, 17px mod names, 16px body, 14px help. Weights: 400 for reading, 550 for values and labels, 630 for headings. The bundled files cover Western European letters; others fall back to DejaVu Sans or Noto Sans.

## Layout

A two-column grid shared by the header and the panes: the left column flexes, the right one is 44% of the window, between 430 and 680px, so the Launch button caps the Setup column and fills the top-right corner of the window. The two panes scroll separately and the header never moves.

- **Below 860px** (tiled windows) everything stacks and the page scrolls. Launch becomes a full-width bar at the very top, and it alone stays pinned.

## Components

- **Header:** the mark, a two-word state ("Bonfire lit", "Bonfire not lit"), then one sentence saying what will load or how much is left to fix. The last exit code and **Open log** sit here too.
- **Mod and DLL rows:** the whole row is one checkbox. Mod folder paths are left out, because they repeat the name. DLL rows show the folder the file is in, because the checkbox moves it.
- **Setup rows:** the whole row is one button. `Change` is drawn as a button so it looks clickable, and becomes `Close`.
- **Browse, Write now and Copy** sit on the label line, so a path gets the full width of the column.
- **On/off** is always the same checkbox. Two or three choices sit side by side; a longer list, such as Proton versions, opens in place under its button and scrolls.
- **Buttons:** stone with an edge by default, smaller for side actions, ink-filled when it is the next step (Detect installs with no game folder, the Mod Engine install when it is missing).
- **Results** are written next to the button that caused them, never in a pop-up.

## Feedback

- Everything a click acts on shows the hand cursor, lights up on hover and changes again while pressed. Text fields show the text cursor.
- What is switched off keeps the plain cursor and loses its fill. What can't be clicked never reacts.
- Keyboard focus is a light ring around the control, whose border turns flame-coloured. Launch, which reaches the window's edges, shows it inside.
- Tab goes through every control in reading order and scrolls to those out of view.

## Motion

Colours change quickly on hover and press. Nothing else moves.
