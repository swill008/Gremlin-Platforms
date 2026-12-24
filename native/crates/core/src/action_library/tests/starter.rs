// SPDX-License-Identifier: GPL-3.0-only

//! The starter set (contract E 5.1): 16 S208's nine built-in flows, in its order, each read from
//! its compiled-in file, written back byte for byte, already in normal form, with S208's level and
//! fits, one open end, all four texts of S165 (notes that point into the flow), outputs naming what
//! they send (S209, E-Q5 a, E-Q8 a), and nothing of a stick, an OSC target or a host the user
//! doesn't have. Through the store: Built-in, in order, read-only, no file (S169).
//!
//! The data checks take a list of entries, so they check drafts as well as `STARTER`.

use crate::action_library::starter::STARTER;
use crate::action_library::{
    load_built_ins, read_gflow, write_gflow, BuiltInEntry, FileUse, FlowLevel, FlowTexts, ItemKey,
    ItemOrigin, NoteTarget, SavedFlow, StoreError,
};
use crate::action_registry;
use crate::action_write::first_property;
use crate::event::InputType;
use crate::flow::place_of;
use crate::profile_xml::Element;

use super::support::{places, World};

/// 16 S208, word for word: name, tag, fits.
const S208: [(&str, FlowLevel, InputType); 9] = [
    (
        "Toggle on press",
        FlowLevel::Simple,
        InputType::JoystickButton,
    ),
    (
        "Short / long press",
        FlowLevel::Simple,
        InputType::JoystickButton,
    ),
    (
        "Double tap for a second button",
        FlowLevel::Simple,
        InputType::JoystickButton,
    ),
    (
        "Hold to repeat a key",
        FlowLevel::Simple,
        InputType::JoystickButton,
    ),
    ("Mode shift", FlowLevel::Advanced, InputType::JoystickButton),
    (
        "Cycle through modes",
        FlowLevel::Advanced,
        InputType::JoystickButton,
    ),
    (
        "Axis curve (gentle center)",
        FlowLevel::Simple,
        InputType::JoystickAxis,
    ),
    (
        "Throttle detents",
        FlowLevel::Advanced,
        InputType::JoystickAxis,
    ),
    (
        "Two-stage trigger",
        FlowLevel::Advanced,
        InputType::JoystickButton,
    ),
];

/// S163's note for open end 1, the first badge of every built-in.
const OPEN_END_NOTE: &str = "your control connects here";

/// Each entry with its flow; a file that doesn't read fails here with its name. Every check runs
/// over all nine, so a missing one fails each of them, not only the list check.
fn read_all(entries: &[BuiltInEntry]) -> Vec<(&'static str, &'static str, SavedFlow)> {
    assert_eq!(
        entries.len(),
        S208.len(),
        "the starter set holds S208's nine"
    );
    entries
        .iter()
        .map(|e| {
            let (flow, _) = read_gflow(e.text)
                .unwrap_or_else(|err| panic!("{} doesn't read: {}", e.file, err.log_reason()));
            (e.file, e.text, flow)
        })
        .collect()
}

/// The text of a box's (or a part's) first property `name`; "" with none.
fn value_of(node: &Element, name: &str) -> String {
    first_property(node, name)
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .unwrap_or_default()
}

fn kind(b: &Element) -> &str {
    b.attribute("type").unwrap_or_default()
}

fn boxes_of<'a>(flow: &'a SavedFlow, tag: &str) -> Vec<&'a Element> {
    flow.boxes.iter().filter(|b| kind(b) == tag).collect()
}

fn texts(flow: &SavedFlow) -> &FlowTexts {
    flow.texts
        .as_ref()
        .unwrap_or_else(|| panic!("{} has no texts", flow.name))
}

