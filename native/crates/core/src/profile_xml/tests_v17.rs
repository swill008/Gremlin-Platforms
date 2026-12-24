// SPDX-License-Identifier: GPL-3.0-only

//! Tests of the version 17 layout (16 S3, S5, S279; 04 S1, S14, S25, S31, S68, S69; 09 S48):
//! binding starts with their connections, boxes with places, connections and lanes, and the
//! refusal of every older version and old layout. Every test fails on the version 16 code: it
//! read only versions 14 to 16, refused version 17, and its bindings were lists of actions.

use super::*;
use crate::error::GremlinError;
use crate::flow::xml::{connections_of, lane_of, place_of};
use crate::flow::{FlowGraph, Lane, Place, OUT};

const SAMPLE: &str = include_str!("../../../../../test/golden_files/profile/v17_sample.xml");

const FIRE: &str = "9f36fc0b-e362-5169-bd56-084a6cf1db8e";
const LANE_ONLY: &str = "4d9f2e77-3f20-4e73-9c57-8b3b5e2fac32";
const TEMPO: &str = "1a1ca0b8-0bdc-5c04-ae13-ec5a48c3a112";
const SHARED: &str = "f5380bc0-e5c4-525a-a2af-657080a53ac5";
const KEY_A: &str = "0ed00319-e5c7-5786-8c32-3f44efefd830";
const CHAIN: &str = "30b0b50b-7349-5a0e-ad2d-d8b926a78168";
const WAIT: &str = "6b1f0a2c-5142-4a95-be79-0d5d703fce54";
const KEY_B: &str = "8e2a4b33-6a54-4b2f-9f1d-1e7e2c3d4b65";
const NOTE_BOX: &str = "a3c6b0d4-8d7e-4c1a-b2f3-4e5d6c7b8a99";
const GIZMO: &str = "deadafcf-604e-5ac8-a959-180fa914fda1";
const BEHIND_GIZMO: &str = "2551dee1-af6d-5f4d-86b3-14753aa8574b";

fn sample() -> Profile {
    read(SAMPLE).unwrap()
}

fn start<'a>(profile: &'a Profile, id: &str) -> &'a Binding {
    profile
        .inputs
        .iter()
        .flat_map(|i| &i.bindings)
        .find(|b| b.id == id)
        .unwrap()
}

/// (id, point, to, order) of each connection.
fn wires(connections: &[crate::flow::BoxConnection]) -> Vec<(&str, &str, &str, u32)> {
    connections
        .iter()
        .map(|c| (c.id.as_str(), c.point.as_str(), c.to.as_str(), c.order))
        .collect()
}

fn element_of<'a>(profile: &'a Profile, id: &str) -> &'a Element {
    profile.action(id).unwrap()
}

/// 16 S3, 04 S1: a version 17 file opens and saves again with exactly its boxes, connections,
/// settings, places and lanes, byte for byte, and as the same model.
#[test]
fn a_version_17_file_round_trips_byte_for_byte() {
    let profile = sample();
    assert_eq!(profile.version, 17);
    let bytes = to_file_bytes(&profile);
    assert_eq!(String::from_utf8(bytes).unwrap(), SAMPLE);
    assert_eq!(read(&write(&profile)).unwrap(), profile);
}

/// 04 S69, 16 S85: each start keeps its id, Treat as, virtual button, Note, place and its
/// connections from `out`, in order; one input keeps its several starts in order.
#[test]
fn starts_read_with_their_treat_as_note_place_and_connections() {
    let profile = sample();
    let fire = start(&profile, FIRE);
    assert_eq!(fire.behavior, "button");
    assert_eq!(fire.note, "Fire & <1>");
    assert_eq!(fire.place, Some(Place { x: 40, y: 120 }));
    assert_eq!(
        wires(&fire.connections),
        [("0c000000-0000-4000-8000-000000000001", OUT, TEMPO, 1)]
    );
    assert!(fire.connections.iter().all(|c| c.from == FIRE));
    let axis = profile
        .inputs
        .iter()
        .find(|i| i.input_type == "axis")
        .unwrap();
    let behaviors: Vec<&str> = axis.bindings.iter().map(|b| b.behavior.as_str()).collect();
    assert_eq!(behaviors, ["axis", "button"]);
    assert!(axis.bindings[0].virtual_button.is_none());
    let vb = axis.bindings[1].virtual_button.as_ref().unwrap();
    assert_eq!(
        vb.child("axis-button-direction").unwrap().text().unwrap(),
        "below"
    );
    assert_eq!(axis.bindings[1].place, Some(Place { x: -40, y: 300 }));
    assert!(start(&profile, LANE_ONLY).connections.is_empty());
}

