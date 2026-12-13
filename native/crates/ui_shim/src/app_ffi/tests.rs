// SPDX-License-Identifier: GPL-3.0-only

//! The Qt application over Qt's off-screen platform: no window, tray, dialog or clipboard
//! of this PC is touched. One test does it all, because a process has one application and
//! every call must come from the thread that made it. The platform is set INSIDE Qt (the
//! shim's `qputenv`) and asserted before anything else happens (a Rust `set_var` does not
//! reach Qt's C library on Windows; incident 2026-12-12).

use std::sync::{Arc, Mutex};

use super::app_shim::*;
use super::test_app::{on_qt_thread, remove_app};
use super::{install_message_handler, remove_message_handler};

#[test]
fn the_application_runs_off_screen_and_tears_down_in_order() {
    on_qt_thread(run);
}

fn run() {
    // Another Qt test may have made the shared application: start from none.
    remove_app();
    let args = vec!["gremlin_platforms.exe".to_owned()];
    let app = app_create(&args, false, "offscreen");
    assert_ne!(app, 0, "the application was made");
    // Refuse to go on anywhere but off-screen: nothing below may reach this PC's screen.
    assert_eq!(app_platform_name(), "offscreen");
    // One application per process.
    assert_eq!(app_create(&args, false, "offscreen"), 0);

    // Qt's messages reach the closure formatted as Qt writes them, from the first one.
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&seen);
    install_message_handler(Box::new(move |line| {
        sink.lock().unwrap().push(line.to_owned())
    }));
    qt_info("qt.log: capturing Qt messages");
    qt_info("second line");
    remove_message_handler();
    qt_info("after the handler is gone");
    assert_eq!(
        *seen.lock().unwrap(),
        ["qt.log: capturing Qt messages", "second line"]
    );

    // The names, font and icon (the icon font file is skipped, as with no file).
    let failed = app_setup(
        "joystick.gremlin.test",
        "",
        "Gremlin-Platforms R2 0.0.0",
        "H2IK",
        "https://whitemagic.github.io/JoystickGremlin/",
        "Gremlin-Platforms R2",
        "Segoe UI",
        15,
        "",
    );
    assert_eq!(failed, "");
    // A font file that is not there is reported, and the rest was set.
    let missing = app_setup(
        "joystick.gremlin.test",
        "",
        "Gremlin-Platforms R2 0.0.0",
        "H2IK",
        "https://whitemagic.github.io/JoystickGremlin/",
        "Gremlin-Platforms R2",
        "Segoe UI",
        15,
        "C:/no/such/font.ttf",
    );
    assert_eq!(missing, "Failed to load BootstrapIcons");

    // A quit asked for before the loop runs ends it at once.
    app_quit_later();
    assert_eq!(app_exec(), 0);

    // The tear-down calls work with no window left, and the application goes.
    app_hide_and_destroy_windows();
    assert!(!object_delete_later(0));
    app_send_deferred_deletes();
    app_delete();
    assert_eq!(app_platform_name(), "");
}

/// OSC Server's Copy buttons put text on the clipboard. The off-screen platform's clipboard
/// lives in this process; the platform is asserted before anything is set, so this PC's real
/// clipboard is never touched (incident 2026-12-12).
#[test]
fn the_clipboard_text_is_set_only_after_asserting_the_offscreen_platform() {
    super::test_app::with_app(|| {
        assert_eq!(
            app_platform_name(),
            "offscreen",
            "refusing to touch a real clipboard"
        );
        assert!(app_clipboard_set_text("127.0.0.1:9000 (wire6 test)"));
        let mut read = String::new();
        assert!(crate::window_tools_ffi::clipboard_text(&mut read));
        assert_eq!(read, "127.0.0.1:9000 (wire6 test)");
    });
}
