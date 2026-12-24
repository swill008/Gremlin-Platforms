// SPDX-License-Identifier: GPL-3.0-only

//! The test mode's dialog watch (13 S48) on a real QML `FileDialog` over Qt's off-screen
//! platform: no dialog, window or file of this PC is touched. Off-screen there is no window
//! system dialog, so Qt shows its own QML dialog (a popup) and the `FileDialog` object itself
//! stays `visible: false`; the watch has to find that popup (found 2026-12-13: the Scripts
//! page's "Add Script" dialog stayed open 40 s). The platform is asserted before any Qt work.

use super::*;
use crate::app_ffi::app_shim::{
    app_exec, app_platform_name, app_send_deferred_deletes, engine_create, engine_load,
    engine_root_window, engine_set_context_text, object_delete_later,
};
use crate::app_ffi::test_app::{before_app_removal, on_qt_thread, with_app};

/// The `Gremlin.Style` singleton is registered once per process.
static STYLED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The one window the dialog tests share. Each run is started by a new `dialogArm` text,
/// "<serial> <kind> <open ms>": the dialog of that kind opens `open ms` in, the window writes
/// how it ended into its own title and quits 0.3 s after that, or after 8 s when nobody
/// answers. A run that is over (or never armed) quits nothing.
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
    property string kind: "file"
    property bool armed: false
    property string arm: dialogArm
    onArmChanged: {
        var parts = arm.split(" ")
        if (parts.length < 3)
            return
        kind = parts[1]
        title = "waiting"
        armed = true
        open.interval = Number(parts[2])
        open.restart()
        safety.restart()
    }
    function finish(text) {
        title = text
        if (!armed)
            return
        armed = false
        safety.stop()
        quit.start()
    }

    // As the program's FilePicker: an empty, hidden Item holds the dialogs.
    Item {
        width: 0; height: 0; visible: false
        FileDialog {
            id: file
            title: "Add Script"
            nameFilters: ["Script files (*.py)"]
            defaultSuffix: "py"
            acceptLabel: "Load"
            onAccepted: win.finish("file accepted " + selectedFile)
            onRejected: win.finish("file rejected")
        }
        FolderDialog {
            id: folder
            title: "Pick a folder"
            onAccepted: win.finish("folder accepted " + selectedFolder)
            onRejected: win.finish("folder rejected")
        }
    }
    // Qt's own QML file dialog on its own, as it is shown while its FileDialog says it is not.
    Impl.FileDialog {
        id: popup
        onAccepted: win.finish("popup accepted " + selectedFile)
        onRejected: win.finish("popup rejected")
    }
    Timer {
        id: open
        objectName: "open"
        onTriggered: ({"folder": folder, "popup": popup}[win.kind] || file).open()
    }
    Timer { id: quit; interval: 300; onTriggered: Qt.quit() }
    Timer { id: safety; interval: 8000; onTriggered: { win.armed = false; Qt.quit() } }
}
"#;

thread_local! {
    /// The shared dialog window's (engine, window) on the Qt test thread; (0, 0) for none.
    static DIALOG_WINDOW: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) };
    /// The last run's serial, so each `dialogArm` text is new.
    static ARMS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// This process's own small folder for the dialog tests' files: the dialogs list the folder of
