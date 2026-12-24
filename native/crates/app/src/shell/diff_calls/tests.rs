// SPDX-License-Identifier: GPL-3.0-only

//! `profile.diff` and `history.diff` over fake sources. Every test fails on the old code: the
//! calls did not exist (`unknown_call`), and `profile_diff` did not exist.

use gremlin_core::clock::{Clock, SystemClock};

use super::*;

fn profile(button: &str) -> String {
    profile_placed(button, "")
}

/// A start joined to one box; `place` is the box's `<place>` ("" for none).
fn profile_placed(button: &str, place: &str) -> String {
    format!(
        "<profile version=\"17\"><inputs><input><device-id>stick</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>20</input-id>\
         <binding id=\"s1\"><behavior>button</behavior><connect id=\"c1\" to=\"a1\"/></binding>\
         </input></inputs><settings/><library>\
         <action id=\"a1\" type=\"map-to-keyboard\"><button>{button}</button>{place}</action>\
         </library><modes><mode>Default</mode></modes></profile>"
    )
}

const FIELD: &str = "modes.Default.bindings[stick/button/20].configs[0].boxes[0].button";

/// The open profile, and History's entries: each entry's title is its "after" text.
struct Fake {
    open: Option<String>,
    entries: Vec<(String, Option<String>)>,
}

impl DiffSources for Fake {
    fn open_text(&self) -> Option<String> {
        self.open.clone()
    }
    fn entries(&self) -> Vec<Entry> {
        self.entries
            .iter()
            .map(|(id, _)| {
                let mut entry = Entry::new();
                entry.insert("id".into(), json!(id));
                entry
            })
            .collect()
    }
    fn profile_text(&self, entry: &Entry, which: &str) -> Option<String> {
        assert_eq!(which, "after");
        let id = entry["id"].as_str().unwrap();
        self.entries.iter().find(|(x, _)| x == id)?.1.clone()
    }
}

/// Files by name: "one.xml" and "two.xml" exist; anything else is missing.
fn files(path: &str) -> Result<String, CallError> {
    match path {
        "one.xml" => Ok(profile("1")),
        "two.xml" => Ok(profile("2")),
        "notes.txt" => Ok("<settings/>".to_owned()),
        _ => Err(CallError::new("missing", Code::NotFound)),
    }
}

fn rig(fake: Fake) -> Arc<ControlApi> {
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    register_with(
        &api,
        Env {
            sources: Arc::new(fake),
            read_file: files,
        },
    );
    api
}

fn plain() -> Fake {
    Fake {
        open: Some(profile("1")),
        entries: vec![
            ("new".into(), Some(profile("2"))),
            ("old".into(), Some(profile("1"))),
            ("settings".into(), None),
        ],
    }
}

fn code(answer: &Value) -> &str {
    assert_eq!(answer["ok"], json!(false), "{answer}");
    answer["code"].as_str().unwrap()
}

fn result(answer: &Value) -> &Value {
    assert_eq!(answer["ok"], json!(true), "{answer}");
    &answer["result"]
}

#[test]
fn the_compare_calls_are_registered_and_only_read() {
    let blank = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    let api = rig(plain());
    for name in ["profile.diff", "history.diff"] {
        assert_eq!(code(&blank.dispatch(name, None)), "unknown_call", "{name}");
        assert!(api.has_call(name), "{name}");
        assert!(api.is_read(name), "{name} only reads");
    }
}

#[test]
fn two_files_differing_in_one_box_answer_that_one_field() {
    let api = rig(plain());
    let answer = api.dispatch(
        "profile.diff",
        Some(&json!({"a": "one.xml", "b": "two.xml"})),
    );
    let r = result(&answer);
    assert_eq!(r["a"], json!("one.xml"));
    assert_eq!(r["b"], json!("two.xml"));
    assert_eq!(
        r["differences"],
        json!([{"path": FIELD, "a": "1", "b": "2"}])
    );
    assert!(r["same"].as_u64().unwrap() > 0);
}

#[test]
fn the_open_profile_is_compared_with_a_file() {
    let api = rig(plain());
    let answer = api.dispatch("profile.diff", Some(&json!({"a": "open", "b": "two.xml"})));
    assert_eq!(result(&answer)["differences"][0]["a"], json!("1"));
    let same = api.dispatch("profile.diff", Some(&json!({"a": "open", "b": "one.xml"})));
    assert_eq!(result(&same)["differences"], json!([]));
}

#[test]
fn nothing_open_is_not_ready_and_a_missing_file_is_not_found() {
    let api = rig(Fake {
        open: None,
        ..plain()
    });
    let none = api.dispatch("profile.diff", Some(&json!({"a": "open", "b": "one.xml"})));
    assert_eq!(code(&none), "not_ready");
    let missing = api.dispatch(
        "profile.diff",
        Some(&json!({"a": "one.xml", "b": "gone.xml"})),
    );
    assert_eq!(code(&missing), "not_found");
}

#[test]
fn a_file_that_is_not_a_profile_is_bad_args() {
    let api = rig(plain());
    let answer = api.dispatch(
        "profile.diff",
        Some(&json!({"a": "one.xml", "b": "notes.txt"})),
    );
    assert_eq!(code(&answer), "bad_args");
}

#[test]
fn two_history_entries_are_compared_through_history() {
    let api = rig(plain());
    let answer = api.dispatch("history.diff", Some(&json!({"a": 2, "b": 1})));
    let r = result(&answer);
    assert_eq!((r["a"].clone(), r["b"].clone()), (json!(2), json!(1)));
    assert_eq!(
        r["differences"],
        json!([{"path": FIELD, "a": "1", "b": "2"}])
    );
}

#[test]
fn an_unknown_history_entry_is_not_found() {
    let api = rig(plain());
    for (a, b) in [(1, 9), (9, 1), (1, 3)] {
        let answer = api.dispatch("history.diff", Some(&json!({"a": a, "b": b})));
        assert_eq!(code(&answer), "not_found", "{a} {b}");
    }
    let zero = api.dispatch("history.diff", Some(&json!({"a": 0, "b": 1})));
    assert_eq!(code(&zero), "bad_args");
}

#[test]
fn the_file_reader_refuses_a_missing_path() {
    let missing = read_profile_file("Z:/no/such/dir/profile.xml").unwrap_err();
    assert_eq!(missing.code, Code::NotFound);
}

/// 08 S146, 13 S150: a box that only moved is no difference, in a file and in History. Fails on
/// the old code, which compared `place` as an attribute.
#[test]
fn a_moved_box_is_no_difference_in_either_call() {
    let moved = profile_placed("1", "<place x=\"300\" y=\"80\"/>");
    let api = rig(Fake {
        open: Some(moved.clone()),
        entries: vec![
            ("new".into(), Some(moved)),
            ("old".into(), Some(profile("1"))),
            ("settings".into(), None),
        ],
    });
    let answer = api.dispatch("profile.diff", Some(&json!({"a": "open", "b": "one.xml"})));
    assert_eq!(result(&answer)["differences"], json!([]));
    let answer = api.dispatch("history.diff", Some(&json!({"a": 2, "b": 1})));
    assert_eq!(result(&answer)["differences"], json!([]));
}
