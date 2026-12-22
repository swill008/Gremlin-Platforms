// SPDX-License-Identifier: GPL-3.0-only

//! `window.open` over a fake command list: menu windows and the page and editor open ids
//! (13 S29, S143).

use std::cell::RefCell;

use serde_json::{json, Map, Value};

use super::{open_call, Command, Commands};
use crate::window_plumbing::tools::Done;
use crate::window_plumbing::windows::CallError;

struct FakeCommands {
    rows: Vec<Command>,
    /// Each run: the id and the arguments it was given.
    runs: RefCell<Vec<(String, Value)>>,
    usable: bool,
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
}

fn menu(id: &str, window: bool) -> Command {
    Command {
        id: id.into(),
        window,
        kind: String::new(),
        args: Vec::new(),
    }
}

fn open_id(id: &str, kind: &str, args: &[&str]) -> Command {
    Command {
        id: id.into(),
        window: false,
        kind: kind.into(),
        args: args.iter().map(|a| (*a).to_owned()).collect(),
    }
}

fn commands(usable: bool) -> FakeCommands {
    FakeCommands {
        rows: vec![
            menu("tools.options", true),
            menu("file.save", false),
            open_id("page.keyboard", "page", &[]),
            open_id("page.deviceBindings", "page", &["device"]),
            open_id("editor.bindingAction", "editor", &["device", "binding"]),
        ],
        runs: RefCell::new(Vec::new()),
        usable,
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
        json!({"id": "editor.bindingAction", "args": {"device": "Stick", "binding": "Button 1"}}),
    )
    .unwrap();
    assert_eq!(
        done.result,
        json!({"opened": "editor.bindingAction", "kind": "editor"})
    );
    assert_eq!(
        c.runs.borrow()[0].1,
        json!({"device": "Stick", "binding": "Button 1"})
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
            "No window, page or editor called 'nope'. Menu windows: tools.options. Pages and \
             editors: page.keyboard, page.deviceBindings (device), editor.bindingAction \
             (device, binding)."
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
