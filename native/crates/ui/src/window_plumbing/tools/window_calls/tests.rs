// SPDX-License-Identifier: GPL-3.0-only

//! `window.open` over a fake command list: menu windows and the page and editor open ids
//! (13 S29, S143).

use std::cell::RefCell;

use serde_json::{json, Map, Value};

use gremlin_core::device_match::Candidate;

use super::{open_call, Command, Commands};
use crate::window_plumbing::tools::Done;
use crate::window_plumbing::windows::CallError;

struct FakeCommands {
    rows: Vec<Command>,
    /// Each run: the id and the arguments it was given.
    runs: RefCell<Vec<(String, Value)>>,
    usable: bool,
    devices: Vec<Candidate>,
}

const STICK_ID: &str = "11111111-2222-3333-4444-555555555555";
const NXT_ID: &str = "aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee";

/// The devices `window.open` can name: the shown name of the second keeps two spaces.
fn fake_devices() -> Vec<Candidate> {
    vec![
        Candidate::new(STICK_ID, &["Stick"]),
        Candidate::new(NXT_ID, &["VKBSim NXT  SEM THQ FSM.GA"]),
    ]
}

impl Commands for FakeCommands {
    fn list(&self) -> Result<Vec<Command>, CallError> {
        Ok(self.rows.clone())
    }
    fn run(&self, row: &Command, args: &Map<String, Value>) -> Result<bool, CallError> {
        self.runs
            .borrow_mut()
            .push((row.id.clone(), Value::Object(args.clone())));
        Ok(self.usable)
    }
    fn devices(&self) -> Result<Vec<Candidate>, CallError> {
        Ok(self.devices.clone())
    }
}

fn menu(id: &str, window: bool) -> Command {
    Command {
        id: id.into(),
        window,
        kind: String::new(),
        args: Vec::new(),
        optional: Vec::new(),
    }
}

/// A menu window command that may be given arguments (the Binding Flow Editor, 13 S162).
fn menu_with_optional(id: &str, optional: &[&str]) -> Command {
    Command {
        optional: optional.iter().map(|a| (*a).to_owned()).collect(),
        ..menu(id, true)
    }
}

fn open_id(id: &str, kind: &str, args: &[&str]) -> Command {
    Command {
        id: id.into(),
        window: false,
        kind: kind.into(),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
        optional: Vec::new(),
    }
}

fn commands(usable: bool) -> FakeCommands {
    FakeCommands {
        rows: vec![
            menu("tools.options", true),
            menu("file.save", false),
            menu_with_optional("tools.bindingFlowEditor", &["device", "control", "mode"]),
            open_id("page.keyboard", "page", &[]),
            open_id("page.deviceBindings", "page", &["device"]),
            open_id("editor.sensitivity", "editor", &["device"]),
        ],
        runs: RefCell::new(Vec::new()),
        usable,
        devices: fake_devices(),
    }
}

fn open(c: &FakeCommands, args: Value) -> Result<Done, CallError> {
    open_call(c, &args)
}

fn fail(c: &FakeCommands, args: Value) -> (String, &'static str) {
    let e = open(c, args).unwrap_err();
    (e.text, e.code)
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
    assert_eq!(
        *c.runs.borrow(),
        vec![("tools.options".to_owned(), json!({}))]
    );
}

#[test]
fn window_open_refuses_what_opens_no_window_and_not_ready_cases() {
    let c = commands(true);
    assert_eq!(
        fail(&c, json!({"id": "file.save"})),
        (
            "'file.save' opens no window; run it with command.run (gremlin-ctl run-command)."
                .to_owned(),
            "refused"
        )
    );
    assert_eq!(
        fail(&c, json!({"id": " "})),
        ("window.open needs id.".to_owned(), "bad_args")
    );
    assert!(c.runs.borrow().is_empty());
    let none = FakeCommands {
        rows: Vec::new(),
        runs: RefCell::new(Vec::new()),
        usable: true,
        devices: Vec::new(),
    };
    assert_eq!(
        fail(&none, json!({"id": "tools.options"})),
        (
            "The menu commands aren't ready yet.".to_owned(),
            "not_ready"
        )
    );
    let busy = commands(false);
    assert_eq!(
        fail(&busy, json!({"id": "tools.options"})),
        ("'tools.options' can't be used now.".to_owned(), "not_ready")
    );
}

