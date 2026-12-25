// SPDX-License-Identifier: GPL-3.0-only

//! 04 S11, S12; 05 S99 (to-do 271, the user 2026-12-25: "approved. lets build that."): a profile
//! with unfinished boxes (a Play Sound with no file before a finished box, a Load Profile with no
//! file) and a loose box (no line comes in, only its lane holds it) is saved and opened again
//! exactly as it is, over the program's own rules; the Run built from the saved text leaves the
//! unfinished boxes out and builds the rest, and the loose box is reached by no binding. Fails on
//! the old code: the saved text left the two unfinished boxes out with the connections into them.

use std::sync::Arc;

use gremlin_core::flow::FlowGraph;
use gremlin_core::profile_model::{actions::et_tostring, LoadContext, ProfileModel};
use gremlin_core::profile_xml::read;
use gremlin_core::wiring::{ActionFactory, LeftOutWhy, Wiring};

const STICK: &str = "11111111-1111-4111-8111-111111111111";

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn button(n: u32, to: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>{n}</input-id><binding id=\"s{n}\"><behavior>button</behavior>\
         <connect id=\"c{n}\" to=\"{to}\"/></binding></input>"
    )
}

fn context() -> LoadContext {
    LoadContext {
        rules: Some(Arc::new(gremlin_actions::validity::rules())),
        ..LoadContext::default()
    }
}

/// Button 1: an unfinished Play Sound, then a finished Text to Speech after it. Button 2: a Load
/// Profile with no file. Button 3: a finished Play Sound. A loose Text to Speech in Default's lane.
fn profile_text() -> String {
    let act = prop("activation-mode", "activation-mode", "both");
    let sound = |file: &str| prop("string", "filename", file) + &prop("int", "volume", "50") + &act;
    let speech = prop("string", "text", "hi")
        + &prop("string", "queue-mode", "queue-front")
        + &prop("float", "playback-rate", "0.0")
        + &prop("float", "playback-volume", "1.0")
        + &prop("float", "playback-pitch", "0.0")
        + &act;
    let load =
        prop("string", "load-profile", "") + &prop("activation-mode", "activation-mode", "press");
    format!(
        "<?xml version=\"1.0\" ?>\n<profile version=\"17\"><inputs>{}{}{}</inputs>\
         <settings><startup-mode>Default</startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
         <library>\
         <action id=\"ps0\" type=\"play-sound\">{}<connect id=\"c9\" point=\"out\" to=\"tt1\"/></action>\
         <action id=\"tt1\" type=\"text-to-speech\">{speech}</action>\
         <action id=\"lp0\" type=\"load-profile\">{load}</action>\
         <action id=\"ps1\" type=\"play-sound\">{}</action>\
         <action id=\"loose\" type=\"text-to-speech\">{speech}<lane mode=\"Default\"/></action>\
         </library><modes><mode>Default</mode></modes></profile>",
        button(1, "ps0"),
        button(2, "lp0"),
        button(3, "ps1"),
        sound(" "),
        sound("a.wav"),
    )
}

fn boxes(model: &ProfileModel) -> Vec<String> {
    model.library().iter().map(et_tostring).collect()
}

#[test]
fn a_profile_with_unfinished_and_loose_boxes_saves_and_opens_as_it_is() {
    let ctx = context();
    let mut model = ProfileModel::load(&profile_text(), None, &ctx).unwrap();
    assert_eq!(
        model.unfinished_boxes().len(),
        2,
        "{:?}",
        model.unfinished_boxes()
    );
    let before = boxes(&model);
    let saved = model
        .save(std::path::Path::new("p.xml"), |_| None, |_, _| Ok(()))
        .unwrap();
    assert_eq!(boxes(&model), before, "the open profile keeps every box");
    for id in ["ps0", "tt1", "lp0", "ps1", "loose"] {
        assert!(
            saved.text.contains(&format!("id=\"{id}\"")),
            "{id} is saved: {}",
            saved.text
        );
    }
    assert!(saved.text.contains("to=\"ps0\"") && saved.text.contains("to=\"lp0\""));
    let opened = ProfileModel::load(&saved.text, None, &ctx).unwrap();
    assert!(
        opened.load_warnings().is_empty(),
        "{:?}",
        opened.load_warnings()
    );
    assert_eq!(boxes(&opened), before, "every box opens as it was saved");
    assert_eq!(opened.unfinished_boxes(), model.unfinished_boxes());
    assert_eq!(opened.xml_text(), saved.text);

    // The Run built from the saved text: the unfinished boxes are left out, the rest is built.
    let mut factory = ActionFactory::new();
    gremlin_actions::register_all(&mut factory);
    let wiring = Wiring::build(&read(&saved.text).unwrap(), &factory).unwrap();
    let mut left_out: Vec<&str> = wiring
        .left_out()
        .iter()
        .filter(|l| matches!(l.why, LeftOutWhy::Unfinished))
        .flat_map(|l| l.boxes.iter().map(String::as_str))
        .collect();
    left_out.sort_unstable();
    assert_eq!(left_out, ["lp0", "ps0"]);
    // The loose box: no binding reaches it, so no press fires it.
    let graph = FlowGraph::of(opened.document());
    assert!(graph.starts_reaching("loose").is_empty());
    assert!(!graph.starts_reaching("ps1").is_empty());
}
