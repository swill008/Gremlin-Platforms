// SPDX-License-Identifier: GPL-3.0-only

//! The window tools' rules over a fake seam (13 S38-S45).

use std::cell::RefCell;

use serde_json::{json, Value};

use super::*;

/// A fake window: an item tree as the C++ walk gives it; the seam records what was sent.
struct Fake {
    windows: Vec<WinInfo>,
    tree: Value,
    platform: String,
    focused: Option<usize>,
    sent: RefCell<Vec<String>>,
    clipboard: RefCell<String>,
}

fn n(id: u64, classes: u32, name: &str, text: Option<&str>, children: Vec<Value>) -> Value {
    json!({
        "id": id, "classes": classes, "objectName": name, "text": text,
        "readOnly": false, "checkable": false, "checked": false, "enabled": true,
        "placeholder": null, "x": id * 10, "y": 5, "width": 40, "height": 20,
        "focus": false, "color": "", "selected": false, "tooltip": "", "value": null,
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
            },
            WinInfo {
                ptr: 22,
                title: "History".into(),
                visible: true,
                main: false,
            },
        ],
        tree: root,
        platform: "offscreen".into(),
        focused: Some(9),
        sent: RefCell::new(Vec::new()),
        clipboard: RefCell::new(String::new()),
    }
}

impl Seam for Fake {
    fn windows(&self) -> Vec<WinInfo> {
        self.windows.clone()
    }
    fn items(&self, _window: usize) -> Option<Tree> {
        parse_tree(&self.tree.to_string())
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
    fn clipboard_set(&self, text: &str) -> bool {
        if self.platform != "offscreen" {
            return false;
        }
        *self.clipboard.borrow_mut() = text.to_owned();
        true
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
            ("item", "modeBox"),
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
