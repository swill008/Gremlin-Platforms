// SPDX-License-Identifier: GPL-3.0-only

//! SIDE-PANELS (batch 7 finding, 07 S128-S131): the Device Mapping Editor's side panels were
//! selected in the View menu but drawn ajar. `restoreSides` set
//! `panelWidth = Number(st.width) * Style.uiScale / 100` from `DeviceMapOptions.sidePanelState(...)`;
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
use crate::qml_text_tests::{block, cut, src};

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
fn function_of(src: &str, start: &str) -> String {
    cut(src, start, "\n    }\n").replace("Style.", "stub.")
}

/// A window root with the pieces `restoreSides` touches, two panels holding the real
/// `shownWidth` binding, and `SEED` run first (nothing, or saved states).
fn side_qml(seed: &str) -> String {
    // `restoreSides` moved out of the window into its side-panels part (to-do 224).
    let editor = include_str!("../../../../qml/DeviceMapSidePanels.qml");
    let panel = include_str!("../../../../qml/SidePanel.qml");
    let restore = function_of(editor, "function restoreSides() {");
    let shown = function_of(panel, "readonly property real shownWidth: {");
    let tpl = r#"
import QtQml
import Gremlin.Backend

QtObject {
    id: root
    property string result: ""
    Component.onCompleted: result = run()

    property list<QtObject> parts: [
        QtObject { id: stub; function dp(x) { return x } property int uiScale: 100 },   // 100 %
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
    function readPanelStore() {}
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

    // G51: at a 150 % UI scale a width kept at 100 % comes back exactly 1.5 times as wide
    // (the old `* Style.dp(1)` used a rounded factor; the stub's dp(1) is 1, so it gave 300).
    let scaled = r#"stub.uiScale = 150
        _opts.setSidePanelState("chips", {width: 300, pinned: false, open: false})"#;
    let got = qml_check(&side_qml(scaled), &[]);
    assert!(got.starts_with("chips=450,450,true"), "150 %: {got}");

    // G62: the resize arrow follows the item's skew. A handle direction goes through the same
    // matrix as the drawing: 90 deg with kx = 1 leans to 45; 0 deg with ky = 1 leans to 45;
    // no skew leaves it. The real `skewedAngle` is cut from RigPointerArea.qml (the old source
    // has none, so the cut panics).
    let pointer = include_str!("../../../../qml/RigPointerArea.qml");
    let skewed = cut(pointer, "    function skewedAngle(deg, n) {", "\n    }\n");
    let angles = format!(
        "import QtQml\nQtObject {{\n    property string result: run()\n{skewed}\n    function run() {{\n        return [Math.round(skewedAngle(45, {{skew: [0, 0]}})), Math.round(skewedAngle(90, {{skew: [1, 0]}})), Math.round(skewedAngle(0, {{skew: [0, 1]}})), Math.round(skewedAngle(30, {{}}))].join(\",\")\n    }}\n}}\n"
    );
    assert_eq!(
        qml_check(&angles, &[]),
        "45,45,45,30",
        "skew turns the handle's arrow"
    );

    // G52: the band select's dead zone is measured in window pixels (the press point and the
    // pointer both go through mapToItem(null, ...)), as the move's is.
    let band = cut(
        pointer,
        "if (ed.dragKind === \"band\") {",
        "\n            return\n        }",
    );
    assert!(
        band.contains("mapToItem(null, m.x, m.y)") && band.contains("pressSceneX"),
        "the band dead zone is in window pixels: {band}"
    );
    assert!(
        !band.contains("bandX0"),
        "no map-pixel distance left: {band}"
    );
}

/// 16 S58, S55 (Stage 1 wave 2 addendum 2.2, question 13 a): the Keyboard Shortcuts window is
/// shared by the two editors and each keeps its own size and place. `ShortcutsWindow.qml` keeps
/// the Device Mapping Editor's name as its default (that editor's saved place stays where it
/// is), its window memory takes the name from `memoryName`, and the Binding Flow Editor's copy
/// sets its own. Fails on the old source: the name was a literal in `ToolWindowMemory`, there
/// was no `memoryName` and no `FlowShortcuts.qml`.
#[test]
fn each_editors_shortcuts_window_keeps_its_own_place() {
    let shared = src(include_str!("../../../../qml/ShortcutsWindow.qml"));
    assert!(
        shared.contains("property string memoryName: \"device-mapping-editor-shortcuts\""),
        "the shared window keeps the Device Mapping Editor's name as its default"
    );
    let memory = block(&shared, "name: _win.memoryName", "ToolWindowMemory {");
    assert!(
        !memory.contains("\"device-mapping-editor-shortcuts\""),
        "the window memory takes its name from memoryName: {memory}"
    );
    let dme = src(include_str!("../../../../qml/DeviceMapShortcuts.qml"));
    assert!(
        !dme.contains("memoryName"),
        "the Device Mapping Editor keeps the default name"
    );
    let flow_path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../../qml/FlowShortcuts.qml"
    );
    let flow = src(&std::fs::read_to_string(flow_path).expect("qml/FlowShortcuts.qml is missing"));
    assert!(
        flow.contains("ShortcutsWindow {")
            && flow.contains("memoryName: \"binding-flow-editor-shortcuts\""),
        "the Binding Flow Editor's shortcuts window keeps its own place"
    );
}
