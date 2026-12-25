// SPDX-License-Identifier: GPL-3.0-only

//! The chart's mark on an unfinished box (04 S11, 05 S45; to-do 271, the user 2026-12-25:
//! "approved. lets build that.", L7 a: each broken box shows its red error mark with its first
//! problem in the tool tip). Fails on the old code: `box_json` gave an unfinished box no mark,
//! because a save left it out.

use std::sync::Arc;

use gremlin_core::profile_model::{LoadContext, ProfileModel};

use super::*;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Button 1 reaches a Load Profile with no file.
fn profile() -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{STICK}\
         </device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"s1\"><behavior>button</behavior><connect id=\"s1-u1\" to=\"u1\"/>\
         </binding></input></inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay><macro-delay-source>options\
         </macro-delay-source></settings><library><action id=\"u1\" type=\"load-profile\">\
         <property type=\"string\"><name>load-profile</name><value></value></property>\
         <property type=\"activation-mode\"><name>activation-mode</name><value>press</value>\
         </property></action></library><modes><mode>Default</mode></modes><scripts/><devices>\
         <device><device-id>{STICK}</device-id><device-name>Stick</device-name></device>\
         </devices></profile>"
    )
}

/// The unfinished box carries the error mark with its rule's first problem.
#[test]
fn an_unfinished_box_has_the_red_mark_with_its_first_problem() {
    gremlin_actions::registry::install();
    let rules = gremlin_actions::validity::rules();
    let ctx = LoadContext {
        rules: Some(Arc::new(rules.clone())),
        ..LoadContext::default()
    };
    let model = ProfileModel::load(&profile(), None, &ctx).expect("loads");
    let first = rules
        .errors(model.action("u1").unwrap())
        .into_iter()
        .next()
        .expect("a Load Profile with no file is unfinished");
    let known = Known {
        facts: None,
        run: FlowRunState::default(),
        values: Default::default(),
        text: Default::default(),
        wraps: Default::default(),
        names: None,
    };
    let chart = build(&model, &known, &View::everything(), "").json;
    let found = chart["boxes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|b| b["id"] == "u1")
        .unwrap_or_else(|| panic!("no box u1: {chart}"));
    assert_eq!(
        found["mark"],
        json!({"kind": "error", "text": first}),
        "{chart}"
    );
}