/// their last answer, and the temp folder itself can be large.
fn dialog_dir() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("gremlin-dialogs-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// Writes a script file for a dialog to answer with; its path with forward slashes. On the Qt
/// test thread, so no other test removes the folder in between.
fn answer_file(name: &str) -> (std::path::PathBuf, String) {
    let name = name.to_owned();
    on_qt_thread(move || {
        let script = dialog_dir().join(name);
        std::fs::write(&script, "print('hi')\n").unwrap();
        let path = script.to_string_lossy().replace('\\', "/");
        (script, path)
    })
}

/// Removes a file of the folder, and the folder once it is empty (Qt test thread only).
fn remove_dialog_file(file: &std::path::Path) {
    let _ = std::fs::remove_file(file);
    let _ = std::fs::remove_dir(dialog_dir());
}

/// Removes an answer file, and the folder once it is empty.
fn remove_answer_file(script: &std::path::Path) {
    let script = script.to_owned();
    on_qt_thread(move || remove_dialog_file(&script));
}

/// The shared dialog window (engine, window), made on first use with the dialog watch
/// installed. It is kept for the process, not made and deleted per test: deleting a window
/// that showed Qt's QML file dialog waits, with no limit, for the dialog's folder list thread,
/// which Qt starts at low priority; under full CPU load that thread gets no time and the
/// delete took 9-15 s per test (to-do 231, 2026-12-21). `remove_app` deletes it first.
fn dialog_window() -> (usize, usize) {
    let made = DIALOG_WINDOW.with(std::cell::Cell::get);
    if made.0 != 0 {
        return made;
    }
    let file = dialog_dir().join("dialogs.qml");
    std::fs::write(&file, QML).unwrap();
    let engine = styled_engine();
    engine_set_context_text(engine, "dialogArm", "");
    let mut errors = String::new();
    let loaded = engine_load(engine, &file.to_string_lossy(), &mut errors);
    remove_dialog_file(&file);
    assert_eq!(loaded, 1, "{errors}");
    let window = engine_root_window(engine);
    assert_ne!(window, 0);
    dialog_watch_install();
    DIALOG_WINDOW.with(|w| w.set((engine, window)));
    before_app_removal(drop_dialog_window);
    (engine, window)
}

/// Deletes the shared dialog window (before the application goes).
fn drop_dialog_window() {
    let (engine, _) = DIALOG_WINDOW.with(|w| w.replace((0, 0)));
    if engine != 0 {
        object_delete_later(engine);
        app_send_deferred_deletes();
    }
}

/// A QML engine with the program's own style: its dialogs are what the watch meets.
fn styled_engine() -> usize {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
    gremlin_os_win::process_env::set_or_warn("QT_QUICK_CONTROLS_STYLE", "GremlinStyle");
    // The `Gremlin.Style` singleton is registered once per process.
    let style = if STYLED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        String::new()
    } else {
        root.join("qml/Style.qml").to_string_lossy().into_owned()
    };
    let theme = root.join("theme").to_string_lossy().into_owned();
    let engine = engine_create(&vec![theme], &style, &Vec::new());
    assert_ne!(engine, 0);
    engine
}

/// Starts one run of the shared window: a dialog of `kind` opens `open_ms` in.
fn arm(engine: usize, kind: &str, open_ms: u32) {
    let serial = ARMS.with(|n| {
        n.set(n.get() + 1);
        n.get()
    });
    engine_set_context_text(engine, "dialogArm", &format!("{serial} {kind} {open_ms}"));
}

/// The title of the window at `window`.
fn title_of(window: usize) -> String {
    serde_json::from_str::<serde_json::Value>(&windows_json())
        .unwrap()
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["ptr"].as_str() == Some(window.to_string().as_str()))
        .map(|w| w["title"].as_str().unwrap_or_default().to_owned())
        .expect("the window is still there")
}

/// One run with one dialog kind, opened 0.3 s in; the window's title once the loop has ended.
fn run(kind: &str, answer: Option<&str>) -> String {
    run_then(kind, answer, false)
}

/// `run`; with `after_exec`, `dialogs_pending` is also asked from another thread once the
/// event loop has ended.
fn run_then(kind: &str, answer: Option<&str>, after_exec: bool) -> String {
    let kind = kind.to_owned();
    let answer = answer.map(str::to_owned);
    with_app(move || {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let (engine, window) = dialog_window();
        push_dialog_answer(answer);
        arm(engine, &kind, 300);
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
        title_of(window)
    })
}

