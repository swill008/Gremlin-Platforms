// SPDX-License-Identifier: GPL-3.0-only

//! BINDING-FLOW stage 1, History carries boxes, connections (with their order) and places
//! (16 S97, S302; 08 S2, S3, S15, S30, S141-S143, S145): an input's entry covers everything its
//! start reaches, once, even through a Wait loop and however long the path; a save in which
//! only places or ids changed records no input entry; a different order of the connections on
//! one point is a change; a box two controls share is an entry for each. A child of `tests`,
//! for its host and file fakes. The Before and After lines and the restores of an entry are
//! in the app's `history_host` tests (HISTORY); the whole-profile part here is the text an
//! entry keeps. A box's place is never recorded as a change, but an entry's box keeps its
//! place so a Restore puts it back (16 S97).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]
#![allow(dead_code, reason = "the fixture is shared by the tests of this file")]

use std::collections::HashMap;

use super::*;
use crate::flow::xml::place_of;
use crate::flow::FlowGraph;
use crate::profile_xml::read;
use crate::stores::history_unpack_text;

// ---- the one profile every test here sends through a path --------------------------------
//
// Button 1 has a fork (its start connects to Tempo, then to the shared Map to vJoy) and the
// Tempo's long point has two connections (so their order matters); Tempo's short point goes
// to a Wait box that connects back to the Tempo (a loop through a Wait); the Map to vJoy
// box on Button 1's start is shared with Button 2 (a join); every box is placed.

const OWN: &str = "97b77b40-07d8-11f0-8028-444553540000";

/// One copy of the profile: `tag` begins every id (so two copies share none), `shift` moves
/// every place, `places` false leaves them out, `swapped` puts the Tempo's two long
/// connections the other way round, `k_button` is the vJoy button of the shared box.
#[derive(Clone, Copy)]
struct Flow {
    tag: char,
    shift: i32,
    places: bool,
    swapped: bool,
    k_button: u32,
}

const FLOW: Flow = Flow {
    tag: 'a',
    shift: 0,
    places: true,
    swapped: false,
    k_button: 1,
};

fn uid(tag: char, n: u32) -> String {
    format!("{tag}0000000-0000-4000-8000-{n:012}")
}

fn cid(tag: char, n: u32) -> String {
    format!("{tag}1111111-0000-4000-8000-{n:012}")
}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn at(f: Flow, x: i32, y: i32) -> String {
    if f.places {
        format!("<place x=\"{}\" y=\"{}\"/>", x + f.shift, y + f.shift)
    } else {
        String::new()
    }
}

/// The ids of the boxes of a copy: (start of Button 1, start of Button 2, Tempo, Wait, the
/// shared Map to vJoy, the second Map to vJoy).
fn ids(f: Flow) -> [String; 6] {
    [1, 2, 11, 12, 13, 14].map(|n| uid(f.tag, n))
}

/// The two `<input>` blocks and the four `<action>` blocks of a copy.
fn flow_parts(f: Flow) -> (Vec<String>, Vec<String>) {
    let [s1, s2, t, w, k, k2] = ids(f);
    let c = |n: u32| cid(f.tag, n);
    let (first, second) = if f.swapped { (&k2, &k) } else { (&k, &k2) };
    let input = |number: u32, binding: String| {
        format!(
            "<input><device-id>{OWN}</device-id><input-type>button</input-type>\
             <mode>Default</mode><input-id>{number}</input-id>{binding}</input>"
        )
    };
    let inputs = vec![
        input(
            1,
            format!(
                "<binding id=\"{s1}\"><behavior>button</behavior><note>Fire</note>{}\
                 <connect id=\"{}\" to=\"{t}\"/><connect id=\"{}\" to=\"{k}\"/></binding>",
                at(f, 0, 120),
                c(1),
                c(2)
            ),
        ),
        input(
            2,
            format!(
                "<binding id=\"{s2}\"><behavior>button</behavior>\
                 <connect id=\"{}\" to=\"{k}\"/></binding>",
                c(3)
            ),
        ),
    ];
    let vjoy = |id: &str, button: u32, place: String| {
        format!(
            "<action id=\"{id}\" type=\"map-to-vjoy\">{}{}{}{place}</action>",
            prop("int", "vjoy-device-id", "1"),
            prop("input_type", "vjoy-input-type", "button"),
            prop("int", "vjoy-input-id", &button.to_string()),
        )
    };
    let actions = vec![
        format!(
            "<action id=\"{t}\" type=\"tempo\">{}<connect id=\"{}\" point=\"short\" to=\"{w}\"/>\
             <connect id=\"{}\" point=\"long\" to=\"{first}\"/>\
             <connect id=\"{}\" point=\"long\" to=\"{second}\"/></action>",
            at(f, 40, 120),
            c(4),
            c(5),
            c(6)
        ),
        format!(
            "<action id=\"{w}\" type=\"wait\">{}{}{}{}<connect id=\"{}\" point=\"out\" to=\"{t}\"/></action>",
            prop("int", "wait-ms", "200"),
            prop("string", "repeat-mode", "hold"),
            prop("int", "repeat-count", "2"),
            at(f, 220, 120),
            c(7)
        ),
        vjoy(&k, f.k_button, at(f, 400, 60)),
        vjoy(&k2, 2, at(f, 400, 180)),
    ];
    (inputs, actions)
}

