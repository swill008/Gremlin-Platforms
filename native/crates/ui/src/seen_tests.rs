// SPDX-License-Identifier: GPL-3.0-only

//! 01 S207 (D-GG8-SEEN): live values go only to a window that can be seen. The window test
//! runs in a child copy of the test program (one application per process); on the code before
//! it every value went to the model, shown or not.

use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

use gremlin_ui_shim::app_ffi::app_shim;

const CHILD: &str = "GREMLIN_SEEN_TEST_CHILD";
const NAME: &str = "seen_tests::live_values_stop_for_a_hidden_window_and_come_back_with_it";

#[test]
fn live_values_stop_for_a_hidden_window_and_come_back_with_it() {
    if std::env::var_os(CHILD).is_none() {
        let exe = std::env::current_exe().expect("the test program");
        let mut child = Command::new(exe)
            .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
            .env(CHILD, "1")
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the child test starts");
        let clock = gremlin_core::clock::program();
        let deadline = clock.monotonic() + Duration::from_secs(60);
        while child.try_wait().expect("the child test").is_none() {
            if clock.monotonic() > deadline {
                let _ = child.kill();
                panic!("the child test ran over a minute");
            }
            clock.sleep(Duration::from_millis(50));
        }
        let out = child.wait_with_output().expect("the child's output");
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
        assert!(out.status.success() && text.contains("1 passed"), "{text}");
        return;
    }
    let args = vec!["gremlin_ui_seen_test.exe".to_owned()];
    assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    assert_eq!(crate::input_viewer_model::sight_check(), "");
}

/// Who follows the input module feed, and what stops it while nobody can see it. A new
/// follower fails here until it says so.
const FOLLOWERS: [(&str, usize, &str); 6] = [
    (
        "modules_feed.rs",
        1,
        "Home: module_model::home_joy holds it",
    ),
    (
        "program_screens.rs",
        2,
        "Device Bindings, vJoy Viewer and the output views: the sight in input_viewer.cpp",
    ),
    (
        "shell/program/screens.rs",
        1,
        "the Xbox page: the sight in xbox_live.cpp",
    ),
    (
        "sensitivity_wiring.rs",
        1,
        "nothing is sent without an open Sensitivity window",
    ),
    (
        "editor_worlds/curve_world.rs",
        1,
        "nothing is sent without an open axis editor",
    ),
    (
        "layout_pages/install.rs",
        1,
        "the Logical Device's own inputs only",
    ),
];

#[test]
fn every_follower_of_the_live_feed_says_what_stops_it() {
    fn count(dir: &Path, base: &Path, found: &mut Vec<(String, usize)>) {
        for entry in std::fs::read_dir(dir).expect("the app's sources").flatten() {
            let path = entry.path();
            if path.is_dir() {
                count(&path, base, found);
                continue;
            }
            let name = path.strip_prefix(base).expect("inside").to_string_lossy();
            let name = name.replace('\\', "/");
            if !name.ends_with(".rs") || name.contains("test") {
                continue;
            }
            let text = std::fs::read_to_string(&path).expect("a source file");
            let n = text.matches(".follow_module_events(").count();
            if n > 0 {
                found.push((name, n));
            }
        }
    }
    let base = Path::new(env!("CARGO_MANIFEST_DIR")).join("../app/src");
    let mut found = Vec::new();
    count(&base, &base, &mut found);
    found.sort();
    let mut want: Vec<(String, usize)> = FOLLOWERS
        .iter()
        .map(|(file, n, _)| ((*file).to_owned(), *n))
        .collect();
    want.sort();
    assert_eq!(
        found, want,
        "a follower isn't in FOLLOWERS with what stops it"
    );
}
