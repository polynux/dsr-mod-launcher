//! The real view and handlers, driven without a window against a throwaway game folder.

use crate::state::{Bonfire, Row, SCENES};
use crate::view::view;
use rune::{Cursor, Env, Key, KeyEvent, Mods, Runtime};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use tempfile::TempDir;

/// A game folder with two mods and one DLL, a Proton that works, and settings that use them.
fn installed(root: &Path) -> Bonfire {
    let game = root.join("game");
    for folder in ["mods/Ash", "mods/Bonfire", "dllMods", "InactiveDLLs"] {
        fs::create_dir_all(game.join(folder)).unwrap();
    }
    for file in ["DarkSoulsRemastered.exe", "dinput8.dll", "dllMods/Fix.dll"] {
        fs::write(game.join(file), "").unwrap();
    }
    let proton = root.join("GE-Proton9-20/proton");
    fs::create_dir_all(proton.parent().unwrap()).unwrap();
    fs::write(&proton, "#!/bin/sh\nexit 3\n").unwrap();
    fs::set_permissions(&proton, fs::Permissions::from_mode(0o755)).unwrap();

    let config = root.join("config");
    let settings = crate::settings::Settings {
        game_dir: game.to_string_lossy().into(),
        proton_path: proton.to_string_lossy().into(),
        compat_data: root.join("prefix").to_string_lossy().into(),
        steam_integration: false,
        ..Default::default()
    };
    settings.save(&config).unwrap();
    Bonfire::load(config)
}

fn window(state: Bonfire, size: (f32, f32)) -> Runtime<Bonfire> {
    let mut rt = Runtime::new(state, view, size, Env::new(true, 1.0));
    settle(&mut rt);
    rt
}

fn settle(rt: &mut Runtime<Bonfire>) {
    for _ in 0..60 {
        rt.frame(1.0 / 60.0);
    }
}

fn click(rt: &mut Runtime<Bonfire>, key: &str) {
    rt.click(key);
    settle(rt);
}

fn press(rt: &mut Runtime<Bonfire>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    settle(rt);
}

fn saved(root: &Path) -> crate::settings::Settings {
    crate::settings::Settings::load(&root.join("config")).unwrap()
}

#[test]
fn turning_a_mod_on_saves_it() {
    let temp = TempDir::new().unwrap();
    let mut rt = window(installed(temp.path()), (1180.0, 860.0));
    click(&mut rt, "mods/Ash");
    assert_eq!(saved(temp.path()).enabled_mods, ["mods/Ash"]);
    assert!(rt.state.mods[0].enabled);
    click(&mut rt, "mods/Ash");
    assert!(saved(temp.path()).enabled_mods.is_empty());
}

#[test]
fn space_toggles_the_focused_mod() {
    let temp = TempDir::new().unwrap();
    let mut rt = window(installed(temp.path()), (1180.0, 860.0));
    rt.focus_by_role("checkbox", "Bonfire");
    press(&mut rt, Key::Text(" ".into()), Mods::NONE);
    assert_eq!(rt.state.settings.enabled_mods, ["mods/Bonfire"]);
}

#[test]
fn turning_a_dll_off_moves_the_file() {
    let temp = TempDir::new().unwrap();
    let mut rt = window(installed(temp.path()), (1180.0, 860.0));
    click(&mut rt, "dll-Fix.dll");
    assert!(temp.path().join("game/InactiveDLLs/Fix.dll").is_file());
    assert!(!temp.path().join("game/dllMods/Fix.dll").exists());
    assert!(rt.state.dlls.active.is_empty());
}

#[test]
fn launching_writes_the_mod_list_and_can_only_happen_once() {
    let temp = TempDir::new().unwrap();
    let mut rt = window(installed(temp.path()), (1180.0, 860.0));
    click(&mut rt, "mods/Ash");
    click(&mut rt, "launch");
    let pid = rt.state.running.as_ref().expect("the game runs").pid;
    let toml = fs::read_to_string(temp.path().join("game/modengine.toml")).unwrap();
    assert!(toml.contains("mods/Ash"));

    rt.state.launch();
    assert_eq!(rt.state.running.as_ref().unwrap().pid, pid);

    rt.update(|state, _| state.game_exited(Some(3)));
    settle(&mut rt);
    assert!(rt.state.can_launch());
    assert_eq!(rt.state.last_exit.as_ref().unwrap().code, Some(3));
    assert!(rt.find("last-run").is_some());
}

