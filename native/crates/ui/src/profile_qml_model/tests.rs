// SPDX-License-Identifier: GPL-3.0-only

//! The 12 `Gremlin.Profile` types in a real QML engine on the off-screen application (the
//! platform is set inside Qt and asserted before anything else): QML that imports the
//! module and types properties with every type loads, and the objects answer, edit the
//! profile and follow the program's notices through the hub as the Python models did.
//!
//! One test, run in its own process: Qt allows one application per process and every call
//! from the thread that made it.

use std::sync::{Arc, Mutex};

use gremlin_core::event::InputType;
use gremlin_core::notices::{Delivery, Handler, Notice, NoticeHub, Origin, SubscriptionId, Topic};
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{InputKey, ProfileModel};
use gremlin_ui_shim::app_ffi::app_shim;

use super::{install_notices, make_bare, new_input_item, new_selection, qml_check, register_types};
use crate::profile_qml::bindings::{BindingAt, Feedback};
use crate::profile_qml::fake::FakePort;
use crate::profile_qml::selection::Selection;
use crate::profile_qml::{self as rules, ProfilePort};

/// A hub that calls its subscribers at once, on the sending thread (the Qt thread here). The
/// program's hub queues the models' subscriptions to the main thread (`Delivery::Queued`);
/// with no event loop in this test the delivery is made at once, so each step reads as the
/// queued call would once the main thread is free.
#[derive(Default)]
struct DirectHub {
    subs: Mutex<Vec<(u64, Topic, Handler)>>,
    deliveries: Mutex<Vec<Delivery>>,
}

impl NoticeHub for DirectHub {
    fn subscribe(&self, topic: Topic, delivery: Delivery, handler: Handler) -> SubscriptionId {
        self.deliveries.lock().unwrap().push(delivery);
        let mut subs = self.subs.lock().unwrap();
        let id = subs.len() as u64 + 1;
        subs.push((id, topic, handler));
        SubscriptionId(id)
    }

    fn unsubscribe(&self, id: SubscriptionId) {
        self.subs.lock().unwrap().retain(|(i, ..)| *i != id.0);
    }

    fn send(&self, notice: Notice, _origin: Origin) {
        let handlers: Vec<Handler> = self
            .subs
            .lock()
            .unwrap()
            .iter()
            .filter(|(_, t, _)| *t == notice.topic())
            .map(|(.., h)| h.clone())
            .collect();
        for h in handlers {
            h(&notice);
        }
    }
}

/// The fake port, sending through the hub as the program's port does.
struct HubPort {
    fake: FakePort,
    hub: Arc<DirectHub>,
}

impl ProfilePort for HubPort {
    fn with_profile(&self, f: &mut dyn FnMut(&mut ProfileModel)) -> bool {
        self.fake.with_profile(f)
    }
    fn send(&self, notice: Notice) {
        self.fake.send(notice.clone());
        self.hub.send(notice, Origin::Rust);
    }
    fn editing_locked(&self) -> bool {
        false
    }
    fn options_macro_delay(&self) -> f64 {
        0.05
    }
    fn vjoy_axes(&self) -> Vec<(i64, Vec<i64>)> {
        vec![(1, vec![1, 2, 3]), (2, vec![1, 2]), (3, vec![4])]
    }
    fn run_active(&self) -> bool {
        false
    }
    fn rename_running_mode(&self, old: &str, new: &str) {
        self.fake.rename_running_mode(old, new);
    }
    fn drop_running_mode(&self, name: &str) {
        self.fake.drop_running_mode(name);
    }
    fn follow_editor(&self, old: &str, new: &str) {
        self.fake.follow_editor(old, new);
    }
    fn binding_feedback(&self, _at: &BindingAt) -> Vec<Feedback> {
        vec![Feedback {
            kind: "warning".to_owned(),
            message: "test".to_owned(),
        }]
    }
}

const QML: &str = r#"
import QtQml
import Gremlin.Profile 1.0

