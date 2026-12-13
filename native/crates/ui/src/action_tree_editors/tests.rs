// SPDX-License-Identifier: GPL-3.0-only

//! The binding model's `rootAction` and the editors of its tree in a real QML engine on the
//! off-screen application (the platform set inside Qt and asserted first): the root editor
//! and its children answer from the profile, and an edit of the tree (an editor's
//! `removeAction`, the binding's Treat as) makes the editors again and sends
//! `rootActionChanged`.
//!
//! One test, run in its own process: Qt allows one application per process and every call
//! from the thread that made it (QMLPROFILE-QT-TESTS).

use std::sync::Arc;

use serde_json::Value;

use gremlin_core::event::InputType;
use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{CreateEnv, InputKey, ProfileModel};
use gremlin_core::profile_xml::Element;
use gremlin_ui_shim::app_ffi::app_shim;

use crate::action_editor_backend::{self as backend, EditorWorld, RustEditorBackend};
use crate::profile_qml::bindings::BindingAt;
use crate::profile_qml::fake::FakePort;
use crate::profile_qml::{self as rules};
use crate::profile_qml_model::{new_input_item, qml_check, register_types};

/// The program's world, with the Qt half this module gives.
struct World;

impl EditorWorld for World {
    fn device_name(&self, guid: &str) -> String {
        guid.to_owned()
    }
    fn input_label(&self, kind: InputType, ident: i64, _guid: &str) -> String {
        format!("{} {ident}", kind.name())
    }
    fn action_priorities(&self) -> Value {
        Value::Array(Vec::new())
    }
    fn actions_for(&self, _behavior: InputType) -> Vec<(String, String)> {
        Vec::new()
    }
    fn plugin_file(&self, relative: &str) -> String {
        format!("core_plugins:{relative}")
    }
    fn qml_file(&self, relative: &str) -> String {
        format!("qml:{relative}")
    }
    fn create_env(&self, _behavior: InputType) -> CreateEnv {
        CreateEnv::default()
    }
    fn start_new(&self, _m: &mut ProfileModel, _tag: &str, _action: &str, _item: &ItemRef) {}
    fn action_feedback(&self, _model: &ProfileModel, _action: &Element) -> Vec<Value> {
        Vec::new()
    }
    fn trace(&self, _control: &str, _text: &str) {}
    fn trace_on(&self) -> bool {
        false
    }
    fn later(&self, _name: &str, _arg: i64) {}
    fn binding_redrawn(&self, at: &BindingAt) {
        super::redrawn(at);
    }
    fn editor_objects(&self, at: &BindingAt, nodes: &[usize]) -> Vec<u64> {
        super::objects(at, nodes)
    }
}

const QML: &str = r#"
import QtQml
import Gremlin.Profile 1.0

QtObject {
    property InputItemBindingModel binding: null
    property InputItemBindingModel axisBinding: null
    property int changes: 0
    property int axisChanges: 0

    function row(model, r, role) { return model.data(model.index(r, 0), role) }
    function names(list) { return list.map(function(e) { return e.name }).join(",") }

    property string result: {
        var out = []
        binding = row(buttonItem, 0, 257)
        binding.rootActionChanged.connect(function() { changes++ })
        var root = binding.rootAction
        out.push("root=" + (root !== null) + ":" + root.name + ":" + root.sequenceIndex)
        out.push("same=" + (binding.rootAction === root))
        var kids = root.getActions("children")
        out.push("children=" + names(kids))
        out.push("child=" + kids[1].sequenceIndex + ":" + kids[1].actionBehavior)
        root.removeAction(1)
        out.push("changes=" + changes + ":" + (binding.rootAction !== root))
        out.push("now=" + names(binding.rootAction.getActions("children")))
        axisBinding = row(axisItem, 0, 257)
        axisBinding.rootActionChanged.connect(function() { axisChanges++ })
        out.push("axis=" + axisBinding.rootAction.getActions("children").length)
        axisBinding.behavior = "button"
        out.push("treatAs=" + axisChanges + ":" + axisBinding.rootAction.getActions("children").length
                 + ":" + axisBinding.rootAction.actionBehavior)
        return out.join(" ")
    }
}
"#;

const NAME: &str =
    "action_tree_editors::tests::the_binding_models_editors_follow_its_tree_off_screen";
const CHILD: &str = "GREMLIN_ACTION_TREE_EDITORS_CHILD";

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
fn the_binding_models_editors_follow_its_tree_off_screen() {
    if std::env::var_os(CHILD).is_none() {
        in_own_process();
        return;
    }
    if app_shim::app_platform_name().is_empty() {
        let args = vec!["gremlin_ui_action_tree_test.exe".to_owned()];
        assert_ne!(app_shim::app_create(&args, false, "offscreen"), 0);
    }
    assert_eq!(app_shim::app_platform_name(), "offscreen");

    let port = Arc::new(FakePort::with_file("actions_all.xml"));
    rules::install(port.clone());
    let editors = Arc::new(RustEditorBackend::new(port.clone(), Arc::new(World)));
    backend::install(editors.clone());
    register_types();

    let stick = "11111111-1111-4111-8111-111111111111";
    let button = InputKey::new(stick, InputType::JoystickButton, 1, "Default");
    let axis = InputKey::new(stick, InputType::JoystickAxis, 1, "Default");
    let objects = [
        ("buttonItem", new_input_item(0, ItemRef::Input(button), 4)),
        ("axisItem", new_input_item(0, ItemRef::Input(axis), 6)),
    ];
    let result = qml_check(QML, &objects);
    backend::uninstall();
    rules::uninstall();
    assert_eq!(
        result,
        [
            "root=true:Root:0",
            "same=true",
            "children=Description,Map to vJoy,Tempo,Double Tap",
            "child=2:button",
            "changes=1:true",
            "now=Map to vJoy,Tempo,Double Tap",
            "axis=5",
            "treatAs=1:0:button",
        ]
        .join(" ")
    );
    // The removal reached the profile: the root's container lost the Description.
    let xml = port.xml();
    assert!(!xml.contains(
        "<action-id>0cc10f87-1b31-5ea8-b192-176a1a13b743</action-id>\n                <action-id>f5380bc0"
    ));
}