fn flow_xml(f: Flow) -> String {
    let (inputs, actions) = flow_parts(f);
    format!(
        "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
         <macro-default-delay>0.05</macro-default-delay></settings><devices/>\
         <modes><mode>Default</mode></modes><inputs>{}</inputs><library>{}</library></profile>",
        inputs.concat(),
        actions.concat()
    )
}

/// A version 17 profile with no bindings.
fn empty_v17() -> &'static str {
    "<profile version=\"17\"><settings><startup-mode>Last Active</startup-mode>\
     <macro-default-delay>0.05</macro-default-delay></settings><devices/>\
     <modes><mode>Default</mode></modes><inputs/><library/></profile>"
}

/// What a profile's boxes, connections (with their order) and places say, with no id in it:
/// a start is named by its control, a box by its kind and place. Two copies with other ids
/// have the same shape; a lost place, connection or order changes it.
#[derive(Debug, PartialEq, Eq)]
struct Shape {
    boxes: Vec<String>,
    connections: Vec<(String, String, String, u32)>,
}

fn shape(text: &str) -> Shape {
    let profile = read(text).unwrap_or_else(|e| panic!("{e}"));
    let graph = FlowGraph::of(&profile);
    let mut label: HashMap<String, String> = HashMap::new();
    for input in &profile.inputs {
        for binding in &input.bindings {
            let place = binding
                .place
                .map_or_else(String::new, |p| format!("@{},{}", p.x, p.y));
            label.insert(
                binding.id.clone(),
                format!("start {}{place}", input.input_id),
            );
        }
    }
    for element in &profile.library {
        let place =
            place_of(element).map_or_else(|| "@none".to_owned(), |p| format!("@{},{}", p.x, p.y));
        label.insert(
            element.attribute("id").unwrap_or_default().to_owned(),
            format!("{}{place}", element.attribute("type").unwrap_or_default()),
        );
    }
    let mut connections: Vec<(String, String, String, u32)> = label
        .keys()
        .flat_map(|id| graph.outs(id))
        .map(|c| {
            (
                label[&c.from].clone(),
                c.point.clone(),
                label[&c.to].clone(),
                c.order,
            )
        })
        .collect();
    connections.sort();
    let mut boxes: Vec<String> = label.values().cloned().collect();
    boxes.sort();
    Shape { boxes, connections }
}

/// The fixture has what its tests rely on (so an empty shape can't pass for a match).
fn check_fixture_shape(shape: &Shape) {
    assert_eq!(shape.boxes.len(), 6, "{shape:?}");
    assert_eq!(shape.connections.len(), 7, "{shape:?}");
    let has = |from: &str, point: &str, to: &str, order: u32| {
        let want = (from.to_owned(), point.to_owned(), to.to_owned(), order);
        assert!(shape.connections.contains(&want), "{want:?} in {shape:?}");
    };
    has("start 1@0,120", "out", "tempo@40,120", 1);
    has("start 1@0,120", "out", "map-to-vjoy@400,60", 2);
    has("start 2", "out", "map-to-vjoy@400,60", 1);
    has("tempo@40,120", "short", "wait@220,120", 1);
    has("tempo@40,120", "long", "map-to-vjoy@400,60", 1);
    has("tempo@40,120", "long", "map-to-vjoy@400,180", 2);
    has("wait@220,120", "out", "tempo@40,120", 1);
}