/// `wait.idle` waits for a dialog awaiting its answer (13 S63): a shown dialog counts as
/// pending until the watch's tick answers it, then 0. The old watch had no such count, so
/// `wait.idle` answered idle before the answer. The dialog is opened on the Qt thread with no
/// event loop turn before the reading, so the watch cannot have answered it yet: no real-time
/// race (the old probe thread had to catch a 50 ms gap, which it missed under load).
#[test]
fn a_shown_dialog_is_pending_until_the_watch_answers_it() {
    let (title, shown, after) = with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let (engine, window) = dialog_window();
        push_dialog_answer(None);
        // Armed with an open far off; the test opens the dialog itself.
        arm(engine, "file", 600_000);
        assert_eq!(fire_timers(window, "open"), 1, "the open timer was running");
        let shown = dialogs_pending();
        assert_eq!(app_exec(), 0);
        (title_of(window), shown, dialogs_pending())
    });
    assert_eq!(title, "file rejected");
    assert_eq!(
        shown, 1,
        "not pending while the dialog waited for its answer"
    );
    assert_eq!(after, 0, "still pending after the answer");
}

/// Audit low: `dialogs_pending` from another thread once the application's event loop has ended
/// answers 0 within its bound. Fails on the old code: it was a blocking queued call into a main
/// thread that no longer ran events, so the API thread waited for ever at quit.
#[test]
fn dialogs_pending_answers_zero_when_the_loop_has_ended() {
    assert_eq!(run_then("file", None, true), "file rejected");
}

#[test]
fn a_file_dialog_takes_the_queued_answer() {
    // An open dialog keeps only a file that exists.
    let (script, path) = answer_file("answer.py");
    let title = run("file", Some(&path));
    remove_answer_file(&script);
    assert_eq!(title, format!("file accepted file:///{path}"));
}

#[test]
fn a_cancelled_answer_rejects_the_file_dialog() {
    assert_eq!(run("file", None), "file rejected");
}

#[test]
fn a_folder_dialog_takes_the_queued_answer() {
    let title = run("folder", Some("C:/answered"));
    assert_eq!(title, "folder accepted file:///C:/answered");
}

/// Off-screen, Qt shows its own QML dialog while the `FileDialog` object reports it is not
/// shown (the Scripts page's "Add Script" dialog under the program's style): the watch answers
/// the popup itself.
#[test]
fn a_shown_qml_file_dialog_popup_takes_the_queued_answer() {
    let (script, path) = answer_file("popup.py");
    let title = run("popup", Some(&path));
    remove_answer_file(&script);
    assert_eq!(title, format!("popup accepted file:///{path}"));
    assert_eq!(run("popup", None), "popup rejected");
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
        // The program's own style, as the dialog window has it.
        let engine = styled_engine();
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
        let title = title_of(window);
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

/// 13 S61 (changed 2026-12-24): `program.exit` asks each shown window why it can't let the
/// program end now through its QML `busyReason()` (the update window while it converts), and
/// gets the sentences that aren't empty; a hidden window and one that answers "" give none.
/// Fails on the old code: there was no `busy_windows_json`, so a window could only say it had
/// unsaved work, which `discard: true` overrides.
#[test]
fn a_busy_window_gives_its_reason() {
    const QML: &str = r#"
import QtQuick
import QtQuick.Window

Window {
    width: 100; height: 100; visible: true
    title: "Converting"
    function busyReason() { return "The files are being converted." }
    Window {
        width: 100; height: 100; visible: true
        title: "Idle"
        function busyReason() { return "" }
    }
    Window {
        width: 100; height: 100; visible: false
        title: "Hidden"
        function busyReason() { return "Hidden work." }
    }
}
"#;
    with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let file = std::env::temp_dir().join(format!("gremlin-busy-{}.qml", std::process::id()));
        std::fs::write(&file, QML).unwrap();
        let engine = engine_create(&Vec::new(), "", &Vec::new());
        assert_ne!(engine, 0);
        let mut errors = String::new();
        assert_eq!(
            engine_load(engine, &file.to_string_lossy(), &mut errors),
            1,
            "{errors}"
        );
        assert_eq!(busy_windows_json(), r#"["The files are being converted."]"#);
        assert_eq!(unsaved_windows_json(), "[]", "busy is not unsaved work");
        object_delete_later(engine);
        app_send_deferred_deletes();
        let _ = std::fs::remove_file(&file);
    });
}

