//! The real view and handlers, driven without a window against a throwaway game folder.

use crate::detect::{Detections, RuntimeInstall};
use crate::fields::{Field, Fix, Issue, Row};
use crate::scenes::SCENES;
use crate::settings::{LaunchTarget, RuntimeKind, Settings};
use crate::state::{Bonfire, Spot};
use crate::view::view;
use rune::{Cursor, Env, Key, KeyEvent, Mods, Runtime};
use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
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

fn scene(name: &str) -> fn(&mut Bonfire) {
    let found = SCENES.iter().find(|(scene, _)| *scene == name);
    found.expect("a scene").1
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

fn focused(rt: &Runtime<Bonfire>) -> Option<String> {
    let mut elements = rt.elements().into_iter();
    elements.find(|element| element.focused)?.key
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
    state.picked(Field::GameDir, Ok(Some("/nowhere".into())));
    let mut rt = window(state, (1180.0, 860.0));
    assert!(!rt.state.can_launch());
    assert!(rt.try_click("launch").is_err() || rt.state.running.is_none());

    // The header button opens the row and puts the cursor in the field.
    click(&mut rt, "fix-game-dir");
    assert!(rt.state.is_open(Row::Game));
    assert_eq!(focused(&rt).as_deref(), Some("game-dir"));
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
    state.picked(
        Field::GameExe,
        Ok(Some(game.join("DarkSoulsRemastered.exe"))),
    );
    assert_eq!(saved(temp.path()).game_exe, "DarkSoulsRemastered.exe");
    state.picked(Field::GameExe, Ok(None));
    assert_eq!(state.settings.game_exe, "DarkSoulsRemastered.exe");
}

/// Each backend message leads to a control that exists once its row is open.
#[test]
fn every_problem_leads_to_the_control_that_fixes_it() {
    let cases = [
        ("Choose the Dark Souls: Remastered game folder.", "game-dir"),
        ("Game folder not found: /games/proton install", "game-dir"),
        ("Choose the executable to launch.", "game-exe"),
        ("Launch target not found: /games/wine binary", "game-exe"),
        ("Could not parse arguments: missing quote", "args"),
        (
            "Choose a Proton install (the `proton` script).",
            "runtime-path",
        ),
        (
            "Choose a Proton compat-data folder (usually x).",
            "compat-data",
        ),
        (
            "The Mod Engine config folder does not exist: /x",
            "engine-config",
        ),
        (
            "Choose the gamescope binary (install it).",
            "gamescope-path",
        ),
        ("Gamescope output resolution needs both.", "output-width"),
        ("Gamescope game resolution is too large.", "game-width"),
        ("Gamescope frame rate must be 1 to 1000.", "frame-cap"),
        (
            "Extra gamescope arguments must not contain `--`",
            "gamescope-args",
        ),
        (
            "Could not parse extra gamescope arguments: x",
            "gamescope-args",
        ),
        (
            "dinput8.dll was not found in the game folder.",
            "install-engine",
        ),
        (
            "Steam integration is on, but no Steam root was found.",
            "steam-root",
        ),
    ];
    for (message, key) in cases {
        let temp = TempDir::new().unwrap();
        let mut state = Bonfire::load(temp.path().into());
        scene("ready")(&mut state);
        state.validation.errors = vec![message.into()];
        state.validation.warnings.clear();
        let mut rt = window(state, (1180.0, 860.0));
        click(&mut rt, &format!("fix-{key}"));
        assert_eq!(focused(&rt).as_deref(), Some(key), "{message}");
    }

    let loader = Settings {
        launch_target: LaunchTarget::Bootstrap,
        ..Settings::default()
    };
    let issue = Issue::new("Launch target not found: /x", true, &loader);
    assert!(issue.is_for(Fix::Field(Field::LoaderExe)));
    let unknown = Issue::new("Could not resolve the runtime executable.", true, &loader);
    assert_eq!(unknown.fix, None);
}

/// Typing in each field reaches the setting it stands for, and the disk.
#[test]
fn every_text_field_can_be_typed_in_and_is_saved() {
    let mut reached = Vec::new();
    for runtime in [RuntimeKind::Proton, RuntimeKind::Wine] {
        let temp = TempDir::new().unwrap();
        let mut state = installed(temp.path());
        state.change(|settings| {
            settings.runtime = runtime;
            settings.steam_integration = true;
            settings.use_gamescope = true;
            settings.launch_target = LaunchTarget::Bootstrap;
        });
        state.open = Row::ALL.to_vec();
        let mut rt = window(state, (1180.0, 8000.0));
        for field in Field::ALL {
            if rt.find(field.key()).is_none() {
                continue;
            }
            let value = if field.is_number() { "12" } else { "x y" };
            rt.update(|_, tx| tx.focus(field.key(), true));
            settle(&mut rt);
            let all = Mods {
                ctrl: true,
                cmd: true,
                ..Mods::NONE
            };
            press(&mut rt, Key::Text("a".into()), all);
            press(&mut rt, Key::Text(value.into()), Mods::NONE);
            assert_eq!(field.read(&rt.state.settings), value, "{field:?}");
            assert!(!rt.state.is_saved(), "{field:?}");
            press(&mut rt, Key::Tab, Mods::NONE);
            assert!(rt.state.is_saved(), "{field:?}");
            assert_eq!(field.read(&saved(temp.path())), value, "{field:?}");
            reached.push(field);
        }
    }
    for field in Field::ALL {
        assert!(reached.contains(&field), "{field:?} is on no screen");
    }
}

#[test]
fn number_fields_drop_everything_but_digits() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    state.edit_mut(Field::OutputWidth).text = "1a9-2 0".into();
    state.typed(Field::OutputWidth);
    assert_eq!(state.edit(Field::OutputWidth).text, "1920");
    assert_eq!(state.settings.gamescope_output_width, 1920);
    state.edit_mut(Field::OutputWidth).text.clear();
    state.typed(Field::OutputWidth);
    assert_eq!(state.settings.gamescope_output_width, 0);
}

