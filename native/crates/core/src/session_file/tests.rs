// SPDX-License-Identifier: GPL-3.0-only

//! 13 S148: the session file's lines, names and the expectation compare. Each test fails on
//! the old code: `session_file` did not exist (none of these compile there).

use super::*;

use std::time::{Duration, UNIX_EPOCH};

/// Every kind of line goes to one JSON object with `kind` first and comes back the same; the
/// API row's line (13 S138) is a call line.
#[test]
fn every_entry_kind_round_trips_through_one_line() {
    let entries = [
        Entry::Header {
            format: FORMAT.into(),
            started: "2026-12-22T15:30:00Z".into(),
            program_version: "2.0.7".into(),
            test_mode: true,
            note: NOTE.into(),
        },
        Entry::Input {
            t_ms: 12,
            device: "{4D1E55B2-F16F-11CF-88CB-001111000030}".into(),
            control: "button 3".into(),
            value: 1.0,
        },
        Entry::Call {
            t_ms: 1234,
            caller: "gremlin-ctl".into(),
            call: "run.start".into(),
            args: json!({}),
            ms: 41.2,
            result: "ok".into(),
        },
        Entry::Window {
            t_ms: 2000,
            call: "window.open".into(),
            args: json!({"id": "tools.options"}),
        },
    ];
    for entry in &entries {
        let line = to_line(entry);
        assert!(!line.contains('\n'), "{line}");
        assert!(line.starts_with("{\"kind\":"), "kind first: {line}");
        assert_eq!(parse_line(&line).as_ref(), Ok(entry), "{line}");
    }
    assert_eq!(
        to_line(&entries[2]),
        r#"{"kind":"call","t_ms":1234,"caller":"gremlin-ctl","call":"run.start","args":{},"ms":41.2,"result":"ok"}"#
    );
}

/// A line that is not JSON, has an unknown kind or misses a field is refused with a reason.
#[test]
fn a_bad_line_is_refused_with_its_reason() {
    assert!(parse_line("not json").unwrap_err().contains("not JSON"));
    assert!(parse_line("[1]").unwrap_err().contains("object"));
    assert!(parse_line(r#"{"kind":"dance"}"#)
        .unwrap_err()
        .contains("unknown kind"));
    let missing = parse_line(r#"{"kind":"input","t_ms":1,"device":"d","value":1}"#);
    assert!(missing.unwrap_err().contains("control"));
}

/// The header says that the file holds what was pressed (13 S148: the first line).
#[test]
fn the_note_says_what_the_file_holds() {
    assert!(NOTE.contains("what was pressed"));
    assert_eq!(MAX_MINUTES, 30);
    assert_eq!(KEPT, 5);
}

/// A recording's file name holds its start time and is recognised by the keep limit; other
/// files in the diagnostics folder are not.
#[test]
fn file_names_are_session_stamp_jsonl() {
    let name = file_name(UNIX_EPOCH + Duration::from_secs(1_766_417_400));
    assert!(is_session_file(&name), "{name}");
    assert!(
        name.starts_with("session-") && name.ends_with(".jsonl"),
        "{name}"
    );
    assert_eq!(name.len(), "session-20261222-153000.jsonl".len(), "{name}");
    assert!(!is_session_file("Gremlin-diagnostics-20261222.zip"));
    assert!(!is_session_file("session-notes.jsonl"));
    assert!(!is_session_file("session-20261222-153000.jsonl.bak"));
    assert_eq!(
        iso(UNIX_EPOCH + Duration::from_secs(1_766_417_400)),
        "2025-12-22T15:30:00Z"
    );
}

/// `"button 3"` reads back as its kind and number; other text does not.
#[test]
fn controls_read_back_as_kind_and_number() {
    assert_eq!(control_text("hat", 1), "hat 1");
    assert_eq!(parse_control("button 3"), Some(("button", 3)));
    assert_eq!(parse_control("key 30"), Some(("key", 30)));
    assert_eq!(parse_control("slider 1"), None);
    assert_eq!(parse_control("button"), None);
    assert_eq!(parse_control("button x"), None);
}

fn out(t_ms: u64, output: &str, value: Value) -> Output {
    Output {
        t_ms,
        output: output.into(),
        value,
    }
}

/// The same outputs have no difference; a changed value answers that one, with its time and
/// both values; one list longer answers the first extra output against null.
#[test]
fn first_difference_names_the_first_changed_output() {
    let got = vec![
        out(10, "vjoy 1", json!({"button": 1, "on": true})),
        out(40, "vjoy 1", json!({"button": 1, "on": false})),
    ];
    assert_eq!(first_difference(&got, &got), None);
    let mut expected = got.clone();
    expected[1].value = json!({"button": 2, "on": false});
    assert_eq!(
        first_difference(&expected, &got),
        Some(json!({
            "t_ms": 40,
            "output": "vjoy 1",
            "expected": {"button": 2, "on": false},
            "got": {"button": 1, "on": false},
        }))
    );
    let short = &got[..1];
    assert_eq!(
        first_difference(short, &got),
        Some(json!({
            "t_ms": 40,
            "output": "vjoy 1",
            "expected": null,
            "got": {"button": 1, "on": false},
        }))
    );
    for output in &got {
        assert_eq!(parse_output_line(&output_line(output)).as_ref(), Ok(output));
    }
}