/// 13 S61: a shown window without a `busyReason()` function gives no reason, and asking it (and
/// `unsaved_windows_json()`, which asks `hasUnsavedWork` and two more) logs nothing (Qt warns "No
/// such method" when a missing function is invoked, once per such
/// window at each `program.exit`). Fails on the old code: the warning was logged.
#[test]
fn a_window_without_busy_reason_gives_none_and_logs_nothing() {
    const QML: &str = r#"
import QtQuick
import QtQuick.Window

Window {
    width: 100; height: 100; visible: true
    title: "Plain"
}
"#;
    with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let file = std::env::temp_dir().join(format!("gremlin-plain-{}.qml", std::process::id()));
        std::fs::write(&file, QML).unwrap();
        let engine = engine_create(&Vec::new(), "", &Vec::new());
        assert_ne!(engine, 0);
        let mut errors = String::new();
        assert_eq!(
            engine_load(engine, &file.to_string_lossy(), &mut errors),
            1,
            "{errors}"
        );
        let seen: std::sync::Arc<std::sync::Mutex<Vec<String>>> = Default::default();
        let sink = std::sync::Arc::clone(&seen);
        crate::app_ffi::install_message_handler(Box::new(move |line| {
            sink.lock().unwrap().push(line.to_owned())
        }));
        let answer = busy_windows_json();
        let unsaved = unsaved_windows_json();
        crate::app_ffi::remove_message_handler();
        assert_eq!(answer, "[]");
        assert_eq!(unsaved, "[]");
        assert_eq!(
            *seen.lock().unwrap(),
            Vec::<String>::new(),
            "nothing logged"
        );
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

/// 13 S142: the Qt half of `screens.list`, `window.move` and `window.state`. Fails on the old
/// code: `screens_json`, `move_window` and `set_window_state` did not exist (does not compile).
#[test]
fn the_screens_are_listed_with_one_primary_and_a_gone_window_is_refused() {
    with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let screens: serde_json::Value = serde_json::from_str(&screens_json()).unwrap();
        let rows = screens.as_array().unwrap();
        assert!(!rows.is_empty(), "the off-screen platform has a screen");
        assert_eq!(rows.iter().filter(|s| s["primary"] == true).count(), 1);
        assert!(rows[0]["width"].as_i64().unwrap() > 0);
        assert!(!move_window(0, 10, 10), "no window at address 0");
        assert!(!set_window_state(0, 2), "no window at address 0");
    });
}

/// After-checkpoint question 27 a (01 S251): Save Diagnostics' window picture is taken on the
/// Qt thread with the debug frame hidden, saved nowhere, and goes to another thread (this
/// test's) to be read and encoded. Fails on the old code: `grab_window_image` did not exist
/// (does not compile); the only grab saved its picture to a file on the Qt thread.
#[test]
fn a_window_picture_stays_in_memory_and_is_encoded_on_another_thread() {
    use crate::pictures_ffi::{color_at_image, png_bytes, test_seams};

    let image = with_app(|| {
        assert_eq!(app_platform_name(), "offscreen", "refusing to go on");
        let window = test_seams::window_new(40, 30, 0xFF33_6699, true);
        assert_ne!(window, 0, "the off-screen test window");
        let image = grab_window_image(window);
        let frame = test_seams::window_frame_opacity(window);
        test_seams::window_free(window);
        assert!(
            (frame - 0.7).abs() < 1e-9,
            "the debug frame is shown again: {frame}"
        );
        assert!(grab_window_image(0).is_null(), "no window at address 0");
        image
    });
    assert!(!image.is_null());
    assert_eq!((image.width(), image.height()), (40, 30));
    assert_eq!(color_at_image(&image, 5.0, 5.0), "#336699");
    let png = png_bytes(&image).expect("the picture as PNG");
    assert!(png.starts_with(b"\x89PNG\r\n\x1a\n"), "a PNG file");
}