/// Every switch and choice in Setup changes the setting it names.
#[test]
fn switches_and_choices_are_saved() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    state.change(|settings| settings.use_gamescope = true);
    state.open = Row::ALL.to_vec();
    let mut rt = window(state, (1180.0, 8000.0));
    let mut check = |key: &str, changed: fn(&Settings) -> bool| {
        assert!(!changed(&saved(temp.path())), "{key} was already set");
        click(&mut rt, key);
        assert!(changed(&saved(temp.path())), "{key} did nothing");
    };
    check("steam-integration", |s| s.steam_integration);
    check("grab-mouse", |s| s.gamescope_grab_mouse);
    check("grab-keyboard", |s| s.gamescope_grab_keyboard);
    check("gamescope-window-2", |s| {
        s.gamescope_screen == crate::settings::GamescopeScreen::Fullscreen
    });
    check("launch-target-1", |s| {
        s.launch_target == LaunchTarget::Bootstrap
    });
    check("runtime-kind-1", |s| s.runtime == RuntimeKind::Wine);
    check("use-gamescope", |s| !s.use_gamescope);
    check("use-mod-engine", |s| !s.use_mod_engine);
    check("turn-on-engine", |s| s.use_mod_engine);
}

fn zip(root: &Path, name: &str, files: &[&str]) -> PathBuf {
    let path = root.join(name);
    let mut archive = zip::ZipWriter::new(fs::File::create(&path).unwrap());
    for file in files {
        let options = zip::write::SimpleFileOptions::default();
        archive.start_file(*file, options).unwrap();
        archive.write_all(b"data").unwrap();
    }
    archive.finish().unwrap();
    path
}

fn said(state: &Bonfire, spot: Spot) -> (&str, bool) {
    let message = state.message(spot).expect("a report");
    (&message.text, message.failed)
}

