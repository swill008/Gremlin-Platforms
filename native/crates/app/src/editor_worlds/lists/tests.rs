// SPDX-License-Identifier: GPL-3.0-only

//! The editors' selection lists and identifier objects over the fake Qt objects.

use serde_json::json;

use gremlin_core::profile_model::{InputKey, ItemRef};
use gremlin_ui::action_editor_backend::rest_world::PickerFacts;
use gremlin_ui::action_editor_backend::Record;
use gremlin_ui::profile_qml::bindings::BindingAt;

use super::*;
use crate::editor_worlds::objects::FakeObjects;

/// A picker source that answers one fixed set of facts.
struct Source(PickerFacts);

impl PickerSource for Source {
    fn facts(&self, _: &Record, _: InputType, _: i64, _: Option<&str>) -> PickerFacts {
        self.0.clone()
    }
}

fn record(handle: Handle) -> Record {
    Record {
        handle,
        tag: "map-to-logical-device".to_owned(),
        at: BindingAt {
            item: ItemRef::Input(InputKey::new("x", InputType::JoystickButton, 1, "Default")),
            root: "root".to_owned(),
        },
        node: 0,
        parent: None,
        action: "a".to_owned(),
        enumeration_index: 0,
        pending: None,
        released: Vec::new(),
    }
}

fn strings(items: &[&str]) -> Vec<String> {
    items.iter().map(|s| (*s).to_owned()).collect()
}

fn over() -> (Arc<FakeObjects>, AppLists, AppIdentifiers) {
    let objects = Arc::new(FakeObjects::default());
    objects.add_editor(7, 700);
    let lists = AppLists::new(Arc::clone(&objects) as _);
    let facts = PickerFacts {
        controls: vec![
            (1, "Button 1".to_owned()),
            (2, "Button 2 — Fire".to_owned()),
        ],
        own: Some((InputType::JoystickButton, 2)),
        missing: false,
    };
    let ids = AppIdentifiers::new(Arc::clone(&objects) as _, Arc::new(Source(facts)));
    (objects, lists, ids)
}

// reuse_or_replace_selection_model: the held list when it holds the same entries.
#[test]
fn the_same_entries_are_the_same_list_and_other_entries_a_new_one_with_the_old_deleted() {
    let (objects, lists, _) = over();
    let (labels, values) = (strings(&["A", "B"]), strings(&["a", "b"]));
    let first = lists.reuse_or_replace(7, "actions", &labels, &values, &[]);
    assert_eq!(objects.parent_of(first), Some(700), "owned by the editor");
    assert_eq!(lists.held(7, "actions"), Some(first));
    assert_eq!(
        lists.reuse_or_replace(7, "actions", &labels, &values, &[]),
        first
    );
    assert!(objects.deleted().is_empty());
    // QML picks "b"; new entries that still have "b" keep it selected.
    objects.pick(first, 1);
    let (labels, values) = (strings(&["C", "B"]), strings(&["c", "b"]));
    let second = lists.reuse_or_replace(7, "actions", &labels, &values, &[]);
    assert_ne!(second, first);
    assert_eq!(objects.deleted(), [first], "the old list is deleted later");
    assert_eq!(lists.selection(7, "actions"), Some(1));
    // Entries without it: the first row.
    let third = lists.reuse_or_replace(7, "actions", &strings(&["X"]), &strings(&["x"]), &[]);
    assert_eq!(lists.selection(7, "actions"), Some(0));
    assert_eq!(objects.list(third).unwrap().1, ["x"]);
}

#[test]
fn a_list_is_the_editors_own_by_key() {
    let (_, lists, _) = over();
    assert_eq!(lists.held(7, "actions"), None);
    assert_eq!(lists.selection(7, "actions"), None);
    let one = lists.reuse_or_replace(7, "actions", &strings(&["A"]), &strings(&["a"]), &[]);
    let other = lists.reuse_or_replace(7, "modes", &strings(&["A"]), &strings(&["a"]), &[]);
    assert_ne!(one, other);
    assert_eq!(lists.held(8, "actions"), None, "another editor has none");
}

#[test]
fn replace_puts_in_a_new_list_with_the_row_chosen() {
    let (objects, lists, _) = over();
    let old = lists.reuse_or_replace(
        7,
        "actions",
        &strings(&["A", "B"]),
        &strings(&["a", "b"]),
        &[],
    );
    let new = lists.replace(
        7,
        "actions",
        &strings(&["A", "B"]),
        &strings(&["a", "b"]),
        &[],
        1,
    );
    assert_ne!(new, old);
    assert_eq!(objects.deleted(), [old]);
    assert_eq!(lists.selection(7, "actions"), Some(1));
    assert_eq!(lists.held(7, "actions"), Some(new));
}

#[test]
fn an_identifier_is_made_for_the_editor_and_read_back() {
    let (objects, _, ids) = over();
    let address = ids.make(
        7,
        Some("f0af472f-8e17-493b-a1eb-7333ee8543f2"),
        Some(InputType::JoystickButton),
        &json!(3),
    );
    assert_eq!(objects.parent_of(address), Some(700));
    let fields = ids.fields(address).unwrap();
    assert_eq!(fields.kind, Some(InputType::JoystickButton));
    assert_eq!(fields.id, json!(3));
    ids.set_fields(
        address,
        IdFields {
            guid: None,
            kind: Some(InputType::JoystickAxis),
            id: json!(2),
        },
    );
    assert_eq!(
        ids.fields(address).unwrap().kind,
        Some(InputType::JoystickAxis)
    );
    assert_eq!(ids.fields(4242), None, "no such object");
}

#[test]
fn an_axis_pair_has_one_view_per_axis_made_when_first_asked() {
    let (_, _, ids) = over();
    let one = ids.view(7, 1);
    assert_eq!(ids.view(7, 1), one);
    assert_ne!(ids.view(7, 2), one);
    assert_ne!(ids.view(8, 1), one, "another editor's own");
    let fields = ids.fields(one).unwrap();
    assert_eq!(
        (fields.guid, fields.kind, fields.id),
        (None, None, Value::Null)
    );
}

// The old program's `ControlPicker(self)` is made with the editor, a child of it, and is the editor's
// one for its life.
#[test]
fn the_control_picker_is_the_editors_own_child_made_once() {
    let (objects, _, ids) = over();
    let picker = ids.control_picker(&record(7));
    assert_ne!(picker, 0);
    assert_eq!(objects.parent_of(picker), Some(700), "owned by the editor");
    assert_eq!(
        ids.control_picker(&record(7)),
        picker,
        "the same object again"
    );
}

#[test]
fn an_editor_with_no_object_has_no_picker() {
    let (_, _, ids) = over();
    assert_eq!(ids.control_picker(&record(8)), 0);
}

#[test]
fn the_pickers_facts_are_the_programs() {
    let (_, _, ids) = over();
    let facts = ids.picker_facts(&record(7), InputType::JoystickButton, 1, None);
    assert_eq!(facts.controls.len(), 2);
    assert_eq!(facts.own, Some((InputType::JoystickButton, 2)));
}
