// SPDX-License-Identifier: GPL-3.0-only

//! The safe list: its order, what it leaves out, and the arguments as they are written.

use super::*;
use serde_json::json;

// Fails on the old code: there was no safe list (13 S138, setting 10 a); binary search needs
// it sorted, and a name twice would hide the second entry.
#[test]
fn the_list_is_sorted_with_each_call_once_and_its_arguments_sorted() {
    for pair in SAFE.windows(2) {
        assert!(pair[0].0 < pair[1].0, "{} then {}", pair[0].0, pair[1].0);
    }
    for (call, args) in SAFE {
        assert!(
            !args.is_empty(),
            "{call}: a call with no arguments needs no entry"
        );
        for pair in args.windows(2) {
            assert!(pair[0] < pair[1], "{call}: {} then {}", pair[0], pair[1]);
        }
        assert!(values_shown(call), "{call}");
    }
}

// Fails on the old code: no safe list. The spec's own examples of calls that can hold the
// user's text, paths or names are never on it, nor are the other calls of that kind.
#[test]
fn calls_that_can_hold_text_paths_or_names_are_not_on_the_list() {
    for call in [
        "window.type",
        "profile.load",
        "support.bundle",
        "option.set",
        "log.mark",
        "log.since",
        "trace.read",
        "trace.set",
        "help.search",
        "search.query",
        "facts.keep",
        "modes.rename",
        "session.replay",
        "profile.diff",
        "osc.send",
        "api.batch",
        "wait.until",
        "window.click",
        "device.export",
        "test.clipboard",
    ] {
        assert!(!values_shown(call), "{call} is on the safe list");
    }
}

// Fails on the old code (13 S138, setting 32 a): the values of every call were written.
#[test]
fn shown_args_keep_names_and_only_the_safe_values() {
    assert_eq!(
        shown_args(
            "window.type",
            &json!({"window": "Main", "text": "my secret"})
        ),
        json!({"window": null, "text": null})
    );
    assert_eq!(
        shown_args("window.open", &json!({"id": "tools.options", "wait": true})),
        json!({"id": "tools.options", "wait": true})
    );
    // An argument the list doesn't name for the call is written by name only.
    assert_eq!(
        shown_args(
            "window.open",
            &json!({"id": "tools.options", "zz": "typed"})
        ),
        json!({"id": "tools.options", "zz": null})
    );
    assert_eq!(shown_args("state", &json!({})), json!({}));
    // Arguments that aren't an object (a bad request) are not written at all.
    assert_eq!(shown_args("window.open", &json!("typed")), Value::Null);
    assert_eq!(shown_args("window.type", &json!(["a"])), Value::Null);
}

// Fails on the old code (FIX-LIST 7, L-4): `tray.set`'s `confirm` was written as null, though
// the program read it (without it the call is refused outside test mode).
#[test]
fn a_calls_confirm_flag_is_written_with_its_value() {
    assert_eq!(
        shown_args("tray.set", &json!({"state": "out", "confirm": true})),
        json!({"state": "out", "confirm": true})
    );
}