#[test]
fn installing_a_mod_zip_turns_the_mod_on() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    let archive = zip(temp.path(), "Swords.zip", &["Swords/parts/a.bnd"]);
    state.install_mod(archive.clone());
    let (text, failed) = said(&state, Spot::Mods);
    assert!(!failed && text.starts_with("Installed Swords"), "{text}");
    assert_eq!(saved(temp.path()).enabled_mods, ["mods/Swords"]);
    let toml = fs::read_to_string(temp.path().join("game/modengine.toml")).unwrap();
    assert!(toml.contains("mods/Swords"));

    // A second install of the same mod is refused and says so.
    state.install_mod(archive);
    let (text, failed) = said(&state, Spot::Mods);
    assert!(
        failed && text.starts_with("Couldn't install Swords.zip"),
        "{text}"
    );
    assert!(!state.busy);
}

#[test]
fn installing_mod_engine_turns_it_on_and_keeps_the_mods() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    fs::remove_file(temp.path().join("game/dinput8.dll")).unwrap();
    state.change(|settings| settings.use_mod_engine = false);
    let archive = zip(temp.path(), "ME2.zip", &["dinput8.dll", "modengine.toml"]);
    state.install_engine(archive.clone());
    let (text, failed) = said(&state, Spot::Engine);
    assert!(!failed && text.starts_with("Installed"), "{text}");
    assert!(saved(temp.path()).use_mod_engine);
    assert!(state.validation.dinput8_present);
    assert_eq!(state.mods.len(), 2);

    // Existing engine files are only replaced when asked to.
    state.install_engine(archive.clone());
    assert!(said(&state, Spot::Engine).1);
    state.overwrite_engine = true;
    state.install_engine(archive);
    assert!(!said(&state, Spot::Engine).1);
}

#[test]
fn nothing_launches_during_an_install() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    state.busy = true;
    state.launch();
    assert!(state.running.is_none());
    let mut rt = window(state, (1180.0, 860.0));
    assert!(rt.try_click("launch").is_err() || rt.state.running.is_none());
}

fn found(root: &Path) -> Detections {
    let runtime = |name: &str, kind| RuntimeInstall {
        name: name.into(),
        path: format!("/{name}"),
        kind,
    };
    Detections {
        steam_roots: vec!["/steam".into()],
        game_dirs: vec![root.join("game").to_string_lossy().into()],
        runtimes: vec![
            runtime("wine", RuntimeKind::Wine),
            runtime("GE", RuntimeKind::Proton),
        ],
        compat_data: Vec::new(),
        suggested_compat_data: "/steam/compat".into(),
        wine_prefix: "/prefix".into(),
        mod_engine_installed: false,
        dinput8_path: None,
        gamescope_path: Some("/usr/bin/gamescope".into()),
    }
}

#[test]
fn detecting_fills_in_what_is_missing() {
    let temp = TempDir::new().unwrap();
    installed(temp.path());
    let mut state = Bonfire::load(temp.path().join("fresh"));
    state.settings = Settings::default();
    state.refresh();
    state.detected(found(temp.path()));
    let settings = Settings::load(&temp.path().join("fresh")).unwrap();
    assert!(settings.game_dir.ends_with("/game"));
    assert_eq!(settings.proton_path, "/GE");
    assert_eq!(settings.compat_data, "/steam/compat");
    assert_eq!(settings.steam_root, "/steam");
    assert_eq!(state.edit(Field::RuntimePath).text, "/GE");
    assert!(
        said(&state, Spot::Setup)
            .0
            .contains("Filled in: game folder")
    );
}

#[test]
fn detecting_leaves_working_choices_alone() {
    let temp = TempDir::new().unwrap();
    let mut state = installed(temp.path());
    state.change(|settings| settings.gamescope_path = "/opt/gamescope".into());
    let before = state.settings.clone();
    let mut other = found(temp.path());
    other.game_dirs = vec!["/elsewhere".into()];
    state.detected(other);
    assert_eq!(state.settings.game_dir, before.game_dir);
    assert_eq!(state.settings.proton_path, before.proton_path);
    assert_eq!(state.settings.compat_data, before.compat_data);
    assert_eq!(state.settings.gamescope_path, before.gamescope_path);
    assert_eq!(state.runtimes.len(), 2);
}

/// The Runtime row, open, with its list of installs dropped down.
fn with_runtime_menu(root: &Path, runtimes: Vec<RuntimeInstall>) -> Runtime<Bonfire> {
    let mut state = installed(root);
    state.runtimes = runtimes;
    state.open = vec![Row::Runtime];
    let mut rt = window(state, (1180.0, 860.0));
    click(&mut rt, "runtime-select");
    assert!(rt.find("runtime-menu").is_some());
    rt
}

