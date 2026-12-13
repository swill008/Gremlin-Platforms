// SPDX-License-Identifier: GPL-3.0-only

//! `state` and `profile.load` over a fake main window: the profile's fields come from the
//! window, an unsaved profile refuses a load (13 S20), a load that does not take says why.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::Mutex;

use gremlin_core::control::{CallError, Code};
use gremlin_core::sync::lock;

use super::*;
use crate::program_screens::tests::world;

/// A window with a profile path, a title, an unsaved flag and a load that may not take.
#[derive(Default)]
struct FakeWindow {
    path: Mutex<String>,
    unsaved: Mutex<bool>,
    takes: Mutex<bool>,
    problem: Mutex<String>,
    asked: Mutex<Vec<String>>,
}

impl Window for FakeWindow {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        lock(&self.asked).push(name.to_owned());
        Ok(match name {
            "profile_path" => json!(lock(&self.path).clone()),
            "window_title" => json!(Path::new(&*lock(&self.path))
                .file_name()
                .map_or("Untitled".to_owned(), |n| n.to_string_lossy().into_owned())),
            "contains_unsaved" => json!(*lock(&self.unsaved)),
            "load_profile" => {
                if *lock(&self.takes) {
                    *lock(&self.path) = args[0].as_str().unwrap().to_owned();
                }
                Value::Null
            }
            "state" => json!({"load_problem": lock(&self.problem).clone()}),
            other => panic!("unexpected call {other}"),
        })
    }
}

fn args(path: &str) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert("path".into(), json!(path));
    map
}

#[test]
fn the_profile_fields_of_state_come_from_the_window() {
    let w = world("ctl-state");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.path) = "C:\\profiles\\one.xml".to_owned();
    *lock(&window.unsaved) = true;
    let parts = Parts {
        engine,
        window: window.clone(),
    };
    let state = state(&parts);
    assert_eq!(state["profile"], "C:\\profiles\\one.xml");
    assert_eq!(state["profile_name"], "one.xml");
    assert_eq!(state["unsaved"], true);
    // The Run's fields are the engine's.
    assert_eq!(state["run"], "stopped");
    w.finish();
}

#[test]
fn an_unsaved_profile_refuses_a_load_and_nothing_loads() {
    let w = world("ctl-unsaved");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.unsaved) = true;
    let parts = Parts {
        engine,
        window: window.clone(),
    };
    let file = w.dir.join("other.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let error = profile_load(&parts, &args(&file.display().to_string())).unwrap_err();
    assert_eq!(error.code, Code::NotReady);
    assert!(error.text.contains("unsaved changes"));
    assert!(!lock(&window.asked).contains(&"load_profile".to_owned()));
    w.finish();
}

#[test]
fn a_load_that_does_not_take_says_why_and_which_profile_is_open() {
    let w = world("ctl-notake");
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    *lock(&window.path) = "C:\\profiles\\before.xml".to_owned();
    *lock(&window.problem) = "The file is damaged.".to_owned();
    let parts = Parts {
        engine,
        window: window.clone(),
    };
    let file = w.dir.join("bad.xml");
    std::fs::write(&file, "<profile/>").unwrap();
    let path = file.display().to_string();
    let error = profile_load(&parts, &args(&path)).unwrap_err();
    assert_eq!(error.code, Code::Failed);
    assert_eq!(
        error.text,
        format!("The profile '{path}' didn't open: The file is damaged; 'C:\\profiles\\before.xml' is still open.")
    );
    // The arguments are checked first: a relative path, a missing file.
    assert_eq!(
        profile_load(&parts, &args("rel.xml")).unwrap_err().code,
        Code::BadArgs
    );
    assert_eq!(
        profile_load(&parts, &args("C:\\nowhere\\x.xml"))
            .unwrap_err()
            .code,
        Code::NotFound
    );
    w.finish();
}

#[test]
fn paths_are_the_same_whatever_their_slashes_and_case() {
    assert!(same_path("C:/P/One.xml", "c:\\p\\one.xml"));
    assert!(!same_path("", ""));
    assert!(!same_path("C:/a.xml", "C:/b.xml"));
}
