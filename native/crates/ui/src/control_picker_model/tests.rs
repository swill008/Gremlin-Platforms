// SPDX-License-Identifier: GPL-3.0-only

//! `ControlPicker` as QML sees it: the four properties, `changed`, `refresh()` and `pick(row)`,
//! over the real editors' backend with a Map to Logical Device action that drives button 2
//! of a Logical Device with buttons 1 and 2. Off-screen, in a child copy of the test program
//! (Qt allows one application per process).

use std::sync::{Arc, Mutex};

use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::{json, Value};

use gremlin_core::action_write::read_int;
use gremlin_core::event::InputType;
use gremlin_core::flow::FlowGraph;

use crate::action_editor_backend::fields::set_property;
use crate::action_editor_backend::rest_world::{IdFields, Identifiers, PickerFacts};
use crate::action_editor_backend::tests::FakeWorld;
use crate::action_editor_backend::RustEditorBackend;
use crate::action_editor_backend::{self as backend, map_to_logical_device, Record};
use crate::action_editor_host::Handle;
use crate::action_editor_models as models;
use crate::profile_qml::fake::{self, FakePort};
use crate::profile_qml::with_open;
use crate::profile_qml_model::qml_check;

/// The Logical Device's answers: buttons 1 and 2, the action's control is not found.
struct Ids;

impl Identifiers for Ids {
    fn make(&self, _: Handle, _: Option<&str>, _: Option<InputType>, _: &Value) -> u64 {
        0
    }
    fn view(&self, _: Handle, _: i64) -> u64 {
        0
    }
    fn fields(&self, _: u64) -> Option<IdFields> {
        None
    }
    fn set_fields(&self, _: u64, _: IdFields) {}
    fn control_picker(&self, _: &Record) -> u64 {
        0
    }
    fn picker_facts(&self, _: &Record, _: InputType, _: i64, _: Option<&str>) -> PickerFacts {
        PickerFacts {
            controls: vec![
                (1, "Button 1".to_owned()),
                (2, "Button 2 — Fire".to_owned()),
            ],
            own: None,
            missing: true,
        }
    }
}

/// The backend over the golden profile, its port, and a Map to Logical Device editor's
/// action id and handle; the action drives button 2.
fn open() -> (Arc<RustEditorBackend>, Arc<FakePort>, String, Handle) {
    crate::binding_pages::testkit::ensure_registry();
    let mut model = fake::load("actions_all.xml");
    model.set_rules(Some(Arc::new(gremlin_actions::validity::rules())));
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let editors = Arc::new(RustEditorBackend::new(port.clone(), world));
    map_to_logical_device::register(&editors, Arc::new(Ids));
    // The first Map to Logical Device box a start reaches (the flow graph's walk), set to
    // button 2, then a draft of it.
    let action = with_open(&*port, |m| {
        let graph = FlowGraph::of(m.document());
        let starts: Vec<String> = graph.starts().iter().map(|s| s.start.clone()).collect();
        let from: Vec<&str> = starts.iter().map(String::as_str).collect();
        graph.reach(&from).into_iter().find(|id| {
            m.action(id)
                .is_some_and(|a| a.attribute("type") == Some("map-to-logical-device"))
        })
    })
    .flatten()
    .expect("no Map to Logical Device box is reached from a start in the golden profile");
    let draft = with_open(&*port, |m| {
        m.edit_action(&action, |a| {
            set_property(a, "logical-input-type", "input_type", "button");
            set_property(a, "logical-input-id", "int", "2");
        });
        m.open_box_draft(&action).expect("a draft")
    })
    .unwrap();
    let handle = editors.open_box_editor(draft).expect("the editor");
    (editors, port, action, handle)
}

const QML: &str = r#"
import QtQml

QtObject {
    id: root
    property int changes: 0
    property string result: run()

    function run() {
        var out = []
        picker.changed.connect(function() { root.changes++ })
        out.push(picker.choices.length + ":" + picker.choices.join("|"))
        out.push("index=" + picker.index)
        out.push("cant=" + picker.cantSendText)
        out.push("label=" + picker.missingLabel)
        picker.refresh()
        out.push("changes=" + root.changes)
        // Out of range: nothing happens (the pick is ignored).
        picker.pick(-1)
        picker.pick(2)
        picker.pick(0)
        return out.join(" ; ")
    }
}
"#;

const NAME: &str = "control_picker_model::tests::the_picker_works_in_qml_off_screen";
const CHILD: &str = "GREMLIN_CONTROL_PICKER_CHILD";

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
fn the_picker_works_in_qml_off_screen() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    // The platform is set inside Qt and asserted before any Qt work.
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_control_picker_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let (editors, port, action, handle) = open();
    backend::install(Arc::clone(&editors));
    // The editor's model: the picker's parent, and the object `pick` writes through.
    let editor = models::new_editor("map-to-logical-device", handle, 0);
    assert_ne!(editor, 0);
    let picker = super::picker_address(editor, handle);
    assert_ne!(picker, 0);
    assert_eq!(
        super::picker_address(editor, handle),
        picker,
        "the editor's one"
    );
    assert_eq!(super::picker_address(0, handle), 0, "no parent, no picker");

    let said = qml_check(QML, &[("picker", picker)]);
    assert_eq!(
        said,
        "2:Button 1|Button 2 — Fire ; index=1 ; cant=Logical Device Button 2 is not Found. ; \
         label=Button 2 ; changes=1"
    );
    // `pick(0)` (button 1) went through the identifier's rule: the action drives button 1.
    let draft = editors
        .record(handle)
        .and_then(|r| r.draft())
        .expect("the editor's draft");
    let held = with_open(&*port, |m| {
        m.draft_settings(draft)
            .and_then(|a| read_int(a, "logical-input-id"))
            .and_then(|i| i.as_i64())
    })
    .flatten();
    assert_eq!(held, Some(1));
    // The box itself still says button 2 until OK (05 S21).
    let live = with_open(&*port, |m| {
        m.action(&action)
            .and_then(|a| read_int(a, "logical-input-id"))
            .and_then(|i| i.as_i64())
    })
    .flatten();
    assert_eq!(live, Some(2));
}
