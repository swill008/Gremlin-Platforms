// SPDX-License-Identifier: GPL-3.0-only

//! `memoryRelease` and `windowTrace` on the off-screen application (the platform is set inside
//! Qt and asserted first): QML calls both objects, a real window is attached and shown, and the
//! hosts hear what the old program's objects told `window_state`. One test, run in its own process: Qt
//! allows one application per process and every call from the thread that made it.

use std::sync::{Arc, Mutex};

use gremlin_ui_shim::app_ffi::app_shim;

use super::{
    memory_release_expose, memory_release_of, memory_release_unused, set_memory_release_host,
    set_window_trace_host, window_trace_attach, window_trace_bridge, window_trace_state_text,
    MemoryReleaseHost, WindowTraceHost,
};
use crate::window_plumbing::state::Snapshot;
use crate::window_plumbing::trace::RememberValue;

/// Everything the objects tell their hosts, in order.
#[derive(Default)]
struct Heard {
    notes: Mutex<Vec<String>>,
    collected: Mutex<u32>,
}

impl Heard {
    fn push(&self, line: String) {
        self.notes.lock().unwrap().push(line);
    }

    fn lines(&self) -> Vec<String> {
        self.notes.lock().unwrap().clone()
    }
}

struct FakeRelease(Arc<Heard>);

impl MemoryReleaseHost for FakeRelease {
    fn collect(&self) {
        *self.0.collected.lock().unwrap() += 1;
    }

    fn note(&self, text: &str) {
        self.0.push(format!("release note|{text}"));
    }

    fn deleted(&self, type_name: &str) {
        self.0.push(format!("release deleted|{type_name}"));
    }
}

struct FakeTrace(Arc<Heard>);

impl WindowTraceHost for FakeTrace {
    fn note(&self, control: &str, text: &str, ring: bool) {
        self.0.push(format!("note|{control}|{text}|{ring}"));
    }

    fn remember(&self, key: &str, value: Option<bool>) {
        self.0.push(format!("remember|{key}|{value:?}"));
    }

    fn remember_all(&self, values: Vec<(&'static str, RememberValue)>) {
        self.0.push(format!("remember_all|{}", values.len()));
    }

    fn set_page(&self, name: &str, what: &str) {
        self.0.push(format!("page|{name}|{what}"));
    }

    fn recall_page_trayed(&self) -> Option<bool> {
        None
    }

    fn monotonic(&self) -> f64 {
        1000.0
    }

    fn tray_says(&self) -> Option<bool> {
        None
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            pages: vec![("Home".to_owned(), "loaded".to_owned())],
            ..Snapshot::default()
        }
    }

    fn recent_lines(&self) -> Vec<String> {
        vec!["12:00:00.000  Main window  restored".to_owned()]
    }

    fn recent_max(&self) -> i64 {
        200
    }

    fn screen_saver_text(&self) -> String {
        "off".to_owned()
    }

    fn log_warning(&self, text: &str) {
        self.0.push(format!("warning|{text}"));
    }

    fn trace_window(&self, control: &str, text: &str) {
        self.0
            .push(format!("window|{control}|{}", text.lines().count()));
    }

    fn window_gone_text(&self) -> String {
        "gone".to_owned()
    }
}

const QML: &str = r#"
import QtQuick
import QtQuick.Window

Window {
    id: win
    visible: false
    width: 300
    height: 200
    property bool trayed: false
    Component.onCompleted: {
        memoryRelease.request()
        windowTrace.page("pending:" + memoryRelease.pending(), "loaded")
        memoryRelease.cancel()
        windowTrace.page("pending:" + memoryRelease.pending(), "loaded")
        windowTrace.page("Home", "failed to load")
    }
    Timer {
        interval: 20
        running: true
        onTriggered: { win.visible = true; win.x = 40; win.y = 50; win.width = 400; later.start() }
    }
    Timer {
        id: later
        interval: 900
        onTriggered: {
            win.trayed = true
            memoryRelease._run()
            windowTrace.saveWindowState()
            Qt.quit()
        }
    }
}
"#;

const NAME: &str = "window_trace_model::tests::qml_drives_the_two_objects_and_the_hosts_hear_them";
const CHILD: &str = "GREMLIN_WINDOW_TRACE_CHILD";

