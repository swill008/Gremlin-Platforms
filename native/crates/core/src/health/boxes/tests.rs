// SPDX-License-Identifier: GPL-3.0-only

//! Health's box lines (16 S5, 04 S46). Old code: no check, no label.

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
const CHANGE: &str = "aaaaaaaa-0000-4000-8000-000000000002";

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

fn is_change_mode(a: &crate::profile_xml::Element) -> bool {
    a.attribute("type") == Some("change-mode")
}

/// 16 S5: a box whose settings can't be read is one line for the binding that reaches it, and
/// a Change Mode with no mode (04 S46) one more; the binding of a box that is read gets none.
#[test]
fn an_unreadable_box_and_a_change_mode_with_no_mode_are_one_line_each() {
    let model = model(|_| Vec::new());
    let lines = box_lines_of(model.document(), model.rules(), &is_change_mode, &|_| {
        Vec::new()
    });
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].check, UNREADABLE);
    assert_eq!(lines[0].start().unwrap().input_id, "1");
    assert_eq!(lines[0].boxes, [VJOY]);
    assert_eq!(lines[0].names, [action_registry::shown_name("map-to-vjoy")]);
    assert_eq!(lines[1].check, NO_MODE);
    assert_eq!(lines[1].start().unwrap().input_id, "2");
    assert_eq!(lines[1].boxes, [CHANGE]);
    let found = crate::health::box_findings(&lines);
    assert_eq!(found[0].why, UNREADABLE_WHY);
    assert_eq!(found[0].fix, UNREADABLE_FIX);
    assert_eq!(found[1].why, NO_MODE_WHY);
    assert_eq!(found[1].fix, NO_MODE_FIX);
}

/// An unfinished box (its rule finds an error) is not an unreadable one: it has its own words.
#[test]
fn an_unfinished_box_is_not_listed_as_unreadable() {
    let model = model(|_| vec!["Choose a vJoy device.".to_owned()]);
    assert!(unreadable_boxes(model.document(), model.rules().unwrap()).is_empty());
}

/// Both checks come after the loop check, with their labels and fixes.
#[test]
fn the_box_checks_have_their_labels_and_fixes() {
    assert_eq!(
        &crate::health::CHECKS[5..],
        ["loop", UNREADABLE, NO_MODE, MISSING_MODE, UNFINISHED]
    );
    assert_eq!(
        crate::health::label(UNFINISHED),
        "Unfinished and loose parts"
    );
    assert_eq!(
        crate::health::fix(UNFINISHED),
        "Open it in the Binding Flow Editor"
    );
    assert_eq!(crate::health::label(MISSING_MODE), MISSING_MODE_LABEL);
    assert_eq!(crate::health::fix(MISSING_MODE), MISSING_MODE_FIX);
    assert_eq!(
        crate::health::label(UNREADABLE),
        "Box settings can't be read"
    );
    assert_eq!(crate::health::fix(UNREADABLE), UNREADABLE_FIX);
    assert_eq!(crate::health::label(NO_MODE), NO_MODE_LABEL);
    assert_eq!(crate::health::fix(NO_MODE), NO_MODE_FIX);
}

/// 04 S46: a Change Mode naming modes the profile doesn't have is one line on the binding that
/// reaches it, with the box warning's own sentence (one mode, then two); a box naming only modes
/// the profile has gets none. Fails on the old code: no such check.
#[test]
fn a_change_mode_naming_missing_modes_is_one_line_with_its_sentence() {
    let model = model(|_| Vec::new());
    let tail = "Make {} in Manage Modes or pick another mode.";
    let named = |names: &'static [&'static str]| {
        move |a: &crate::profile_xml::Element| {
            if a.attribute("id") == Some(CHANGE) {
                names.iter().map(|n| (*n).to_owned()).collect()
            } else {
                Vec::new()
            }
        }
    };
    let lines = |names: &'static [&'static str]| {
        box_lines_of(model.document(), model.rules(), &|_| false, &named(names))
            .into_iter()
            .filter(|l| l.check == MISSING_MODE)
            .collect::<Vec<_>>()
    };
    assert!(lines(&["Default"]).is_empty(), "a mode the profile has");
    let one = lines(&["Missing One"]);
    assert_eq!(one.len(), 1, "{one:?}");
    assert_eq!(one[0].start().unwrap().input_id, "2");
    assert_eq!(one[0].boxes, [CHANGE]);
    let found = crate::health::box_findings(&one);
    assert_eq!(
        found[0].why,
        format!(
            "Mode 'Missing One' isn't in this profile. {}",
            tail.replace("{}", "it")
        )
    );
    assert_eq!(found[0].fix, MISSING_MODE_FIX);
    let two = crate::health::box_findings(&lines(&["Gone A", "Gone B"]));
    assert_eq!(
        two[0].why,
        format!(
            "Modes 'Gone A' and 'Gone B' aren't in this profile. {}",
            tail.replace("{}", "them")
        )
    );
}

const DESCRIPTION: &str = "aaaaaaaa-0000-4000-8000-000000000003";

