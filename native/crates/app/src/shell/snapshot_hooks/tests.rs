// SPDX-License-Identifier: GPL-3.0-only

//! `test.snapshot` / `test.restore` with the program side's hooks (13 S82), over a fake main
//! window: the open profile comes back and the tool windows are closed.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::Mutex;

use gremlin_core::control::CallError;
use gremlin_core::sync::lock;
use serde_json::json;

use super::*;
use crate::program_screens::tests::world;

/// A window with a profile path; a load takes when the file exists.
#[derive(Default)]
struct FakeWindow {
    path: Mutex<String>,
    asked: Mutex<Vec<String>>,
}

impl Window for FakeWindow {
    fn call(&self, name: &str, args: &Value) -> Result<Value, CallError> {
        lock(&self.asked).push(name.to_owned());
        Ok(match name {
            "profile_path" => json!(lock(&self.path).clone()),
            "load_profile" => {
                *lock(&self.path) = args[0].as_str().unwrap().to_owned();
                Value::Null
            }
            "new_profile" => {
                lock(&self.path).clear();
                Value::Null
            }
            other => panic!("unexpected call {other}"),
        })
    }
}

/// The main thread of the test: the job runs where it is asked.
struct Inline;

impl OnMain for Inline {
    fn run(&self, job: Box<dyn FnOnce() -> Result<Value, String> + Send>) -> Result<Value, String> {
        job()
    }
}

fn rig(
    tag: &str,
) -> (
    crate::program_screens::tests::World,
    Arc<FakeWindow>,
    Arc<Engine>,
    Arc<Mutex<u32>>,
) {
    let w = world(tag);
    // Snapshots work only in a home the harness marked (audit M1/Q4): the marker sits in the
    // folder above the program folder.
    std::fs::write(
        w.dir
            .parent()
            .unwrap()
            .join(crate::test_mode::snapshots::TEST_HOME_MARKER),
        b"",
    )
    .unwrap();
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let window = Arc::new(FakeWindow::default());
    let closes = Arc::new(Mutex::new(0_u32));
    let counted = Arc::clone(&closes);
    add_over(
        &engine,
        Arc::clone(&window) as Arc<dyn Window>,
        Arc::new(move || {
            *lock(&counted) += 1;
            Ok(vec!["Options".to_owned()])
        }),
        Arc::new(Inline),
    );
    (w, window, engine, closes)
}

fn call(engine: &Arc<Engine>, name: &str, snapshot: &str) -> Value {
    let api = crate::test_mode::control_api(engine, "test");
    let answer = api.dispatch(name, Some(&json!({"name": snapshot})));
    answer["result"].clone()
}

#[test]
fn restore_opens_the_snapshots_profile_again_and_closes_the_windows() {
    let (w, window, engine, closes) = rig("snap-profile");
    let saved = w.dir.join("Saved.xml");
    std::fs::write(&saved, "<profile/>").unwrap();
    *lock(&window.path) = saved.to_string_lossy().into_owned();
    let kept = call(&engine, "test.snapshot", "a");
    assert_eq!(kept["snapshot"], json!("a"), "{kept}");
    // Another profile is open when the restore comes.
    *lock(&window.path) = "C:\\elsewhere\\Other.xml".to_owned();
    let done = call(&engine, "test.restore", "a");
    assert_eq!(done["restored"], json!("a"), "{done}");
    assert_eq!(
        *lock(&window.path),
        saved.to_string_lossy(),
        "the snapshot's profile is open again"
    );
    assert_eq!(*lock(&closes), 1);
    assert_eq!(done["windows_closed"], json!(["Options"]), "{done}");
    let put_back = done["put_back"].to_string();
    assert!(
        put_back.contains("profile") && put_back.contains("windows"),
        "{done}"
    );
    let not_put_back = done["not_put_back"].to_string();
    assert!(
        !not_put_back.contains("\"profile\"") && !not_put_back.contains("\"windows\""),
        "{done}"
    );
    w.finish();
}

#[test]
fn a_snapshot_without_a_saved_profile_restores_a_new_empty_one() {
    let (w, window, engine, _closes) = rig("snap-new");
    let _ = call(&engine, "test.snapshot", "b");
    *lock(&window.path) = "C:\\elsewhere\\Other.xml".to_owned();
    let done = call(&engine, "test.restore", "b");
    assert_eq!(done["restored"], json!("b"), "{done}");
    assert!(lock(&window.path).is_empty());
    assert!(lock(&window.asked).contains(&"new_profile".to_owned()));
    w.finish();
}
