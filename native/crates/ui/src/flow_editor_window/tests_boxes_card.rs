// SPDX-License-Identifier: GPL-3.0-only

//! The several-box window (16 S83 for several boxes, 16 S87; contract 3.9 under question 3 a,
//! 5.4's `boxes_card` rows), over the real path of [`super::tests_values`]' env. Every test
//! fails on the code before EDIT-RULES: there was no `boxes_card` module.

use serde_json::{json, Value};

use super::tests::parsed;
use super::tests_values::{editor, env, shown};
use super::Dialog;

fn three() -> Vec<String> {
    vec!["osc1".to_owned(), "osc2".to_owned(), "osc3".to_owned()]
}

fn field<'a>(answer: &'a Value, key: &str) -> &'a Value {
    answer["fields"]
        .as_array()
        .and_then(|all| all.iter().find(|f| f["key"] == key))
        .unwrap_or(&Value::Null)
}

/// C-8: the boxes' different addresses and Max show "(mixed)"; Max set to 2.0 and OK is one
/// step "Edit 3 boxes" that sets every Max and keeps each box's own address.
#[test]
fn mixed_fields_stay_unless_changed() {
    let env = env();
    let mut ed = editor(&env);
    let answer = parsed(&ed.boxes_edit(&three()));
    assert_eq!(answer["title"], "Edit Settings of 3 Boxes · Send OSC");
    assert_eq!(field(&answer, "address")["mixed"], true, "{answer}");
    assert_eq!(field(&answer, "max")["mixed"], true, "{answer}");
    assert!(
        field(&answer, "values").is_null(),
        "a Card value is no field"
    );
    assert!(
        field(&answer, "target_address").is_null(),
        "a shared item is no field"
    );
    assert_eq!(ed.boxes_set("max", &json!(2.0)), "");
    assert_eq!(ed.boxes_ok(), "");
    assert_eq!(env.undo_label().as_deref(), Some("Edit 3 boxes"));
    for id in ["osc1", "osc2", "osc3"] {
        assert_eq!(shown(&mut ed, id, "max"), "2.00", "{id}");
    }
    assert_eq!(shown(&mut ed, "osc1", "address"), "/mixer/fader1");
    assert_eq!(shown(&mut ed, "osc2", "address"), "/b");
    assert_eq!(shown(&mut ed, "osc3", "address"), "/c");
    assert!(!ed.settings_open());
}

/// 3.9, 16 S87: two boxes behind one start (Button 1's start also connected to osc2) are
/// written together: OK checks every draft first and then writes them all as one step, so the
/// first box's write never makes the second's draft look outdated. Fails on the old code: OK
/// checked each draft just before writing it, after the one before was written, and refused
/// "This input was changed while its action editor was open.".
#[test]
fn boxes_behind_one_start_are_written_together() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(super::tests_leaders::draw(&mut ed, "s1", "", "osc2"), "");
    let two = vec!["osc1".to_owned(), "osc2".to_owned()];
    assert!(parsed(&ed.boxes_edit(&two))["fields"].is_array());
    assert_eq!(ed.boxes_set("max", &json!(2.0)), "");
    assert_eq!(ed.boxes_ok(), "");
    assert_eq!(env.undo_label().as_deref(), Some("Edit 2 boxes"));
    assert_eq!(shown(&mut ed, "osc1", "max"), "2.00");
    assert_eq!(shown(&mut ed, "osc2", "max"), "2.00");
    assert!(!ed.settings_open());
}

/// 16 S87: a box changed elsewhere after the window opened refuses the whole OK; nothing
/// changes and the window stays open.
#[test]
fn one_refusal_refuses_the_whole_step() {
    let env = env();
    let mut ed = editor(&env);
    assert!(parsed(&ed.boxes_edit(&three()))["fields"].is_array());
    assert_eq!(ed.value_set("osc2", "address", &json!("/z"), false), "");
    let before = env.port.xml();
    assert_eq!(ed.boxes_set("max", &json!(2.0)), "");
    assert_eq!(
        ed.boxes_ok(),
        "This input was changed while its action editor was open."
    );
    assert_eq!(env.port.xml(), before);
    assert!(matches!(ed.dialog(), Some(Dialog::Boxes { .. })));
    assert!(ed.settings_open());
}

/// 3.9: the window holds one draft per box from `boxes_edit` on; closing it discards them all.
#[test]
fn the_drafts_open_at_boxes_edit() {
    let env = env();
    let mut ed = editor(&env);
    assert!(parsed(&ed.boxes_edit(&three()))["fields"].is_array());
    match ed.dialog() {
        Some(Dialog::Boxes { boxes, .. }) => {
            let ids: Vec<&str> = boxes.iter().map(|(id, _)| id.as_str()).collect();
            assert_eq!(ids, ["osc1", "osc2", "osc3"]);
            let open = env.with(|m| boxes.iter().all(|(_, d)| m.draft_settings(*d).is_some()));
            assert!(open, "every draft is open");
        }
        other => panic!("no several-box window: {other:?}"),
    }
    assert!(ed.settings_open());
    ed.closing();
    assert!(ed.dialog().is_none());
    assert!(!ed.settings_open(), "every draft is discarded");
    assert_eq!(env.undo_label(), None);
}

/// S6: the activation field is `{"value": bool}` when the boxes agree and `{"mixed": true}`
/// when they differ, never a bare bool or the word "mixed" (the QML shows checked, unchecked,
/// partly checked from exactly this). Send OSC is Both and Change Mode is Press, so Press
/// agrees and Release is mixed. Fails on the old code: there was no several-box window.
#[test]
fn activation_is_a_value_or_mixed() {
    let env = env();
    let mut ed = editor(&env);
    let same = parsed(&ed.boxes_edit(&["osc1".to_owned(), "osc2".to_owned()]));
    assert_eq!(
        same["activation"]["press"],
        json!({ "value": true }),
        "{same}"
    );
    assert_eq!(
        same["activation"]["release"],
        json!({ "value": true }),
        "{same}"
    );
    ed.closing();
    let differ = parsed(&ed.boxes_edit(&["osc1".to_owned(), "cm1".to_owned()]));
    assert_eq!(
        differ["activation"]["press"],
        json!({ "value": true }),
        "{differ}"
    );
    assert_eq!(
        differ["activation"]["release"],
        json!({ "mixed": true }),
        "{differ}"
    );
    ed.closing();
}