// ---- the saves ---------------------------------------------------------------------------

/// The input entries of one save (what `record_save` writes one by one).
fn input_changes(before: Option<&str>, after: &str) -> Vec<Change> {
    changes(before, after, &rule)
        .into_iter()
        .filter(|c| c.kind == "input")
        .collect()
}

fn button_of(change: &Change) -> String {
    change
        .subject
        .get("inputId")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_owned()
}

/// The entries `record_save` writes for one save, as History's area file holds them.
fn written(before: Option<&str>, after: &str) -> Vec<Value> {
    let files = Arc::new(Files::default());
    let history = History::new(
        Box::new(SharedFiles(Arc::clone(&files))),
        Arc::new(Host),
        Arc::new(VirtualClock::starting_now()),
    );
    record_save(
        &history,
        "C:/profiles/flow.xml",
        "flow.xml",
        before,
        after,
        &rule,
        &[],
    );
    files
        .read_area("profile")
        .map(|d| String::from_utf8(d).unwrap())
        .unwrap_or_default()
        .lines()
        .map(|line| crate::pyjson::parse(line).expect("line"))
        .collect()
}

/// One input, Button 1, whose start leads through `length` Wait boxes in a line; the last Wait
/// waits `last_ms`.
fn chain_xml(length: u32, last_ms: u32) -> String {
    let tag = 'c';
    let start = uid(tag, 1);
    let first = uid(tag, 100);
    let mut library = String::new();
    for n in 0..length {
        let id = uid(tag, 100 + n);
        let ms = if n + 1 == length { last_ms } else { 200 };
        let next = if n + 1 < length {
            format!(
                "<connect id=\"{}\" point=\"out\" to=\"{}\"/>",
                cid(tag, 100 + n),
                uid(tag, 101 + n)
            )
        } else {
            String::new()
        };
        library.push_str(&format!(
            "<action id=\"{id}\" type=\"wait\">{}{}{}{next}</action>",
            prop("int", "wait-ms", &ms.to_string()),
            prop("string", "repeat-mode", "hold"),
            prop("int", "repeat-count", "2"),
        ));
    }
    format!(
        "<profile version=\"17\"><devices/><modes><mode>Default</mode></modes><inputs>\
         <input><device-id>{OWN}</device-id><input-type>button</input-type><mode>Default</mode>\
         <input-id>1</input-id><binding id=\"{start}\"><behavior>button</behavior>\
         <connect id=\"{}\" to=\"{first}\"/></binding></input></inputs>\
         <library>{library}</library></profile>",
        cid(tag, 1)
    )
}

/// 08 S2, S30, S142, S143: a binding added in a save is one entry per input, covering what its
/// start reaches, once each, though the Wait box leads back to the Tempo; Button 2's entry holds
/// only the shared box it reaches. Fails on the old code: it finds no actions in a version 17
/// input ("Added the actions" is never made, or says "No actions").
#[test]
fn an_input_entry_covers_what_its_start_reaches_once() {
    let text = flow_xml(FLOW);
    check_fixture_shape(&shape(&text));
    let entries = input_changes(None, &text);
    assert_eq!(entries.len(), 2, "{entries:?}");
    assert_eq!(button_of(&entries[0]), "1");
    assert_eq!(button_of(&entries[1]), "2");
    for entry in &entries {
        assert!(
            entry.title.starts_with("Added the actions of ")
                && entry
                    .title
                    .ends_with(&format!(" Button {} in Default", button_of(entry))),
            "{}",
            entry.title
        );
    }
    let one = entries[0].after.to_string();
    for (kind, count) in [("tempo", 1), ("wait", 1), ("map-to-vjoy", 2)] {
        assert_eq!(
            one.matches(&format!("type=\\\"{kind}\\\"")).count(),
            count,
            "Button 1 reaches {kind} {count} time(s): {one}"
        );
    }
    let two = entries[1].after.to_string();
    assert_eq!(two.matches("type=\\\"map-to-vjoy\\\"").count(), 1, "{two}");
    assert!(!two.contains("tempo"), "{two}");
}

