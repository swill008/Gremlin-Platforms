// SPDX-License-Identifier: GPL-3.0-only

use std::cell::RefCell;

use super::*;
use serde_json::json;

/// What the real old program's `WindowPlacement` did over fake settings, screens and windows
/// (saved answers, kept by hand): its
/// result, every call on the settings and the window, in order, and the settings afterwards.
const GOLDEN: &str = include_str!("testdata/golden.json");

/// The values `_ensure()` registers for a key that has none.
fn defaults() -> Vec<(&'static str, Value)> {
    vec![
        ("window-x", json!(0)),
        ("window-y", json!(0)),
        ("window-width", json!(1400)),
        ("window-height", json!(900)),
        ("window-maximized", json!(false)),
        ("display-panels", json!("{}")),
        ("close-pane-after-ok", json!(false)),
        ("action-pane-width", json!(560)),
        ("tool-windows", json!("{}")),
        ("pane-splits", json!("{}")),
        ("tool-rows", json!("{}")),
        ("list-appearance", json!("{}")),
    ]
}

struct Fake {
    store: RefCell<Map<String, Value>>,
    log: RefCell<Vec<String>>,
    screens: Vec<Screen>,
    cursor: Option<usize>,
    main: Option<usize>,
    min: RefCell<(i64, i64)>,
    margins: Margins,
    dpr: f64,
    visible: bool,
    maximized: RefCell<bool>,
    geom: Rect,
}

impl Fake {
    fn push(&self, line: String) {
        self.log.borrow_mut().push(line);
    }
}

impl Store for Fake {
    fn ensure(&self) {
        self.push("ensure".into());
        let mut store = self.store.borrow_mut();
        for (key, value) in defaults() {
            store.entry(key.to_string()).or_insert(value);
        }
    }
    fn get(&self, key: &str) -> Value {
        self.store.borrow()[key].clone()
    }
    fn set(&self, key: &str, value: Value) {
        self.push(format!("set {key} {}", dumps_sorted(&value)));
        self.store.borrow_mut().insert(key.to_string(), value);
    }
}

impl Host for Fake {
    fn screens(&self) -> Vec<Screen> {
        self.screens.clone()
    }
    fn cursor_screen(&self) -> Option<Screen> {
        self.cursor.map(|i| self.screens[i])
    }
    fn main_window_screen(&self) -> Option<Screen> {
        self.main.or(self.cursor).map(|i| self.screens[i])
    }
}

impl Window for Fake {
    fn minimum_size(&self) -> (i64, i64) {
        *self.min.borrow()
    }
    fn frame_margins(&self) -> Margins {
        self.margins
    }
    fn device_pixel_ratio(&self) -> f64 {
        self.dpr
    }
    fn is_visible(&self) -> bool {
        self.visible
    }
    fn is_maximized(&self) -> bool {
        *self.maximized.borrow()
    }
    fn set_visibility(&self, maximized: bool) {
        *self.maximized.borrow_mut() = maximized;
        self.push(format!(
            "setVisibility {}",
            if maximized { "Maximized" } else { "Windowed" }
        ));
    }
    fn set_window_state(&self, maximized: bool) {
        self.push(format!(
            "setWindowStates {}",
            if maximized { "Max" } else { "None" }
        ));
    }
    fn set_geometry(&self, r: Rect) {
        self.push(format!("setGeometry {} {} {} {}", r.x, r.y, r.w, r.h));
    }
    fn set_minimum_width(&self, width: i64) {
        self.push(format!("setMinimumWidth {width}"));
        self.min.borrow_mut().0 = width;
    }
    fn set_minimum_height(&self, height: i64) {
        self.push(format!("setMinimumHeight {height}"));
        self.min.borrow_mut().1 = height;
    }
    fn pos_size(&self) -> Rect {
        self.geom
    }
    fn set_width(&self, width: i64) {
        self.push(format!("setWidth {width}"));
    }
    fn set_height(&self, height: i64) {
        self.push(format!("setHeight {height}"));
    }
}

fn num(v: &Value) -> i64 {
    v.as_i64().unwrap()
}

fn fake_of(case: &Value) -> Fake {
    let window = &case["window"];
    let (min, margins) = if window.is_null() {
        ((0, 0), [0; 4])
    } else {
        (
            (num(&window["min"][0]), num(&window["min"][1])),
            [0, 1, 2, 3].map(|i| num(&window["margins"][i])),
        )
    };
    let geom = &window["geom"];
    Fake {
        store: RefCell::new(case["store"].as_object().unwrap().clone()),
        log: RefCell::new(Vec::new()),
        screens: case["screens"]
            .as_array()
            .map(|screens| {
                screens
                    .iter()
                    .map(|s| Screen {
                        avail: Rect::new(num(&s[0]), num(&s[1]), num(&s[2]), num(&s[3])),
                        dpr: s[4].as_f64().unwrap(),
                    })
                    .collect()
            })
            .unwrap_or_default(),
        cursor: case["cursor"].as_u64().map(|i| i as usize),
        main: case["main"].as_u64().map(|i| i as usize),
        min: RefCell::new(min),
        margins: Margins {
            left: margins[0],
            top: margins[1],
            right: margins[2],
            bottom: margins[3],
        },
        dpr: window["dpr"].as_f64().unwrap_or(1.0),
        visible: window["visible"].as_bool().unwrap_or(false),
        maximized: RefCell::new(window["maximized"].as_bool().unwrap_or(false)),
        geom: if geom.is_null() {
            Rect::new(0, 0, 0, 0)
        } else {
            Rect::new(num(&geom[0]), num(&geom[1]), num(&geom[2]), num(&geom[3]))
        },
    }
}

