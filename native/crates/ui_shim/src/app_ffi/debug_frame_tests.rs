// SPDX-License-Identifier: GPL-3.0-only

//! Red debug mode's frame on every program window (01 S110, S125, S147; the old program
//! `debug_mode._Installer` and `hidden_frames`), over Qt's off-screen platform: no window of
//! this PC is touched. The frame component is a stub (the real `DebugFrame.qml` needs the whole
//! program's QML modules); what is tested is the shim's part: the frame is added once to a
//! window made after the install, it carries `gremlinDebugFrame`, and a window grab hides it
//! and gives it back. The platform is asserted before any Qt work.

use super::app_shim::*;
use super::test_app::{remove_app, with_app};
use crate::window_tools_ffi::{grab_window, items_json, windows_json};

const FRAME_NAME: &str = "gremlinDebugFrame";

/// A frame that writes each opacity change into its window's title.
const FRAME_QML: &str = r#"
import QtQuick
import QtQuick.Window

Item {
    onOpacityChanged: if (Window.window) Window.window.title += " op" + opacity
}
"#;

/// A window that ends the event loop after 2.4 s: the install's scans (focus, the 1500 ms
/// timer) have run by then.
const WINDOW_QML: &str = r#"
import QtQuick
import QtQuick.Window

Window {
    width: 200; height: 100; visible: true
    title: "t"
    Timer { interval: 2400; running: true; onTriggered: Qt.quit() }
}
"#;

fn count_frames(node: &serde_json::Value) -> usize {
    let own = usize::from(node["objectName"].as_str() == Some(FRAME_NAME));
    own + node["children"]
        .as_array()
        .map_or(0, |kids| kids.iter().map(count_frames).sum())
}

fn title_of(window: usize) -> String {
    serde_json::from_str::<serde_json::Value>(&windows_json())
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["ptr"].as_str() == Some(window.to_string().as_str()))
        .map(|w| w["title"].as_str().unwrap_or_default().to_owned())
        .expect("the window is there")
}

/// Fails on the old code: `debug_frame_install` did not exist (no window got a frame in the
/// Rust program), and a screenshot grab left the frame in place (the title would stay "t").
#[test]
fn a_new_window_gets_one_frame_and_a_grab_hides_it() {
    with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let dir = std::env::temp_dir();
        let pid = std::process::id();
        let frame_file = dir.join(format!("gremlin-frame-{pid}.qml"));
        let window_file = dir.join(format!("gremlin-frame-window-{pid}.qml"));
        let png = dir.join(format!("gremlin-frame-{pid}.png"));
        std::fs::write(&frame_file, FRAME_QML).unwrap();
        std::fs::write(&window_file, WINDOW_QML).unwrap();

        assert!(debug_frame_install(&frame_file.to_string_lossy()));
        // Once per program.
        assert!(!debug_frame_install(&frame_file.to_string_lossy()));

        // The window comes after the install: the scan finds it.
        let engine = engine_create(&Vec::new(), "", &Vec::new());
        assert_ne!(engine, 0);
        let mut errors = String::new();
        assert_eq!(
            engine_load(engine, &window_file.to_string_lossy(), &mut errors),
            1,
            "{errors}"
        );
        let window = engine_root_window(engine);
        assert_ne!(window, 0);
        assert_eq!(app_exec(), 0);

        let tree =
            |w: usize| -> serde_json::Value { serde_json::from_str(&items_json(w)).unwrap() };
        assert_eq!(count_frames(&tree(window)), 1, "exactly one frame");
        assert_eq!(title_of(window), "t", "nothing hid it yet");

        // The screenshot's grab: the frame is hidden during it, restored after.
        let _ = grab_window(window, &png.to_string_lossy());
        assert_eq!(title_of(window), "t op0 op1");
        assert_eq!(count_frames(&tree(window)), 1, "shown again, still one");

        object_delete_later(engine);
        app_send_deferred_deletes();
        for file in [&frame_file, &window_file, &png] {
            let _ = std::fs::remove_file(file);
        }
        // The installer stays with the application: take it away for the other tests.
        remove_app();
    });
}
