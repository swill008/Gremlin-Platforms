// SPDX-License-Identifier: GPL-3.0-only

//! The chart's mark on a Change Mode that names a mode the profile doesn't have (04 S46).
//! Fails on the old code: the box carried no mark, so the chart showed it as fine.

use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::Value;

use super::*;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

fn prop(name: &str, value: &str) -> String {
    format!("<property type=\"string\"><name>{name}</name><value>{value}</value></property>")
}

/// Button 1 connected to a Change Mode (id `cm`) that switches to `target`.
fn profile(target: &str) -> String {
    let library = format!(
        "<action id=\"cm\" type=\"change-mode\">{}<target-mode>{}</target-mode>{}</action>",
        prop("change-type", "switch"),
        prop("name", target),
        prop("activation-mode", "both"),
    );
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{STICK}\
         </device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"s1\"><behavior>button</behavior><connect id=\"s1-cm\" to=\"cm\"/>\
         </binding></input></inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay><macro-delay-source>options\
         </macro-delay-source></settings><library>{library}</library><modes><mode>Default\
         </mode></modes><scripts/><devices><device><device-id>{STICK}</device-id>\
         <device-name>Stick</device-name></device></devices></profile>"
    )
}

fn mark_of_box(target: &str) -> Value {
    gremlin_actions::registry::install();
    let model = ProfileModel::load(&profile(target), None, &LoadContext::default()).expect("loads");
    let known = Known {
        facts: None,
        run: FlowRunState::default(),
        values: Default::default(),
        text: Default::default(),
        wraps: Default::default(),
        names: None,
    };
    let chart = build(&model, &known, &View::everything(), "").json;
    let boxes = chart["boxes"].as_array().expect("boxes");
    boxes
        .iter()
        .find(|b| b["id"] == "cm")
        .unwrap_or_else(|| panic!("no box cm: {chart}"))["mark"]
        .clone()
}

/// A Change Mode naming a mode the profile lacks is marked with a warning and Health's
/// sentence; one naming a mode it has is not marked.
#[test]
fn a_change_mode_naming_a_missing_mode_gets_a_warning_mark_with_the_sentence() {
    let mark = mark_of_box("Ghost");
    assert_eq!(mark["kind"], "warning", "{mark}");
    let text = mark["text"].as_str().unwrap_or_default();
    assert!(text.contains("'Ghost'"), "{text}");
    assert_eq!(
        text,
        gremlin_core::health::boxes::missing_modes_text(&["Ghost".to_owned()])
    );
    assert!(mark_of_box("Default").is_null());
}