/// The `program` attribute of a file's root (A: information only; the round trip keeps it).
fn program_of(text: &str) -> String {
    crate::profile_xml::parse_element(text)
        .unwrap()
        .attribute("program")
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn the_starter_set_is_s208s_list_in_its_order() {
    let names: Vec<String> = read_all(STARTER)
        .into_iter()
        .map(|(_, _, f)| f.name)
        .collect();
    let want: Vec<&str> = S208.iter().map(|(name, ..)| *name).collect();
    assert_eq!(names, want);
    assert!(!names.iter().any(|n| n == "Axis with a precision button"));
    // The files are numbered in S208's order, so the folder lists them as the program does.
    for (i, entry) in STARTER.iter().enumerate() {
        assert!(
            entry.file.starts_with(&format!("{:02}-", i + 1)) && entry.file.ends_with(".gflow"),
            "{}",
            entry.file
        );
    }
    // None is left out on loading.
    assert_eq!(load_built_ins(STARTER).len(), S208.len());
}

#[test]
fn each_built_in_reads_and_writes_back_the_same() {
    for (file, text, _) in read_all(STARTER) {
        let (flow, facts) = read_gflow(text).unwrap();
        assert_eq!(facts.origin, None, "{file}: a built-in names no origin");
        assert_eq!(facts.saved, None, "{file}: a built-in has no saved time");
        let written = write_gflow(&flow, FileUse::BuiltIn, &program_of(text));
        assert_eq!(written, text, "{file} isn't in the writer's own form");
    }
}

#[test]
fn each_built_in_is_already_in_normal_form_and_keeps_the_rules() {
    for (file, _, flow) in read_all(STARTER) {
        assert_eq!(flow.check(), Ok(()), "{file}");
        assert_eq!(
            flow.normalized(&places()),
            flow,
            "{file} isn't in normal form"
        );
    }
}

#[test]
fn each_built_in_has_s208s_level_and_fits() {
    for ((file, _, flow), (_, level, fits)) in read_all(STARTER).into_iter().zip(S208) {
        assert_eq!(flow.level, level, "{file}");
        assert_eq!(flow.fits_inputs(), vec![fits], "{file}");
    }
}

#[test]
fn each_built_in_uses_only_kinds_the_program_has() {
    for (file, _, flow) in read_all(STARTER) {
        for b in &flow.boxes {
            assert!(
                action_registry::get(kind(b)).is_some(),
                "{file}: {} isn't a kind the program has",
                kind(b)
            );
        }
    }
}

#[test]
fn each_built_in_has_one_open_end() {
    for (file, _, flow) in read_all(STARTER) {
        assert_eq!(flow.open_ends.len(), 1, "{file}");
        assert_eq!(flow.open_ends[0].n, 1, "{file}");
    }
}

#[test]
fn each_built_in_has_all_four_texts_and_notes_that_point_into_it() {
    for (file, _, flow) in read_all(STARTER) {
        let t = texts(&flow);
        assert!(!flow.description.trim().is_empty(), "{file}: What it does");
        assert!(!t.where_to_use.trim().is_empty(), "{file}: Where to use it");
        assert!(!t.settings_to_change.trim().is_empty(), "{file}: Settings");
        let first = t.how_it_flows.first().expect("How it flows has notes");
        assert_eq!(first.target, NoteTarget::OpenEnd(1), "{file}");
        assert_eq!(first.text, OPEN_END_NOTE, "{file}");
        let ids: Vec<&str> = flow
            .boxes
            .iter()
            .filter_map(|b| b.attribute("id"))
            .collect();
        for note in &t.how_it_flows {
            assert!(!note.text.trim().is_empty(), "{file}: an empty note");
            match &note.target {
                NoteTarget::OpenEnd(n) => assert_eq!(*n, 1, "{file}"),
                NoteTarget::Box(id) => assert!(ids.contains(&id.as_str()), "{file}: {id}"),
            }
        }
        for b in &flow.boxes {
            assert!(place_of(b).is_some(), "{file}: a box with no saved place");
        }
    }
}

#[test]
fn each_output_names_what_it_sends_and_the_settings_text_says_so() {
    for (file, _, flow) in read_all(STARTER) {
        let settings = &texts(&flow).settings_to_change;
        let vjoy = boxes_of(&flow, "map-to-vjoy");
        let mut buttons: Vec<i64> = Vec::new();
        for b in &vjoy {
            assert_eq!(value_of(b, "vjoy-device-id"), "1", "{file}: vJoy 1 (S209)");
            let number: i64 = value_of(b, "vjoy-input-id").parse().unwrap();
            if value_of(b, "vjoy-input-type") == "button" {
                buttons.push(number);
            }
        }
        if !vjoy.is_empty() {
            assert!(settings.contains("vJoy 1"), "{file}: {settings}");
        }
        // E-Q8 a: the button flows start at button 1, and 2 where they need two.
        buttons.sort_unstable();
        buttons.dedup();
        assert!(
            buttons.is_empty() || buttons == [1] || buttons == [1, 2],
            "{file}: {buttons:?}"
        );
        // A key output (Map to Keyboard, or a Macro that taps one): Settings names the key.
        if !boxes_of(&flow, "map-to-keyboard").is_empty() || !boxes_of(&flow, "macro").is_empty() {
            assert!(settings.contains("key"), "{file}: {settings}");
        }
        for b in boxes_of(&flow, "change-mode") {
            for mode in b.elements().filter(|e| e.tag == "target-mode") {
                let name = value_of(mode, "name");
                assert!(settings.contains(&name), "{file}: the mode {name}");
            }
        }
        // E-Q5 a: every flow sends something: to vJoy, a key, or the modes.
        let sends = ["map-to-vjoy", "map-to-keyboard", "macro", "change-mode"];
        assert!(
            flow.boxes.iter().any(|b| sends.contains(&kind(b))),
            "{file} sends nothing"
        );
    }
}

#[test]
fn no_built_in_names_a_stick_an_osc_target_a_host_or_a_file() {
    for (file, text, flow) in read_all(STARTER) {
        assert_eq!(
            flow.stick, None,
            "{file}: no stick (the user's sticks differ)"
        );
        assert!(flow.osc_targets.is_empty(), "{file}: no OSC target");
        for tag in ["send-osc", "run-command", "load-profile", "play-sound"] {
            assert!(boxes_of(&flow, tag).is_empty(), "{file}: {tag}");
        }
        for part in [
            "device-guid",
            "<stick",
            "host=",
            "osc-target",
            ":\\",
            "uuid",
        ] {
            assert!(!text.contains(part), "{file} holds {part:?}");
        }
    }
}

#[test]
fn the_built_ins_are_read_only_and_have_no_file() {
    let w = World::new("starter", load_built_ins(STARTER));
    let items = w.lib.items();
    assert_eq!(items.len(), S208.len());
    for (i, (item, (name, ..))) in items.iter().zip(S208).enumerate() {
        assert_eq!(item.key, ItemKey::BuiltIn(u32::try_from(i).unwrap()));
        assert_eq!(item.origin, ItemOrigin::BuiltIn);
        assert_eq!(item.flow.name, name);
        assert_eq!(item.saved, None);
    }
    let first = ItemKey::BuiltIn(0);
    assert_eq!(w.lib.rename(&first, "Mine now"), Err(StoreError::ReadOnly));
    assert_eq!(w.lib.delete(&first), Err(StoreError::ReadOnly));
    assert_eq!(w.lib.path_of(&first), None);
    assert!(w.files().is_empty(), "{:?}", w.files());
}
