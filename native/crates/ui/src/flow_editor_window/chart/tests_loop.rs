// SPDX-License-Identifier: GPL-3.0-only

//! The chart's loop mark (16 S79): a connection's `loop_back` is the layout's own mark
//! (`Laid::loop_backs`), so it is on the connection the shown view draws going back. Fails on
//! the old code: the mark came from a second walk over every start in the profile's order
//! (`FlowGraph::loop_backs`), which in Button 2's view below marked w2 -> w1, a connection that
//! view draws going forward, and left w1 -> w2, drawn going back, plain.

use gremlin_core::profile_model::{LoadContext, ProfileModel};
use serde_json::Value;

use super::*;

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// Button `n` of the Stick in Default, its start `start` connected to `to`.
fn button(n: u32, start: &str, to: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>{n}</input-id><binding id=\"{start}\"><behavior>button</behavior>\
         <connect id=\"{start}-{to}\" to=\"{to}\"/></binding></input>"
    )
}

/// A Wait box connected to `to`.
fn wait(id: &str, to: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"wait\">\
         <property type=\"int\"><name>wait-ms</name><value>200</value></property>\
         <property type=\"string\"><name>repeat-mode</name><value>hold</value></property>\
         <connect id=\"{id}-{to}\" point=\"out\" to=\"{to}\"/></action>"
    )
}

/// Buttons 1 and 2 enter the loop w1 -> w2 -> w1, Button 1 at w1 and Button 2 at w2.
fn profile() -> String {
    let inputs = [button(1, "s1", "w1"), button(2, "s2", "w2")].concat();
    let library = [wait("w1", "w2"), wait("w2", "w1")].concat();
    format!(
        "<?xml version=\"1.0\" ?><profile version=\"17\"><inputs>{inputs}</inputs><settings>\
         <startup-mode>Last Active</startup-mode><macro-default-delay>0.05</macro-default-delay>\
         <macro-delay-source>options</macro-delay-source></settings><library>{library}</library>\
         <modes><mode>Default</mode></modes><scripts/><devices><device><device-id>{STICK}\
         </device-id><device-name>Stick</device-name></device></devices></profile>"
    )
}

fn connection<'c>(chart: &'c Value, id: &str) -> &'c Value {
    chart["leaders"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"] == id)
        .unwrap_or_else(|| panic!("no connection {id}: {chart}"))
}

/// 16 S63, S79, map gap BF-W1-25 (a), D-16-NO-BANDS: the view of everything walks Button 1 first,
/// so w2 -> w1 is drawn going back and marked; Button 2's view is that layout with the rest left
/// out, so it draws the loop at the same places and w2 -> w1 is its mark too.
#[test]
fn the_loop_mark_is_on_the_connection_the_shown_view_draws_going_back() {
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
    let button2 = View::Control {
        device: STICK.to_owned(),
        control: "button 2".to_owned(),
    };
    for (view, back, on) in [
        (View::everything(), "w2-w1", "w1-w2"),
        (button2, "w2-w1", "w1-w2"),
    ] {
        let chart = build(&model, &known, &view, "").json;
        let (_, laid) = lay_out(&model, &view);
        let x = |id: &str| laid.places.get(id).map(|place| place.x);
        for (id, marked) in [(back, true), (on, false)] {
            let c = connection(&chart, id);
            assert_eq!(c["loop_back"], marked, "{view:?} {id}: {chart}");
            let (from, to) = (
                c["from"]["box"].as_str().unwrap(),
                c["to"]["box"].as_str().unwrap(),
            );
            assert_eq!(x(to) <= x(from), marked, "{view:?} {id} drawn going back");
        }
    }
}