/// 04 S31, 16 S19, S20: the connections leaving one point keep the file's order, numbered
/// from 1, whatever their ids; the file holds no number.
#[test]
fn connections_keep_the_files_order_on_each_point() {
    let profile = sample();
    let tempo = element_of(&profile, TEMPO);
    let expected = [
        ("0c000000-0000-4000-8000-000000000012", "short", KEY_A, 1),
        ("0c000000-0000-4000-8000-000000000011", "short", SHARED, 2),
        ("0c000000-0000-4000-8000-000000000013", "long", CHAIN, 1),
    ];
    assert_eq!(wires(&connections_of(tempo)), expected);
    let again = read(&write(&profile)).unwrap();
    assert_eq!(wires(&connections_of(element_of(&again, TEMPO))), expected);
    let graph = FlowGraph::of(&again);
    let short: Vec<&str> = graph
        .out(TEMPO, "short")
        .iter()
        .map(|c| c.to.as_str())
        .collect();
    assert_eq!(short, [KEY_A, SHARED]);
    assert_eq!(place_of(tempo), Some(Place { x: 220, y: 120 }));
    assert!(!write(&profile).contains("order="));
}

/// 16 S5: a kind this program doesn't know keeps every child, its connections and place
/// included, and the box behind it is still saved.
#[test]
fn an_unknown_kind_keeps_its_connections_and_place() {
    let profile = sample();
    let gizmo = element_of(&profile, GIZMO);
    assert_eq!(place_of(gizmo), Some(Place { x: 300, y: 500 }));
    assert_eq!(
        wires(&connections_of(gizmo)),
        [(
            "0c000000-0000-4000-8000-000000000061",
            "zap",
            BEHIND_GIZMO,
            1
        )]
    );
    let again = read(&write(&profile)).unwrap();
    assert_eq!(element_of(&again, GIZMO), gizmo);
    assert!(again.action(BEHIND_GIZMO).is_some());
}

/// 04 S14, S68: a box no connection reaches is written with its lane; a start no connection
/// leaves is still written while a box's lane names it; a lane with no binding is kept.
#[test]
fn lanes_are_kept_and_keep_their_start() {
    let again = read(&write(&sample())).unwrap();
    assert_eq!(
        lane_of(element_of(&again, KEY_B)),
        Some(Lane {
            mode: "Combat".to_owned(),
            binding: Some(LANE_ONLY.to_owned())
        })
    );
    assert_eq!(start(&again, LANE_ONLY).note, "Lane only");
    assert_eq!(
        lane_of(element_of(&again, NOTE_BOX)),
        Some(Lane {
            mode: "Default".to_owned(),
            binding: None
        })
    );
}

