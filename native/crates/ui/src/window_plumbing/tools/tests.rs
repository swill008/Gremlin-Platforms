// SPDX-License-Identifier: GPL-3.0-only

//! The window tools' rules over a fake seam (13 S38-S45).

use std::cell::RefCell;

use serde_json::{json, Value};

use super::*;
use crate::window_plumbing::windows as cw;
use crate::window_plumbing::windows::CallError;

/// A fake window: an item tree as the C++ walk gives it; the seam records what was sent.
struct Fake {
    windows: Vec<WinInfo>,
    tree: Value,
    platform: String,
    focused: Option<usize>,
    sent: RefCell<Vec<String>>,
    clipboard: RefCell<String>,
    /// The spin box's field text.
    field: RefCell<String>,
    /// `close_window` says the window stayed open.
    stuck: bool,
    /// `grab`'s answer.
    grabbed: String,
    /// Trees the next `items` calls give, one per call (the last one stays).
    script: RefCell<Vec<Value>>,
    /// `scroll`'s answer and the QML Menu `read_menu` finds.
    scrolled: Value,
    menu: Option<Value>,
    source: Option<String>,
    /// The `FlowEditor`'s `chartJson` (None: the window has no editor object).
    chart: Option<String>,
    /// How many windows `close_window` answers "stayed" for (by title: the History one).
    stuck_title: Option<String>,
}

fn n(id: u64, classes: u32, name: &str, text: Option<&str>, children: Vec<Value>) -> Value {
    json!({
        "id": id, "classes": classes, "objectName": name, "text": text,
        "readOnly": false, "checkable": false, "checked": false, "enabled": true,
        "placeholder": null, "x": id * 10, "y": 5, "width": 40, "height": 20,
        "focus": false, "color": "", "tooltip": "", "value": null,
        "children": children,
    })
}

fn fake() -> Fake {
    // root(0) > button "Apply"(1) > text(2); row Rectangle "historyEntry:7"(3) > text(4),
    // unnamed mouse area(5); combo "modeBox"(6) > text(7); spin "count"(8) > field(9);
    // a turned-off button "Locked"(10); a popup item(11) > menu item "Copy"(12) > text(13).
    let mut apply = n(
        1,
        1,
        "",
        Some("Apply"),
        vec![n(2, 16, "", Some("Apply"), vec![])],
    );
    apply["color"] = json!("#c0392b");
    apply["tooltip"] = json!("Apply the change");
    let mut row = n(
        3,
        0,
        "historyEntry:7",
        None,
        vec![
            n(4, 16, "", Some("Changed mode"), vec![]),
            n(5, 2, "", None, vec![]),
        ],
    );
    row["selected"] = json!(true);
    let mut combo = n(
        6,
        class::COMBO_BOX,
        "modeBox",
        None,
        vec![n(7, 16, "", Some("Default"), vec![])],
    );
    combo["value"] = json!("Default");
    let mut spin = n(
        8,
        cw::class::SPIN_BOX,
        "count",
        None,
        vec![n(9, 4, "", Some("3"), vec![])],
    );
    spin["value"] = json!(3);
    let mut locked = n(10, 1, "", Some("Locked"), vec![]);
    locked["enabled"] = json!(false);
    let mut popup = n(
        11,
        class::POPUP,
        "",
        None,
        vec![n(
            12,
            1,
            "",
            Some("Copy"),
            vec![n(13, 16, "", Some("Copy"), vec![])],
        )],
    );
    popup["popup"] = json!("rowMenu");
    let root = n(0, 0, "", None, vec![apply, row, combo, spin, locked, popup]);
    Fake {
        windows: vec![
            WinInfo {
                ptr: 11,
                title: "Main".into(),
                visible: true,
                main: true,
                key: String::new(),
            },
            WinInfo {
                ptr: 22,
                title: "History".into(),
                visible: true,
                main: false,
                key: String::new(),
            },
        ],
        tree: root,
        platform: "offscreen".into(),
        focused: Some(9),
        sent: RefCell::new(Vec::new()),
        clipboard: RefCell::new(String::new()),
        field: RefCell::new("3".into()),
        stuck: false,
        grabbed: "640x480".into(),
        script: RefCell::new(Vec::new()),
        scrolled: json!({"contentY": 120, "atStart": false, "atEnd": false}),
        menu: None,
        source: Some("WindowHistory.qml".into()),
        chart: None,
        stuck_title: None,
    }
}

impl Seam for Fake {
    fn windows(&self) -> Vec<WinInfo> {
        self.windows.clone()
    }
    fn items(&self, _window: usize) -> Option<Tree> {
        let mut script = self.script.borrow_mut();
        let tree = match script.len() {
            0 => self.tree.clone(),
            1 => script[0].clone(),
            _ => script.remove(0),
        };
        parse_tree(&tree.to_string())
    }
    fn geometry(&self, _window: usize) -> Option<(i64, i64, i64, i64)> {
        Some((100, 50, 300, 200))
    }
    fn focused_id(&self, _window: usize) -> Option<usize> {
        self.focused
    }
    fn activate(&self, window: usize) {
        self.sent.borrow_mut().push(format!("activate {window}"));
    }
    fn focus_item(&self, id: usize) -> bool {
        self.sent.borrow_mut().push(format!("focus {id}"));
        true
    }
    fn key(&self, window: usize, key: &KeyPress, press: bool) {
        self.sent.borrow_mut().push(format!(
            "key {window} {:#x} {:#x} {:?} {press}",
            key.key, key.modifiers, key.text
        ));
    }
    fn mouse(&self, window: usize, kind: i32, x: f64, y: f64, button: i32, held: i32, gap: i32) {
        self.sent.borrow_mut().push(format!(
            "mouse {window} {kind} {x} {y} {button} {held} {gap}"
        ));
    }
    fn resize(&self, _window: usize, width: i32, height: i32) -> Option<(i64, i64)> {
        Some((i64::from(width.max(200)), i64::from(height)))
    }
    fn set_value(
        &self,
        id: usize,
        kind: i32,
        text: &str,
        number: f64,
        by_index: bool,
    ) -> Option<Value> {
        self.sent
            .borrow_mut()
            .push(format!("set {id} {kind} {text:?} {number} {by_index}"));
        if text == "Nope" {
            return Some(json!({"missing": true}));
        }
        Some(match kind {
            5 => json!({"value": serde_json::from_str::<Value>(text).unwrap()}),
            1 => json!({"value": if by_index { "Second" } else { text }}),
            _ => json!({"value": number}),
        })
    }
    fn platform(&self) -> String {
        self.platform.clone()
    }
    fn clipboard_text(&self) -> Option<String> {
        (self.platform == "offscreen").then(|| self.clipboard.borrow().clone())
    }
    fn fire_timers(&self, window: usize, name: &str) -> Option<i64> {
        self.sent
            .borrow_mut()
            .push(format!("timers {window} {name:?}"));
        Some(if name == "none" { 0 } else { 2 })
    }
    fn close_window(&self, window: usize) -> bool {
        self.sent.borrow_mut().push(format!("close {window}"));
        let by_title = self.stuck_title.as_ref().and_then(|t| {
            self.windows
                .iter()
                .find(|w| w.ptr == window)
                .map(|w| &w.title == t)
        });
        by_title.unwrap_or(self.stuck)
    }
    fn press_later(&self, id: usize) {
        self.sent.borrow_mut().push(format!("press {id}"));
    }
    fn field_text(&self, _id: usize) -> Option<Option<String>> {
        Some(Some(self.field.borrow().clone()))
    }
    fn type_keys(&self, id: usize, text: &str) {
        self.sent.borrow_mut().push(format!("type {id} {text:?}"));
        if text != "nope" {
            *self.field.borrow_mut() = text.to_owned();
        }
    }
    fn set_text(&self, id: usize, text: &str) {
        self.sent
            .borrow_mut()
            .push(format!("settext {id} {text:?}"));
        *self.field.borrow_mut() = text.to_owned();
    }
    fn finish_edit(&self, id: usize, in_spin_box: bool) {
        self.sent
            .borrow_mut()
            .push(format!("finish {id} {in_spin_box}"));
    }
    fn folder_of(&self, path: &str) -> (bool, String) {
        let (folder, _) = path.rsplit_once(['/', '\\']).unwrap_or(("", path));
        (!folder.contains("missing"), folder.to_owned())
    }
    fn grab(&self, window: usize, path: &str) -> String {
        self.sent.borrow_mut().push(format!("grab {window} {path}"));
        self.grabbed.clone()
    }
    fn clipboard_set(&self, text: &str) -> bool {
        if self.platform != "offscreen" {
            return false;
        }
        *self.clipboard.borrow_mut() = text.to_owned();
        true
    }
    fn grab_rect(&self, window: usize, path: &str, rect: (i64, i64, i64, i64)) -> String {
        self.sent
            .borrow_mut()
            .push(format!("grabrect {window} {path} {rect:?}"));
        format!("{}x{}", rect.2, rect.3)
    }
    fn scroll(&self, id: usize, mode: i32, amount: f64, target: Option<usize>) -> Option<Value> {
        self.sent
            .borrow_mut()
            .push(format!("scroll {id} {mode} {amount} {target:?}"));
        Some(self.scrolled.clone())
    }
    fn read_menu(&self, _window: usize, name: &str) -> Option<Value> {
        self.menu.clone().filter(|m| m["name"] == name)
    }
    fn window_source(&self, _window: usize) -> Option<String> {
        self.source.clone()
    }
    fn flow_chart_json(&self, _window: usize) -> Option<String> {
        self.chart.clone()
    }
    fn animations_off(&self, off: bool) {
        self.sent.borrow_mut().push(format!("animations {off}"));
    }
}

