// SPDX-License-Identifier: GPL-3.0-only

//! The title bars on the off-screen application (the platform is set inside Qt and asserted
//! first; nothing is written to a real title bar, `native` is off): bars made with
//! `app == 0` watch the running application, a window shown gets "program - its title", and
//! a title change updates the bar. One test, run in its own process: Qt allows one
//! application per process and every call from the thread that made it.

use gremlin_ui_shim::app_ffi::app_shim;

use super::{last, new};

const QML: &str = r#"
import QtQuick

Window {
    title: "Device Library"
    visible: true
    Component.onCompleted: title = "Options"
}
"#;

const NAME: &str = "title_bars::tests::a_shown_window_gets_the_program_first";
const CHILD: &str = "GREMLIN_TITLE_BARS_CHILD";

/// Runs this test alone in a child copy of the test program: the wait is bounded (2 min); a
/// child still running then is stopped.
fn in_own_process() {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut child = Command::new(exe)
        .args(["--exact", NAME, "--test-threads=1", "--nocapture"])
        .env(CHILD, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = child.try_wait().expect("the child test") {
            break status;
        }
        if clock.monotonic() > deadline {
            let _ = child.kill();
            panic!("the child test ran over 2 minutes");
        }
        clock.sleep(Duration::from_millis(50));
    };
    let out = child.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

#[test]
fn a_shown_window_gets_the_program_first() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt (`app_create`) and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_title_bars_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    // `app == 0`: the running application; not native, so only kept.
    let bars = new(0, "Gremlin-Platforms R2 9.9", false, true);
    assert_ne!(bars, 0);
    assert_eq!(last(bars), "", "nothing written before a window shows");

    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0);
    let dir = std::env::temp_dir().join(format!("gp-title-bars-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Titled.qml");
    std::fs::write(&file, QML).unwrap();
    let mut errors = String::new();
    let roots = app_shim::engine_load(engine, &file.to_string_lossy(), &mut errors);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(roots, 1, "{errors}");

    assert_eq!(last(bars), "Gremlin-Platforms R2 9.9 - Options");
}
