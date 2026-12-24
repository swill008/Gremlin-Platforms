// SPDX-License-Identifier: GPL-3.0-only

//! 05 (Device Bindings layout gate), 01 S206: the page model's `layoutOffReason` property, the
//! sentence the greyed layout controls show and the control API's refusal says. A
//! `HardwareLayoutModel {}` with no device shown (no card on Home: the null id) says "Plug in a
//! device to change its layout."; the empty string is what a known device gives. The property
//! is told by `deviceChanged`, which the page signals on `setDevice`. Fails on the old code: the
//! model had no `layoutOffReason` (the QML read `undefined`, so no layout control was ever
//! greyed). One test, run in its own process (Qt allows one application per process).

use std::sync::Arc;

use gremlin_core::held_layouts::HeldLayouts;
use gremlin_ui_shim::app_ffi::app_shim;

use crate::backends::hardware_layout::{
    self, AnnouncedInputs, DeviceFacts, HardwareDevices, HardwareNotes, HardwarePageParts,
};
use crate::backends::held_test_files::MemFiles;
use crate::backends::layout_profile::test_world::TestWorld;
use crate::backends::layout_profile::RustLayoutProfile;
use crate::backends::osc_layout::Notices;
use crate::binding_pages::control_layout::{InputKey, Leaf};
use crate::binding_pages::page_restore::RedrawNotice;
use crate::binding_pages::qt_base::{EventQueue, LayoutHost};
use crate::layout_pages::{HardwareMade, KeyboardMade, LayoutPageMakers, LogicalMade, OscMade};
use crate::profile_qml_model::qml_check;

struct NoDevices;

impl HardwareDevices for NoDevices {
    fn device(&self, _guid: &str) -> Option<DeviceFacts> {
        None
    }
}

struct NoNotes;

impl HardwareNotes for NoNotes {
    fn item_note(&self, _: Option<&InputKey>, _: Option<&[usize]>) -> String {
        String::new()
    }
    fn sequence_leaves(&self, _: &InputKey, _: usize) -> Vec<Leaf> {
        Vec::new()
    }
}

struct NoHost;

impl LayoutHost for NoHost {
    fn notify(&self, _title: &str, _text: &str) {}
}

/// The program's makers for a Device Bindings model only.
struct Makers;

impl LayoutPageMakers for Makers {
    fn hardware(&self, queue: EventQueue, inputs: AnnouncedInputs) -> HardwareMade {
        let files = Arc::new(MemFiles::default());
        let (hub, _main) = crate::backends::test_support::hub();
        let parts = HardwarePageParts {
            held: Arc::new(HeldLayouts::new(files.clone(), files.clone(), hub.clone())),
            files,
            devices: std::rc::Rc::new(NoDevices),
            hub,
            redraw: RedrawNotice::new(),
        };
        let profile = RustLayoutProfile::new(TestWorld::empty(), "");
        let backend = hardware_layout::install(&parts, profile, Box::new(NoNotes), queue, inputs);
        HardwareMade {
            backend,
            host: Arc::new(NoHost),
        }
    }
    fn keyboard(&self, _queue: EventQueue) -> KeyboardMade {
        unreachable!("only a Device Bindings model")
    }
    fn logical(&self, _queue: EventQueue) -> LogicalMade {
        unreachable!("only a Device Bindings model")
    }
    fn osc(&self, _queue: EventQueue, _notices: Notices) -> OscMade {
        unreachable!("only a Device Bindings model")
    }
}

/// A fresh model shows no device and says why; showing the null device (what the main window
/// does with no card) says the same.
const QML: &str = r#"
import QtQml
import Gremlin.Backend 1.0

QtObject {
    id: root
    property var page: HardwareLayoutModel {}
    property string result: {
        var first = page.layoutOffReason
        page.setDevice("{00000000-0000-0000-0000-000000000000}", "")
        return "first=" + first + " same=" + (page.layoutOffReason === first)
    }
}
"#;

const NAME: &str = "hardware_layout_gate_tests::the_page_model_says_why_its_layout_is_off";
const CHILD: &str = "GREMLIN_HARDWARE_LAYOUT_GATE_CHILD";

/// Runs this test alone in a child copy of the test program (bounded: 2 min).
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
fn the_page_model_says_why_its_layout_is_off() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_layout_gate_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    cxx_qt::init_qml_module!("Gremlin.Backend");
    crate::layout_pages::install(Arc::new(Makers));
    let result = qml_check(QML, &[]);
    crate::layout_pages::uninstall();
    assert_eq!(
        result,
        "first=Plug in a device to change its layout. same=true"
    );
}