/// Fails on the old code (S143): `window.open` knew only the menu's window commands, so a
/// page id was "No command called ...". It does not compile on the old code (`Command` has
/// no `kind` or `args`).
#[test]
fn window_open_opens_a_page_by_its_open_id() {
    let c = commands(true);
    let done = open(&c, json!({"id": "page.keyboard"})).unwrap();
    assert_eq!(
        done.result,
        json!({"opened": "page.keyboard", "kind": "page"})
    );
    assert_eq!(done.log.as_deref(), Some("Opened page 'page.keyboard'"));
    assert_eq!(
        *c.runs.borrow(),
        vec![("page.keyboard".to_owned(), json!({}))]
    );
}

/// Fails on the old code (S143): an editor id and its arguments were not known.
#[test]
fn window_open_hands_an_editor_its_arguments() {
    let c = commands(true);
    let done = open(
        &c,
        json!({"id": "editor.sensitivity", "args": {"device": "Stick"}}),
    )
    .unwrap();
    assert_eq!(
        done.result,
        json!({"opened": "editor.sensitivity", "kind": "editor"})
    );
    assert_eq!(c.runs.borrow()[0].1, json!({"device": STICK_ID}));
}

/// Fails on the old code (13 S162): a menu command "takes no args", so the Binding Flow Editor
/// could not be asked to show a control. Does not compile on the old code (`Command` has no
/// `optional`).
#[test]
fn window_open_hands_a_menu_window_its_optional_arguments() {
    let c = commands(true);
    let done = open(
        &c,
        json!({"id": "tools.bindingFlowEditor", "args": {"device": "Stick", "control": "button 3"}}),
    )
    .unwrap();
    assert_eq!(done.result, json!({"ran": true}));
    assert_eq!(
        c.runs.borrow()[0].1,
        json!({"device": STICK_ID, "control": "button 3"})
    );
    // None of them is needed: the window opens as it was left.
    open(&c, json!({"id": "tools.bindingFlowEditor"})).unwrap();
    assert_eq!(c.runs.borrow()[1].1, json!({}));
    // A name it does not take is refused, naming the ones it does.
    assert_eq!(
        fail(
            &c,
            json!({"id": "tools.bindingFlowEditor", "args": {"box": "1"}})
        ),
        (
            "'tools.bindingFlowEditor' takes device, control, mode, not 'box'.".to_owned(),
            "bad_args"
        )
    );
}

/// Fails on the old code (S143): the arguments were never checked.
#[test]
fn window_open_checks_the_arguments_of_an_open_id() {
    let c = commands(true);
    assert_eq!(
        fail(&c, json!({"id": "page.deviceBindings"})),
        (
            "'page.deviceBindings' needs args.device.".to_owned(),
            "bad_args"
        )
    );
    assert_eq!(
        fail(
            &c,
            json!({"id": "page.deviceBindings", "args": {"device": "  "}})
        ),
        (
            "'page.deviceBindings' needs args.device.".to_owned(),
            "bad_args"
        )
    );
    assert_eq!(
        fail(
            &c,
            json!({"id": "page.keyboard", "args": {"device": "Stick"}})
        ),
        (
            "'page.keyboard' takes no args, not 'device'.".to_owned(),
            "bad_args"
        )
    );
    assert_eq!(
        fail(&c, json!({"id": "tools.options", "args": {"a": "b"}})),
        ("'tools.options' takes no args.".to_owned(), "bad_args")
    );
    assert_eq!(
        fail(&c, json!({"id": "page.keyboard", "args": "x"})),
        ("window.open args must be an object.".to_owned(), "bad_args")
    );
    assert!(c.runs.borrow().is_empty());
}

