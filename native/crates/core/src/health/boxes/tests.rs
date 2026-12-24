// SPDX-License-Identifier: GPL-3.0-only

//! Health's box lines (16 S5). Old code: no check, no label.

use std::sync::Arc;

use super::*;
use crate::profile_model::{ActionRules, LoadContext};

const FILE: &str = r#"<profile version="17"><inputs>
<input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>
<binding id="11111111-0000-4000-8000-000000000001"><behavior>button</behavior><connect id="cccccccc-0000-4000-8000-000000000001" to="aaaaaaaa-0000-4000-8000-000000000001"/></binding></input>
<input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>2</input-id>
<binding id="11111111-0000-4000-8000-000000000002"><behavior>button</behavior><connect id="cccccccc-0000-4000-8000-000000000002" to="aaaaaaaa-0000-4000-8000-000000000002"/></binding></input>
<input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>3</input-id>
<binding id="11111111-0000-4000-8000-000000000003"><behavior>button</behavior><connect id="cccccccc-0000-4000-8000-000000000003" to="aaaaaaaa-0000-4000-8000-000000000003"/></binding></input>
</inputs><library>
<action id="aaaaaaaa-0000-4000-8000-000000000001" type="map-to-vjoy"><property type="string"><name>action-label</name><value>Map to vJoy</value></property><property type="activation-mode"><name>activation-mode</name><value>both</value></property></action>
<action id="aaaaaaaa-0000-4000-8000-000000000002" type="change-mode"><property type="string"><name>action-label</name><value>Change Mode</value></property><property type="activation-mode"><name>activation-mode</name><value>both</value></property></action>
<action id="aaaaaaaa-0000-4000-8000-000000000003" type="description"><property type="string"><name>action-label</name><value>Description</value></property><property type="activation-mode"><name>activation-mode</name><value>both</value></property></action>
</library><settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings><modes><mode>Default</mode></modes></profile>"#;

const VJOY: &str = "aaaaaaaa-0000-4000-8000-000000000001";

/// Rules where Map to vJoy's settings can't be read (its hook can't load it), Change Mode and
/// Description are read.
fn rules(vjoy_rule: fn(&crate::profile_xml::Element) -> Vec<String>) -> Arc<ActionRules> {
    let mut rules = ActionRules::new();
    rules.register("map-to-vjoy", "Map to vJoy", vjoy_rule);
    rules.register_writer("map-to-vjoy", |_, _| None);
    rules.register_writer("change-mode", |a, _| Some(a.clone()));
    rules.register_writer("description", |a, _| Some(a.clone()));
    Arc::new(rules)
}

fn model(vjoy_rule: fn(&crate::profile_xml::Element) -> Vec<String>) -> ProfileModel {
    let ctx = LoadContext {
        rules: Some(rules(vjoy_rule)),
        ..LoadContext::default()
    };
    ProfileModel::load(FILE, None, &ctx).unwrap()
}

/// 16 S5: a box whose settings can't be read is one line for the binding that reaches it; the
/// bindings of boxes that are read get none.
#[test]
fn an_unreadable_box_is_one_line() {
    let model = model(|_| Vec::new());
    let lines = box_lines_of(model.document(), model.rules());
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].check, UNREADABLE);
    assert_eq!(lines[0].start.input_id, "1");
    assert_eq!(lines[0].boxes, [VJOY]);
    assert_eq!(lines[0].names, [action_registry::shown_name("map-to-vjoy")]);
    let found = crate::health::box_findings(&lines);
    assert_eq!(found[0].why, UNREADABLE_WHY);
    assert_eq!(found[0].fix, UNREADABLE_FIX);
}

/// An unfinished box (its rule finds an error) is not an unreadable one: it has its own words.
#[test]
fn an_unfinished_box_is_not_listed_as_unreadable() {
    let model = model(|_| vec!["Choose a vJoy device.".to_owned()]);
    assert!(unreadable_boxes(model.document(), model.rules().unwrap()).is_empty());
}

/// The check comes after the loop check, with its label and fix.
#[test]
fn the_box_checks_have_their_labels_and_fixes() {
    assert_eq!(&crate::health::CHECKS[5..], ["loop", UNREADABLE]);
    assert_eq!(
        crate::health::label(UNREADABLE),
        "Box settings can't be read"
    );
    assert_eq!(crate::health::fix(UNREADABLE), UNREADABLE_FIX);
}