#[test]
fn a_missing_game_folder_blocks_launch_until_it_is_fixed() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    let good = state.settings.game_dir.clone();
    state.picked_game_dir(Ok(Some("/nowhere".into())));
    let mut rt = window(state, (1180.0, 860.0));
    assert!(!rt.state.can_launch());
    assert!(rt.try_click("launch").is_err() || rt.state.running.is_none());

    // The header button opens the row and puts the cursor in the field.
    click(&mut rt, "fix-game");
    assert!(rt.state.game_open);
    press(
        &mut rt,
        Key::Text("a".into()),
        Mods {
            ctrl: true,
            cmd: true,
            ..Mods::NONE
        },
    );
    press(&mut rt, Key::Text(good.clone()), Mods::NONE);
    assert_eq!(rt.state.settings.game_dir, good);
    assert!(rt.state.can_launch());

    // Typing is saved when the field loses focus.
    assert_eq!(saved(temp.path()).game_dir, "/nowhere");
    press(&mut rt, Key::Tab, Mods::NONE);
    assert_eq!(saved(temp.path()).game_dir, good);
}

#[test]
fn an_executable_inside_the_game_folder_stays_relative() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    let game = temp.path().join("game");
    state.picked_game_exe(Ok(Some(game.join("DarkSoulsRemastered.exe"))));
    assert_eq!(saved(temp.path()).game_exe, "DarkSoulsRemastered.exe");
    state.picked_game_exe(Ok(None));
    assert_eq!(state.settings.game_exe, "DarkSoulsRemastered.exe");
}

#[test]
fn problems_land_on_the_row_that_fixes_them() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    let row = |state: &mut Bonfire, message: &str| {
        state.validation.errors = vec![message.into()];
        state.issues()[0].row
    };
    let cases = [
        ("Game folder not found: /games/proton/wine", Row::Game),
        ("Choose the executable to launch.", Row::Game),
        (
            "Choose a Proton compat-data folder (usually x).",
            Row::Runtime,
        ),
        ("Choose a Wine binary.", Row::Runtime),
        (
            "dinput8.dll was not found in the game folder.",
            Row::ModEngine,
        ),
        (
            "Gamescope frame rate must be between 1 and 1000.",
            Row::Display,
        ),
        ("Could not parse extra gamescope arguments: x", Row::Display),
        ("Could not parse arguments: x", Row::Command),
    ];
    for (message, expected) in cases {
        assert_eq!(row(&mut state, message), expected, "{message}");
    }
}

/// Every scene at every size keeps its text and controls inside the window's width.
#[test]
fn nothing_overflows_sideways() {
    for (name, scene) in SCENES {
        for width in [360.0, 400.0, 700.0, 859.0, 860.0, 900.0, 1180.0, 1920.0] {
            let temp = TempDir::new().unwrap();
            let mut state = Bonfire::load(temp.path().into());
            scene(&mut state);
            let rt = window(state, (width, 800.0));
            for element in rt.elements() {
                let [x, _, w, _] = element.rect;
                assert!(
                    x >= -0.5 && x + w <= width + 0.5,
                    "{name} at {width}: {} spans {x}..{}",
                    element.path,
                    x + w
                );
            }
        }
    }
}

/// Stacked, Launch stays in reach however far the page is scrolled.
#[test]
fn launch_stays_pinned_in_a_narrow_window() {
    let temp = TempDir::new().unwrap();
    let mut state = Bonfire::load(temp.path().into());
    SCENES.iter().find(|(name, _)| *name == "many").unwrap().1(&mut state);
    let mut rt = window(state, (500.0, 700.0));
    rt.update(|_, tx| tx.scroll_to("scroll", 0.0, 1500.0));
    settle(&mut rt);
    let ([_, y, _, _], _) = rt.presented("launch").unwrap();
    assert!(y.abs() < 1.0, "launch sits at {y}");
}

/// Whatever a click acts on shows the hand; a Launch that can't act says so.
#[test]
fn the_pointer_shows_what_can_be_clicked() {
    for name in ["open", "blocked"] {
        let temp = TempDir::new().unwrap();
        let mut state = Bonfire::load(temp.path().into());
        SCENES.iter().find(|(scene, _)| *scene == name).unwrap().1(&mut state);
        let mut rt = window(state, (1180.0, 860.0));
        let controls: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|element| matches!(&*element.role, "button" | "checkbox"))
            .collect();
        assert!(controls.len() > 6, "{name}: {} controls", controls.len());
        for control in controls {
            let [x, y, w, h] = control.rect;
            rt.pointer_move(x + w / 2.0, y + h / 2.0);
            rt.frame(1.0 / 60.0);
            let expected = if control.path.ends_with("launch") && !rt.state.can_launch() {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            };
            assert_eq!(rt.cursor(), expected, "{name}: {}", control.path);
        }
        // Rows that can't be edited yet don't pretend to be clickable.
        let (x, y) = rt.find("Mod Engine-row").unwrap();
        rt.pointer_move(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.cursor(), Cursor::Default);
    }
}
