// SPDX-License-Identifier: GPL-3.0-only

//! QML-TYPES: `DeviceNames`, `OscDeviceManagementModel` and `OscBulkCapture` as QML makes them
//! (`ModelFactory.create(...)`, typed `property DeviceNames x:` as `DialogDeviceMappingEditor.qml`
//! and `OscPage.qml` do), off-screen, in a child copy of the test program (Qt allows one
//! application per process; the platform is set inside Qt and asserted before any Qt work).
//!
//! On the old code these fail: the Rust program had no `DeviceNames`, `OscBulkCapture` or
//! `OscDeviceManagementModel` (`ModelFactory: unknown type`, and `DeviceNames is not a type`
//! at the type name of the property), so the Device Mapping Editor and the OSC page's Add,
//! Import and Bulk capture windows did nothing. The rules behind the OSC model (adding,
//! importing, TouchOSC, Bulk capture's skips) are tested against Python's answers in
//! `gremlin_core::osc_device_model::tests`, `gremlin_core::osc_bulk::tests` and
//! `os_win::osc_manager`'s Listen tests; here are the objects' QML surface and the names.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::{Arc, Mutex};

use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::Map;

use crate::device_names_model::{self, NameSource};
use crate::folder_memory::FolderStore;
use crate::profile_qml_model::qml_check;
use crate::program_types::{self, Hosts, TesterLink};

#[derive(Default)]
struct Hub {
    subs: Mutex<Vec<(Topic, Delivery, Handler)>>,
}

impl NoticeHub for Hub {
    fn subscribe(&self, topic: Topic, delivery: Delivery, handler: Handler) -> SubscriptionId {
        let mut subs = self.subs.lock().unwrap();
        subs.push((topic, delivery, handler));
        SubscriptionId(subs.len() as u64)
    }

    fn unsubscribe(&self, _id: SubscriptionId) {}

    fn send(&self, _notice: Notice, _origin: Origin) {}
}

struct NoFolders;

impl FolderStore for NoFolders {
    fn places(&self) -> gremlin_core::file_refs::Places {
        gremlin_core::file_refs::Places::default()
    }
    fn folders(&self) -> Map<String, serde_json::Value> {
        Map::new()
    }
    fn set_folders(&self, _folders: Map<String, serde_json::Value>) {}
}

struct NoTester;

impl TesterLink for NoTester {
    fn built(&self) -> bool {
        false
    }
    fn launch(&self) -> String {
        String::new()
    }
}

/// "guid-1" has the alias "Left Wing"; every other key shows what it was given.
struct Aliases;

impl NameSource for Aliases {
    fn display(&self, key: &str, fallback: &str) -> String {
        if key == "guid-1" {
            "Left Wing".to_owned()
        } else {
            fallback.to_owned()
        }
    }
}

const NAMES_QML: &str = r#"
import QtQml
import Gremlin.Device 1.0
import Gremlin.UI 1.0

QtObject {
    id: root
    property string result: run()

    // As DialogDeviceMappingEditor.qml makes it.
    readonly property DeviceNames names: ModelFactory.create("DeviceNames", root, {})

    function run() {
        var out = []
        out.push(names.display("guid-1", "Stick"))
        out.push(names.display("guid-2", "Pedals"))
        return out.join("|")
    }
}
"#;

const OSC_QML: &str = r#"
import QtQml
import Gremlin.Device 1.0
import Gremlin.UI 1.0

QtObject {
    id: root
    property string result: run()

    // As OscPage.qml and OscAddDialog.qml make them.
    readonly property OscDeviceManagementModel devices:
        ModelFactory.create("OscDeviceManagementModel", root)
    readonly property OscBulkCapture bulk: ModelFactory.create("OscBulkCapture", root)

    function run() {
        var out = []
        out.push("guid=" + devices.guid)
        out.push("listening=" + devices.listening)
        out.push("skipped=" + devices.bulkSkipped)
        out.push("rows=" + devices.rowCount())
        out.push("seen=" + devices.matchesSeen("/a/*"))
        out.push("copy=" + devices.copyText(""))
        devices.setMode("Default")
        devices.setCaptureSettings({"mode": "axis"})
        devices.cancelListen()
        out.push("import=" + JSON.stringify(devices.readImportText("C:/no/such/gremlin_file.txt")))
        out.push("importInputs=[" + devices.importInputs("/a 1") + "]")
        out.push("ok=" + typeof devices.createConfiguredInput + typeof devices.createMappedInput
                 + typeof devices.previewTouchOsc + typeof devices.importTouchOsc
                 + typeof devices.listenForInput + typeof devices.listenForCommand
                 + typeof devices.refreshInput)
        bulk.start(null, {})
        bulk.start(devices, {"mode": "axis"})
        out.push("skippedAfter=" + devices.bulkSkipped)
        return out.join(" | ")
    }
}
"#;