#[test]
fn picking_a_detected_runtime_uses_it() {
    let temp = TempDir::new().unwrap();
    let mut rt = with_runtime_menu(temp.path(), found(temp.path()).runtimes);
    assert!(rt.find("install-/wine").is_none(), "Wine is not a Proton");
    click(&mut rt, "install-/GE");
    assert_eq!(saved(temp.path()).proton_path, "/GE");
    assert_eq!(rt.state.edit(Field::RuntimePath).text, "/GE");
    assert!(rt.find("runtime-menu").is_none());
}

#[test]
fn a_long_list_of_runtimes_scrolls_and_works_from_the_keyboard() {
    let temp = TempDir::new().unwrap();
    let many = (0..50).map(|i| RuntimeInstall {
        name: format!("Proton {i}"),
        path: format!("/p{i}"),
        kind: RuntimeKind::Proton,
    });
    let mut rt = with_runtime_menu(temp.path(), many.collect());
    let ([_, y, _, h], _) = rt.presented("runtime-menu").unwrap();
    assert!(h <= 330.0 && y + h <= 860.0, "the list is {h} tall at {y}");

    assert_eq!(focused(&rt).as_deref(), Some("install-/p0"));
    press(&mut rt, Key::End, Mods::NONE);
    assert_eq!(focused(&rt).as_deref(), Some("install-/p49"));
    let ([_, top, _, height], _) = rt.presented("install-/p49").unwrap();
    assert!(top >= y && top + height <= y + h, "the last one is in view");
    press(&mut rt, Key::Enter, Mods::NONE);
    assert_eq!(saved(temp.path()).proton_path, "/p49");

    // It opens again on the install in use, and Escape leaves it alone.
    click(&mut rt, "runtime-select");
    assert_eq!(focused(&rt).as_deref(), Some("install-/p49"));
    press(&mut rt, Key::Escape, Mods::NONE);
    assert!(!rt.state.runtime_menu);
    assert_eq!(focused(&rt).as_deref(), Some("runtime-select"));
    assert_eq!(rt.state.settings.proton_path, "/p49");
}

/// Every scene at every size keeps its text and controls inside the window's width.
#[test]
fn nothing_overflows_sideways() {
    for (name, scene) in SCENES {
        for width in [360.0, 400.0, 700.0, 859.0, 860.0, 900.0, 1180.0, 1920.0] {
            let temp = TempDir::new().unwrap();
            let mut state = Bonfire::load(temp.path().into());
            scene(&mut state);
            let rt = window(state, (width, 8000.0));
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
    scene("many")(&mut state);
    let mut rt = window(state, (500.0, 700.0));
    rt.update(|_, tx| tx.scroll_to("scroll", 0.0, 1500.0));
    settle(&mut rt);
    let ([_, y, _, _], _) = rt.presented("launch").unwrap();
    assert!(y.abs() < 1.0, "launch sits at {y}");
}

/// Whatever a click acts on shows the hand, and what is switched off says so.
#[test]
fn the_pointer_shows_what_can_be_clicked() {
    for name in ["open", "blocked-open", "wine", "empty"] {
        let temp = TempDir::new().unwrap();
        let mut state = Bonfire::load(temp.path().into());
        scene(name)(&mut state);
        let mut rt = window(state, (1180.0, 8000.0));
        let controls: Vec<_> = rt
            .elements()
            .into_iter()
            .filter(|element| matches!(&*element.role, "button" | "checkbox" | "radio"))
            .collect();
        assert!(controls.len() > 6, "{name}: {} controls", controls.len());
        for control in controls {
            let [x, y, w, h] = control.rect;
            rt.pointer_move(x + w / 2.0, y + h / 2.0);
            rt.frame(1.0 / 60.0);
            let expected = if control.disabled {
                Cursor::NotAllowed
            } else {
                Cursor::Pointer
            };
            assert_eq!(rt.cursor(), expected, "{name}: {}", control.path);
        }
    }
}
