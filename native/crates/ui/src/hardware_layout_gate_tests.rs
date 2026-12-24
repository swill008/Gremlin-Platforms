// SPDX-License-Identifier: GPL-3.0-only

//! 05 (Device Bindings layout gate), 01 S206: the page model's `layoutOffReason` property, the
//! sentence the greyed layout controls show and the control API's refusal says. A
//! `HardwareLayoutModel {}` with no device shown (no card on Home: the null id) says "Plug in a
//! device to change its layout."; the empty string is what a known device gives. The property
//! is told by `deviceChanged`, which the page signals on `setDevice`. Fails on the old code: the
//! model had no `layoutOffReason` (the QML read `undefined`, so no layout control was ever
//! greyed). One test, run in its own process (Qt allows one application per process).

use std::sync::Arc;

use gremlin_core::held_layouts::{HeldLayouts, LayoutFiles};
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

/// Module files that hold no file for the shown device on the first looks (it has no module
/// yet) and hold it from then on (its module is found between two loads of the store).
struct FoundLater {
    inner: Arc<MemFiles>,
    looks: std::sync::atomic::AtomicU32,
}

/// Looks before the module is found: the null device (1) and the shown device's own load (2, 3);
/// the load of the `_on_pending` notice finds it.
const FOUND_AT: u32 = 3;

impl LayoutFiles for FoundLater {
    fn path(&self, guid: &str, name: &str) -> Option<std::path::PathBuf> {
        self.inner.path(guid, name)
    }
    fn doc(&self, guid: &str, name: &str) -> Option<serde_json::Map<String, serde_json::Value>> {
        let n = self.looks.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
        (n > FOUND_AT).then(|| self.inner.doc(guid, name)).flatten()
    }
    fn file_exists(&self, guid: &str, name: &str) -> bool {
        self.inner.file_exists(guid, name)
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
            files: Arc::new(FoundLater {
                inner: files,
                looks: std::sync::atomic::AtomicU32::new(0),
            }),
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
/// does with no card) says the same. A device that appears while the store reloads on the
/// page's own `_on_pending` notice (no `setDevice`) lifts the reason, and `deviceChanged` tells
/// it once: the one place every reload passes tells it, not each caller.
const QML: &str = r#"
import QtQml
import Gremlin.Backend 1.0

QtObject {
    id: root
    property var page: HardwareLayoutModel {}
    property string result: {
        var first = page.layoutOffReason
        page.setDevice("{00000000-0000-0000-0000-000000000000}", "")
        var same = page.layoutOffReason === first
        page.setDevice("{11111111-2222-3333-4444-555555555555}", "")
        var before = page.layoutOffReason
        page.deviceChanged.connect(function() { root.told += 1 })
        page._onNotice("_on_pending", "discarded", "{11111111-2222-3333-4444-555555555555}")
        return "first=" + first + " same=" + same + " before=" + before
            + " after=[" + page.layoutOffReason + "] told=" + told
    }
    property int told: 0
}
"#;

const NAME: &str = "hardware_layout_gate_tests::the_page_model_says_why_its_layout_is_off";
const CHILD: &str = "GREMLIN_HARDWARE_LAYOUT_GATE_CHILD";

/// Runs this test alone in a child copy of the test program (bounded: 2 min).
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
        "first=Plug in a device to change its layout. same=true \
         before=Plug in a device to change its layout. after=[] told=1"
    );
}