fn run(f: &Fake, name: &str, args: Value) -> Result<Done, CallError> {
    call(f, name, &args, "Gremlin-Platforms R2 1.0")
}

#[test]
fn key_names_become_qt_keys_with_modifiers_and_text() {
    let keys = parse_keys("Ctrl+F esc a A Shift+Tab F2 Enter ctrl++ +").unwrap();
    let got: Vec<(String, i32, i32, String)> = keys
        .into_iter()
        .map(|k| (k.name, k.key, k.modifiers, k.text))
        .collect();
    assert_eq!(
        got,
        vec![
            ("Ctrl+F".into(), 0x46, CTRL, String::new()),
            ("Esc".into(), 0x0100_0000, 0, "\u{1b}".into()),
            ("a".into(), 0x41, 0, "a".into()),
            ("A".into(), 0x41, SHIFT, "A".into()),
            ("Shift+Tab".into(), 0x0100_0002, SHIFT, String::new()),
            ("F2".into(), 0x0100_0031, 0, String::new()),
            ("Enter".into(), 0x0100_0004, 0, "\r".into()),
            ("Ctrl++".into(), 0x2b, CTRL, String::new()),
            ("+".into(), 0x2b, 0, "+".into()),
        ]
    );
}

#[test]
fn unknown_keys_and_too_many_are_bad_args() {
    let e = parse_keys("Ctrl+Nope").unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("No key called 'Ctrl+Nope'.", "bad_args")
    );
    assert_eq!(parse_keys("Hyper+a").unwrap_err().code, "bad_args");
    assert_eq!(parse_keys("F13").unwrap_err().code, "bad_args");
    assert_eq!(parse_keys("  ").unwrap_err().text, "window.key needs keys.");
    let many = vec!["a"; MAX_KEYS + 1].join(" ");
    assert_eq!(
        parse_keys(&many).unwrap_err().text,
        "window.key takes at most 50 keys."
    );
}

#[test]
fn window_key_focuses_the_item_then_presses_each_key_and_names_the_focus() {
    let f = fake();
    let done = run(
        &f,
        "window.key",
        json!({"window": "history", "keys": "a Enter", "item": "count"}),
    )
    .unwrap();
    assert_eq!(
        done.result,
        json!({"keys": ["a", "Enter"], "focused": "count"})
    );
    assert_eq!(
        done.log.as_deref(),
        Some("Pressed keys 'a Enter' in 'History'")
    );
    let sent = f.sent.borrow();
    assert_eq!(sent[0], "activate 22");
    assert_eq!(sent[1], "focus 8"); // the spin box itself: its own objectName wins
    assert_eq!(sent[3], "key 22 0x41 0x0 \"a\" true");
    assert_eq!(sent[4], "key 22 0x41 0x0 \"a\" false");
    assert_eq!(sent.len(), 7);
}

/// Two windows share the title "Keyboard Shortcuts" (the flow editor's and the Device Mapping
/// Editor's); the window calls find the flow editor's by its key, as action.list does (W2-SYNC
/// C cleanup 11), a key before a title, any case.
#[test]
fn the_window_calls_find_a_window_by_its_key_before_its_title() {
    let mut f = fake();
    for (ptr, key) in [(55, "flowShortcuts"), (66, "")] {
        f.windows.push(WinInfo {
            ptr,
            title: "Keyboard Shortcuts".into(),
            visible: true,
            main: false,
            key: key.into(),
        });
    }
    f.windows.push(WinInfo {
        ptr: 77,
        title: "Binding Flow Editor".into(),
        visible: true,
        main: false,
        key: "flowEditor".into(),
    });
    run(
        &f,
        "window.key",
        json!({"window": "flowShortcuts", "keys": "a"}),
    )
    .unwrap();
    assert_eq!(f.sent.borrow()[0], "activate 55");
    f.sent.borrow_mut().clear();
    run(
        &f,
        "window.key",
        json!({"window": "FLOWEDITOR", "keys": "a"}),
    )
    .unwrap();
    assert_eq!(f.sent.borrow()[0], "activate 77");
    // The title still finds a window; two of one title still refuse.
    let e = run(
        &f,
        "window.key",
        json!({"window": "Keyboard Shortcuts", "keys": "a"}),
    )
    .unwrap_err();
    assert_eq!(e.code, "not_found");
}

