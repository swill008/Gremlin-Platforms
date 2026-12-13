// SPDX-License-Identifier: GPL-3.0-only

//! SIDE-PANELS (batch 7 finding, 07 S128-S131): the Device Mapping Editor's side panels were
//! ticked in the View menu but drawn ajar. `restoreSides` set
//! `panelWidth = Number(st.width) * Style.dp(1)` from `DeviceMapOptions.sidePanelState(...)`;
//! with no options host installed the slot answers the empty map, the width was NaN, Qt
//! ignores a NaN width and the drawer kept its folded geometry. This test drives that QML
//! path: the real `restoreSides` function and the real `SidePanel.shownWidth` binding are cut
//! out of `qml/DialogDeviceMappingEditor.qml` and `qml/SidePanel.qml` (so an old or new source
//! is what runs), run over two panel objects and a real `DeviceMapOptions {}`, off-screen.
//! First with NO host installed (the panel's own width must be kept and the drawn width
//! finite; on the old source it is NaN), then with the host installed and a saved width
//! (written the way `sideChangedByUser` writes it, restored as saved). The child copy of the
//! test program is the one-application-per-process guard (the platform is set inside Qt and
//! asserted before any Qt work).

use std::sync::Arc;

use gremlin_core::clock::VirtualClock;
use gremlin_core::config::Config;
use gremlin_ui_shim::app_ffi::app_shim;

use crate::device_map::options::Settings;
use crate::device_map_options_model::{set_host, OptionsHost};
use crate::profile_qml_model::qml_check;

struct Host(Config);

impl OptionsHost for Host {
    fn settings(&self) -> &dyn Settings {
        &self.0
    }
    fn group_title(&self, key: &str) -> String {
        key.to_owned()
    }
    fn entry_title(&self, name: &str) -> String {
        name.to_owned()
    }
    fn config_changed(&self) {}
}

struct Dir(std::path::PathBuf);

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The editor's `restoreSides` and the panel's `shownWidth`, cut from the real QML sources.
fn cut(src: &str, start: &str, end: &str) -> String {
    let src = src.replace("\r\n", "\n");
    let from = src
        .find(start)
        .unwrap_or_else(|| panic!("{start} is in the QML source"));
    let len = src[from..]
        .find(end)
        .unwrap_or_else(|| panic!("{start} ends"));
    src[from..from + len + end.len()].replace("Style.", "stub.")
}

/// A window root with the pieces `restoreSides` touches, two panels holding the real
/// `shownWidth` binding, and `SEED` run first (nothing, or saved states).
fn side_qml(seed: &str) -> String {
    let editor = include_str!("../../../../qml/DialogDeviceMappingEditor.qml");
    let panel = include_str!("../../../../qml/SidePanel.qml");
    let restore = cut(editor, "function restoreSides() {", "\n    }\n");
    let shown = cut(panel, "readonly property real shownWidth: {", "\n    }\n");
    let tpl = r#"
import QtQml
import Gremlin.Backend

QtObject {
    id: root
    property string result: ""
    Component.onCompleted: result = run()

    property list<QtObject> parts: [
        QtObject { id: stub; function dp(x) { return x } },   // dp is 1 here
        // As DialogDeviceMappingEditor.qml makes it.
        DeviceMapOptions { id: _opts },
        // SidePanel's own width state and its real shownWidth binding.
        QtObject {
            id: _chipsSide
            property real panelWidth: 260
            property bool pinned: false
            property bool open: false
            property real minWidth: 180
            property real maxWidth: 520
            property real liveWidth: -1
            SHOWN
        },
        QtObject {
            id: _layersSide
            property real panelWidth: 260
            property bool pinned: false
            property bool open: false
            property real minWidth: 180
            property real maxWidth: 520
            property real liveWidth: -1
            SHOWN
        }
    ]

    // What restoreSides touches.
    property bool sidesRestored: false
    property bool chipsSqueezed: false
    property bool layersSqueezed: false
    property bool chipsBgFolded: false
    property bool bgMode: false
    function readPanelStore() {}
    function bgFoldChips(on) {}
    function fitSides() {}

    RESTORE

    function line(p) {
        return [p.panelWidth, p.shownWidth, isFinite(p.shownWidth), p.pinned, p.open].join(",")
    }

    function run() {
        SEED
        restoreSides()
        return "chips=" + line(_chipsSide) + " | layers=" + line(_layersSide)
    }
}
"#;
    tpl.replace("SHOWN", &shown)
        .replace("RESTORE", &restore)
        .replace("SEED", seed)
}

const NAME: &str = "side_panel_state_qml_tests::side_panel_state_reaches_qml_as_python_returned_it";
const CHILD: &str = "GREMLIN_SIDE_PANEL_CHILD";

/// Runs this test alone in a child copy of the test program; the wait is bounded (2 min).
#[allow(clippy::expect_used)] // a test helper: a failed spawn must fail the test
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
fn side_panel_state_reaches_qml_as_python_returned_it() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_side_panel_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    // No options host installed: sidePanelState answers the empty map. The panels keep their
    // own width and draw it (the old source made it NaN and the drawer stayed folded).
    let got = qml_check(&side_qml(""), &[]);
    assert_eq!(
        got, "chips=260,260,true,false,false | layers=260,260,true,false,false",
        "no host: a finite width, the panel's own"
    );

    let dir = std::env::temp_dir().join(format!("gremlin_side_panels_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let _dir = Dir(dir.clone());
    let clock = VirtualClock::new(std::time::SystemTime::UNIX_EPOCH, std::time::Duration::ZERO);
    let cfg = Config::open(dir.join("configuration.json"), Arc::new(clock));
    set_host(Arc::new(Host(cfg)));

    // Host installed, widths saved as sideChangedByUser saves them (width / dp, open, no pin
    // for Layers): restored as saved.
    let seed = r#"_opts.setSidePanelState("chips", {width: 333, pinned: false, open: false})
        _opts.setSidePanelState("layers", {width: 800 / 2, open: true})"#;
    let got = qml_check(&side_qml(seed), &[]);
    assert_eq!(
        got, "chips=333,333,true,false,false | layers=400,400,true,false,true",
        "host installed: the saved widths"
    );
}
