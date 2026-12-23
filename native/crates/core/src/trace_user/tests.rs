// SPDX-License-Identifier: GPL-3.0-only

//! The User actions row: what each use writes, and when nothing is written.

use super::*;
use crate::clock::SystemClock;
use crate::trace::Line;
use std::sync::{Arc, Mutex};

/// Tests that use the program's own tracer run one at a time.
static GLOBAL_TRACER: Mutex<()> = Mutex::new(());

fn tracer(row_on: bool) -> Tracer {
    let t = Tracer::new(Arc::new(SystemClock), None);
    t.set_enabled(true);
    t.set_row(Row::UserActions, row_on);
    t
}

fn user_lines(t: &Tracer) -> Vec<Line> {
    t.lines()
        .into_iter()
        .filter(|l| l.point == "USER")
        .collect()
}

/// S227: a button pressed through its action writes one USER line with its action id.
#[test]
fn a_button_writes_one_user_line_with_its_action_id() {
    let t = tracer(true);
    used_on(
        &t,
        "Device Library",
        UserKind::Button,
        "library.delete",
        "Delete",
    );
    let lines = user_lines(&t);
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].control, "Device Library");
    assert_eq!(lines[0].detail, "button library.delete \"Delete\"");
    assert!(!lines[0].warning);
}

/// S227: a shortcut writes one USER line with its command id.
#[test]
fn a_shortcut_writes_its_command_id() {
    let t = tracer(true);
    used_on(&t, "Main", UserKind::Shortcut, "file.save", "Save Profile");
    let lines = user_lines(&t);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].control, "Main");
    assert!(
        lines[0].detail.starts_with("shortcut file.save"),
        "{}",
        lines[0].detail
    );
}

/// S227 (setting 3): typing writes "changed" and never the text.
#[test]
fn a_value_writes_changed_and_never_the_text() {
    let t = tracer(true);
    used_on(
        &t,
        "Options",
        UserKind::Value,
        "profileName",
        "my secret password",
    );
    let lines = user_lines(&t);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].control, "Options");
    assert_eq!(lines[0].detail, "value profileName changed");
    let all = format!("{:?}", t.lines());
    assert!(!all.contains("secret"), "{all}");
}

/// Off means off: the row cleared writes nothing, and neither does tracing being off.
#[test]
fn an_unticked_row_writes_nothing() {
    let t = tracer(false);
    used_on(&t, "Main", UserKind::Button, "home", "Home");
    assert!(user_lines(&t).is_empty());
    let off = tracer(true);
    off.set_enabled(false);
    used_on(&off, "Main", UserKind::Button, "home", "Home");
    off.set_enabled(true);
    assert!(user_lines(&off).is_empty());
}

/// A control API run of an action or command is not the user; the scope ends with its guard.
#[test]
fn an_api_run_is_not_a_user_action() {
    let _only = GLOBAL_TRACER.lock().unwrap_or_else(|e| e.into_inner());
    // `api_scope` reads the program's tracer, so this test selects the row there. A cleared
    // row opens no scope, so a later select is not blocked by it.
    global().set_row(Row::UserActions, false);
    assert!(!api_scope().counted);
    assert_eq!(API_DEPTH.with(Cell::get), 0);
    global().set_enabled(true);
    global().set_row(Row::UserActions, true);
    let before = user_lines(global()).len();
    {
        let _scope = api_scope();
        used("Main", UserKind::Button, "home", "Home");
    }
    assert_eq!(user_lines(global()).len(), before, "inside the scope");
    used("Main", UserKind::Button, "home", "Home");
    assert_eq!(user_lines(global()).len(), before + 1, "after the scope");
    global().set_row(Row::UserActions, false);
    global().set_enabled(false);
}

/// The kind names QML sends; an unknown one writes nothing.
#[test]
fn kind_names_round_trip_and_unknown_does_nothing() {
    let _only = GLOBAL_TRACER.lock().unwrap_or_else(|e| e.into_inner());
    for kind in UserKind::ALL {
        assert_eq!(UserKind::from_key(kind.key()), Some(kind));
    }
    assert_eq!(UserKind::from_key("menu-item"), Some(UserKind::MenuItem));
    assert_eq!(UserKind::from_key("click"), None);
    let before = user_lines(global()).len();
    used_by_key("Main", "click", "home", "Home");
    assert_eq!(user_lines(global()).len(), before);
}

/// A line stays one line of bounded length.
#[test]
fn shown_text_is_one_short_line() {
    let t = tracer(true);
    let long = format!("first\nsecond\t{}", "x".repeat(500));
    used_on(&t, "Main", UserKind::MenuItem, "tools.options", &long);
    let line = &user_lines(&t)[0];
    assert!(!line.detail.contains('\n') && !line.detail.contains('\t'));
    assert!(line.detail.chars().count() < 200, "{}", line.detail.len());
}