/// 04 S68: a start with no connection and no box whose lane names it is not written, its Treat
/// as and Note with it; an input left with no start is not written either. The writer of one
/// input (snapshots, packs) still writes every start it holds.
#[test]
fn a_start_with_nothing_is_not_written() {
    let mut profile = sample();
    let mut empty = start(&profile, FIRE).clone();
    empty.id = "e0000000-0000-4000-8000-000000000001".to_owned();
    empty.note = "Nothing here".to_owned();
    empty.connections.clear();
    let axis = profile
        .inputs
        .iter_mut()
        .find(|i| i.input_type == "axis")
        .unwrap();
    axis.bindings.push(empty.clone());
    let mut lonely = profile.inputs[0].clone();
    lonely.input_id = "9".to_owned();
    lonely.bindings = vec![empty.clone()];
    profile.inputs.push(lonely.clone());
    let written = write(&profile);
    assert!(!written.contains("Nothing here"), "{written}");
    assert!(!written.contains("<input-id>9</input-id>"), "{written}");
    let again = read(&written).unwrap();
    let axis = again
        .inputs
        .iter()
        .find(|i| i.input_type == "axis")
        .unwrap();
    assert_eq!(axis.bindings.len(), 2);
    let one = input_element(&lonely);
    let notes: Vec<String> = one
        .elements()
        .filter(|e| e.tag == "binding")
        .filter_map(|b| b.child("note")?.text())
        .collect();
    assert_eq!(notes, ["Nothing here"]);
}

/// 04 S14: a box nothing reaches and no lane holds (deleted, replaced) stays out of the file.
#[test]
fn a_box_nothing_reaches_and_no_lane_holds_is_not_written() {
    let mut profile = sample();
    let mut stray = element_of(&profile, KEY_A).clone();
    stray.set_attribute("id", "e0000000-0000-4000-8000-0000000000aa");
    profile.library.push(stray);
    let written = write(&profile);
    assert!(!written.contains("0000000000aa"), "{written}");
    assert_eq!(read(&written).unwrap(), sample());
}

/// 04 S14: an unfinished box is left out of a save with the connections into it; the boxes
/// after it are still saved, and one that nothing in the file reaches any more gets the lane of
/// the binding that reached it, so it reads back as a box of that binding.
#[test]
fn an_unfinished_box_is_left_out_with_the_connections_into_it() {
    let profile = sample();
    let written = write_filtered(&profile, &|a| a.attribute("id") != Some(CHAIN));
    let again = read(&written).unwrap();
    assert!(again.action(CHAIN).is_none());
    assert!(!written.contains(&format!("to=\"{CHAIN}\"")), "{written}");
    let points: Vec<String> = connections_of(element_of(&again, TEMPO))
        .into_iter()
        .map(|c| c.point)
        .collect();
    assert_eq!(points, ["short", "short"]);
    // The Wait box came after the Chain: kept, in the binding and mode that reached it.
    assert_eq!(
        lane_of(element_of(&again, WAIT)),
        Some(Lane {
            mode: "Default".to_owned(),
            binding: Some(FIRE.to_owned())
        })
    );
    // The shared output is still reached from the Tempo: no lane.
    assert_eq!(lane_of(element_of(&again, SHARED)), None);
}

/// 04 S68: a start whose only connections go to boxes a save leaves out has no connection left
/// and is not written, nor its input; a start with one kept connection keeps only that one; a
/// start a left-out box led to a kept box for is written, named by that box's lane. Fails on the
/// old code: a start with any connection was written, so button 1 was saved with an empty start.
#[test]
fn a_start_whose_only_connections_go_to_left_out_boxes_is_not_written() {
    let button = |n: u32, connects: &str| {
        format!(
            "<input><device-id>d</device-id><input-type>button</input-type><mode>Default</mode>\
             <input-id>{n}</input-id><binding id=\"s{n}\"><behavior>button</behavior>{connects}\
             </binding></input>"
        )
    };
    let text = format!(
        "<profile version=\"17\"><inputs>{}{}{}</inputs><settings/><library>\
         <action id=\"x\" type=\"play-sound\"/><action id=\"k\" type=\"map-to-keyboard\"/>\
         <action id=\"y\" type=\"play-sound\"><connect id=\"c5\" point=\"out\" to=\"after\"/>\
         </action><action id=\"after\" type=\"map-to-keyboard\"/></library>\
         <modes><mode>Default</mode></modes></profile>",
        button(1, "<connect id=\"c1\" to=\"x\"/>"),
        button(
            2,
            "<connect id=\"c2\" to=\"x\"/><connect id=\"c3\" to=\"k\"/>"
        ),
        button(3, "<connect id=\"c4\" to=\"y\"/>"),
    );
    let profile = read(&text).unwrap();
    let written = write_filtered(&profile, &|a| !matches!(a.attribute("id"), Some("x" | "y")));
    let again = read(&written).unwrap();
    let ids: Vec<&str> = again.inputs.iter().map(|i| i.input_id.as_str()).collect();
    assert_eq!(ids, ["2", "3"], "{written}");
    assert_eq!(
        wires(&start(&again, "s2").connections),
        [("c3", OUT, "k", 1)]
    );
    assert!(start(&again, "s3").connections.is_empty());
    assert_eq!(
        lane_of(element_of(&again, "after")),
        Some(Lane {
            mode: "Default".to_owned(),
            binding: Some("s3".to_owned())
        })
    );
}

