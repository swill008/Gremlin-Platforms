// SPDX-License-Identifier: GPL-3.0-only

//! UNKNOWN-ACTION (16 S5; coverage map, the old program's Unknown Action model): a box of a kind
//! this program doesn't have (04 Q7) is opened by its editor like any other. The page is
//! `qml/UnknownAction.qml`, its `note` is `unknown_note` and the box's saved data is untouched.
//! Its fixture is `testdata/unknown.xml`, a version 17 profile whose box `type="future-thing"`
//! keeps a `<connect>` and a `<place>`.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::sync::Arc;

use serde_json::json;

use gremlin_core::profile_model::{LoadContext, ProfileModel};

use super::base_calls::BaseProp;
use super::tests::FakeWorld;
use super::*;
use crate::profile_qml::fake::FakePort;

const FIXTURE: &str = include_str!("testdata/unknown.xml");

/// The old unknown-action note for "future-thing", as the old program's text reads.
pub(crate) const NOTE: &str =
    "This program has no 'future-thing' action. It is kept as it is and saved \
                    with the profile, but does nothing.";

/// A profile with an unknown box (`type="future-thing"`), and a backend over it.
pub(crate) fn open() -> (Arc<FakePort>, RustEditorBackend) {
    crate::binding_pages::testkit::ensure_registry();
    let model = ProfileModel::load(FIXTURE, None, &LoadContext::default()).unwrap();
    let port = Arc::new(FakePort::new(Some(model)));
    let world = Arc::new(FakeWorld {
        port: Arc::clone(&port),
        facts: json!({}),
        trace_on: Mutex::new(false),
    });
    let backend = RustEditorBackend::new(port.clone(), world);
    (port, backend)
}

/// The editors of every box of the library, each over a draft of its own: (tag, handle).
pub(crate) fn editors(port: &FakePort, backend: &RustEditorBackend) -> Vec<(String, Handle)> {
    let drafts: Vec<DraftId> = with_open(port, |m| {
        let ids: Vec<String> = m
            .library()
            .iter()
            .filter_map(|a| a.attribute("id").map(str::to_owned))
            .collect();
        ids.iter()
            .filter_map(|id| m.open_box_draft(id).ok())
            .collect()
    })
    .unwrap();
    drafts
        .into_iter()
        .map(|draft| {
            let handle = backend.open_box_editor(draft).expect("an editor");
            (backend.record(handle).unwrap().tag, handle)
        })
        .collect()
}

/// Fails today: the fixture was the deleted core action-tree file, and editors opened by a
/// binding's tree node.
#[test]
fn an_unknown_kind_opens_its_note_page() {
    let (port, backend) = open();
    let all = editors(&port, &backend);
    let (_, unknown) = all
        .iter()
        .find(|(tag, _)| tag == "future-thing")
        .expect("the unknown box has an editor");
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
    let feedback = backend
        .base_get(*unknown, BaseProp::UserFeedback)
        .unwrap()
        .unwrap();
    assert_eq!(feedback[0]["message"], json!(NOTE));
    // Only an unknown kind has a note: a known one still answers KeyError.
    let (_, known) = all.iter().find(|(tag, _)| tag == "description").unwrap();
    let err = backend.base_get(*known, BaseProp::Note).unwrap_err();
    assert_eq!(err.to_string(), "not found: 'note'");
}

#[test]
fn an_unknown_box_is_saved_back_as_the_file_had_it() {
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
    assert!(before.contains("<place"), "its place stays");
    assert!(before.contains("<connect"), "its connection stays");
}