/// L7 a (2026-12-25, "approved. lets build that.": "the Health list names them"): an unfinished
/// box is one "Unfinished and loose parts" line on the row of the binding that reaches it, with
/// its first problem; a loose leader one on the row of the box it is attached to. Fails on the
/// old code: no such check, so Health named neither.
#[test]
fn unfinished_boxes_and_loose_leaders_are_lines_on_their_bindings_rows() {
    let file = FILE.replace(
        "</profile>",
        &format!(
            r#"<leaders><leader id="c9" from="{DESCRIPTION}" point="out" in-x="610" in-y="350"/></leaders></profile>"#
        ),
    );
    let ctx = LoadContext {
        rules: Some(rules(|_| vec!["Choose a vJoy device.".to_owned()])),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&file, None, &ctx).unwrap();
    let lines: Vec<BoxLine> =
        box_lines_of(model.document(), model.rules(), &|_| false, &|_| Vec::new())
            .into_iter()
            .filter(|l| l.check == UNFINISHED)
            .collect();
    assert_eq!(lines.len(), 2, "{lines:?}");
    assert_eq!(lines[0].start().unwrap().input_id, "1");
    assert_eq!(lines[0].boxes, [VJOY]);
    assert_eq!(
        lines[0].words,
        ["Unfinished box: Map to vJoy - Choose a vJoy device."]
    );
    assert_eq!(lines[1].start().unwrap().input_id, "3");
    assert!(
        lines[1].words[0].starts_with("Loose leader from "),
        "{lines:?}"
    );
    let found = crate::health::box_findings(&lines);
    assert!(found[1].why.contains("leader"), "{found:?}");
    assert_eq!(found[1].fix, UNFINISHED_FIX);
}

/// 04 S111 (to-do 272 L25 a, the user: "approved"): the parts no binding reaches are one line on
/// an "in <mode>" row: an unfinished box nothing leads to (in its lane's mode) and a leader with
/// both ends free (in the profile's first mode), counted as the other lines are. Fails on the
/// old code: such parts had no row and were not listed (gap G-04-UNFINISHED-NO-ROW).
#[test]
fn parts_no_binding_reaches_are_one_line_on_their_modes_row() {
    let lost = r#"<action id="aaaaaaaa-0000-4000-8000-000000000009" type="map-to-vjoy"><property type="string"><name>action-label</name><value>Map to vJoy</value></property><property type="activation-mode"><name>activation-mode</name><value>both</value></property></action>
</library>"#;
    let file = FILE.replace("</library>", lost).replace(
        "</profile>",
        r#"<leaders><leader id="c8" out-x="10" out-y="20" in-x="200" in-y="20"/></leaders></profile>"#,
    );
    let ctx = LoadContext {
        rules: Some(rules(|_| vec!["Choose a vJoy device.".to_owned()])),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&file, None, &ctx).unwrap();
    let lines = box_lines_of(model.document(), model.rules(), &|_| false, &|_| Vec::new());
    let on_mode: Vec<&BoxLine> = lines.iter().filter(|l| l.mode().is_some()).collect();
    assert_eq!(on_mode.len(), 1, "{lines:?}");
    let line = on_mode[0];
    assert_eq!(line.check, UNFINISHED);
    assert_eq!(line.mode(), Some("Default"));
    assert!(line.start().is_none());
    assert_eq!(line.boxes, ["aaaaaaaa-0000-4000-8000-000000000009"]);
    assert_eq!(
        line.words,
        [
            "Unfinished box: Map to vJoy - Choose a vJoy device.",
            "Loose leader: both ends are free, so it carries nothing.",
        ]
    );
    // The binding's own line stays on its row; the mode line counts like the rest.
    assert!(lines
        .iter()
        .any(|l| l.check == UNFINISHED && l.start().is_some_and(|s| s.input_id == "1")));
    let found = crate::health::box_findings(&lines);
    assert_eq!(found.len(), lines.len());
}

/// 44 a: a cut binding is one "Unfinished and loose parts" line on its own row, with no rules
/// and no loose leader needed (G3's status line). Fails without the line: a cut was no finding.
#[test]
fn a_cut_binding_is_a_line_on_its_row() {
    let mut profile = crate::profile_xml::read(FILE).unwrap();
    assert!(box_lines_of(&profile, None, &|_| false, &|_| Vec::new()).is_empty());
    profile.inputs[1].bindings[0]
        .gate_leaders
        .get_mut(crate::flow::Gate::Claim)
        .cut = Some(crate::flow::GateCut::Gone);
    let lines = box_lines_of(&profile, None, &|_| false, &|_| Vec::new());
    assert_eq!(
        lines.len(),
        1,
        "{:?}",
        lines.iter().map(|l| &l.words).collect::<Vec<_>>()
    );
    let line = &lines[0];
    assert_eq!(line.check, UNFINISHED);
    assert_eq!(line.start().map(|s| s.input_id.as_str()), Some("2"));
    assert_eq!(
        line.words,
        ["Button 2: the leader into its Claim gate is detached."]
    );
}