const NAME: &str = "qml_types_tests::the_three_types_work_in_qml_off_screen";
const CHILD: &str = "GREMLIN_QML_TYPES_CHILD";

/// Runs this test alone in a child copy of the test program; the wait is bounded (2 min).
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
fn the_three_types_work_in_qml_off_screen() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_qml_types_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let hub = Arc::new(Hub::default());
    let notices: Arc<dyn NoticeHub> = hub.clone();
    program_types::install(Hosts {
        folders: Arc::new(NoFolders),
        tester: Arc::new(NoTester),
        notices,
    });
    let factory = program_types::factory_names();
    for name in ["DeviceNames", "OscDeviceManagementModel", "OscBulkCapture"] {
        assert!(factory.contains(&name.to_owned()), "{name}: {factory:?}");
    }
    // `signal.deviceNamesChanged` and the notices that show the OSC rows again are followed on
    // the main thread's delivery.
    {
        let subs = hub.subs.lock().unwrap();
        for topic in [
            Topic::DeviceNamesChanged,
            Topic::ProfileChanged,
            Topic::OscDeviceModified,
            Topic::OscDeviceReloaded,
            Topic::InputItemChanged,
        ] {
            assert!(
                subs.iter()
                    .any(|(t, d, _)| *t == topic && *d == Delivery::Auto),
                "{topic:?} is not followed"
            );
        }
    }

    // Made by the factory only: `DeviceNames {}` in QML is refused.
    let direct = qml_check(
        "import QtQml\nimport Gremlin.Device 1.0\nQtObject { property var o: DeviceNames {} }",
        &[],
    );
    assert!(direct.starts_with("error: "), "{direct}");

    device_names_model::set_source(Arc::new(Aliases));
    assert_eq!(qml_check(NAMES_QML, &[]), "Left Wing|Pedals");

    // No rows installed in this process: the surface answers as Python's did with no rows.
    let osc = qml_check(OSC_QML, &[]);
    assert_eq!(
        osc,
        [
            "guid=a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70",
            "listening=false",
            "skipped=0",
            "rows=0",
            "seen=0",
            "copy=false",
            // A QVariantMap's keys are sorted.
            r#"import={"error":"The file can't be read: The system cannot find the path specified","text":""}"#,
            "importInputs=[]",
            "ok=functionfunctionfunctionfunctionfunctionfunctionfunction",
            "skippedAfter=0",
        ]
        .join(" | ")
    );

    bulk_start_takes_the_windows_settings_as_qml_hands_them();
}

/// 46: `OscAddDialog.qml` calls `_bulk.start(deviceModel, settings())` with a JavaScript
/// object, which a `QVariant` parameter receives as a `QJSValue`. Bulk capture must make
/// inputs of that window's mode (Axis), not a default Button.
/// Fails on old code: `json_of` knew only `QVariantMap`, read the `QJSValue` as null, and the
/// capture settings stayed empty.
fn bulk_start_takes_the_windows_settings_as_qml_hands_them() {
    use std::pin::Pin;
    let model_address = crate::osc_device_model_qt::new_model_address(0);
    let bulk_address = crate::osc_device_model_qt::new_bulk_address(0);
    assert_ne!(model_address, 0);
    let result = qml_check(
        r#"
import QtQml
QtObject {
    property string result: run()
    function run() {
        bulk.start(devices, {"mode": "axis"})
        return "done"
    }
}
"#,
        &[("devices", model_address), ("bulk", bulk_address)],
    );
    assert_eq!(result, "done");
    // SAFETY: the address is the live object `new_model_address` just made, read on this (the
    // Qt) thread only.
    #[allow(unsafe_code)]
    let model: Pin<&mut crate::osc_device_model_qt::qobject::OscDeviceManagementModel> = unsafe {
        Pin::new_unchecked(
            &mut *(model_address
                as *mut crate::osc_device_model_qt::qobject::OscDeviceManagementModel),
        )
    };
    assert_eq!(
        crate::osc_device_model_qt::capture_mode(&model).as_deref(),
        Some("axis")
    );
}
