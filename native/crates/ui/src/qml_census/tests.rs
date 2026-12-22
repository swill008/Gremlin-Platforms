// SPDX-License-Identifier: GPL-3.0-only

//! The QML object census on the off-screen application (the platform is set inside Qt and
//! asserted before any window is made). Each Qt test runs alone in a child copy of the test
//! program: Qt allows one application per process, and the census's hooks are process-wide.
//!
//! - 01 S218: a window made and closed twice leaves its types listed (made, ended, alive by
//!   type and by the QML file below the `qml` folder), the mark starts the counts again, and
//!   off keeps nothing.
//! - 13 S133: `now` counts every object in the windows without the hooks.
//! - Hooks: a hook that was there before is called too and given back at the stop; another
//!   hook version is refused and nothing is put in front.

// The hooks test reads and writes Qt's hook data through its exported address.
#![allow(unsafe_code)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::trace_memory::{CensusRead, CensusSource};
use gremlin_ui_shim::app_ffi::app_shim;

use super::{counting, ffi, mark, now, parse_read, start_now, QtCensus};

/// Runs `name` alone in a child copy of the test program with `child` set; the wait is
/// bounded (2 min) and a child still running then is stopped.
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
fn in_own_process(name: &str, child: &str) {
    use std::process::{Command, Stdio};
    use std::time::Duration;
    let exe = std::env::current_exe().expect("the test program");
    let mut process = Command::new(exe)
        .args(["--exact", name, "--test-threads=1", "--nocapture"])
        .env(child, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the child test starts");
    let clock = gremlin_core::clock::program();
    let deadline = clock.monotonic() + Duration::from_secs(120);
    let status = loop {
        if let Some(status) = process.try_wait().expect("the child test") {
            break status;
        }
        if clock.monotonic() > deadline {
            let _ = process.kill();
            panic!("the child test ran over 2 minutes");
        }
        clock.sleep(Duration::from_millis(50));
    };
    let out = process.wait_with_output().expect("the child's output");
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(status.success() && text.contains("1 passed"), "{text}");
}

/// The off-screen application, its platform asserted first.
fn offscreen_app(program: &str) {
    if app_shim::app_platform_name().is_empty() {
        let args = vec![program.to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");
}

/// Summed over every file: (made, ended, alive) of a type.
fn of_type(read: &CensusRead, type_name: &str) -> (u64, u64, i64) {
    read.types
        .iter()
        .filter(|t| t.type_name == type_name)
        .fold((0, 0, 0), |(m, e, a), t| {
            (m + t.made, e + t.ended, a + t.alive)
        })
}

#[test]
fn the_read_keeps_every_field() {
    let read = parse_read(
        r#"{"counting": true, "since_start": false, "mark_age_s": 12.5,
            "types": [{"type_name": "StatusCard", "file": "StatusCard.qml", "made": 12,
                       "ended": 10, "alive": 2}],
            "unclassified_made": 3, "unclassified_ended": 4, "other_threads": 5}"#,
    )
    .unwrap();
    assert!(read.counting);
    assert!(!read.since_start);
    assert!((read.mark_age_s - 12.5).abs() < 1e-9);
    assert_eq!(read.types.len(), 1);
    let t = &read.types[0];
    assert_eq!(
        (
            t.type_name.as_str(),
            t.file.as_str(),
            t.made,
            t.ended,
            t.alive
        ),
        ("StatusCard", "StatusCard.qml", 12, 10, 2)
    );
    assert_eq!(
        (
            read.unclassified_made,
            read.unclassified_ended,
            read.other_threads
        ),
        (3, 4, 5)
    );
    assert!(parse_read("not json").is_err());
}

const ROUNDS_NAME: &str =
    "qml_census::tests::a_window_made_and_closed_twice_leaves_its_types_listed";
const ROUNDS_CHILD: &str = "GREMLIN_QML_CENSUS_ROUNDS_CHILD";

/// The leaked piece: an item with a rectangle in it.
const PROBE_QML: &str =
    "import QtQuick\nItem { property int probe: 1\n Rectangle { width: 4; height: 4 } }\n";

/// The window opened and closed: one probe in it, and one more given to the holder (it
/// stays after the window ends).
const WINDOW_QML: &str = r#"import QtQuick
Window {
    width: 120; height: 80
    property QtObject holder: null
    CensusProbe { }
    Component.onCompleted: if (holder) holder.keep(Qt.createComponent("CensusProbe.qml").createObject(holder))
}
"#;

/// A window that opens and closes ProbeWindow twice, one step per timer tick (the event loop
/// waits between steps, so each object's type is read while it lives), then quits. It is
/// shown (off-screen) so that closing ProbeWindow never closes the last shown window: Qt
/// quits the event loop then, and only one round would run.
const MAIN_QML: &str = r#"import QtQuick
Window {
    id: root
    visible: true
    width: 50; height: 50
    property var kept: []
    property int round: 0
    property var shown: null
    function keep(o) { kept.push(o) }
    Timer {
        interval: 30; repeat: true; running: true
        onTriggered: {
            if (root.shown) {
                root.shown.close()
                root.shown.destroy()
                root.shown = null
                root.round++
                return
            }
            if (root.round === 2) {
                running = false
                Qt.quit()
                return
            }
            root.shown = Qt.createComponent("ProbeWindow.qml").createObject(null, {holder: root, visible: true})
        }
    }
}
"#;

#[test]
fn a_window_made_and_closed_twice_leaves_its_types_listed() {
    if std::env::var_os(ROUNDS_CHILD).is_none() {
        in_own_process(ROUNDS_NAME, ROUNDS_CHILD);
        return;
    }
    offscreen_app("gremlin_ui_qml_census_test.exe");
    assert!(!counting(), "off until started");
    assert!(!mark(), "no mark while off");
    let off = QtCensus.read(20).unwrap();
    assert!(!off.counting && off.types.is_empty());

    assert!(start_now());
    assert!(counting());
    let dir = std::env::temp_dir()
        .join(format!("gp-qml-census-{}", std::process::id()))
        .join("qml");
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("CensusProbe.qml"), PROBE_QML).unwrap();
    std::fs::write(dir.join("ProbeWindow.qml"), WINDOW_QML).unwrap();
    let main = dir.join("Main.qml");
    std::fs::write(&main, MAIN_QML).unwrap();
    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0);
    let mut errors = String::new();
    assert_eq!(
        app_shim::engine_load(engine, &main.to_string_lossy(), &mut errors),
        1,
        "{errors}"
    );
    assert_eq!(app_shim::app_exec(), 0);
    app_shim::app_send_deferred_deletes();

    let read = QtCensus.read(200).unwrap();
    assert!(read.counting && read.since_start, "{read:?}");
    // Two probes per round: one in the window (ended with it), one kept by the holder.
    assert_eq!(of_type(&read, "CensusProbe"), (4, 2, 2), "{read:?}");
    // The window's own type: made twice, ended twice.
    assert_eq!(of_type(&read, "ProbeWindow"), (2, 2, 0), "{read:?}");
    // The rectangle inside each probe, read from the file below the `qml` folder.
    assert!(
        read.types
            .iter()
            .any(|t| t.type_name == "QQuickRectangle" && t.file == "CensusProbe.qml"),
        "{read:?}"
    );
    for t in read.types.iter().filter(|t| t.type_name == "CensusProbe") {
        assert!(
            t.file == "CensusProbe.qml" || t.file == "ProbeWindow.qml",
            "a file below the qml folder: {t:?}"
        );
    }
    // Most alive first.
    assert!(
        read.types.windows(2).all(|w| w[0].alive >= w[1].alive),
        "{read:?}"
    );
    assert!(QtCensus.read(1).unwrap().types.len() <= 1, "top is kept to");

    // 13 S133 `qml.objects.now`: the kept probes are under the hidden main window.
    let counted = now(200).unwrap();
    assert!(counted["windows"].as_u64().unwrap() >= 1, "{counted}");
    assert!(counted["total"].as_u64().unwrap() > 0, "{counted}");
    let probes: u64 = counted["types"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|t| t["type_name"] == "CensusProbe")
        .map(|t| t["count"].as_u64().unwrap())
        .sum();
    assert_eq!(probes, 2, "{counted}");

    // The mark: every count starts again.
    assert!(mark());
    let marked = QtCensus.read(200).unwrap();
    assert!(!marked.since_start, "{marked:?}");
    assert_eq!(of_type(&marked, "CensusProbe"), (0, 0, 0), "{marked:?}");

    // Off keeps nothing; `now` still counts.
    ffi::census_stop();
    assert!(!counting());
    let stopped = QtCensus.read(200).unwrap();
    assert!(!stopped.counting && stopped.types.is_empty(), "{stopped:?}");
    assert!(now(5).unwrap()["total"].as_u64().unwrap() > 0);
    let _ = std::fs::remove_dir_all(dir.parent().unwrap());
}

