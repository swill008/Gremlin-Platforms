// SPDX-License-Identifier: GPL-3.0-only

//! The endpoint file's error texts against the old program's: the JSON parse error
//! (`tests/fixtures/json_errors.json`, saved answers, kept by hand from `json.loads`), the
//! UTF-8 problem and the plain reason of an unreadable file (question 22 a), all through the real
//! `client::connect` path.

#![allow(clippy::unwrap_used, reason = "test code")]

use gremlin_core::pyjson;
use gremlin_ctl::client;
use serde_json::Value;

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-ctl-rs-{tag}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn unreadable(path: &std::path::Path) -> String {
    let e = client::connect(1.0, Some(path)).err().unwrap();
    assert_eq!(e.code(), "control_off");
    let t = e.text();
    // "(endpoint file unreadable: <reason> (<path>)). ..." for a file the OS refuses;
    // "(endpoint file unreadable: <reason>). ..." for a file that reads but isn't JSON.
    let marker = "(endpoint file unreadable: ";
    let from = t.find(marker).unwrap() + marker.len();
    let to = t.rfind("). ").unwrap();
    t[from..to].to_string()
}

#[test]
fn the_json_error_text_is_pythons_for_every_made_case() {
    let path = format!(
        "{}/tests/fixtures/json_errors.json",
        env!("CARGO_MANIFEST_DIR")
    );
    let cases: Vec<(String, Option<String>)> =
        serde_json::from_str::<Value>(&std::fs::read_to_string(path).unwrap())
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .map(|c| {
                (
                    c[0].as_str().unwrap().to_string(),
                    c[1].as_str().map(str::to_string),
                )
            })
            .collect();
    assert!(cases.len() > 3000);
    let mut wrong = Vec::new();
    for (text, want) in &cases {
        let got = pyjson::json_error_text(text);
        if &got != want {
            wrong.push(format!("{text:?}: want {want:?}, got {got:?}"));
        }
    }
    assert!(
        wrong.is_empty(),
        "{} differ, first: {:#?}",
        wrong.len(),
        &wrong[..wrong.len().min(8)]
    );
}

#[test]
fn a_bad_endpoint_file_shows_pythons_json_error() {
    let dir = temp_dir("jsonerr");
    let path = dir.join("endpoint.json");
    std::fs::write(&path, "not json").unwrap();
    assert_eq!(
        unreadable(&path),
        "Expecting value: line 1 column 1 (char 0)"
    );
    std::fs::write(&path, "{\"a\": 1,\n \"b\" 2}").unwrap();
    assert_eq!(
        unreadable(&path),
        "Expecting ':' delimiter: line 2 column 6 (char 14)"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn bytes_that_are_not_utf8_show_plain_words() {
    let dir = temp_dir("utf8err");
    let path = dir.join("endpoint.json");
    for bytes in [&b"{\"a\": \"\xff\"}"[..], &b"ab\xe2\x82"[..]] {
        std::fs::write(&path, bytes).unwrap();
        let text = unreadable(&path);
        assert_eq!(text, "the file isn't valid UTF-8 text");
        assert!(!text.contains("codec"));
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_endpoint_path_that_is_a_folder_shows_a_plain_reason() {
    let dir = temp_dir("oserr");
    let text = unreadable(&dir);
    // "<plain reason> (<path>)": the path is named once, after the reason.
    let named = format!(" ({})", dir.display());
    let reason = text
        .strip_suffix(&named)
        .unwrap_or_else(|| panic!("{text}"));
    assert!(!reason.is_empty());
    for bad in ["Errno", "WinError", "os error", "Permission denied", "\\"] {
        assert!(!reason.contains(bad), "{text}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