/// 04 S25, 16 S279: versions 14, 15 and 16, and a file of the old shape whatever its number,
/// are refused with the old-layout sentence.
#[test]
fn old_versions_and_old_shapes_give_the_old_layout_sentence() {
    let old_list = "<inputs><input><device-id>d</device-id><input-type>button</input-type>\
        <mode>Default</mode><input-id>1</input-id><action-configuration>\
        <root-action>r</root-action><behavior>button</behavior></action-configuration>\
        </input></inputs><library><action id=\"r\" type=\"root\"><actions>\
        <action-id>a</action-id></actions></action></library>";
    let texts = [
        "<profile version=\"14\"/>".to_owned(),
        "<profile version=\"15\"/>".to_owned(),
        "<profile version=\"16\"><inputs/><library/></profile>".to_owned(),
        format!("<profile version=\"16\">{old_list}</profile>"),
        format!("<profile>{old_list}</profile>"),
        format!("<profile version=\"17\">{old_list}</profile>"),
        "<profile><library><action id=\"t\" type=\"tempo\"><short-actions>\
         <action-id>a</action-id></short-actions></action></library></profile>"
            .to_owned(),
    ];
    for text in &texts {
        let error = read(text).unwrap_err();
        assert!(error.is_old_layout(), "{text}: {error}");
        assert_eq!(
            error.to_string(),
            "This file uses the old layout. Update it to open it.",
            "{text}"
        );
    }
}

/// 04 S25, 09 S48: any other version is refused with the version sentence.
#[test]
fn other_versions_are_refused_with_the_version_sentence() {
    for (text, n) in [
        ("<profile version=\"18\"/>", "18"),
        ("<profile version=\"13\"/>", "13"),
        ("<profile/>", "0"),
    ] {
        let error = read(text).unwrap_err();
        assert!(matches!(error, GremlinError::Profile(_)), "{text}");
        assert_eq!(
            error.to_string(),
            format!("This profile is of version {n}; only version 17 can be read."),
        );
    }
    assert!(matches!(
        read("<profile version=\"x\"/>"),
        Err(GremlinError::Profile(_))
    ));
    assert_eq!(read("<profile version=\"17\"/>").unwrap().version, 17);
}

/// 16 S279: the shape test finds each old marker at any depth, an `<action-id>` only inside an
/// `<action>`, and nothing in a version 17 file.
#[test]
fn the_shape_test_finds_each_old_marker() {
    let shape = |text: &str| is_old_layout(&parse_element(text).unwrap());
    assert!(shape("<pack><a><b><action-configuration/></b></a></pack>"));
    assert!(shape("<input><root-action>r</root-action></input>"));
    assert!(shape("<action-configuration/>"));
    assert!(shape(
        "<library><action id=\"c\" type=\"chain\"><chain-0><action-id>x</action-id>\
         </chain-0></action></library>"
    ));
    assert!(!shape("<inputs><action-id>x</action-id></inputs>"));
    assert!(!shape(SAMPLE));
}

