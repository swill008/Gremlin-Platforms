// SPDX-License-Identifier: GPL-3.0-only

//! `OutputModuleDevices` as QML sees it: made by `ModelFactory` (as `VJoySelector.qml` does),
//! the properties and signals, update choices, and the `cantSendChanged` subscription.
//! The rules themselves are tested against the old program's answers in
//! `gremlin_core::output_devices`. Off-screen, in a child copy of the test program (Qt
//! allows one application per process).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};

use gremlin_core::modules::{Claim, Kind};
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::output_devices::{DriverIds, OutputDevicesPort, OutputModuleInfo};
use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::Map;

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

    fn send(&self, notice: Notice, _origin: Origin) {
        let handlers: Vec<Handler> = self
            .subs
            .lock()
            .unwrap()
            .iter()
            .filter(|(t, ..)| *t == notice.topic())
            .map(|(.., h)| h.clone())
            .collect();
        for handler in handlers {
            handler(&notice);
        }
    }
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

/// vJoy 1 claims buttons 1-4 and axes 1-2 and the driver lists them; the test turns the
/// driver's list off by clearing `listed`. `reads` counts the module reads (each reads every
/// module file in the program).
struct Port {
    listed: Mutex<bool>,
    reads: AtomicUsize,
}

impl OutputDevicesPort for Port {
    fn vjoy_modules(&self) -> Vec<OutputModuleInfo> {
        self.reads.fetch_add(1, SeqCst);
        vec![OutputModuleInfo {
            vjoy_id: 1,
            name: "Stick".to_owned(),
            claim: Claim {
                buttons: (1..=4).collect(),
                axes: (1..=2).collect(),
                ..Claim::default()
            },
        }]
    }

    fn vjoy_driver_snapshot(&self, vjoy_ids: &[u32]) -> BTreeMap<u32, DriverIds> {
        if !*self.listed.lock().unwrap() {
            return BTreeMap::new();
        }
        vjoy_ids
            .iter()
            .map(|&id| {
                (
                    id,
                    DriverIds {
                        axes: (1..=8).collect(),
                        buttons: (1..=32).collect(),
                        hats: BTreeSet::new(),
                    },
                )
            })
            .collect()
    }

    fn osc_uid(&self, _kind: Kind, _number: u32) -> Option<String> {
        None
    }

    fn osc_uids(&self) -> gremlin_core::output_devices::OscUids {
        std::sync::Arc::new(|_, _| None)
    }
}

const QML: &str = r#"
import QtQml
import Gremlin.Device 1.0
import Gremlin.UI 1.0

QtObject {
    id: root
    property var log: []
    property string result: run()

    // As VJoySelector.qml makes it.
    readonly property OutputModuleDevices picker: ModelFactory.create("OutputModuleDevices", root, {})

    function run() {
        var out = []
        picker.currentSelectionChanged.connect(function(v, t, i) { out.push("sel=" + v + ":" + t + ":" + i) })
        picker.currentValuesChanged.connect(function(v, i) { out.push("val=" + v + ":" + i) })
        picker.choicesChanged.connect(function() { out.push("choices") })
        picker.validTypesChanged.connect(function() { out.push("types") })
        out.push("has=" + picker.hasValidVJoyDevices)
        picker.validTypes = ["button", "axis"]
        out.push("types=" + picker.validTypes.join(","))
        out.push("devices=" + picker.vjoyDevices.join(","))
        picker.setInitialState(1, "button", 2)
        out.push("choices=" + picker.inputChoices.join(","))
        picker.setState("Stick", "Button 3")
        picker.setInitialState(1, "button", 9)
        out.push("flag=" + picker.currentUnclaimed + ":" + picker.currentReason)
        picker.setInitialState(1, "bogus", 1)
        out.push("afterBogus=" + picker.currentUnclaimed)
        out.push("log=" + out.length)
        picker._update_choices()
        out.push("again=" + picker.inputChoices.length)
        return out.join(" | ")
    }
}
"#;

const QML_OFF: &str = r#"
import QtQml
import Gremlin.Device 1.0
import Gremlin.UI 1.0

QtObject {
    id: root
    property string result: run()
    readonly property OutputModuleDevices picker: ModelFactory.create("OutputModuleDevices", root, {})

    function run() {
        picker.validTypes = ["button"]
        picker.setInitialState(1, "button", 2)
        return picker.currentUnclaimed + "|" + picker.currentReason + "|" + picker.inputChoices.join(",")
    }
}
"#;

const NAME: &str = "output_devices_model::tests::the_selector_works_in_qml_off_screen";
const CHILD: &str = "GREMLIN_OUTPUT_DEVICES_CHILD";

/// Runs this test alone in a child copy of the test program (as `profile_qml_model`'s test);
/// the wait is bounded (2 min).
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
fn the_selector_works_in_qml_off_screen() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_output_devices_test.exe".to_owned()];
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
    assert!(program_types::factory_names().contains(&"OutputModuleDevices".to_owned()));
    // `signal.cantSendChanged` is followed on the main thread's delivery.
    assert!(hub
        .subs
        .lock()
        .unwrap()
        .iter()
        .any(
            |(topic, delivery, _)| *topic == Topic::CantSendChanged && *delivery == Delivery::Auto
        ));

    // Made by the factory only: `OutputModuleDevices {}` in QML is refused.
    let direct = qml_check(
        "import QtQml\nimport Gremlin.Device 1.0\nQtObject { property var o: OutputModuleDevices {} }",
        &[],
    );
    assert!(direct.starts_with("error: "), "{direct}");

    // The world the object reads: set before it is made.
    let port = Arc::new(Port {
        listed: Mutex::new(true),
        reads: AtomicUsize::new(0),
    });
    super::set_port(port.clone());
    let listed = qml_check(QML, &[]);
    assert_eq!(
        listed,
        [
            "has=true",
            "types",
            "choices",
            "types=button,axis",
            "devices=Stick",
            "choices",
            "val=Stick:Button 2",
            "sel=1:button:2",
            "choices=Button 1,Button 2,Button 3,Button 4,X Axis,Y Axis",
            "choices",
            "val=Stick:Button 3",
            "sel=1:button:3",
            "choices",
            "val=Stick:⚠ Button 9",
            "flag=true:vJoy 1's Button 9 is not Found (vJoy 1 has Buttons 1–4).",
            // An unknown type name is logged and changes nothing (it is not an error).
            "afterBogus=true",
            "log=16",
            // update choices: read again, the flagged binding kept as it is.
            "choices",
            "val=Stick:⚠ Button 9",
            "again=7",
        ]
        .join(" | ")
    );

    // To-do 229: made and given its types is one build, one module read; `_update_choices`
    // is the second. The old code read again for the first types pass (3).
    assert_eq!(port.reads.load(SeqCst), 2, "module reads");

    // The driver doesn't list vJoy 1 (turned off): the same control is flagged.
    *port.listed.lock().unwrap() = false;
    let off = qml_check(QML_OFF, &[]);
    assert_eq!(
        off,
        "true|vJoy 1 is not Found.|Button 1,Button 3,Button 4,⚠ Button 2"
    );
    assert_eq!(port.reads.load(SeqCst), 3, "one more picker, one more read");
}
