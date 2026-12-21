// SPDX-License-Identifier: GPL-3.0-only

//! UNKNOWN-ACTION (coverage map, the old program's Unknown Action model): an action of a type
//! this program doesn't have (04 Q7) is opened by its editor like any other. The page is
//! `qml/UnknownAction.qml`, its `note` is `unknown_note` and the action's saved data is
//! untouched. Before, `qmlPath` raised `KeyError: 'future-thing'` (no entry in `qml_file`)
//! and `note` was no name the backend knew.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::sync::Arc;

use serde_json::json;

use gremlin_core::profile_model::library_ops::ItemRef;
use gremlin_core::profile_model::{InputKey, LoadContext, ProfileModel};

use super::base_calls::BaseProp;
use super::tests::FakeWorld;
use super::*;
use crate::profile_qml::fake::FakePort;

const FIXTURE: &str = include_str!("../../../core/src/action_tree/testdata/expected.json");

/// `gremlin.unknown_action.unknown_note("future-thing")`, as the old program's text reads.
pub(crate) const NOTE: &str =
    "This program has no 'future-thing' action. It is kept as it is and saved \
                    with the profile, but does nothing.";

/// A profile with an unknown action (`type="future-thing"`) under Button 1's tree, and a
/// backend over it.
pub(crate) fn open() -> (Arc<FakePort>, RustEditorBackend) {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    let text = fixture["fake"].as_str().unwrap();
    let model = ProfileModel::load(text, None, &LoadContext::default()).unwrap();
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    (port, backend)
}

/// The editors of every node of every binding: (tag, handle).
pub(crate) fn editors(port: &FakePort, backend: &RustEditorBackend) -> Vec<(String, Handle)> {
    let ats: Vec<BindingAt> = with_open(port, |m| {
        m.inputs()
            .flat_map(|i| {
                i.bindings
                    .iter()
                    .map(|b| (i.clone(), b.root_action.clone()))
                    .collect::<Vec<_>>()
            })
            .map(|(i, root)| BindingAt {
                item: ItemRef::Input(InputKey::of(&i)),
                root,
            })
            .collect()
    })
    .unwrap();
    let mut out = Vec::new();
    for at in ats {
        for node in 0..backend.tree(&at).tree().nodes().len() {
            let handle = backend.open_editor(&at, node, 0).expect("an editor");
            out.push((backend.record(handle).unwrap().tag, handle));
        }
    }
    out
}

#[test]
fn an_unknown_actions_editor_page_and_note_are_pythons() {
    let (port, backend) = open();
    let all = editors(&port, &backend);
    let (_, unknown) = all
        .iter()
        .find(|(tag, _)| tag == "future-thing")
        .expect("the unknown action has an editor");
    // The old program: `UnknownActionModel._qml_path_impl` is the program's `qml:UnknownAction.qml`.
    assert_eq!(
        backend.base_get(*unknown, BaseProp::QmlPath).unwrap(),
        Some(json!("file:///qml:UnknownAction.qml"))
    );
    assert_eq!(
        backend.base_get(*unknown, BaseProp::Note).unwrap(),
        Some(json!(NOTE))
    );
    assert_eq!(
        backend.base_get(*unknown, BaseProp::Name).unwrap(),
        Some(json!("Unknown Action"))
    );
    // The action's own warning is the same text.
    let feedback = backend
        .base_get(*unknown, BaseProp::UserFeedback)
        .unwrap()
        .unwrap();
    assert_eq!(feedback[0]["message"], json!(NOTE));
    // Only an unknown action has a note: a known one still answers KeyError.
    let (_, known) = all.iter().find(|(tag, _)| tag == "description").unwrap();
    let err = backend.base_get(*known, BaseProp::Note).unwrap_err();
    assert_eq!(err.to_string(), "not found: 'note'");
}

#[test]
fn an_unknown_action_is_saved_back_as_the_file_had_it() {
    let (port, backend) = open();
    let before = port.xml();
    assert!(before.contains("type=\"future-thing\""), "{before}");
    let all = editors(&port, &backend);
    for (_, handle) in &all {
        for prop in [
            BaseProp::QmlPath,
            BaseProp::Note,
            BaseProp::Name,
            BaseProp::Icon,
            BaseProp::UserFeedback,
            BaseProp::IsValid,
        ] {
            let _ = backend.base_get(*handle, prop);
        }
    }
    assert_eq!(port.xml(), before, "reading the editors changed the data");
    assert!(before.contains("knob"), "{before}");
}