/// 08 S141, S15, 16 S97: a save in which only places changed records no input entry, and
/// neither does a profile with every place left out. Fails on the old code: every attribute but
/// `id` is compared, so the `<place>` that moved is a change.
#[test]
fn a_save_that_only_moves_boxes_records_no_input_entry() {
    let before = flow_xml(FLOW);
    for after in [
        flow_xml(Flow { shift: 60, ..FLOW }),
        flow_xml(Flow {
            places: false,
            ..FLOW
        }),
    ] {
        assert_eq!(input_changes(Some(&before), &after), Vec::<Change>::new());
        let kinds: Vec<Value> = written(Some(&before), &after)
            .iter()
            .map(|e| e["kind"].clone())
            .collect();
        assert!(!kinds.contains(&serde_json::json!("input")), "{kinds:?}");
    }
}

/// 08 S3: boxes and connections that only got new ids (an editor's OK copies them, an insert
/// or an import makes new ones) are no change. Fails on the old code: a start is its root
/// action, and a connection's id is an attribute it doesn't skip.
#[test]
fn new_ids_alone_are_no_change() {
    let before = flow_xml(FLOW);
    let after = flow_xml(Flow { tag: 'b', ..FLOW });
    assert_eq!(input_changes(Some(&before), &after), Vec::<Change>::new());
}

/// 08 S3, 16 S19: a different order number on connections that leave one point is a change,
/// because the order is how the binding runs. It is Button 1's entry only: Button 2 doesn't
/// reach the Tempo. Fails on the old code: no connections.
#[test]
fn another_order_on_one_point_is_a_change_of_the_controls_that_reach_it() {
    let before = flow_xml(FLOW);
    let after = flow_xml(Flow {
        swapped: true,
        ..FLOW
    });
    let entries = input_changes(Some(&before), &after);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(button_of(&entries[0]), "1");
    assert!(
        entries[0].title.starts_with("Changed the actions of "),
        "{}",
        entries[0].title
    );
    assert!(
        entries[0].before != entries[0].after,
        "Before and After differ in the order"
    );
}

/// 08 S142: a change to a box that several controls reach is an entry for each. Fails on the old
/// code: a box shared by two roots is two copies.
#[test]
fn a_changed_shared_box_is_an_entry_for_each_control_that_reaches_it() {
    let before = flow_xml(FLOW);
    let after = flow_xml(Flow {
        k_button: 5,
        ..FLOW
    });
    let entries = input_changes(Some(&before), &after);
    let buttons: Vec<String> = entries.iter().map(button_of).collect();
    assert_eq!(buttons, ["1", "2"], "{entries:?}");
}

/// 08 S143: no limit on the length of a path cuts a long binding short. A change in the 70th
/// box of a line is seen (today's walkers stop at a depth of 50). Fails on the old code.
#[test]
fn a_long_path_is_read_to_its_end() {
    let before = chain_xml(70, 200);
    let after = chain_xml(70, 300);
    let entries = input_changes(Some(&before), &after);
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert_eq!(
        input_changes(Some(&before), &before),
        Vec::<Change>::new(),
        "the same text is no change"
    );
}

/// 08 S5, S45 (pins what holds today: a whole profile's entry keeps the saved text as it is, so
/// a restore of the whole profile puts every box back in its place): the entry's After is the
/// profile text, places included. It passes on the old code too.
#[test]
fn a_whole_profile_entry_keeps_the_text_with_its_places() {
    let text = flow_xml(FLOW);
    let entries = written(None, &text);
    let whole = entries
        .iter()
        .find(|e| e["kind"] == "profile")
        .expect("the Saved entry");
    // A whole profile's side is kept compressed: {"packed": text} (08 S5).
    let kept = history_unpack_text(whole["after"]["packed"].as_str().unwrap()).unwrap();
    assert_eq!(kept.as_deref(), Some(text.as_str()));
    assert!(kept.unwrap().contains("<place x=\"40\" y=\"120\"/>"));
}