/// Runs this test alone in a child copy of the test program (QMLPROFILE-QT-TESTS): the wait
/// is bounded (2 min); a child still running then is stopped.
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
fn qml_drives_the_two_objects_and_the_hosts_hear_them() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt (`app_create`) and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_window_trace_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let heard = Arc::new(Heard::default());
    set_memory_release_host(Arc::new(FakeRelease(heard.clone())));
    set_window_trace_host(Arc::new(FakeTrace(heard.clone())));

    let engine = app_shim::engine_create(&Vec::new(), "", &Vec::new());
    assert_ne!(engine, 0);
    assert_eq!(
        memory_release_of(engine as u64),
        0,
        "none before the first use"
    );
    let release = memory_release_expose(engine as u64);
    assert_ne!(release, 0);
    assert_eq!(
        memory_release_expose(engine as u64),
        release,
        "one per engine"
    );
    assert_eq!(memory_release_of(engine as u64), release);
    let trace = window_trace_bridge();
    assert_ne!(trace, 0);
    assert_eq!(window_trace_bridge(), trace, "one WindowTrace");
    app_shim::engine_set_context_object(engine, "memoryRelease", release as usize);
    app_shim::engine_set_context_object(engine, "windowTrace", trace as usize);

    let dir = std::env::temp_dir().join(format!("gp-window-trace-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Window.qml");
    std::fs::write(&file, QML).unwrap();
    let mut errors = String::new();
    let roots = app_shim::engine_load(engine, &file.to_string_lossy(), &mut errors);
    assert_eq!(roots, 1, "{errors}");
    let window = app_shim::engine_root_window(engine);
    assert_ne!(window, 0);
    window_trace_attach(window as u64, engine as u64);
    assert_eq!(app_shim::app_exec(), 0);
    let _ = std::fs::remove_dir_all(&dir);

    let lines = heard.lines();
    let has = |line: &str| lines.iter().any(|l| l == line);
    let starts = |prefix: &str| lines.iter().any(|l| l.starts_with(prefix));

    // The page reports: the timer is pending after request(), not after cancel().
    assert!(has("page|pending:true|loaded"), "{lines:?}");
    assert!(has("page|pending:false|loaded"), "{lines:?}");
    // "failed to load" is always a tray event (kept in the recent events).
    assert!(has("note|Home|Home failed to load|true"), "{lines:?}");
    // The taps: the window shown, moved, the page's trayed flag changing.
    assert!(has("note|Main window|shown (Windowed)|true"), "{lines:?}");
    assert!(starts("note|Main window|moved to "), "{lines:?}");
    assert!(has("note|Main window|page trayed: yes|true"), "{lines:?}");
    assert!(has("remember|page_trayed|Some(true)"), "{lines:?}");
    assert!(starts("remember_all|"), "{lines:?}");
    // The memory release ran: the host collected and noted it.
    assert_eq!(*heard.collected.lock().unwrap(), 1);
    assert!(has("release note|unused QML memory released"), "{lines:?}");
    // Save Window State: the block to the system log and to the WINDOW row.
    let block = lines
        .iter()
        .find_map(|l| l.strip_prefix("warning|"))
        .expect("the block");
    assert!(block.starts_with("Window state (asked for):"), "{block}");
    assert!(
        block.contains("window: visible yes, visibility shown (Windowed)"),
        "{block}"
    );
    assert!(
        block.contains("tray: tray says hidden-to-tray unknown, page says trayed yes"),
        "{block}"
    );
    assert!(block.contains("loaded: Home"), "{block}");
    assert!(block.contains("Screen Saver Mode: off"), "{block}");
    assert!(
        block.contains("12:00:00.000  Main window  restored"),
        "{block}"
    );
    assert!(starts("window|Main window|"), "{lines:?}");
    // The state text on its own, and a release asked for directly.
    assert!(window_trace_state_text().starts_with("Window state (asked for):"));
    assert!(memory_release_unused(engine as u64));
    assert_eq!(*heard.collected.lock().unwrap(), 2);
    assert!(!memory_release_unused(0), "no engine, nothing to do");
}
