// SPDX-License-Identifier: GPL-3.0-only

//! The control API's save over the Backend's own rules and a fake host (13 S20, S61; 04 S11):
//! `BackendSave` takes the profile's path from the host, writes with the window's `saveProfile`
//! (its file-is-there check and its `saveProblem` text) and tells Whole, Partial and Failed apart.
//! The app's tests drive the same call over the real profile; these pin the Backend side.

use super::*;
use crate::main_window::backend::api_save::{api_save, BackendSave};

const PATH: &str = "C:\\p\\a.xml";

/// The API's save of the host's open profile, with no box unfinished.
fn save(rules: &BackendRules, host: &mut Host, args: Value) -> Value {
    let none = || Ok(Vec::new());
    let mut steps = BackendSave {
        rules,
        host,
        unfinished: &none,
    };
    api_save(&mut steps, Some(&args)).unwrap()
}

fn host_at(path: Option<&str>) -> Host {
    let mut host = load_host(false, None);
    host.env["files"] = json!([PATH]);
    host.path = path.map(str::to_owned);
    host
}

/// A save that writes everything answers the path the host has and keeps the path.
/// Guard: the Backend's `BackendSave` had no test of its own.
#[test]
fn a_whole_save_answers_the_hosts_path() {
    let rules = BackendRules::new();
    let mut host = host_at(Some(PATH));
    let answer = save(&rules, &mut host, json!({}));
    assert_eq!(
        answer,
        json!({"profile": PATH, "saved": true, "left_out": []})
    );
    assert!(
        host.log.contains(&format!("to_xml:{PATH}")),
        "{:?}",
        host.log
    );
}

/// A profile with no file yet is not_ready and the host writes nothing.
#[test]
fn a_profile_with_no_path_is_not_ready_and_writes_nothing() {
    let rules = BackendRules::new();
    let mut host = host_at(None);
    let answer = save(&rules, &mut host, json!({}));
    assert_eq!(answer["code"], "not_ready", "{answer}");
    assert!(!host.log.iter().any(|l| l.starts_with("to_xml:")));
}

/// The profile was written but another file its Save writes was not: failed, and the text says
/// the profile was saved (once).
#[test]
fn a_partial_save_names_the_file_the_window_names() {
    let rules = BackendRules::new();
    let mut host = host_at(Some(PATH));
    host.env["to_xml"] = json!("incomplete");
    let answer = save(&rules, &mut host, json!({}));
    assert_eq!(answer["code"], "failed", "{answer}");
    let text = answer["error"].as_str().unwrap();
    assert!(text.starts_with("The profile was saved to a.xml"), "{text}");
    assert!(text.contains("Device Library; OSC.xml"), "{text}");
    assert_eq!(text.matches("The profile was saved").count(), 1, "{text}");
}

/// Nothing was written: failed with the window's plain reason.
#[test]
fn a_failed_write_answers_the_windows_reason() {
    let rules = BackendRules::new();
    let mut host = host_at(Some(PATH));
    host.env["to_xml"] = json!("error");
    let answer = save(&rules, &mut host, json!({}));
    assert_eq!(answer["code"], "failed", "{answer}");
    let text = answer["error"].as_str().unwrap();
    assert!(text.starts_with("The profile wasn't saved: "), "{text}");
    assert!(text.contains("Check the folder and try again"), "{text}");
}

/// The write said yes but the file is not there: failed, with the file-is-there text, once.
#[test]
fn a_file_missing_after_the_write_is_a_failed_save() {
    let rules = BackendRules::new();
    let mut host = host_at(Some(PATH));
    host.env["files"] = json!([]);
    let answer = save(&rules, &mut host, json!({}));
    assert_eq!(answer["code"], "failed", "{answer}");
    let text = answer["error"].as_str().unwrap();
    assert!(text.contains("isn't there after saving"), "{text}");
    assert_eq!(text.matches("wasn't saved").count(), 1, "{text}");
    assert!(host.log.iter().any(|l| l.starts_with("isfile:")));
}