QtObject {
    property ModeListModel modes: modesObject
    property ModeHierarchyModel hierarchy: hierarchyObject
    property StartupModeModel startup: startupObject
    property ProfileSettingsModel settings: settingsObject
    property VJoyInputOrOutputModel vjoyModes: vjoyModesObject
    property OutputVJoyListModel outputs: outputsObject
    property OutputVJoyInitialValuesModel initial: null
    property LabelValueSelectionModel selection: selectionObject
    property InputItemModel inputItem: inputItemObject
    property InputItemBindingModel binding: null
    property VirtualButtonModel virtualButton: null
    property HatDirectionModel hat: null

    function row(model, r, role) { return model.data(model.index(r, 0), role) }

    property string result: {
        var out = []
        out.push("modes=" + modes.rowCount() + ":" + row(modes, 0, 257) + "/" + row(modes, 0, 259))
        out.push("taken=" + hierarchy.nameTaken("default", ""))
        hierarchy.newMode("Zulu")
        out.push("afterNew=" + modes.rowCount() + ":" + startup.rowCount())
        out.push("parents=" + JSON.stringify(hierarchy.validParents("Combat")))
        out.push("startup=" + startup.currentSelectionIndex + ":" + row(startup, 0, 257))
        startup.currentSelectionIndex = 0
        out.push("startupNow=" + startup.currentSelectionIndex)
        out.push("delay=" + settings.macroDefaultDelay + ":" + settings.macroDelayFromOptions)
        settings.macroDefaultDelay = 0.5
        out.push("delayNow=" + settings.macroDefaultDelay)
        out.push("vjoy=" + vjoyModes.rowCount() + ":" + row(vjoyModes, 1, 258))
        out.push("outputs=" + outputs.rowCount())
        initial = row(outputs, 0, 258)
        out.push("initial=" + row(outputs, 0, 257) + ":" + initial.rowCount() + ":" + row(initial, 0, 257)
                 + ":" + row(initial, 1, 258))
        vjoyModes.setData(vjoyModes.index(1, 0), true, 258)
        out.push("outputsNow=" + outputs.rowCount())
        selection.currentValue = "b"
        out.push("selection=" + selection.currentSelectionIndex + ":" + row(selection, 1, 257))
        out.push("bindings=" + inputItem.rowCount())
        binding = row(inputItem, 0, 257)
        out.push("binding=" + binding.inputType + ":" + binding.behavior + ":" + binding.actionCount()
                 + ":" + binding.userFeedback.length + ":" + (binding.rootAction === null))
        binding.behavior = "button"
        virtualButton = binding.virtualButton
        virtualButton.lowerLimit = 0.25
        out.push("vb=" + virtualButton.lowerLimit + ":" + virtualButton.direction)
        inputItem.deleteActionSequnce(binding)
        out.push("bindingsNow=" + inputItem.rowCount())
        return out.join(" ")
    }
}
"#;

const NAME: &str =
    "profile_qml_model::tests::the_types_load_in_qml_and_follow_the_program_off_screen";
const CHILD: &str = "GREMLIN_PROFILE_QML_CHILD";

/// Runs this test alone in a child copy of the test program: Qt allows one application per
/// process and every call from its thread, and other Qt tests of this crate make the
/// application on their own threads (`backends::map_store`'s picture test). The wait is
/// bounded (2 min); a child still running then is stopped.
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
fn the_types_load_in_qml_and_follow_the_program_off_screen() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt (`app_create`) and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_profile_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let hub = Arc::new(DirectHub::default());
    let port = Arc::new(HubPort {
        fake: FakePort::with_file("actions_all.xml"),
        hub: hub.clone(),
    });
    rules::install(port.clone());
    let as_hub: Arc<dyn NoticeHub> = hub.clone();
    let subs = install_notices(&as_hub);
    assert_eq!(subs.len(), 4);
    assert!(hub
        .deliveries
        .lock()
        .unwrap()
        .iter()
        .all(|d| *d == Delivery::Queued));
    register_types();
    register_types(); // once only

    let axis = InputKey::new(
        "11111111-1111-4111-8111-111111111111",
        InputType::JoystickAxis,
        1,
        "Default",
    );
    let objects = [
        ("modesObject", make_bare("ModeListModel")),
        ("hierarchyObject", make_bare("ModeHierarchyModel")),
        ("startupObject", make_bare("StartupModeModel")),
        ("settingsObject", make_bare("ProfileSettingsModel")),
        ("vjoyModesObject", make_bare("VJoyInputOrOutputModel")),
        ("outputsObject", make_bare("OutputVJoyListModel")),
        (
            "selectionObject",
            new_selection(
                0,
                Selection::new(
                    vec!["A".into(), "B".into()],
                    vec!["a".into(), "b".into()],
                    Vec::new(),
                    Vec::new(),
                ),
            ),
        ),
        (
            "inputItemObject",
            new_input_item(0, ItemRef::Input(axis.clone()), 4),
        ),
    ];
    assert!(objects.iter().all(|(_, a)| *a != 0), "{objects:?}");
    assert_eq!(make_bare("NoSuchModel"), 0);
    // Python's ActionModel (the editors' abstract base) is not registered: no QML names it.
    assert_eq!(make_bare("ActionModel"), 0);
    let base = qml_check(
        "import QtQml\nimport Gremlin.Profile 1.0\nQtObject { property ActionModel a: null }",
        &[],
    );
    assert!(base.starts_with("error: "), "{base}");

    let result = qml_check(QML, &objects);
    rules::uninstall();
    assert_eq!(
        result,
        [
            "modes=4:Cargo & <bay>/2",
            "taken=true",
            "afterNew=5:6",
            r#"parents=[{"value":""},{"value":"Cargo & <bay>"},{"value":"Default"},{"value":"Zulu"}]"#,
            "startup=2:Last Active",
            "startupNow=0",
            "delay=0.00001:false",
            "delayNow=0.5",
            "vjoy=3:false",
            "outputs=1",
            "initial=2:2:X Axis:0",
            "outputsNow=0",
            "selection=1:B",
            "bindings=1",
            "binding=axis:axis:5:1:true",
            "vb=0.25:anywhere",
            "bindingsNow=0",
        ]
        .join(" ")
    );
    let log = port.fake.take();
    assert!(log.contains(&"notice:modesChanged".to_owned()), "{log:?}");
    assert!(
        log.contains(&"notice:inputItemChanged[4]".to_owned()),
        "{log:?}"
    );
    // The edits reached the profile.
    let xml = port.fake.xml();
    assert!(xml.contains("<mode>Zulu</mode>"), "a new mode");
    assert!(
        xml.contains("<vjoy-input-id>2</vjoy-input-id>"),
        "vJoy 2 as an input"
    );
}