#[test]
fn window_key_refuses_a_turned_off_item_and_an_unknown_window() {
    let f = fake();
    let e = run(
        &f,
        "window.key",
        json!({"window": "History", "keys": "a", "item": "Locked"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("'Locked' is turned off in 'History'.", "refused")
    );
    let e = run(&f, "window.key", json!({"window": "Nope", "keys": "a"})).unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("No window called 'Nope'.", "not_found")
    );
    assert!(f.sent.borrow().is_empty());
}

#[test]
fn window_click_on_a_named_row_clicks_its_centre() {
    let f = fake();
    let done = run(
        &f,
        "window.click",
        json!({"window": "History", "at": "historyEntry:7"}),
    )
    .unwrap();
    assert_eq!(
        done.result,
        json!({"clicked": "historyEntry:7", "at": [50, 15]})
    );
    assert_eq!(
        done.log.as_deref(),
        Some("Clicked 'historyEntry:7' in 'History'")
    );
    assert_eq!(
        *f.sent.borrow(),
        vec!["mouse 22 0 50 15 1 1 1000", "mouse 22 1 50 15 1 0 16"]
    );
}

#[test]
fn window_click_right_double_and_points() {
    let f = fake();
    let done = run(
        &f,
        "window.click",
        json!({"window": "History", "at": [12.5, 7], "button": "right", "count": 2}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"clicked": "12.5,7", "at": [12.5, 7]}));
    assert_eq!(
        *f.sent.borrow(),
        vec![
            "mouse 22 0 12.5 7 2 2 1000",
            "mouse 22 1 12.5 7 2 0 16",
            "mouse 22 0 12.5 7 2 2 16",
            "mouse 22 1 12.5 7 2 0 16",
        ]
    );
    let e = run(
        &f,
        "window.click",
        json!({"window": "History", "at": [300, 7]}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        (
            "The point [300, 7] is outside 'History' (300x200).",
            "bad_args"
        )
    );
    let e = run(
        &f,
        "window.click",
        json!({"window": "History", "at": "Apply", "button": "side"}),
    )
    .unwrap_err();
    assert_eq!(e.text, "No button 'side'; use left, right or middle.");
    let e = run(
        &f,
        "window.click",
        json!({"window": "History", "at": "Apply", "count": 3}),
    )
    .unwrap_err();
    assert_eq!(e.text, "window.click count is 1 or 2.");
    let e = run(&f, "window.click", json!({"window": "History", "at": [1]})).unwrap_err();
    assert_eq!(
        e.text,
        "window.click at is an item's name or a point [x, y] in the window."
    );
    let e = run(
        &f,
        "window.click",
        json!({"window": "History", "at": "Nothing"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("No item 'Nothing' in 'History'.", "not_found")
    );
}

#[test]
fn window_drag_presses_moves_in_ten_steps_and_lets_go() {
    let f = fake();
    let done = run(
        &f,
        "window.drag",
        json!({"window": "History", "from": [0, 0], "to": "Apply"}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"from": [0, 0], "to": [30, 15]}));
    assert_eq!(
        done.log.as_deref(),
        Some("Dragged from '0,0' to 'Apply' in 'History'")
    );
    let sent = f.sent.borrow();
    assert_eq!(sent.len(), 12);
    assert_eq!(sent[0], "mouse 22 0 0 0 1 1 1000");
    assert_eq!(sent[1], "mouse 22 2 3 1.5 1 1 16");
    assert_eq!(sent[10], "mouse 22 2 30 15 1 1 16");
    assert_eq!(sent[11], "mouse 22 1 30 15 1 0 16");
}

#[test]
fn window_resize_answers_the_size_taken() {
    let f = fake();
    let done = run(
        &f,
        "window.resize",
        json!({"window": "Main", "width": 100, "height": 90}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"width": 200, "height": 90}));
    assert_eq!(done.log.as_deref(), Some("Resized 'Main' to 200x90"));
    let e = run(
        &f,
        "window.resize",
        json!({"window": "Main", "width": 0, "height": 90}),
    )
    .unwrap_err();
    assert_eq!(e.text, "window.resize width is 1-10000.");
}

fn with_range_slider() -> Fake {
    let mut f = fake();
    let mut range = n(14, class::RANGE_SLIDER, "levelSlider", None, vec![]);
    range["value"] = json!([1.0, 5.0]);
    f.tree["children"].as_array_mut().unwrap().push(range);
    f
}

#[test]
fn window_set_takes_both_ends_of_a_range_slider() {
    let f = with_range_slider();
    for value in [
        json!([0.25, 0.75]),
        json!("0.25..0.75"),
        json!(" 0.25 .. 0.75 "),
    ] {
        let done = run(
            &f,
            "window.set",
            json!({"window": "History", "item": "levelSlider", "value": value}),
        )
        .unwrap();
        assert_eq!(done.result, json!({"value": [0.25, 0.75]}));
    }
    assert!(f.sent.borrow().iter().any(|s| s.starts_with("set 14 5 ")));
    // Window.read reports both ends.
    let r = run(
        &f,
        "window.read",
        json!({"window": "History", "details": true}),
    )
    .unwrap();
    let rows = r.result["items"].as_array().unwrap();
    let row = rows.iter().find(|x| x["name"] == "levelSlider").unwrap();
    assert_eq!(row["value"], json!([1.0, 5.0]));
}

#[test]
fn window_set_hands_a_decimal_value_to_a_spin_box_unrounded() {
    // The decimal box's scaling (13 S44) is the Qt half's; the rules must not round first.
    let f = fake();
    let done = run(
        &f,
        "window.set",
        json!({"window": "History", "item": "count", "value": 0.25}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"value": 0.25}));
    assert!(f
        .sent
        .borrow()
        .iter()
        .any(|s| s == "set 8 2 \"\" 0.25 false"));
}

#[test]
fn window_set_refuses_a_range_slider_value_that_is_not_a_low_high_pair() {
    let f = with_range_slider();
    for value in [
        json!(3),
        json!("3"),
        json!([1]),
        json!([1, 2, 3]),
        json!([3, 1]),
        json!("a..b"),
        json!(["x", 2]),
    ] {
        let e = run(
            &f,
            "window.set",
            json!({"window": "History", "item": "levelSlider", "value": value}),
        )
        .unwrap_err();
        assert_eq!(e.code, "bad_args", "{value}");
        assert!(
            e.text
                .starts_with("'levelSlider' takes a low and a high number"),
            "{}",
            e.text
        );
    }
}

