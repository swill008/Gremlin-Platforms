// SPDX-License-Identifier: GPL-3.0-only

//! The shell over a real Qt application on Qt's off-screen platform. Nothing reaches this
//! PC's screen, tray, clipboard or logs folder: the platform is set inside Qt and asserted
//! first, and qt.log goes to a temporary folder. One test, because a process has one
//! application and Qt's calls stay on the thread that made it.

use std::sync::Arc;

use gremlin_core::clock::{Clock, SystemClock};

use super::super::qt_log::{MARKER, NAME};
use super::super::quit::{release_steps, QtRelease};
use super::super::startup::IDENTITY;
use super::*;

#[test]
fn qt_log_gets_the_marker_through_qt_and_the_application_goes_at_the_end() {
    let mut app = QtApplication::create(
        &["gremlin_platforms.exe".to_owned()],
        true,
        Some("offscreen"),
    )
    .expect("the application");
    assert_eq!(
        app.platform_name(),
        "offscreen",
        "refusing to go on elsewhere"
    );
    assert!(QtApplication::create(&[], false, None).is_none());
    // The pre-read of the display scaling went into Qt's own environment.
    assert_eq!(
        std::env::var("QT_ENABLE_HIGHDPI_SCALING").ok().as_deref(),
        Some("0")
    );

    let folder = std::env::temp_dir().join(format!("gremlin_qtapp_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    install_qt_log(&folder, Arc::clone(&clock)).unwrap();
    app_ffi_message("a QML warning");
    uninstall_qt_log();
    let text = std::fs::read_to_string(folder.join(NAME)).unwrap();
    let lines: Vec<&str> = text.lines().collect();
    assert_eq!(lines.len(), 2, "{text}");
    assert!(lines[0].ends_with(&format!(" {MARKER}")) && lines[0].len() == 20 + MARKER.len());
    assert!(lines[1].ends_with(" a QML warning"));

    assert!(app
        .setup(&IDENTITY, "0.0.0", Path::new(""), Path::new(""), 15)
        .is_ok());
    assert!(app
        .setup(
            &IDENTITY,
            "0.0.0",
            Path::new(""),
            Path::new("C:/no/such.ttf"),
            15
        )
        .is_err());
    // The tear-down in the shell's order, with no window and no engine.
    release_steps(&mut app as &mut dyn QtRelease);
    assert_eq!(app_shim::app_platform_name(), "");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A Qt message from outside the shell: `qInfo` through the installed handler.
fn app_ffi_message(text: &str) {
    app_shim::qt_info(text);
}