/// Runs the slot of a case; the value it gives, as the old program's `json.dumps` of it would show.
fn call(fake: &Fake, fn_name: &str, args: &[Value]) -> Value {
    let text = |i: usize| args[i].as_str().unwrap();
    match fn_name {
        "restore" => {
            restore_window(fake, fake, fake);
            Value::Null
        }
        "save" => {
            save_window(fake, fake);
            Value::Null
        }
        "restoreTool" => {
            restore_tool(fake, fake, fake, text(0), num(&args[1]), num(&args[2]));
            Value::Null
        }
        "saveTool" => {
            save_tool(fake, fake, text(0));
            Value::Null
        }
        "listAppearance" => json!(list_appearance_json(fake, text(0))),
        "setListAppearance" => {
            set_list_appearance_json(fake, text(0), text(1));
            Value::Null
        }
        "listAppearanceFor" => json!(list_appearance_for_json(fake, text(0), text(1))),
        "hasOwnListAppearance" => json!(has_own_list_appearance(fake, text(0), text(1))),
        "setListAppearanceFor" => {
            set_list_appearance_for_json(fake, text(0), text(1), text(2));
            Value::Null
        }
        "applyListAppearanceToAll" => {
            apply_list_appearance_to_all_json(fake, text(0), text(1));
            Value::Null
        }
        "toolRowState" => json!(tool_row_state(fake, text(0))),
        "saveToolRowState" => {
            save_tool_row_state(fake, text(0), text(1));
            Value::Null
        }
        "closePaneAfterOk" => json!(close_pane_after_ok(fake)),
        "setClosePaneAfterOk" => {
            set_close_pane_after_ok(fake, args[0].as_bool().unwrap());
            Value::Null
        }
        "actionPaneWidth" => json!(action_pane_width(fake)),
        "setActionPaneWidth" => {
            set_action_pane_width(fake, num(&args[0]));
            Value::Null
        }
        "displayPanelOpen" => json!(display_panel_open(fake, text(0), text(1))),
        "setDisplayPanelOpen" => {
            set_display_panel_open(fake, text(0), text(1), args[2].as_bool().unwrap());
            Value::Null
        }
        other => panic!("unknown slot {other}"),
    }
}

#[test]
fn every_call_result_and_setting_matches_the_python_class() {
    let golden: Value = serde_json::from_str(GOLDEN).unwrap();
    let cases = golden.as_object().unwrap();
    assert_eq!(cases.len(), 690);
    for (name, case) in cases {
        let fake = fake_of(case);
        // `WindowPlacement()` registers the settings first
        Store::ensure(&fake);
        fake.log.borrow_mut().clear();
        let args = case["args"].as_array().unwrap();
        let got = call(&fake, case["fn"].as_str().unwrap(), args);
        assert_eq!(got, case["result"], "{name}: result");
        let log: Vec<Value> = fake.log.borrow().iter().map(|l| json!(l)).collect();
        assert_eq!(Value::Array(log), case["log"], "{name}: calls");
        assert_eq!(
            Value::Object(fake.store.borrow().clone()),
            case["after"],
            "{name}: settings"
        );
    }
}

/// A plain settings store (no screens or window), for the store-only calls.
struct Settings(RefCell<Map<String, Value>>);

impl Store for Settings {
    fn ensure(&self) {
        let mut store = self.0.borrow_mut();
        for (key, value) in defaults() {
            store.entry(key.to_string()).or_insert(value);
        }
    }
    fn get(&self, key: &str) -> Value {
        self.0.borrow()[key].clone()
    }
    fn set(&self, key: &str, value: Value) {
        self.0.borrow_mut().insert(key.to_string(), value);
    }
}

/// D-SENS-SPACE: the Sensitivity window fits itself to its content only while it has no
/// saved size; `has_tool` says whether it has one. Fails on the old code: there was no
/// `has_tool` (the window fitted itself on every open and lost the size the user dragged).
#[test]
fn has_tool_is_true_only_for_a_tool_window_with_a_saved_size() {
    let settings = Settings(RefCell::new(Map::new()));
    assert!(!has_tool(&settings, "sensitivity"));
    settings.set(
        KEY_TOOLS,
        json!(r#"{"sensitivity": {"x": 10, "y": 20, "w": 900, "h": 700}, "half": {"x": 1}}"#),
    );
    assert!(has_tool(&settings, "sensitivity"));
    assert!(!has_tool(&settings, "half"));
    assert!(!has_tool(&settings, "history"));
}

/// START-FLASH: restoring the main window while it is hidden must not show it. Fails on the old
/// code (it compiles there): the first call was `setVisibility Windowed`, which shows a hidden
/// window at Qt's automatic place before it is moved.
#[test]
fn restore_window_never_shows_a_hidden_window() {
    let case = json!({
        "store": {"window-x": 100, "window-y": 100, "window-width": 800, "window-height": 600,
                  "window-maximized": true},
        "screens": [[0, 0, 1920, 1080, 1.0]],
        "cursor": 0,
        "window": {"dpr": 1.0, "geom": [0, 0, 800, 600], "margins": [0, 0, 0, 0],
                   "maximized": false, "min": [100, 100], "visible": false},
    });
    let fake = fake_of(&case);
    Store::ensure(&fake);
    fake.log.borrow_mut().clear();
    restore_window(&fake, &fake, &fake);
    let log = fake.log.borrow();
    assert!(
        log.iter().all(|l| !l.starts_with("setVisibility")),
        "a hidden window was shown: {log:?}"
    );
    assert!(log.contains(&"setWindowStates None".to_string()), "{log:?}");
    assert!(log.contains(&"setWindowStates Max".to_string()), "{log:?}");
}
