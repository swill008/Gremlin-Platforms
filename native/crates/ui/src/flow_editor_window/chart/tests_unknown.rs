// SPDX-License-Identifier: GPL-3.0-only

//! The chart's mark on a box of a kind this program doesn't have (16 S5). Fails on the old code:
//! `box_json` marked only unreadable, can't-send, looping and missing-mode boxes, so an unknown
//! kind (kept as written, passing nothing on) was drawn with no "can't run" mark.

use gremlin_core::profile_model::{LoadContext, ProfileModel};

use super::*;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

fn profile() -> String {
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs><input><device-id>{STICK}\
         </device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"s1\"><behavior>button</behavior><connect id=\"s1-u1\" to=\"u1\"/>\
         </binding></input></inputs><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay><macro-delay-source>options\
         </macro-delay-source></settings><library><action id=\"u1\" type=\"not-a-real-kind\"/>\
         </library><modes><mode>Default</mode></modes><scripts/><devices><device><device-id>\
         {STICK}</device-id><device-name>Stick</device-name></device></devices></profile>"
    )
}

/// 16 S5: the unknown box carries an error mark with the program's own words for it.
#[test]
fn an_unknown_kind_box_carries_the_cant_run_mark() {
    gremlin_actions::registry::install();
    let model = ProfileModel::load(&profile(), None, &LoadContext::default()).expect("loads");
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
        json!({"kind": "error", "text": unknown_note("not-a-real-kind")}),
        "{chart}"
    );
}
