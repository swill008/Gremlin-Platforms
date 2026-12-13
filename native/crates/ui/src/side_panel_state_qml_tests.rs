// SPDX-License-Identifier: GPL-3.0-only

//! SIDE-PANELS (batch 7 finding, 07 S128-S131): the Device Mapping Editor's side panels were
//! ticked in the View menu but drawn ajar. `restoreSides` sets
//! `panelWidth = Number(st.width) * Style.dp(1)` from `DeviceMapOptions.sidePanelState(...)`;
//! a state with no numeric `width` makes that NaN, Qt ignores a NaN width and the drawer keeps
//! its folded geometry. Here `DeviceMapOptions` is made by QML as the editor makes it
//! (`DeviceMapOptions {}`), off-screen, over a real settings file, and what QML reads must be
//! what Python's `_clean_side` returned: an object of number `width` and boolean `pinned`,
//! `open`, for the default and for a saved state, written the way `sideChangedByUser` writes
//! it. The child copy of the test program is the one-application-per-process guard (the
//! platform is set inside Qt and asserted before any Qt work).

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

const SIDE_QML: &str = r#"
import QtQml
import Gremlin.Backend

QtObject {
    id: root
    property string result: run()

    // As DialogDeviceMappingEditor.qml makes it.
    readonly property DeviceMapOptions opts: DeviceMapOptions {}

    // What restoreSides and SidePanel read, and the restoreSides width formula (dp is 1 here).
    function show(st) {
        return [typeof st, typeof st.width, typeof st.pinned, typeof st.open,
                st.width, st.pinned, st.open, isFinite(Number(st.width) * 1)].join(",")
    }

    function run() {
        var out = []
        out.push("chips0=" + show(opts.sidePanelState("chips")))
        out.push("layers0=" + show(opts.sidePanelState("layers")))
        out.push("properties0=" + show(opts.sidePanelState("properties")))
        opts.setSidePanelState("chips", {width: 333, pinned: false, open: false})
        out.push("chips1=" + show(opts.sidePanelState("chips")))
        // As sideChangedByUser saves: width / dp, open, no pinned.
        opts.setSidePanelState("layers", {width: 800 / 2, open: true})
        out.push("layers1=" + show(opts.sidePanelState("layers")))
        out.push("keys=" + Object.keys(opts.sidePanelState("chips")).sort().join("/"))
        return out.join(" | ")
    }
}
"#;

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

    let dir = std::env::temp_dir().join(format!("gremlin_side_panels_{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let _dir = Dir(dir.clone());
    let clock = VirtualClock::new(std::time::SystemTime::UNIX_EPOCH, std::time::Duration::ZERO);
    let cfg = Config::open(dir.join("configuration.json"), Arc::new(clock));
    set_host(Arc::new(Host(cfg)));

    let got = qml_check(SIDE_QML, &[]);
    assert_eq!(
        got,
        [
            "chips0=object,number,boolean,boolean,260,true,true,true",
            "layers0=object,number,boolean,boolean,300,false,false,true",
            "properties0=object,number,boolean,boolean,260,false,false,true",
            "chips1=object,number,boolean,boolean,333,false,false,true",
            "layers1=object,number,boolean,boolean,400,false,true,true",
            "keys=open/pinned/width",
        ]
        .join(" | ")
    );
}
