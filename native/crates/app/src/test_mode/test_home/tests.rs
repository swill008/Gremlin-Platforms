use super::*;
use std::path::PathBuf;

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("test-home-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

/// 13 S137: an unmarked profile folder is refused, naming the marker and the flag that makes
/// one. Fails on the old code: test mode started in any folder.
#[test]
fn an_unmarked_home_is_refused() {
    let dir = temp("unmarked");
    fs::create_dir_all(&dir).unwrap();
    let why = check_marked(&dir).unwrap_err();
    assert!(
        why.contains(TEST_HOME_MARKER) && why.contains("--test-home"),
        "{why}"
    );
    fs::write(dir.join(TEST_HOME_MARKER), b"").unwrap();
    assert!(check_marked(&dir).is_ok());
    let _ = fs::remove_dir_all(&dir);
}

/// 13 S136: the folder is made with the marker, and marking twice keeps what is there.
#[test]
fn the_home_is_made_and_marked() {
    let dir = temp("mark").join("deep").join("home");
    mark(&dir).unwrap();
    assert!(dir.join(TEST_HOME_MARKER).is_file());
    fs::write(dir.join("keep.txt"), b"x").unwrap();
    mark(&dir).unwrap();
    assert!(dir.join("keep.txt").is_file());
    assert!(check_marked(&dir).is_ok());
    let _ = fs::remove_dir_all(dir.parent().unwrap().parent().unwrap());
}

/// 13 S136: test mode, offline, and off-screen unless a screen is named.
#[test]
fn the_copy_runs_in_test_mode_offline_and_off_screen_unless_a_screen_is_named() {
    let folder = Path::new(r"E:\homes\one");
    let get = |vars: &[(&str, OsString)], name: &str| {
        vars.iter()
            .find(|(n, _)| *n == name)
            .map(|(_, v)| v.clone())
    };
    let off = environment(folder, None);
    assert_eq!(
        get(&off, "USERPROFILE"),
        Some(folder.as_os_str().to_owned())
    );
    assert_eq!(get(&off, "GREMLIN_TEST_API"), Some(OsString::from("1")));
    assert_eq!(get(&off, "GREMLIN_OFFLINE"), Some(OsString::from("1")));
    assert_eq!(
        get(&off, "QT_QPA_PLATFORM"),
        Some(OsString::from("offscreen"))
    );
    let shown = environment(folder, Some("left"));
    assert_eq!(get(&shown, "QT_QPA_PLATFORM"), None);
    assert_eq!(get(&shown, "GREMLIN_TEST_API"), Some(OsString::from("1")));
}

/// 13 S137: `test.paths` answers the folders in use, all inside the home, and names a chosen
/// folder outside it with the one used instead (a copied configuration pointing at `C:\`).
/// Fails on the old code: the call did not exist and the folder was used as chosen.
#[test]
fn test_paths_answers_the_folders_in_use_and_the_fenced_ones() {
    use gremlin_core::config::Value as Setting;
    let root = temp("paths");
    let home = root.join("home");
    let data = home.join("Gremlin Platforms");
    fs::create_dir_all(&data).unwrap();
    crate::test_mode::tests::install_actions();
    let engine = super::super::Engine::new(&data).unwrap();
    let config = engine.sources.config();
    config
        .register(
            "global",
            "files",
            "scripts-folder",
            gremlin_core::config::PropertyType::String,
            Setting::Text(String::new()),
            "",
            serde_json::Map::new(),
            false,
        )
        .unwrap();
    let outside = root.join("outside").join("scripts");
    config
        .set(
            "global",
            "files",
            "scripts-folder",
            Setting::Text(outside.display().to_string()),
        )
        .unwrap();
    let api = super::super::calls::control_api(&engine, "test");
    let reply = api.dispatch("test.paths", Some(&serde_json::json!({})));
    let r = &reply["result"];
    assert_eq!(r["marker"], serde_json::json!(false), "{reply}");
    let inside = |key: &str| {
        let path = PathBuf::from(r[key].as_str().unwrap_or_else(|| panic!("{key}: {reply}")));
        path.starts_with(&home) || path.to_string_lossy().starts_with(&*home.to_string_lossy())
    };
    for key in [
        "data", "logs", "profiles", "modules", "scripts", "export", "history", "plugins",
        "library", "updates",
    ] {
        assert!(inside(key), "{key}: {reply}");
    }
    assert!(!outside.exists(), "nothing made outside the home");
    let fallbacks = r["fallbacks"].as_array().unwrap();
    assert_eq!(fallbacks.len(), 1, "{reply}");
    assert_eq!(
        fallbacks[0]["chosen"],
        serde_json::json!(outside.display().to_string())
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&root);
}

/// 10 S84: `test.paths` names the Action Library's folder (`actionLibrary`, test mode only),
/// beside the Device Library's and inside the home, so a Python end-to-end test can check its
/// files. Fails on the old code: the answer had no such key.
#[test]
fn test_paths_names_the_action_library() {
    let root = temp("paths-al");
    let home = root.join("home");
    let data = home.join("Gremlin Platforms");
    fs::create_dir_all(&data).unwrap();
    let engine = super::super::Engine::new(&data).unwrap();
    let api = super::super::calls::control_api(&engine, "test");
    let reply = api.dispatch("test.paths", Some(&serde_json::json!({})));
    let r = &reply["result"];
    let action = PathBuf::from(
        r["actionLibrary"]
            .as_str()
            .unwrap_or_else(|| panic!("{reply}")),
    );
    let library = PathBuf::from(r["library"].as_str().unwrap());
    assert_eq!(action.file_name().unwrap(), "action library", "{reply}");
    assert_eq!(action.parent(), library.parent(), "{reply}");
    assert!(
        action.starts_with(&home)
            || action
                .to_string_lossy()
                .starts_with(&*home.to_string_lossy()),
        "{reply}"
    );
    assert!(!action.exists(), "asking for it makes nothing");
    engine.shutdown();
    let _ = fs::remove_dir_all(&root);
}

/// 13 S136: every variable of the copy goes through the one setter that reaches the C runtime
/// (where Qt reads QT_QPA_PLATFORM), and a refused one ends the start. Fails on the old code
/// (plain `set_var`, which Qt never saw); does not compile on it (`prepare_with` is new).
#[test]
fn the_variables_go_through_the_setter_that_qt_sees() {
    let dir = temp("setter");
    let mut seen: Vec<(String, OsString)> = Vec::new();
    prepare_with(&dir, None, |name, value| {
        seen.push((name.to_owned(), value.to_owned()));
        Ok(())
    })
    .unwrap();
    assert!(seen
        .iter()
        .any(|(n, v)| n == "QT_QPA_PLATFORM" && v == "offscreen"));
    assert!(seen
        .iter()
        .any(|(n, v)| n == "USERPROFILE" && v == dir.as_os_str()));
    let mut named: Vec<(String, OsString)> = Vec::new();
    prepare_with(&dir, Some("left"), |name, value| {
        named.push((name.to_owned(), value.to_owned()));
        Ok(())
    })
    .unwrap();
    assert!(!named.iter().any(|(n, _)| n == "QT_QPA_PLATFORM"));
    let why = prepare_with(&dir, None, |_, _| Err("no".to_owned())).unwrap_err();
    assert!(why.contains("could not be set"), "{why}");
    let _ = fs::remove_dir_all(&dir);
}

/// 13 S136 (answer 4, user 2026-12-22 "approved as recommended"): a copy started with
/// `--test-screen <name>` in test mode places its main window and its tool windows on that
/// screen, whatever place the copied settings hold (here the user's main screen); without test
/// mode, with no name, or with a name no screen has, the flag does nothing. Fails on the old code:
/// the name only kept off-screen mode off, and the windows opened at the saved place; does not
/// compile on it (`test_screen_place` is new).
#[test]
fn a_named_test_screen_places_the_windows_on_it_in_test_mode_only() {
    use gremlin_ui::window_placement::{
        self as placement, Host, Margins, Rect, Store, Window, KEY_H, KEY_TOOLS, KEY_W, KEY_X,
        KEY_Y,
    };
    use gremlin_ui::window_plumbing::tools::place;
    use serde_json::Value;
    use std::cell::{Cell, RefCell};
    use std::collections::HashMap;

    struct Saved(RefCell<HashMap<String, Value>>);
    impl Store for Saved {
        fn ensure(&self) {}
        fn get(&self, key: &str) -> Value {
            self.0.borrow().get(key).cloned().unwrap_or(Value::Null)
        }
        fn set(&self, key: &str, value: Value) {
            self.0.borrow_mut().insert(key.to_owned(), value);
        }
    }
    struct Placed(Cell<Rect>);
    impl Window for Placed {
        fn minimum_size(&self) -> (i64, i64) {
            (0, 0)
        }
        fn frame_margins(&self) -> Margins {
            Margins {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            }
        }
        fn device_pixel_ratio(&self) -> f64 {
            1.25
        }
        fn is_visible(&self) -> bool {
            false
        }
        fn is_maximized(&self) -> bool {
            false
        }
        fn set_visibility(&self, _: bool) {}
        fn set_window_state(&self, _: bool) {}
        fn set_geometry(&self, rect: Rect) {
            self.0.set(rect);
        }
        fn set_minimum_width(&self, _: i64) {}
        fn set_minimum_height(&self, _: i64) {}
        fn pos_size(&self) -> Rect {
            self.0.get()
        }
        fn set_width(&self, _: i64) {}
        fn set_height(&self, _: i64) {}
    }
    let screen = |name: &str, x, y, width, height, scale| place::Screen {
        name: name.to_owned(),
        x,
        y,
        width,
        height,
        scale,
        refresh: 60.0,
        primary: x == 0,
    };
    let screens = [
        screen(r"\\.\DISPLAY1", 0, 0, 3413, 1400, 1.5),
        screen(r"\\.\DISPLAY5", 3200, 2160, 1536, 816, 1.25),
    ];
    // Normal use, no name, a name no screen has: nothing.
    assert_eq!(test_screen_place(false, Some("DISPLAY5"), &screens), None);
    assert_eq!(test_screen_place(true, None, &screens), None);
    assert_eq!(test_screen_place(true, Some("DISPLAY9"), &screens), None);
    assert_eq!(test_screen_place(true, Some(" "), &screens), None);
    let on = test_screen_place(true, Some("display5"), &screens).expect("DISPLAY5");
    assert_eq!(on.0.avail, Rect::new(3200, 2160, 1536, 816));
    assert_eq!(on.screens().len(), 1);
    let inside = |r: Rect| {
        let a = on.0.avail;
        r.x >= a.x && r.y >= a.y && r.x + r.w <= a.x + a.w && r.y + r.h <= a.y + a.h
    };
    // The copied settings hold the user's places, on DISPLAY1.
    let saved = Saved(RefCell::new(HashMap::new()));
    saved.set(KEY_X, Value::from(989));
    saved.set(KEY_Y, Value::from(244));
    saved.set(KEY_W, Value::from(1200));
    saved.set(KEY_H, Value::from(700));
    saved.set(
        KEY_TOOLS,
        Value::String(r#"{"Device Library": {"x": 400, "y": 300, "w": 900, "h": 600}}"#.to_owned()),
    );
    let main = Placed(Cell::new(Rect::new(0, 0, 1400, 900)));
    placement::restore_window(&saved, &on, &main);
    assert!(inside(main.0.get()), "main window at {:?}", main.0.get());
    let tool = Placed(Cell::new(Rect::new(0, 0, 900, 600)));
    placement::restore_tool(&saved, &on, &tool, "Device Library", 900, 600);
    assert!(inside(tool.0.get()), "tool window at {:?}", tool.0.get());
    // A place already on the named screen is kept.
    saved.set(KEY_X, Value::from(3300));
    saved.set(KEY_Y, Value::from(2210));
    placement::restore_window(&saved, &on, &main);
    assert_eq!(main.0.get(), Rect::new(3300, 2210, 1200, 700));
}

/// 13 S136: the program sets the named screen's placement before Main.qml loads (the main
/// window is placed as it loads), only through `test_screen_place` and only in test mode.
#[test]
fn the_start_places_by_the_test_screen_before_the_main_window_loads() {
    let program = include_str!("../../shell/program.rs");
    let start = include_str!("../../shell/program/start_window.rs");
    let at = |text: &str| program.find(text).unwrap_or_else(|| panic!("{text}"));
    assert!(at("self.place_on_test_screen();") < at("self.root.join(MAIN_QML)"));
    assert!(start.contains("test_home::test_screen_place(self.test_mode(), Some(name), &screens)"));
    assert!(start.contains("window_placement_model::place_by("));
}
