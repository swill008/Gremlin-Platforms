// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window on its OWN page model (no Device Bindings page shows the device:
//! `SensitivityWindow.qml`'s `_ownLayout`, a `HardwareLayoutModel {}` the window makes) hears
//! the open profile's `settingsHaveEditsChanged` (13 S58 (4), 05 S156, 16 S85): a Save that was
//! held while a settings dialog had edits is asked again when the edits go, and the window's
//! Save problem clears. The notice comes the program's way: the hub's topic is delivered to
//! every live page model (`deliver_notice("_on_settings_edits")`, `binding_pages.cpp`), the
//! window's own one included, which passes it on as its `settingsHaveEditsChanged`, and
//! `sensitivity_live.cpp` connects that to the window's `onSettingsHaveEditsChanged`.
//!
//! The page also reads its Undo state again on the notice and says whether a settings dialog is
//! open (`settingsOpen`, 05 S36: the bar's reason for a greyed Undo).
//!
//! Fails on the old code: the window connected to the page's `paneModelChanged()`, a signal no
//! page has had since ROWS-BRIDGE, so the held Save stayed refused; the page had no
//! `settingsOpen` and re-read nothing on the notice. One test, run in its own
//! process (Qt allows one application per process).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::clock::VirtualClock;
use gremlin_core::held_layouts::HeldLayouts;
use gremlin_ui_shim::app_ffi::app_shim;

use super::side::SensitivityQt;
use super::tests::FakeWorld;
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
use crate::editor_error::EditorError;
use crate::layout_pages::{HardwareMade, KeyboardMade, LayoutPageMakers, LogicalMade, OscMade};
use crate::profile_qml_model::qml_check;
use crate::sensitivity_backend::{self, SensitivityBackend};

/// No device is plugged in.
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

/// The program's makers for a Device Bindings model only (the window makes no other page).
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
        unreachable!("the window makes only a Device Bindings model")
    }
    fn logical(&self, _queue: EventQueue) -> LogicalMade {
        unreachable!("the window makes only a Device Bindings model")
    }
    fn osc(&self, _queue: EventQueue, _notices: Notices) -> OscMade {
        unreachable!("the window makes only a Device Bindings model")
    }
}

/// The backend the window calls: the Qt calls are `SensitivityQt`'s; the open profile's
/// settings dialog has edits (`edits`) until the test's notice. Every axis is there.
struct Router {
    qt: Arc<SensitivityQt>,
    edits: AtomicBool,
    /// Set once the Save was held: the next refresh is the moment the dialog's edits go.
    armed: AtomicBool,
    /// True while the notice is being delivered: what the window asks then, it asks because
    /// of the notice.
    delivering: AtomicBool,
    log: Mutex<Vec<String>>,
}

impl Router {
    fn note(&self, text: String) {
        self.log.lock().unwrap().push(text);
    }
}

impl SensitivityBackend for Router {
    fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Result<Value, EditorError> {
        let during = if self.delivering.load(Ordering::SeqCst) {
            " (during the notice)"
        } else {
            ""
        };
        self.note(format!("{name} {}{during}", json!(args)));
        if let Some(answer) = self.qt.call(handle, name, &args) {
            return answer;
        }
        Ok(match name {
            "item_present" => json!(true),
            "pane_holds" => json!(self.edits.load(Ordering::SeqCst)),
            "pane_block" => {
                let held = self.edits.load(Ordering::SeqCst);
                if held {
                    self.armed.store(true, Ordering::SeqCst);
                }
                json!({"blocked": held, "held": if held { args[0].clone() } else { json!([]) }})
            }
            "running" => {
                if self.armed.swap(false, Ordering::SeqCst) {
                    // The settings dialog's edits are dropped: the hub's topic reaches every
                    // live page model, as `layout_pages::install`'s subscription delivers it.
                    self.edits.store(false, Ordering::SeqCst);
                    self.note("dialog edits dropped".to_owned());
                    self.delivering.store(true, Ordering::SeqCst);
                    crate::control_layout_model::deliver_notice("_on_settings_edits", "", "");
                    self.delivering.store(false, Ordering::SeqCst);
                }
                json!(false)
            }
            "read" => json!({"parsed": false, "item": false}),
            _ => Value::Null,
        })
    }
}

/// The window on its own page model: Save is held while the dialog has edits, then (the
/// window's `refresh`, where the Router drops the edits and sends the notice) asked again.
const QML: &str = r#"
import QtQml
import Gremlin.Backend 1.0

QtObject {
    id: root
    property var own: HardwareLayoutModel {}
    property var window: SensitivityWindowModel { id: win; layout: own }
    property string result: {
        var saved = win.save()
        var held = win.saveProblem
        // The page reads Undo and its open dialog again on the notice (05 S36).
        var reread = 0
        own.revisionChanged.connect(function() { reread += 1 })
        win.refresh()
        return "open=" + own.settingsOpen + " reread=" + (reread > 0)
            + " saved=" + saved + " held=" + held + " after=" + win.saveProblem
    }
}
"#;

const NAME: &str = "sensitivity_world::qt_settings_edits::a_window_on_its_own_page_asks_its_held_save_again_when_a_dialogs_edits_go";
const CHILD: &str = "GREMLIN_SENSITIVITY_SETTINGS_EDITS_CHILD";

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
fn a_window_on_its_own_page_asks_its_held_save_again_when_a_dialogs_edits_go() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_sensitivity_edits_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");
    cxx_qt::init_qml_module!("Gremlin.Backend");

    crate::layout_pages::install(Arc::new(Makers));
    let world = Arc::new(FakeWorld::default());
    let owner = crate::backend_model::bare_address();
    assert_ne!(owner, 0);
    world.set_owner(owner);
    let qt = SensitivityQt::new_real(world, Arc::new(VirtualClock::starting_now()));
    let router = Arc::new(Router {
        qt: Arc::clone(&qt),
        edits: AtomicBool::new(true),
        armed: AtomicBool::new(false),
        delivering: AtomicBool::new(false),
        log: Mutex::default(),
    });
    sensitivity_backend::install(router.clone());

    let result = qml_check(QML, &[]);
    let log = router.log.lock().unwrap().clone();
    // Held: Save wrote nothing and says why; asked again: nothing holds it.
    // The page says whether a settings dialog is open (none here: the Router's dialog is the
    // window's fake) and reads Undo again on the notice.
    assert!(
        result.starts_with("open=false reread=true saved=false held="),
        "{result} {log:?}"
    );
    assert!(
        result.contains("close its action editor first."),
        "{result} {log:?}"
    );
    assert!(result.ends_with(" after="), "{result} {log:?}");
    assert!(log.contains(&"dialog edits dropped".to_owned()), "{log:?}");
    // The notice itself makes the window ask the held axes again (and let them go).
    assert!(
        log.contains(&"pane_holds [[\"\"]] (during the notice)".to_owned()),
        "the held Save is asked again when the notice comes: {log:?}"
    );
    sensitivity_backend::install(Arc::new(NoBackend));
    crate::layout_pages::uninstall();
}

/// The backend slot emptied again.
struct NoBackend;

impl SensitivityBackend for NoBackend {
    fn call(&self, _handle: u64, _name: &str, _args: Vec<Value>) -> Result<Value, EditorError> {
        Ok(Value::Null)
    }
}