/// 16 S3, 04 S25: the writer writes version 17, whatever version the model says, and no old
/// list.
#[test]
fn the_writer_writes_version_17_and_no_old_list() {
    let mut profile = sample();
    profile.version = 16;
    let written = write(&profile);
    assert!(written.starts_with("<?xml version=\"1.0\" ?>\n<profile version=\"17\">"));
    for old in [
        "<root-action",
        "<action-configuration",
        "<action-id",
        "type=\"root\"",
    ] {
        assert!(!written.contains(old), "{old}");
    }
    assert!(write(&Profile::default()).contains("<profile version=\"17\">"));
}

/// 04 S69: a start needs its id, and an axis or hat treated as a button needs its virtual
/// button settings, or the profile is refused.
#[test]
fn a_start_without_its_id_or_virtual_button_is_refused() {
    let input = |binding: &str| {
        format!(
            "<profile version=\"17\"><inputs><input><device-id>d</device-id>\
             <input-type>axis</input-type><mode>Default</mode><input-id>1</input-id>\
             {binding}</input></inputs></profile>"
        )
    };
    let no_id = read(&input("<binding><behavior>axis</behavior></binding>")).unwrap_err();
    assert!(matches!(no_id, GremlinError::Profile(_)), "{no_id}");
    assert!(no_id.to_string().contains("binding id"), "{no_id}");
    let no_vb = read(&input(
        "<binding id=\"s\"><behavior>button</behavior></binding>",
    ));
    assert!(matches!(no_vb, Err(GremlinError::Profile(_))));
    let fine = read(&input(
        "<binding id=\"s\"><behavior>axis</behavior></binding>",
    ))
    .unwrap();
    assert_eq!(fine.inputs[0].bindings[0].id, "s");
    assert_eq!(fine.inputs[0].bindings[0].note, "");
    assert_eq!(fine.inputs[0].bindings[0].place, None);
}

/// 15 S10, 16 S3: a start made from a plugin command keeps `plugin-command` as an attribute
/// of `<binding>`; a start without one writes no such attribute. Fails on the code before
/// this change: `Binding` had no `plugin_command` and the reader ignored the attribute.
#[test]
fn a_start_keeps_the_plugin_command_it_came_from() {
    let profile = sample();
    assert_eq!(
        start(&profile, FIRE).plugin_command.as_deref(),
        Some("demo-plugin:fire-gear")
    );
    assert_eq!(start(&profile, LANE_ONLY).plugin_command, None);
    let text = write(&profile);
    assert_eq!(text.matches("plugin-command=").count(), 1);
    assert!(text.contains(
        "<binding id=\"9f36fc0b-e362-5169-bd56-084a6cf1db8e\" plugin-command=\"demo-plugin:fire-gear\">"
    ));
    let mut linked = profile.clone();
    for input in &mut linked.inputs {
        for binding in &mut input.bindings {
            binding.plugin_command = None;
        }
    }
    assert!(!write(&linked).contains("plugin-command"));
    assert_eq!(
        read(&write(&profile)).unwrap(),
        profile,
        "the link survives a save and load"
    );
}

