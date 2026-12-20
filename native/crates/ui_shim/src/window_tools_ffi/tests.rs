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

/// The `Gremlin.Style` singleton is registered once per process.
static STYLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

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
    run_probed(kind, answer, name, 300, false, false).0
}

/// `run`, with the dialog opened `open_ms` in; with `probe`, a thread reads `dialogs_pending()`
/// for 0.6 s and the second answer is how many of its readings were not 0 (and the third, the
/// last reading).
fn run_probed(
    kind: &str,
    answer: Option<&str>,
    name: &str,
    open_ms: u32,
    probe: bool,
    after_exec: bool,
) -> (String, usize, usize) {
    let kind = kind.to_owned();
    let answer = answer.map(str::to_owned);
    let name = name.to_owned();
    with_app(move || {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let file =
            std::env::temp_dir().join(format!("gremlin-dialog-{}-{name}.qml", std::process::id()));
        let qml = QML.replace("KIND", &format!("\"{kind}\"")).replace(
            "interval: 300; running",
            &format!("interval: {open_ms}; running"),
        );
        std::fs::write(&file, qml).unwrap();
        // The program's own style: its dialogs are what the watch meets.
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        env_set("QT_QUICK_CONTROLS_STYLE", "GremlinStyle");
        // The `Gremlin.Style` singleton is registered once per process.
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
        // A thread watches the real event loop for 600 ms, so it reads the real clock.
        #[allow(
            clippy::disallowed_methods,
            reason = "the probe watches the real event loop in real time"
        )]
        let prober = probe.then(|| {
            std::thread::spawn(|| {
                let end = std::time::Instant::now() + std::time::Duration::from_millis(600);
                let (mut busy, mut last) = (0, 0);
                while std::time::Instant::now() < end {
                    last = dialogs_pending();
                    busy += usize::from(last != 0);
                    std::thread::sleep(std::time::Duration::from_millis(2));
                }
                (busy, last)
            })
        });
        assert_eq!(app_exec(), 0);
        if after_exec {
            // The event loop has ended: a call from another thread gets no answer from the
            // main thread. It must say 0 within its bound, not wait for ever.
            let (tx, rx) = std::sync::mpsc::channel();
            std::thread::spawn(move || {
                let _ = tx.send(dialogs_pending());
            });
            let got = rx.recv_timeout(std::time::Duration::from_secs(10));
            assert_eq!(got, Ok(0), "dialogs_pending hung with the loop ended");
        }
        let (busy, last) = prober.map_or((0, 0), |t| t.join().unwrap());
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
        (title, busy, last)
    })
}

/// `wait.idle` waits for a dialog awaiting its answer (13 S63): a shown dialog counts as
/// pending until the watch's tick answers it, then 0. The old watch had no such count, so
/// `wait.idle` answered idle before the answer. The dialog opens 0.35 s in (the watch ticks at
/// 0.1 s steps from the start), so there is a gap before its next tick to read.
#[test]
fn a_shown_dialog_is_pending_until_the_watch_answers_it() {
    let (title, busy, last) = run_probed("file", None, "pending", 350, true, false);
    assert_eq!(title, "file rejected");
    assert!(
        busy >= 1,
        "never seen pending while the dialog waited for its answer"
    );
    assert_eq!(last, 0, "still pending after the answer");
}

/// Audit low: `dialogs_pending` from another thread once the application's event loop has ended
/// answers 0 within its bound. Fails on the old code: it was a blocking queued call into a main
/// thread that no longer ran events, so the API thread waited for ever at quit.
#[test]
fn dialogs_pending_answers_zero_when_the_loop_has_ended() {
    let (title, _, _) = run_probed("file", None, "pending-ended", 300, false, true);
    assert_eq!(title, "file rejected");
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

/// Test mode's animation switch also turns Qt's own menu, combo and tooltip effects off, and
/// turning it back on restores them (user 3a, 2026-12-19). The old switch only finished QML
/// animations, so the effects stayed on.
#[test]
fn the_animation_switch_turns_qt_effects_off_and_back_on() {
    with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        animations_set(false);
        assert!(ui_effects_enabled(), "effects are on when animations run");
        animations_set(true);
        assert!(!ui_effects_enabled(), "effects are off in test mode");
        animations_set(false);
        assert!(ui_effects_enabled());
    });
}

/// A popup and a scroll bar with fades; the title says what is left of them 0.3 s in.
const FADES_QML: &str = r#"
import QtQuick
import QtQuick.Window
import QtQuick.Controls

ApplicationWindow {
    id: win
    width: 200; height: 100; visible: true
    title: "waiting"
    Popup {
        id: pop
        enter: Transition { NumberAnimation { property: "opacity"; from: 0; to: 1 } }
        exit: Transition { NumberAnimation { property: "opacity"; from: 1; to: 0 } }
    }
    ScrollBar {
        id: bar
        states: State { name: "on"; when: bar.active }
        transitions: Transition { NumberAnimation { property: "opacity"; to: 0 } }
    }
    Timer {
        interval: 300; running: true
        onTriggered: { win.title = (pop.enter === null ? "popup bare" : "popup fades")
                       + " / " + (bar.transitions.length === 0 ? "bar bare" : "bar fades");
                       Qt.quit() }
    }
}
"#;

fn run_fades(switch: &[bool]) -> String {
    let switch = switch.to_vec();
    with_app(move || {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let file = std::env::temp_dir().join(format!("gremlin-fades-{}.qml", std::process::id()));
        std::fs::write(&file, FADES_QML).unwrap();
        // The program's own style, as `run` makes it (one style per process).
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        env_set("QT_QUICK_CONTROLS_STYLE", "GremlinStyle");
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
        for off in switch {
            animations_set(off);
            // A walk of the window is what takes the fades off.
            items_json(window);
        }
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

/// Qt Controls' popup transitions and scroll bar fades come off in test mode and back with the
/// switch (user 3a, 2026-12-19); the old code only finished QML animation objects.
#[test]
fn test_mode_takes_popup_and_scroll_bar_fades_off() {
    assert_eq!(run_fades(&[true]), "popup bare / bar bare");
}

#[test]
fn animations_on_again_puts_the_fades_back() {
    assert_eq!(run_fades(&[true, false]), "popup fades / bar fades");
}

/// `program.exit` asks each shown window whether it has unsaved edits through its QML
/// `hasUnsavedWork()`, and names the ones that say yes (user 2a, 2026-12-19). The old code only
/// knew the open profile, so a tool window's edits were lost without a word.
#[test]
fn a_window_with_unsaved_work_is_named() {
    const QML: &str = r#"
import QtQuick
import QtQuick.Window

Window {
    width: 100; height: 100; visible: true
    title: "Edits"
    function hasUnsavedWork() { return true }
}
"#;
    with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let file = std::env::temp_dir().join(format!("gremlin-unsaved-{}.qml", std::process::id()));
        std::fs::write(&file, QML).unwrap();
        let engine = engine_create(&Vec::new(), "", &Vec::new());
        assert_ne!(engine, 0);
        let mut errors = String::new();
        assert_eq!(
            engine_load(engine, &file.to_string_lossy(), &mut errors),
            1,
            "{errors}"
        );
        assert_eq!(unsaved_windows_json(), r#"["Edits"]"#);
        object_delete_later(engine);
        app_send_deferred_deletes();
        let _ = std::fs::remove_file(&file);
    });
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