/// Fails on the old code (S143): an unknown id named only "No command called".
#[test]
fn window_open_names_both_lists_for_an_unknown_id() {
    let c = commands(true);
    assert_eq!(
        fail(&c, json!({"id": "nope"})),
        (
            "No window, page or editor called 'nope'. Menu windows: tools.options, \
             tools.bindingFlowEditor (device?, control?, mode?). Pages and editors: \
             page.keyboard, page.deviceBindings (device), editor.sensitivity (device)."
                .to_owned(),
            "not_found"
        )
    );
}

/// Fails on the old code (S143): a page that does not show answers `not_ready`, never ok.
#[test]
fn window_open_answers_not_ready_while_the_page_is_not_showing() {
    let c = commands(false);
    assert_eq!(
        fail(&c, json!({"id": "page.keyboard"})),
        (
            "'page.keyboard' isn't showing; it can't be shown now.".to_owned(),
            "not_ready"
        )
    );
}

/// Fails on the old code (13 S124, S143, S162): the editor and the pages were handed the name as
/// typed, and each looked it up its own way; a name with two spaces, typed with one, found
/// nothing. Now the one match hands every run the device's id.
#[test]
fn window_open_resolves_a_device_by_id_or_shown_name() {
    let c = commands(true);
    for (id, device) in [
        ("page.deviceBindings", "stick"),
        (
            "page.deviceBindings",
            "{11111111-2222-3333-4444-555555555555}",
        ),
        ("page.deviceBindings", "VKBSim NXT SEM THQ FSM.GA"),
        ("tools.bindingFlowEditor", "vkbsim nxt  sem thq fsm.ga"),
    ] {
        open(&c, json!({"id": id, "args": {"device": device}})).unwrap();
    }
    let ids: Vec<Value> = c
        .runs
        .borrow()
        .iter()
        .map(|r| r.1["device"].clone())
        .collect();
    assert_eq!(
        ids,
        vec![
            json!(STICK_ID),
            json!(STICK_ID),
            json!(NXT_ID),
            json!(NXT_ID)
        ]
    );
}

/// Fails on the old code: a device that is not there reached the page, which answered
/// `not_ready` "isn't showing"; the editor answered `not_found` about a control.
#[test]
fn window_open_refuses_a_missing_device_as_not_found() {
    let c = commands(true);
    for id in ["page.deviceBindings", "tools.bindingFlowEditor"] {
        let (text, code) = fail(&c, json!({"id": id, "args": {"device": "No Such Stick"}}));
        assert_eq!(code, "not_found", "{id}");
        assert!(text.contains("No Such Stick"), "{text}");
    }
    assert!(c.runs.borrow().is_empty());
}

/// 13 S143: two devices share a shown name ("Test Stick" and its twin). Each one's id opens
/// that device, never the first; the shared name is `bad_args` listing both ids. The id of a
/// twin was the case that stayed on the other device. Fails on the old code: the page looked
/// the name up among the cards and took the first, and the id was only tried second.
#[test]
fn window_open_by_a_twins_id_opens_the_twin_and_a_shared_name_is_bad_args() {
    let twin = "bbbbbbbb-2222-3333-4444-555555555555";
    let mut c = commands(true);
    c.devices = vec![
        Candidate::new(STICK_ID, &["Test Stick"]),
        Candidate::new(twin, &["Test Stick"]),
    ];
    open(
        &c,
        json!({"id": "page.deviceBindings", "args": {"device": twin}}),
    )
    .unwrap();
    open(
        &c,
        json!({"id": "page.deviceBindings", "args": {"device": STICK_ID}}),
    )
    .unwrap();
    let ids: Vec<Value> = c
        .runs
        .borrow()
        .iter()
        .map(|r| r.1["device"].clone())
        .collect();
    assert_eq!(ids, vec![json!(twin), json!(STICK_ID)]);
    let (text, code) = fail(
        &c,
        json!({"id": "page.deviceBindings", "args": {"device": "test stick"}}),
    );
    assert_eq!(code, "bad_args");
    assert!(text.contains(twin) && text.contains(STICK_ID), "{text}");
    assert_eq!(c.runs.borrow().len(), 2, "the shared name ran nothing");
}