/// 16 S3, S96 (D-16-MOVE-ANY): a start keeps its Mode and Claim gates' places
/// (`<place gate x y>`, after its own place, before its connections) and a mode lane keeps its
/// inherited chip's place (`<modes><place mode x y>`, after the modes); both are written back
/// and read again as they were, and a place for a mode the profile doesn't have is left out.
/// Fails on the code before this change: `Binding` had no `gate_places` and `Profile` no
/// `lane_places`; the reader dropped both.
#[test]
fn gate_and_inherited_chip_places_round_trip() {
    let mut profile = sample();
    let fire = profile
        .inputs
        .iter_mut()
        .flat_map(|i| &mut i.bindings)
        .find(|b| b.id == FIRE)
        .unwrap();
    assert_eq!(fire.gate_places, crate::flow::GatePlaces::default());
    fire.gate_places.mode = Some(Place { x: 200, y: 108 });
    fire.gate_places.claim = Some(Place { x: 400, y: -8 });
    let mode = profile.modes[0].name.clone();
    profile
        .lane_places
        .insert(mode.clone(), Place { x: 300, y: 6 });
    let text = write(&profile);
    assert!(
        text.contains(r#"<place gate="mode" x="200" y="108"/>"#),
        "{text}"
    );
    assert!(
        text.contains(r#"<place gate="claim" x="400" y="-8"/>"#),
        "{text}"
    );
    assert!(
        text.contains(&format!(r#"<place mode="{mode}" x="300" y="6"/>"#)),
        "{text}"
    );
    let at = |needle: &str| text.find(needle).unwrap();
    let binding = &text[at(&format!(r#"<binding id="{FIRE}""#))..];
    let own = binding.find(r#"<place x="40" y="120"/>"#).unwrap();
    let gate = binding.find(r#"<place gate="mode""#).unwrap();
    let connect = binding.find("<connect").unwrap();
    assert!(own < gate && gate < connect, "{binding}");
    let back = read(&text).unwrap();
    assert_eq!(back, profile);
    assert_eq!(start(&back, FIRE).place, Some(Place { x: 40, y: 120 }));
    assert_eq!(write(&back), text);
    // A chip place of a mode that isn't in the list is not kept.
    let stray = text.replace(
        &format!(r#"<place mode="{mode}""#),
        r#"<place mode="Nowhere""#,
    );
    assert!(read(&stray).unwrap().lane_places.is_empty());
}

/// 16 S63 (D-16-FREE-CONTROL): a free control box is a layout entry at the end of `<inputs>`
/// (`<place device input-type input-id mode x y>`), never a binding: it is written back and read
/// again as it was, the inputs are as before, and one for a mode the profile doesn't have is left
/// out. Fails on the code before this change: `Profile` had no `free_controls` and the reader
/// dropped the entry.
#[test]
fn a_free_control_box_round_trips_as_a_layout_entry() {
    let mut profile = sample();
    let inputs = profile.inputs.clone();
    let mode = profile.modes[0].name.clone();
    profile.free_controls.push(crate::flow::FreeControl {
        device_id: "11111111-1111-4111-8111-111111111111".to_owned(),
        input_type: "button".to_owned(),
        input_id: "9".to_owned(),
        mode: mode.clone(),
        place: Place { x: 700, y: 64 },
    });
    let text = write(&profile);
    let entry = format!(
        r#"<place device="11111111-1111-4111-8111-111111111111" input-type="button" input-id="9" mode="{mode}" x="700" y="64"/>"#
    );
    assert!(text.contains(&entry), "{text}");
    assert!(text.find(&entry).unwrap() < text.find("</inputs>").unwrap());
    let back = read(&text).unwrap();
    assert_eq!(back.free_controls, profile.free_controls);
    assert_eq!(back.inputs, inputs, "no binding is made for it");
    assert_eq!(write(&back), text);
    let stray = text.replace(
        &format!(r#"mode="{mode}" x="700""#),
        r#"mode="Nowhere" x="700""#,
    );
    assert!(read(&stray).unwrap().free_controls.is_empty());
}

/// 16 S70 (the user, 2026-12-24: "Your choice is saved with the profile's layout"): the
/// Binding Flow Editor's `<flow-layout>` after `<devices>` is read and written back byte for
/// byte, and a file without it (every profile before) is written as before. Uses only `read`
/// and `write`, so it builds on the code before the central box's choice and fails there: that
/// reader dropped the section.
#[test]
fn the_flow_layout_section_round_trips_and_a_file_without_it_is_unchanged() {
    let layout = "    <flow-layout>\n        <central-box id=\"j1\" mode=\"Default\" gate=\"mode\" x=\"200\" y=\"-14\"/>\n    </flow-layout>\n";
    let with = SAMPLE.replace("</profile>\n", &format!("{layout}</profile>\n"));
    assert_ne!(with, SAMPLE);
    let profile = read(&with).unwrap();
    assert_eq!(String::from_utf8(to_file_bytes(&profile)).unwrap(), with);
    assert_eq!(
        String::from_utf8(to_file_bytes(&sample())).unwrap(),
        SAMPLE,
        "a file with no flow-layout is written as before"
    );
}
