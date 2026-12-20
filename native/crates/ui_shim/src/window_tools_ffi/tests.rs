// SPDX-License-Identifier: GPL-3.0-only

//! The test mode's dialog watch (13 S48) on a real QML `FileDialog` over Qt's off-screen
//! platform: no dialog, window or file of this PC is touched. Off-screen there is no window
//! system dialog, so Qt shows its own QML dialog (a popup) and the `FileDialog` object itself
//! stays `visible: false`; the watch has to find that popup (found 2026-12-13: the Scripts
//! page's "Add Script" dialog stayed open 40 s). The platform is asserted before any Qt work.

use super::*;
use crate::app_ffi::app_shim::{
    app_exec, app_platform_name, app_send_deferred_deletes, engine_create, engine_load,
    engine_root_window, env_set, object_delete_later,
};
use crate::app_ffi::test_app::with_app;

/// A window that opens a file dialog (or a folder dialog) 0.3 s in and writes how it ended into
/// its own title; it quits 0.3 s after that, or after 8 s when nobody answers.
const QML: &str = r#"
import QtQuick
import QtQuick.Window
import QtQuick.Controls
import QtQuick.Dialogs
import QtQuick.Dialogs.quickimpl as Impl

ApplicationWindow {
    id: win
    width: 200; height: 100; visible: true
    title: "waiting"

    // As the program's FilePicker: an empty, hidden Item holds the dialogs.
    Item {
        width: 0; height: 0; visible: false
        FileDialog {
            id: file
            title: "Add Script"
            nameFilters: ["Script files (*.py)"]
            defaultSuffix: "py"
            acceptLabel: "Load"
            onAccepted: { win.title = "file accepted " + selectedFile; quit.start() }
            onRejected: { win.title = "file rejected"; quit.start() }
        }
        FolderDialog {
            id: folder
            title: "Pick a folder"
            onAccepted: { win.title = "folder accepted " + selectedFolder; quit.start() }
            onRejected: { win.title = "folder rejected"; quit.start() }
        }
    }
    // Qt's own QML file dialog on its own, as it is shown while its FileDialog says it is not.
    Impl.FileDialog {
        id: popup
        onAccepted: { win.title = "popup accepted " + selectedFile; quit.start() }
        onRejected: { win.title = "popup rejected"; quit.start() }
    }
    Timer {
        interval: 300; running: true
        onTriggered: ({"folder": folder, "popup": popup}[KIND] || file).open()
    }
    Timer { id: quit; interval: 300; onTriggered: Qt.quit() }
    Timer { interval: 8000; running: true; onTriggered: Qt.quit() }
}
"#;

/// Runs the window with one dialog kind; the window's title once the loop has ended.
fn run(kind: &str, answer: Option<&str>, name: &str) -> String {
    let kind = kind.to_owned();
    let answer = answer.map(str::to_owned);
    let name = name.to_owned();
    with_app(move || {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let file =
            std::env::temp_dir().join(format!("gremlin-dialog-{}-{name}.qml", std::process::id()));
        std::fs::write(&file, QML.replace("KIND", &format!("\"{kind}\""))).unwrap();
        // The program's own style: its dialogs are what the watch meets.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        env_set("QT_QUICK_CONTROLS_STYLE", "GremlinStyle");
        // The `Gremlin.Style` singleton is registered once per process.
        static STYLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        let style = if STYLED.swap(true, std::sync::atomic::Ordering::SeqCst) {
            String::new()
        } else {
            root.join("qml/Style.qml").to_string_lossy().into_owned()
        };
        let theme = root.join("theme").to_string_lossy().into_owned();
        let engine = engine_create(&vec![theme], &style, &Vec::new());
        assert_ne!(engine, 0);
        let mut errors = String::new();
        assert_eq!(
            engine_load(engine, &file.to_string_lossy(), &mut errors),
            1,
            "{errors}"
        );
        let window = engine_root_window(engine);
        assert_ne!(window, 0);
        push_dialog_answer(answer);
        dialog_watch_install();
        assert_eq!(app_exec(), 0);
        let title = serde_json::from_str::<serde_json::Value>(&windows_json())
            .unwrap()
            .as_array()
            .unwrap()
            .iter()
            .find(|w| w["ptr"].as_str() == Some(window.to_string().as_str()))
            .map(|w| w["title"].as_str().unwrap_or_default().to_owned())
            .expect("the window is still there");
        object_delete_later(engine);
        app_send_deferred_deletes();
        let _ = std::fs::remove_file(&file);
        title
    })
}

#[test]
fn a_file_dialog_takes_the_queued_answer() {
    // An open dialog keeps only a file that exists.
    let script = std::env::temp_dir().join(format!("gremlin-dialog-{}.py", std::process::id()));
    std::fs::write(&script, "print('hi')\n").unwrap();
    let path = script.to_string_lossy().replace('\\', "/");
    let title = run("file", Some(&path), "answer");
    let _ = std::fs::remove_file(&script);
    assert_eq!(title, format!("file accepted file:///{path}"));
}

#[test]
fn a_cancelled_answer_rejects_the_file_dialog() {
    assert_eq!(run("file", None, "cancel"), "file rejected");
}

#[test]
fn a_folder_dialog_takes_the_queued_answer() {
    let title = run("folder", Some("C:/answered"), "folder");
    assert_eq!(title, "folder accepted file:///C:/answered");
}

/// Off-screen, Qt shows its own QML dialog while the `FileDialog` object reports it is not
/// shown (the Scripts page's "Add Script" dialog under the program's style): the watch answers
/// the popup itself.
#[test]
fn a_shown_qml_file_dialog_popup_takes_the_queued_answer() {
    let script = std::env::temp_dir().join(format!("gremlin-popup-{}.py", std::process::id()));
    std::fs::write(&script, "print('hi')\n").unwrap();
    let path = script.to_string_lossy().replace('\\', "/");
    let title = run("popup", Some(&path), "popup");
    let _ = std::fs::remove_file(&script);
    assert_eq!(title, format!("popup accepted file:///{path}"));
    assert_eq!(run("popup", None, "popup-cancel"), "popup rejected");
}

/// 12a: the real Help book comes out of the QML engine as JSON: chapters, topics with their
/// HTML bodies, and each topic's visible text. Fails on the old code: `help_book_json` did not
/// exist.
#[test]
fn the_help_book_is_dumped_as_json() {
    let json = with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../qml");
        help_book_json(&root.to_string_lossy())
    });
    let book: serde_json::Value = serde_json::from_str(&json).expect(&json);
    assert!(book.get("error").is_none(), "{json}");
    let chapters = book["chapters"].as_array().unwrap();
    let topics = book["topics"].as_array().unwrap();
    let plain = book["plain"].as_array().unwrap();
    assert!(chapters.len() >= 10, "{} chapters", chapters.len());
    assert!(topics.len() > 20);
    assert_eq!(topics.len(), plain.len());
    assert!(topics
        .iter()
        .all(|t| t["id"].is_string() && t["title"].is_string()));
    assert!(topics
        .iter()
        .all(|t| t["body"].as_str().is_some_and(|b| b.contains('<'))));
    assert!(plain.iter().all(|p| !p.as_str().unwrap().contains("<p>")));
    // A missing folder is an error text, not a crash.
    let none = with_app(|| help_book_json("Z:/no/such/qml"));
    assert!(serde_json::from_str::<serde_json::Value>(&none).unwrap()["error"].is_string());
}
