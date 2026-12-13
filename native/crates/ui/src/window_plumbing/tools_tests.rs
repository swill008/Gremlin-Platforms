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
    /// The spin box's field text.
    field: RefCell<String>,
    /// `close_window` says the window stayed open.
    stuck: bool,
    /// `grab`'s answer.
    grabbed: String,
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
        field: RefCell::new("3".into()),
        stuck: false,
        grabbed: "640x480".into(),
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
    fn close_window(&self, window: usize) -> bool {
        self.sent.borrow_mut().push(format!("close {window}"));
        self.stuck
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

// ---- window.open, close, press, type, screenshot and the plain read ------------------------

struct FakeCommands {
    rows: Vec<Command>,
    runs: RefCell<Vec<String>>,
    usable: bool,
}

impl Commands for FakeCommands {
    fn list(&self) -> Result<Vec<Command>, CallError> {
        Ok(self.rows.clone())
    }
    fn run(&self, id: &str) -> Result<bool, CallError> {
        self.runs.borrow_mut().push(id.to_owned());
        Ok(self.usable)
    }
}

fn commands(usable: bool) -> FakeCommands {
    let row = |id: &str, window: bool| Command {
        id: id.into(),
        window,
    };
    FakeCommands {
        rows: vec![row("tools.options", true), row("file.save", false)],
        runs: RefCell::new(Vec::new()),
        usable,
    }
}

fn open(c: &FakeCommands, args: Value) -> Result<Done, CallError> {
    open_call(c, &args)
}

#[test]
fn window_open_runs_a_window_command_and_logs_it() {
    let c = commands(true);
    let done = open(&c, json!({"id": "tools.options"})).unwrap();
    assert_eq!(done.result, json!({"ran": true}));
    assert_eq!(
        done.log.as_deref(),
        Some("Ran menu command 'tools.options'")
    );
    assert_eq!(*c.runs.borrow(), vec!["tools.options".to_owned()]);
}

#[test]
fn window_open_refuses_what_opens_no_window_and_unknown_ids() {
    let c = commands(true);
    let code = |id: Value| {
        let e = open(&c, json!({ "id": id })).unwrap_err();
        (e.text, e.code)
    };
    assert_eq!(
        code(json!("file.save")),
        (
            "'file.save' opens no window; run it with command.run (gremlin-ctl run-command)."
                .to_owned(),
            "refused"
        )
    );
    assert_eq!(
        code(json!("nope")),
        ("No command called 'nope'.".to_owned(), "not_found")
    );
    assert_eq!(
        code(json!(" ")),
        ("window.open needs id.".to_owned(), "bad_args")
    );
    assert!(c.runs.borrow().is_empty());
    let none = FakeCommands {
        rows: Vec::new(),
        runs: RefCell::new(Vec::new()),
        usable: true,
    };
    let e = open(&none, json!({"id": "tools.options"})).unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("The menu commands aren't ready yet.", "not_ready")
    );
    let busy = commands(false);
    let e = open(&busy, json!({"id": "tools.options"})).unwrap_err();
    assert_eq!(
        (e.text.as_str(), e.code),
        ("'tools.options' can't be used now.", "not_ready")
    );
}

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
        json!({"kind": "button", "name": "", "text": "Apply", "enabled": true})
    );
    let field = rows.iter().find(|r| r["kind"] == "field").unwrap();
    assert_eq!(
        field,
        &json!({"kind": "field", "name": "count", "text": "3", "enabled": true, "placeholder": ""})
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
            {"title": "rowMenu", "visible": true, "popup": true, "window": "Main"},
        ])
    );
    // A popup without a name is "popup"; a hidden window's popups are not listed.
    f.tree["children"][5]["popup"] = Value::Null;
    let done = run(&f, "window.list", json!({})).unwrap();
    assert_eq!(done.result[2]["title"], json!("popup"));
    assert_eq!(done.result.as_array().unwrap().len(), 3);
}