#[test]
fn window_set_picks_by_text_index_or_number_and_refuses_other_items() {
    let f = fake();
    let done = run(
        &f,
        "window.set",
        json!({"window": "History", "item": "modeBox", "value": "Flying"}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"value": "Flying"}));
    assert_eq!(
        done.log.as_deref(),
        Some("Set 'modeBox' to 'Flying' in 'History'")
    );
    let done = run(
        &f,
        "window.set",
        json!({"window": "History", "item": "modeBox", "value": 1}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"value": "Second"}));
    let done = run(
        &f,
        "window.set",
        json!({"window": "History", "item": "count", "value": "7"}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"value": 7.0}));
    assert_eq!(
        *f.sent.borrow(),
        vec![
            "set 6 1 \"Flying\" 0 false",
            "set 6 1 \"\" 1 true",
            "set 8 2 \"\" 7 false"
        ]
    );
    let e = run(
        &f,
        "window.set",
        json!({"window": "History", "item": "modeBox", "value": "Nope"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("'Nope' isn't in 'modeBox' in 'History'.", "not_found")
    );
    let e = run(
        &f,
        "window.set",
        json!({"window": "History", "item": "Apply", "value": 1}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        (
            "'Apply' isn't a combo box, spin box, slider or tab bar.",
            "refused"
        )
    );
    let e = run(
        &f,
        "window.set",
        json!({"window": "History", "item": "count", "value": "lots"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("'count' takes a number.", "bad_args")
    );
}

#[test]
fn window_read_details_add_geometry_colour_focus_rows_and_popups() {
    let f = fake();
    let done = run(
        &f,
        "window.read",
        json!({"window": "History", "details": true}),
    )
    .unwrap();
    assert!(done.log.is_none());
    let r = done.result;
    assert_eq!(
        r["geometry"],
        json!({"x": 100, "y": 50, "width": 300, "height": 200})
    );
    assert_eq!(r["focused"], json!("count"));
    let rows = r["items"].as_array().unwrap();
    let kinds: Vec<(&str, &str)> = rows
        .iter()
        .map(|r| (r["kind"].as_str().unwrap(), r["name"].as_str().unwrap()))
        .collect();
    assert_eq!(
        kinds,
        vec![
            ("button", ""),
            ("item", "historyEntry:7"),
            ("text", ""),
            ("choice", "modeBox"),
            ("text", ""),
            ("item", "count"),
            ("field", "count"),
            ("button", ""),
            ("button", ""),
        ]
    );
    let apply = &rows[0];
    assert_eq!(apply["text"], json!("Apply"));
    assert_eq!(apply["color"], json!("#c0392b"));
    assert_eq!(apply["tooltip"], json!("Apply the change"));
    assert_eq!(apply["x"], json!(10));
    assert_eq!(apply["popup"], json!(""));
    assert_eq!(rows[1]["text"], json!("Changed mode"));
    assert_eq!(rows[1]["selected"], json!(true));
    assert_eq!(rows[3]["value"], json!("Default"));
    // a drop-down reads back as a value row with its shown entry as text (13 S129)
    assert_eq!(rows[3]["text"], json!("Default"));
    assert_eq!(rows[5]["value"], json!(3));
    assert_eq!(rows[6]["placeholder"], json!(""));
    assert_eq!(rows[8]["text"], json!("Copy"));
    assert_eq!(rows[8]["popup"], json!("rowMenu"));
}

#[test]
fn the_clipboard_tool_works_only_off_screen() {
    let f = fake();
    let done = run(&f, "test.clipboard", json!({"text": "copied"})).unwrap();
    assert_eq!(done.result, json!({"text": "copied"}));
    assert_eq!(
        run(&f, "test.clipboard", json!({})).unwrap().result,
        json!({"text": "copied"})
    );
    let mut real = fake();
    real.platform = "windows".into();
    let e = run(&real, "test.clipboard", json!({"text": "x"})).unwrap_err();
    assert_eq!((e.text.as_str(), e.code), (NOT_OFFSCREEN, "refused"));
    assert_eq!(*real.clipboard.borrow(), "");
}

#[test]
fn an_unknown_tool_is_unknown_call() {
    let e = run(&fake(), "window.fly", json!({})).unwrap_err();
    assert_eq!(e.code, "unknown_call");
}

#[test]
fn fire_timers_fires_the_windows_timers_or_one_by_name() {
    let f = fake();
    let done = run(&f, "test.fire_timers", json!({"window": "History"})).unwrap();
    assert_eq!(done.result, json!({"fired": 2}));
    assert!(done.log.is_none());
    run(
        &f,
        "test.fire_timers",
        json!({"window": "History", "timer": " searchDelay "}),
    )
    .unwrap();
    assert_eq!(
        *f.sent.borrow(),
        vec!["timers 22 \"\"", "timers 22 \"searchDelay\""]
    );
    let e = run(
        &f,
        "test.fire_timers",
        json!({"window": "History", "timer": "none"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("No running timer 'none' in 'History'.", "not_found")
    );
}

// ---- window.open, close, press, type, screenshot and the plain read ------------------------

// window.open's rules (menu windows, page and editor open ids) are tested in
// window_calls/tests.rs.

#[test]
fn window_close_closes_but_never_the_main_window_or_one_that_stays() {
    let f = fake();
    let done = run(&f, "window.close", json!({"window": "history"})).unwrap();
    assert_eq!(done.result, json!({"closed": "History"}));
    assert_eq!(done.log.as_deref(), Some("Closed window 'History'"));
    assert_eq!(*f.sent.borrow(), vec!["close 22".to_owned()]);
    let e = run(&f, "window.close", json!({"window": "Main"})).unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("The API doesn't close the main window.", "refused")
    );
    let mut stuck = fake();
    stuck.stuck = true;
    let e = run(&stuck, "window.close", json!({"window": "History"})).unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        (
            "'History' stayed open; it may be asking about unsaved changes in the program.",
            "refused"
        )
    );
}

#[test]
fn window_press_queues_the_click_and_answers_the_button() {
    let f = fake();
    let done = run(
        &f,
        "window.press",
        json!({"window": "History", "button": "apply"}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"pressed": "Apply"}));
    assert_eq!(done.log.as_deref(), Some("Pressed 'Apply' in 'History'"));
    assert_eq!(*f.sent.borrow(), vec!["press 1".to_owned()]);
}

#[test]
fn window_press_refuses_a_turned_off_button_and_an_unknown_one() {
    let f = fake();
    let e = run(
        &f,
        "window.press",
        json!({"window": "History", "button": "Locked"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("'Locked' is turned off in 'History'.", "refused")
    );
    let e = run(
        &f,
        "window.press",
        json!({"window": "History", "button": "Nothing"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("No button 'Nothing' in 'History'.", "not_found")
    );
    assert!(f.sent.borrow().is_empty());
}

#[test]
fn window_type_types_finishes_and_answers_the_shown_text() {
    let f = fake();
    let done = run(
        &f,
        "window.type",
        json!({"window": "History", "field": "count", "text": "7"}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"text": "7"}));
    assert_eq!(done.log.as_deref(), Some("Typed into 'count' in 'History'"));
    assert_eq!(
        *f.sent.borrow(),
        vec!["type 9 \"7\"".to_owned(), "finish 9 true".to_owned()]
    );
}

#[test]
fn window_type_puts_the_old_text_back_when_the_field_turns_it_away() {
    let f = fake();
    let e = run(
        &f,
        "window.type",
        json!({"window": "History", "field": "count", "text": "nope"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("'count' in 'History' doesn't take 'nope'.", "refused")
    );
    assert_eq!(
        *f.sent.borrow(),
        vec!["type 9 \"nope\"".to_owned(), "settext 9 \"3\"".to_owned()]
    );
    assert_eq!(*f.field.borrow(), "3");
    let e = run(
        &f,
        "window.type",
        json!({"window": "History", "field": "count"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("window.type needs text.", "bad_args")
    );
}

#[test]
fn window_screenshot_checks_the_path_then_answers_the_size() {
    let f = fake();
    let shot = |path: &str| {
        run(
            &f,
            "window.screenshot",
            json!({"window": "History", "path": path}),
        )
    };
    let e = shot("shot.png").unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("Give the full path.", "bad_args")
    );
    let e = shot("C:/pics/shot.jpg").unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("The picture path must end in .png.", "bad_args")
    );
    let e = shot("C:/missing/shot.png").unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("No folder 'C:/missing'.", "not_found")
    );
    let done = shot("C:/pics/Shot.PNG").unwrap();
    assert_eq!(
        done.result,
        json!({"path": "C:/pics/Shot.PNG", "width": 640, "height": 480})
    );
    assert!(done.log.is_none());
    let mut hidden = fake();
    hidden.windows[1].visible = false;
    let e = run(
        &hidden,
        "window.screenshot",
        json!({"window": "History", "path": "C:/pics/a.png"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("'History' isn't shown.", "not_ready")
    );
    for (grabbed, text) in [
        ("null", "Couldn't take a picture of 'History'."),
        ("nosave", "Couldn't write 'C:/pics/a.png'."),
    ] {
        let mut bad = fake();
        bad.grabbed = grabbed.into();
        let e = run(
            &bad,
            "window.screenshot",
            json!({"window": "History", "path": "C:/pics/a.png"}),
        )
        .unwrap_err();
        assert_eq!((e.text.as_str(), e.code), (text, "failed"));
    }
}

#[test]
fn window_read_without_details_is_the_plain_rows() {
    let f = fake();
    let done = run(&f, "window.read", json!({"window": "History"})).unwrap();
    assert_eq!(done.result["title"], json!("History"));
    assert!(done.result.get("geometry").is_none());
    let rows = done.result["items"].as_array().unwrap();
    assert_eq!(
        rows[0],
        json!({"kind": "button", "name": "", "text": "Apply", "enabled": true, "action": ""})
    );
    let field = rows.iter().find(|r| r["kind"] == "field").unwrap();
    assert_eq!(
        field,
        &json!({"kind": "field", "name": "count", "text": "3", "enabled": true, "placeholder": "", "action": ""})
    );
    let flagged = run(
        &f,
        "window.read",
        json!({"window": "History", "details": false}),
    )
    .unwrap();
    assert_eq!(flagged.result, done.result);
}

#[test]
fn window_read_details_give_visible_and_opacity_on_every_row() {
    // 13 S52. Fails on the old code: the rows had neither field.
    let mut f = fake();
    f.tree["children"][0]["opacity"] = json!(0.4);
    let done = run(
        &f,
        "window.read",
        json!({"window": "Main", "details": true}),
    )
    .unwrap();
    let rows = done.result["items"].as_array().unwrap().clone();
    for row in &rows {
        assert_eq!(row["visible"], json!(true), "{row}");
        assert!(row["opacity"].is_number(), "{row}");
    }
    assert_eq!(rows[0]["text"], json!("Apply"));
    assert_eq!(rows[0]["opacity"], json!(0.4));
    assert_eq!(rows[1]["opacity"], json!(1.0));
    // The plain read has neither.
    let plain = run(&f, "window.read", json!({"window": "Main"})).unwrap();
    assert!(plain.result["items"][0].get("opacity").is_none());
}

#[test]
fn window_read_details_give_open_and_panel_width_on_a_side_panel_only() {
    // 13 S52. Fails on the old code: no `open` or `panelWidth` on the row.
    let mut f = fake();
    let mut panel = n(14, 0, "chipsSide", None, vec![]);
    panel["open"] = json!(true);
    panel["panelWidth"] = json!(260.0);
    panel["width"] = json!(7);
    f.tree["children"].as_array_mut().unwrap().push(panel);
    let done = run(
        &f,
        "window.read",
        json!({"window": "Main", "details": true}),
    )
    .unwrap();
    let rows = done.result["items"].as_array().unwrap();
    let side = rows.iter().find(|r| r["name"] == "chipsSide").unwrap();
    assert_eq!(side["open"], json!(true));
    assert_eq!(side["panelWidth"], json!(260.0));
    assert_eq!(side["width"], json!(7));
    // Rows that declare no panel have neither field.
    for row in rows.iter().filter(|r| r["name"] != "chipsSide") {
        assert!(
            row.get("open").is_none() && row.get("panelWidth").is_none(),
            "{row}"
        );
    }
}

#[test]
fn window_list_names_each_open_popup_in_a_shown_window() {
    // 13 S53. Fails on the old code: only windows were listed, with no `popup` field.
    let mut f = fake();
    f.windows[1].visible = false;
    let done = run(&f, "window.list", json!({})).unwrap();
    assert_eq!(
        done.result,
        json!([
            {"title": "Main", "visible": true, "popup": false},
            {"title": "History", "visible": false, "popup": false},
            {"title": "rowMenu", "visible": true, "popup": true, "window": "Main", "popupKind": "popup"},
        ])
    );
    // A popup without a name is "popup"; a hidden window's popups are not listed.
    f.tree["children"][5]["popup"] = Value::Null;
    let done = run(&f, "window.list", json!({})).unwrap();
    assert_eq!(done.result[2]["title"], json!("popup"));
    assert_eq!(done.result.as_array().unwrap().len(), 3);
}

// ---- control API batch 1: window calls ---------------------------------------------------------

/// A window tree with a custom menu, a Qt menu with a separator and a sub menu, and a list.
fn menu_tree() -> Value {
    let mut copy = n(
        12,
        1,
        "",
        Some("Copy"),
        vec![n(13, 16, "", Some("Copy"), vec![])],
    );
    copy["shortcut"] = json!("Ctrl+C");
    let mut off = n(14, 1, "", Some("Delete"), vec![]);
    off["enabled"] = json!(false);
    let mut sep = n(15, 0, "", None, vec![]);
    sep["separator"] = json!(true);
    let mut more = n(16, 1, "", Some("More"), vec![]);
    more["submenu"] = json!(true);
    more["subOpen"] = json!(true);
    let mut head = n(17, 1, "", Some("\u{25b8} Move to"), vec![]);
    head["checked"] = json!(false);
    let mut popup = n(11, class::POPUP, "", None, vec![copy, off, sep, more, head]);
    popup["popup"] = json!("rowMenu");
    popup["popupKind"] = json!("menu");
    popup["popupTitle"] = json!("Row");
    // A second popup: a dialog, not a menu.
    let mut dialog = n(
        20,
        class::POPUP,
        "",
        None,
        vec![n(21, 1, "", Some("OK"), vec![])],
    );
    dialog["popup"] = json!("saveDialog");
    dialog["popupKind"] = json!("message");
    n(0, 0, "", None, vec![popup, dialog])
}

#[test]
fn popups_lists_each_open_popup_with_its_entries() {
    let mut f = fake();
    f.tree = menu_tree();
    let done = run(&f, "window.popups", json!({"window": "history"})).unwrap();
    let popups = done.result["popups"].as_array().unwrap();
    assert_eq!(popups.len(), 2);
    assert_eq!(popups[0]["name"], "rowMenu");
    assert_eq!(popups[0]["popupKind"], "menu");
    assert_eq!(popups[0]["window"], "History");
    assert_eq!(popups[0]["title"], "Row");
    assert_eq!(popups[1]["popupKind"], "message");
    let items = popups[0]["items"].as_array().unwrap();
    let texts: Vec<&str> = items.iter().map(|i| i["text"].as_str().unwrap()).collect();
    assert_eq!(texts, ["Copy", "Delete", "", "More", "Move to"]);
    assert_eq!(items[0]["shortcut"], "Ctrl+C");
    assert_eq!(items[1]["enabled"], false);
    assert_eq!(items[2]["separator"], true);
    // A sub menu head by the Qt flag, and by the custom menu's mark.
    assert_eq!(
        (items[3]["submenu"].clone(), items[3]["open"].clone()),
        (json!(true), json!(true))
    );
    assert_eq!(
        (items[4]["submenu"].clone(), items[4]["open"].clone()),
        (json!(true), json!(false))
    );
    // The dialog's own button is the dialog's, not the menu's.
    assert_eq!(popups[1]["items"][0]["text"], "OK");
}

#[test]
fn popups_is_an_empty_list_when_none_is_open_and_skips_hidden_windows() {
    let mut f = fake();
    f.tree = n(0, 0, "", None, vec![n(1, 1, "", Some("Apply"), vec![])]);
    assert_eq!(
        run(&f, "window.popups", json!({})).unwrap().result,
        json!({"popups": []})
    );
    f.tree = menu_tree();
    f.windows[0].visible = false;
    f.windows[1].visible = false;
    assert_eq!(
        run(&f, "window.popups", json!({})).unwrap().result,
        json!({"popups": []})
    );
    assert_eq!(
        run(&f, "window.popups", json!({"window": "Nowhere"}))
            .unwrap_err()
            .code,
        "not_found"
    );
}

#[test]
fn menu_read_gives_the_open_menus_only_and_a_named_menu_even_when_closed() {
    let mut f = fake();
    f.tree = menu_tree();
    let open = run(&f, "menu.read", json!({"window": "main"}))
        .unwrap()
        .result;
    let menus = open["menus"].as_array().unwrap();
    assert_eq!(menus.len(), 1, "the dialog is not a menu: {open}");
    assert_eq!(menus[0]["name"], "rowMenu");
    assert_eq!(menus[0]["open"], true);
    f.menu = Some(json!({"name": "fileMenu", "title": "File", "open": false, "items": []}));
    let closed = run(&f, "menu.read", json!({"menu": "fileMenu"}))
        .unwrap()
        .result;
    assert_eq!(closed["menus"][0]["title"], "File");
    assert_eq!(closed["menus"][0]["window"], "Main");
    assert_eq!(
        run(&f, "menu.read", json!({"menu": "noMenu"}))
            .unwrap_err()
            .code,
        "not_found"
    );
}

#[test]
fn find_returns_every_match_with_its_centre_and_none_is_not_an_error() {
    let f = fake();
    let by_name = run(
        &f,
        "window.find",
        json!({"window": "main", "item": "count"}),
    )
    .unwrap()
    .result;
    let m = &by_name["matches"][0];
    assert_eq!(
        (m["name"].clone(), m["x"].clone(), m["width"].clone()),
        (json!("count"), json!(80), json!(40))
    );
    assert_eq!(m["centre"], json!([100, 15]));
    // By text, any case: the button's own row, not the text inside it.
    let by_text = run(
        &f,
        "window.find",
        json!({"window": "main", "item": "apply"}),
    )
    .unwrap()
    .result;
    assert_eq!(by_text["matches"].as_array().unwrap().len(), 1);
    assert_eq!(by_text["matches"][0]["kind"], "button");
    let none = run(
        &f,
        "window.find",
        json!({"window": "main", "item": "Nothing here"}),
    )
    .unwrap()
    .result;
    assert_eq!(none, json!({"matches": []}));
    // Several with one name are all returned (pick_any would refuse).
    let mut f2 = fake();
    f2.tree = n(
        0,
        0,
        "",
        None,
        vec![
            n(1, 1, "go", Some("A"), vec![]),
            n(2, 1, "go", Some("B"), vec![]),
        ],
    );
    let two = run(&f2, "window.find", json!({"window": "main", "item": "go"}))
        .unwrap()
        .result;
    assert_eq!(two["matches"].as_array().unwrap().len(), 2);
    let one = run(
        &f2,
        "window.find",
        json!({"window": "main", "item": "go", "limit": 1}),
    )
    .unwrap()
    .result;
    assert_eq!(one["matches"].as_array().unwrap().len(), 1);
    assert_eq!(
        run(
            &f2,
            "window.find",
            json!({"window": "main", "item": "go", "by": "x"})
        )
        .unwrap_err()
        .code,
        "bad_args"
    );
}

fn list_tree() -> Value {
    let mut list = n(
        1,
        class::FLICKABLE,
        "rows",
        None,
        vec![n(2, 16, "", Some("Row 40"), vec![])],
    );
    list["value"] = json!(null);
    n(
        0,
        0,
        "",
        None,
        vec![list, n(3, 16, "", Some("Outside"), vec![])],
    )
}

#[test]
fn scroll_finds_the_list_around_the_target_and_passes_the_mode() {
    let mut f = fake();
    f.tree = list_tree();
    let done = run(
        &f,
        "window.scroll",
        json!({"window": "main", "target": "Row 40"}),
    )
    .unwrap();
    assert_eq!(done.result["scrolled"], true);
    assert_eq!(done.result["contentY"], 120);
    assert_eq!(done.log.as_deref(), Some("Scrolled 'Row 40' in 'Main'"));
    run(
        &f,
        "window.scroll",
        json!({"window": "main", "item": "rows", "to": "bottom"}),
    )
    .unwrap();
    run(&f, "window.scroll", json!({"window": "main", "by": -50})).unwrap();
    run(&f, "window.scroll", json!({"window": "main", "by": "page"})).unwrap();
    let sent = f.sent.borrow();
    assert_eq!(sent[0], "scroll 1 3 0 Some(2)");
    assert_eq!(sent[1], "scroll 1 2 0 None");
    assert_eq!(sent[2], "scroll 1 0 -50 None");
    assert_eq!(sent[3], "scroll 1 4 1 None");
}

#[test]
fn scroll_refuses_what_is_not_in_a_list_and_bad_arguments() {
    let mut f = fake();
    f.tree = list_tree();
    let e = run(
        &f,
        "window.scroll",
        json!({"window": "main", "target": "Outside"}),
    )
    .unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("'Outside' is not in a scrolling list.", "refused")
    );
    assert_eq!(
        run(&f, "window.scroll", json!({"window": "main"}))
            .unwrap_err()
            .code,
        "bad_args"
    );
    assert_eq!(
        run(
            &f,
            "window.scroll",
            json!({"window": "main", "to": "top", "by": 3})
        )
        .unwrap_err()
        .code,
        "bad_args"
    );
    assert_eq!(
        run(&f, "window.scroll", json!({"window": "main", "to": "item"}))
            .unwrap_err()
            .code,
        "bad_args"
    );
    assert_eq!(
        run(
            &f,
            "window.scroll",
            json!({"window": "main", "target": "Nope"})
        )
        .unwrap_err()
        .code,
        "not_found"
    );
    // No list at all in the window.
    let g = fake();
    assert_eq!(
        run(&g, "window.scroll", json!({"window": "main", "to": "top"}))
            .unwrap_err()
            .code,
        "refused"
    );
    assert!(f.sent.borrow().is_empty(), "nothing reached Qt");
}

#[test]
fn close_all_closes_every_window_but_the_main_one_and_lists_the_stayers() {
    let mut f = fake();
    f.windows.push(WinInfo {
        ptr: 33,
        title: "Search".into(),
        visible: true,
        main: false,
        key: String::new(),
    });
    f.windows.push(WinInfo {
        ptr: 44,
        title: "Hidden".into(),
        visible: false,
        main: false,
        key: String::new(),
    });
    f.stuck_title = Some("History".into());
    let done = run(&f, "window.close_all", json!({})).unwrap();
    assert_eq!(done.result["closed"], json!(["Search"]));
    assert_eq!(done.result["stayed"], json!(["History"]));
    assert_eq!(done.log.as_deref(), Some("Closed windows 'Search'"));
    // Newest first; the main window and the hidden one are never touched.
    assert_eq!(*f.sent.borrow(), ["close 33", "close 22"]);
    let e = fake();
    let none = run(&e, "window.close_all", json!({})).unwrap();
    assert_eq!(none.result["closed"], json!(["History"]));
    let alone = Fake {
        windows: vec![e.windows[0].clone()],
        ..fake()
    };
    let nothing = run(&alone, "window.close_all", json!({})).unwrap();
    assert_eq!(
        (nothing.result["closed"].clone(), nothing.log),
        (json!([]), None)
    );
}

#[test]
fn screenshot_of_an_item_crops_to_its_rectangle_with_a_margin_inside_the_window() {
    let f = fake();
    let done = run(
        &f,
        "window.screenshot",
        json!({"window": "main", "path": "C:/shots/a.png", "item": "count", "margin": 5}),
    )
    .unwrap();
    // "count": x 80, y 5, 40x20; window 300x200; margin 5 clamps at the top edge.
    assert_eq!(done.result["rect"], json!([75, 0, 50, 30]));
    assert_eq!(done.result["item"], "count");
    assert_eq!(done.result["width"], 50);
    assert_eq!(
        f.sent.borrow()[0],
        "grabrect 11 C:/shots/a.png (75, 0, 50, 30)"
    );
    // Without item the whole window as before.
    let whole = run(
        &f,
        "window.screenshot",
        json!({"window": "main", "path": "C:/shots/b.png"}),
    )
    .unwrap();
    assert_eq!(
        whole.result,
        json!({"path": "C:/shots/b.png", "width": 640, "height": 480})
    );
}

#[test]
fn screenshot_of_an_item_refuses_one_that_is_not_shown_or_unknown() {
    let mut f = fake();
    f.tree = n(
        0,
        0,
        "",
        None,
        vec![{
            let mut z = n(1, 1, "zero", Some("Zero"), vec![]);
            z["width"] = json!(0);
            z
        }],
    );
    let e = run(
        &f,
        "window.screenshot",
        json!({"window": "main", "path": "C:/s/a.png", "item": "zero"}),
    )
    .unwrap_err();
    assert_eq!(e.code, "not_ready");
    let e = run(
        &f,
        "window.screenshot",
        json!({"window": "main", "path": "C:/s/a.png", "item": "none"}),
    )
    .unwrap_err();
    assert_eq!(e.code, "not_found");
    let e = run(
        &f,
        "window.screenshot",
        json!({"window": "main", "path": "C:/s/a.png", "item": "zero", "margin": 999}),
    )
    .unwrap_err();
    assert_eq!(e.code, "bad_args");
}

#[test]
fn animations_call_sets_the_switch() {
    let f = fake();
    assert_eq!(
        run(&f, "test.animations", json!({})).unwrap().result,
        json!({"animations": false})
    );
    assert_eq!(
        run(&f, "test.animations", json!({"off": false}))
            .unwrap()
            .result,
        json!({"animations": true})
    );
    assert_eq!(*f.sent.borrow(), ["animations true", "animations false"]);
    assert_eq!(
        run(&f, "test.animations", json!({"off": "x"}))
            .unwrap_err()
            .code,
        "bad_args"
    );
}

// ---- window.wait -------------------------------------------------------------------------------

fn waiter(args: Value) -> Waiter {
    Waiter::new(&args, "Gremlin-Platforms R2 1.0").unwrap()
}

fn looks(w: &mut Waiter, f: &Fake, max: usize) -> Option<(usize, Value)> {
    for i in 1..=max {
        if let Some(v) = w.poll(f).unwrap() {
            return Some((i, v));
        }
    }
    None
}

#[test]
fn wait_for_an_item_that_shows_up_on_the_third_look() {
    let f = fake();
    let empty = n(0, 0, "", None, vec![]);
    let with = n(
        0,
        0,
        "",
        None,
        vec![n(1, 1, "saveBtn", Some("Save"), vec![])],
    );
    *f.script.borrow_mut() = vec![empty.clone(), empty, with];
    let mut w = waiter(json!({"window": "main", "item": "saveBtn"}));
    let (looks_taken, answer) = looks(&mut w, &f, 10).unwrap();
    assert_eq!(looks_taken, 3);
    assert_eq!(answer["matched"], true);
    assert_eq!(answer["items"][0]["name"], "saveBtn");
}

#[test]
fn wait_for_text_enabled_gone_and_popup() {
    let f = fake();
    // Text anywhere, any case, a part of a line.
    let mut w = waiter(json!({"window": "main", "text": "changed MODE"}));
    assert!(looks(&mut w, &f, 1).is_some());
    let mut w = waiter(json!({"window": "main", "text": "not there"}));
    assert!(looks(&mut w, &f, 3).is_none());
    // Enabled: "Locked" is turned off; waiting for it turned on does not match, off does.
    let mut w = waiter(json!({"window": "main", "item": "Locked", "enabled": true}));
    assert!(looks(&mut w, &f, 2).is_none());
    let mut w = waiter(json!({"window": "main", "item": "Locked", "enabled": false}));
    assert!(looks(&mut w, &f, 1).is_some());
    // Gone: an item that is not there at once matches; one that is there does not.
    let mut w = waiter(json!({"window": "main", "item": "Missing", "gone": true}));
    assert!(looks(&mut w, &f, 1).is_some());
    let mut w = waiter(json!({"window": "main", "item": "Apply", "gone": true}));
    assert!(looks(&mut w, &f, 2).is_none());
    // A popup by its name.
    let mut w = waiter(json!({"window": "main", "popup": "rowMenu"}));
    assert!(looks(&mut w, &f, 1).is_some());
    let mut w = waiter(json!({"window": "main", "popup": "otherMenu"}));
    assert!(looks(&mut w, &f, 1).is_none());
}

#[test]
fn wait_stable_needs_two_equal_looks() {
    let f = fake();
    let a = n(
        0,
        0,
        "",
        None,
        vec![n(1, 1, "slide", Some("Panel"), vec![])],
    );
    let mut b = a.clone();
    b["children"][0]["x"] = json!(500);
    *f.script.borrow_mut() = vec![a.clone(), b.clone(), b];
    let mut w = waiter(json!({"window": "main", "item": "slide", "stable": true}));
    let (taken, _) = looks(&mut w, &f, 10).unwrap();
    // look 1 sets the first picture, look 2 differs (it moved), look 3 equals look 2.
    assert_eq!(taken, 3);
}

#[test]
fn wait_for_a_window_that_opens_later_and_one_that_closes() {
    let mut f = fake();
    f.windows[1].visible = false; // History is not shown yet
    let mut w = waiter(json!({"window": "history"}));
    assert!(looks(&mut w, &f, 2).is_none());
    f.windows[1].visible = true;
    assert!(looks(&mut w, &f, 1).is_some());
    // It closes under a wait for something else: not_found, not a silent loop.
    f.windows[1].visible = false;
    let mut w2 = waiter(json!({"window": "history", "text": "zzz"}));
    f.windows[1].visible = true;
    assert!(w2.poll(&f).unwrap().is_none());
    f.windows[1].visible = false;
    assert_eq!(w2.poll(&f).unwrap_err().code, "not_found");
    // Waiting for the window to go.
    // Audit M4: with nothing else named it is met only when the window is not shown. Fails on
    // the old code: the empty list of conditions was vacuously met while the window was shown.
    let mut gone = waiter(json!({"window": "history", "gone": true}));
    f.windows[1].visible = true;
    assert!(gone.poll(&f).unwrap().is_none(), "still shown: not gone");
    f.windows[1].visible = false;
    assert!(gone.poll(&f).unwrap().is_some());
}

#[test]
fn wait_timeout_names_the_condition_and_what_was_last_seen() {
    let f = fake();
    let mut w = waiter(json!({"window": "main", "item": "Nowhere"}));
    assert!(w.poll(&f).unwrap().is_none());
    let e = w.timeout_error(250);
    assert_eq!(e.code, "timeout");
    assert!(
        e.text
            .starts_with("Waited 250 ms in 'main' for item 'Nowhere' to show; last seen: "),
        "{}",
        e.text
    );
    assert!(e.text.contains("Changed mode"), "{}", e.text);
}

#[test]
fn wait_arguments_are_checked() {
    let args = |v: Value| Waiter::new(&v, "P").unwrap_err().code;
    assert_eq!(args(json!({})), "bad_args");
    assert_eq!(args(json!({"window": "main", "enabled": true})), "bad_args");
    assert_eq!(
        args(json!({"window": "main", "item": "a", "enabled": true, "gone": true})),
        "bad_args"
    );
    assert_eq!(
        args(json!({"window": "main", "timeout_ms": 30001})),
        "bad_args"
    );
    assert_eq!(args(json!({"window": "main", "stable": "yes"})), "bad_args");
    assert_eq!(wait_timeout_ms(&json!({})).unwrap(), 10_000);
    assert_eq!(
        wait_timeout_ms(&json!({"timeout_ms": 30000})).unwrap(),
        30_000
    );
}

// ---- window.errors -----------------------------------------------------------------------------

#[test]
fn error_ring_parses_the_qml_file_bounds_itself_and_keeps_only_warnings_up() {
    let mut r = ErrorRing::new();
    r.record(0, "debug line");
    r.record(4, "info line");
    assert_eq!(r.last(), 0);
    r.record(
        1,
        "qrc:/qml/WindowHistory.qml:12:5: TypeError: Cannot read property 'x' of null",
    );
    r.record(
        2,
        "qml: file:///C:/x y/SidePanel.qml:7: Binding loop detected",
    );
    r.record(3, "plain fatal");
    let all = r.after(0);
    assert_eq!(all.len(), 3);
    assert_eq!(
        (all[0].level, all[0].component.as_str(), all[0].line),
        ("warning", "WindowHistory.qml", 12)
    );
    assert_eq!((all[1].level, all[1].line), ("critical", 7));
    assert_eq!((all[2].level, all[2].component.as_str()), ("fatal", ""));
    assert_eq!(r.after(2).len(), 1);
    for i in 0..ERROR_RING_MAX + 20 {
        r.record(1, &format!("m {i}"));
    }
    let kept = r.after(0);
    assert_eq!(kept.len(), ERROR_RING_MAX);
    assert_eq!(kept.last().unwrap().seq, r.last());
    r.clear();
    assert!(r.after(0).is_empty());
    assert!(r.last() > 500, "numbers go on after a clear");
}

#[test]
fn window_errors_filters_by_window_component_since_and_the_allow_list() {
    let f = fake();
    // The ring is process-wide: use unique marker texts and `since` from the start of the test.
    let before = run(&f, "window.errors", json!({})).unwrap().result["next"]
        .as_u64()
        .unwrap();
    record_message(1, "qrc:/qml/WindowHistory.qml:3:1: ZZ-one TypeError");
    record_message(1, "qrc:/qml/WindowSearch.qml:9:2: ZZ-two Binding loop");
    record_message(
        1,
        "This plugin does not support propagateSizeHints() ZZ-three",
    );
    record_message(0, "ZZ-debug is not kept");
    let got = run(&f, "window.errors", json!({"since": before}))
        .unwrap()
        .result;
    let texts: Vec<&str> = got["errors"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["text"].as_str().unwrap())
        .collect();
    assert_eq!(texts.len(), 2, "the known benign line is hidden: {got}");
    assert_eq!(got["hidden_benign"], 1);
    let all = run(&f, "window.errors", json!({"since": before, "all": true}))
        .unwrap()
        .result;
    assert_eq!(all["errors"].as_array().unwrap().len(), 3);
    // The window History was made from WindowHistory.qml.
    let win = run(
        &f,
        "window.errors",
        json!({"since": before, "window": "history"}),
    )
    .unwrap()
    .result;
    assert_eq!(win["errors"].as_array().unwrap().len(), 1);
    assert_eq!(win["errors"][0]["component"], "WindowHistory.qml");
    let comp = run(
        &f,
        "window.errors",
        json!({"since": before, "component": "search"}),
    )
    .unwrap()
    .result;
    assert_eq!(comp["errors"].as_array().unwrap().len(), 1);
    // Added allow-list entries hide a line too.
    let allowed = run(
        &f,
        "window.errors",
        json!({"since": before, "allow": ["binding loop"]}),
    )
    .unwrap()
    .result;
    assert_eq!(allowed["errors"].as_array().unwrap().len(), 1);
    assert_eq!(
        run(&f, "window.errors", json!({"allow": "x"}))
            .unwrap_err()
            .code,
        "bad_args"
    );
}

// ---- S115-S117, S127 (to-do 214) ---------------------------------------------------------

/// A window with a named empty text, an unnamed empty text, a check, a button with an action
/// and one that is exempt, a list row and a combo box.
fn state_tree() -> Value {
    let named_empty = n(1, 16, "modeBadge", Some(""), vec![]);
    let unnamed_empty = n(2, 16, "", Some(""), vec![]);
    let mut check = n(3, 1, "autoLoad", Some("Auto load"), vec![]);
    check["checkable"] = json!(true);
    check["checked"] = json!(true);
    let mut act = n(4, 1, "save", Some("Save"), vec![]);
    act["actionId"] = json!("profile.save");
    let mut exempt = n(5, 1, "hint", Some("?"), vec![]);
    exempt["noAction"] = json!("Only shows a tooltip.");
    let mut row = n(6, 0, "entry", None, vec![]);
    row["selected"] = json!(false);
    let mut combo = n(7, class::COMBO_BOX, "modeBox", None, vec![]);
    combo["value"] = json!("Default");
    n(
        0,
        0,
        "",
        None,
        vec![named_empty, unnamed_empty, check, act, exempt, row, combo],
    )
}

fn read_state(details: bool) -> Vec<Value> {
    let mut f = fake();
    f.tree = state_tree();
    run(
        &f,
        "window.read",
        json!({"window": "History", "details": details}),
    )
    .unwrap()
    .result["items"]
        .as_array()
        .unwrap()
        .clone()
}

/// S115. Fails on the old code: a text row with no text was dropped even when named.
#[test]
fn a_named_text_with_no_text_is_listed_in_both_reads() {
    for details in [false, true] {
        let rows = read_state(details);
        let named: Vec<_> = rows.iter().filter(|r| r["name"] == "modeBadge").collect();
        assert_eq!(named.len(), 1, "details {details}");
        assert_eq!(named[0]["kind"], "text");
        assert_eq!(named[0]["text"], "");
        let empty_texts = rows.iter().filter(|r| r["kind"] == "text").count();
        assert_eq!(
            empty_texts, 1,
            "the unnamed empty text stays out (details {details})"
        );
    }
}

/// S116. Fails on the old code: every details row carried `selected` (false on a check) and
/// every plain-less item carried a null `value`.
#[test]
fn each_row_gives_only_the_state_fields_of_its_type() {
    let rows = read_state(true);
    let by = |name: &str| rows.iter().find(|r| r["name"] == name).unwrap().clone();
    let check = by("autoLoad");
    assert_eq!(check["checked"], json!(true));
    assert!(check.get("selected").is_none());
    assert!(check.get("value").is_none());
    assert!(check.get("placeholder").is_none());
    let button = by("save");
    assert!(button.get("checked").is_none() && button.get("selected").is_none());
    assert_eq!(by("entry")["selected"], json!(false));
    assert_eq!(by("modeBox")["value"], json!("Default"));
    assert!(by("modeBox").get("checked").is_none());
}

/// S127. Fails on the old code: rows had no `action` or `exempt`.
#[test]
fn rows_give_the_action_and_exempt_in_both_reads() {
    for details in [false, true] {
        let rows = read_state(details);
        let by = |name: &str| rows.iter().find(|r| r["name"] == name).unwrap().clone();
        assert_eq!(by("save")["action"], json!("profile.save"));
        assert!(by("save").get("exempt").is_none());
        assert_eq!(by("autoLoad")["action"], json!(""));
        assert_eq!(by("hint")["exempt"], json!(true));
        assert_eq!(by("hint")["action"], json!(""));
    }
}

fn popup_kinds_tree() -> Value {
    let mut menu = n(
        11,
        class::POPUP,
        "",
        None,
        vec![n(12, 1, "", Some("Copy"), vec![])],
    );
    menu["popup"] = json!("rowMenu");
    menu["popupKind"] = json!("menu");
    let mut tip = n(
        13,
        class::POPUP,
        "",
        None,
        vec![n(14, 16, "", Some("Tip"), vec![])],
    );
    tip["popup"] = json!("tip");
    tip["popupKind"] = json!("tooltip");
    let mut notice = n(
        15,
        class::POPUP,
        "",
        None,
        vec![n(16, 1, "", Some("OK"), vec![])],
    );
    notice["popup"] = json!("notice");
    notice["popupKind"] = json!("message");
    let mut plain = n(17, class::POPUP, "", None, vec![]);
    plain["popup"] = json!("other");
    n(0, 0, "", None, vec![menu, tip, notice, plain])
}

/// S117. Fails on the old code: `window.list` popup rows had no kind, `window.popups` called
/// a message box "dialog" and a tooltip "popup", and details rows had no `popupKind`.
#[test]
fn popups_carry_a_kind_in_the_list_the_popups_and_the_details() {
    let mut f = fake();
    f.tree = popup_kinds_tree();
    let list = run(&f, "window.list", json!({})).unwrap().result;
    let kinds: Vec<(String, String)> = list
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["popup"] == true && r["window"] == "History")
        .map(|r| {
            (
                r["title"].as_str().unwrap().into(),
                r["popupKind"].as_str().unwrap().into(),
            )
        })
        .collect();
    assert_eq!(
        kinds,
        [
            ("rowMenu", "menu"),
            ("tip", "tooltip"),
            ("notice", "message"),
            ("other", "popup")
        ]
        .map(|(a, b)| (a.to_string(), b.to_string()))
    );
    let popups = run(&f, "window.popups", json!({"window": "history"}))
        .unwrap()
        .result;
    let got: Vec<&str> = popups["popups"]
        .as_array()
        .unwrap()
        .iter()
        .map(|p| p["popupKind"].as_str().unwrap())
        .collect();
    assert_eq!(got, ["menu", "tooltip", "message", "popup"]);
    let rows = run(
        &f,
        "window.read",
        json!({"window": "History", "details": true}),
    )
    .unwrap()
    .result["items"]
        .as_array()
        .unwrap()
        .clone();
    let ok = rows.iter().find(|r| r["text"] == "OK").unwrap();
    assert_eq!(ok["popup"], json!("notice"));
    assert_eq!(ok["popupKind"], json!("message"));
}

/// S117. Fails on the old code: `window.wait {popup}` matched a popup's name only.
#[test]
fn wait_for_a_popup_by_its_kind() {
    let mut f = fake();
    f.tree = popup_kinds_tree();
    let mut w = waiter(json!({"window": "main", "popup": "message"}));
    assert!(looks(&mut w, &f, 1).is_some());
    let mut w = waiter(json!({"window": "main", "popup": "palette"}));
    assert!(looks(&mut w, &f, 1).is_none());
}

/// 13 S42 (D-13-FLOW-READ): the Binding Flow Editor's `window.read` also answers `flowEditor`,
/// its chart JSON parsed; another window has no such key.
#[test]
fn window_read_on_the_flow_editor_adds_its_chart_and_no_other_window_does() {
    let mut f = fake();
    f.windows[1].key = "flowEditor".into();
    // The no-bands chart's shape (D-16-NO-BANDS): modes, top-level bindings and central.
    f.chart = Some(
        r#"{"modes":[{"mode":"Default","parent":""}],"bindings":[],"central":[],"boxes":[],"connections":[]}"#
            .into(),
    );
    let want = json!({
        "modes": [{"mode": "Default", "parent": ""}],
        "bindings": [],
        "central": [],
        "boxes": [],
        "connections": [],
    });
    for args in [
        json!({"window": "flowEditor"}),
        json!({"window": "History", "details": true}),
    ] {
        let done = run(&f, "window.read", args).unwrap();
        assert_eq!(done.result["flowEditor"], want);
        assert_eq!(done.result["title"], json!("History"));
    }
    let main = run(
        &f,
        "window.read",
        json!({"window": "Main", "details": true}),
    )
    .unwrap();
    assert!(main.result.get("flowEditor").is_none());
    let main = run(&f, "window.read", json!({"window": "Main"})).unwrap();
    assert!(main.result.get("flowEditor").is_none());
}

#[test]
fn window_read_on_a_flow_editor_with_no_chart_object_fails() {
    let mut f = fake();
    f.windows[1].key = "flowEditor".into();
    let e = run(&f, "window.read", json!({"window": "flowEditor"})).unwrap_err();
    assert_eq!(e.code, "failed");
}