const HOOKS_NAME: &str = "qml_census::tests::earlier_hooks_are_chained_and_given_back";
const HOOKS_CHILD: &str = "GREMLIN_QML_CENSUS_HOOKS_CHILD";

#[link(name = "kernel32")]
extern "system" {
    fn GetModuleHandleW(name: *const u16) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

/// Qt's `qtHookData` (exported by Qt6Core.dll, or Qt6Cored.dll for a debug Qt).
#[allow(clippy::expect_used)] // a test helper: the test program links Qt6Core
fn hook_data() -> *mut usize {
    for dll in ["Qt6Core.dll", "Qt6Cored.dll"] {
        let wide: Vec<u16> = dll.encode_utf16().chain(Some(0)).collect();
        // SAFETY: a NUL-terminated name; the module is only looked up, not loaded.
        let module = unsafe { GetModuleHandleW(wide.as_ptr()) };
        if !module.is_null() {
            // SAFETY: a NUL-terminated export name of a loaded module.
            let data = unsafe { GetProcAddress(module, c"?qtHookData@@3PA_KA".as_ptr().cast()) };
            assert!(!data.is_null(), "{dll} exports qtHookData");
            return data.cast();
        }
    }
    panic!("Qt6Core is loaded");
}

/// Reads hook data entry `index` (0 version, 3 AddQObject, 4 RemoveQObject).
fn hook(data: *mut usize, index: usize) -> usize {
    // SAFETY: Qt's hook data has 7 entries (index 1); the test is the only writer.
    unsafe { data.add(index).read_volatile() }
}

fn set_hook(data: *mut usize, index: usize, value: usize) {
    // SAFETY: as `hook`.
    unsafe { data.add(index).write_volatile(value) }
}

static EARLIER_ADDS: AtomicUsize = AtomicUsize::new(0);
static EARLIER_REMOVES: AtomicUsize = AtomicUsize::new(0);

extern "C" fn earlier_add(_object: *mut c_void) {
    EARLIER_ADDS.fetch_add(1, Ordering::SeqCst);
}

extern "C" fn earlier_remove(_object: *mut c_void) {
    EARLIER_REMOVES.fetch_add(1, Ordering::SeqCst);
}

#[test]
fn earlier_hooks_are_chained_and_given_back() {
    if std::env::var_os(HOOKS_CHILD).is_none() {
        in_own_process(HOOKS_NAME, HOOKS_CHILD);
        return;
    }
    let data = hook_data();
    assert_eq!(hook(data, 0), 3, "Qt 6.11's hook data version");
    assert!(hook(data, 1) > 4, "the object hooks are there");
    let add = earlier_add as extern "C" fn(*mut c_void) as usize;
    let remove = earlier_remove as extern "C" fn(*mut c_void) as usize;
    set_hook(data, 3, add);
    set_hook(data, 4, remove);

    // Another version: refused, nothing put in front.
    set_hook(data, 0, 99);
    assert!(!start_now());
    assert!(!counting());
    assert_eq!((hook(data, 3), hook(data, 4)), (add, remove));
    set_hook(data, 0, 3);

    // Counting: the census's hooks are in front and the earlier ones still hear every object.
    assert!(start_now());
    assert_ne!(hook(data, 3), add, "the census's hook is in front");
    offscreen_app("gremlin_ui_qml_census_hooks_test.exe");
    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0);
    assert!(
        EARLIER_ADDS.load(Ordering::SeqCst) > 0,
        "the earlier hook heard the objects"
    );
    // A read reads the waiting objects' types (no event loop runs here), then they end.
    let before = QtCensus.read(200).unwrap();
    assert!(before.types.iter().any(|t| t.made > 0), "{before:?}");
    assert!(app_shim::object_delete_later(engine));
    app_shim::app_send_deferred_deletes();
    assert!(EARLIER_REMOVES.load(Ordering::SeqCst) > 0, "and their ends");
    let read = QtCensus.read(200).unwrap();
    assert!(read.counting, "{read:?}");
    assert!(
        read.types.iter().any(|t| t.made > 0 && t.ended > 0),
        "the engine's objects were counted: {read:?}"
    );

    // The stop gives the earlier hooks back.
    ffi::census_stop();
    assert_eq!((hook(data, 3), hook(data, 4)), (add, remove));
    set_hook(data, 3, 0);
    set_hook(data, 4, 0);
}
