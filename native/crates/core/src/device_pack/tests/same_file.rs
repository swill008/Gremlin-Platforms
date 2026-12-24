// SPDX-License-Identifier: GPL-3.0-only

//! Importing the same exported file twice, and the plain words for file problems.

use super::*;
use crate::profile_model::LoadContext;

// ---- Gripe 11: the same file twice, on a profile that was saved and loaded again --------

const GUID_FILE: &str = "97b77b40-07d8-11f0-8028-444553540000";

/// A box (id `aaaaaaaa-…`) with its settings, then its connections, each `(point, to)`; a
/// connection's id is the box's with `cccccccc` first and its number second.
fn export_action(id: &str, kind: &str, to: &[(&str, &str)], props: &str) -> String {
    let connects: String = to
        .iter()
        .enumerate()
        .map(|(k, (point, to))| {
            format!(
                "<connect id=\"cccccccc-{k:04x}-4000-8000-{}\" point=\"{point}\" to=\"{to}\"/>",
                &id[24..]
            )
        })
        .collect();
    format!(
        "<action id=\"{id}\" type=\"{kind}\">{props}<property type=\"string\"><name>action-label</name><value>{kind}</value></property>{connects}</action>"
    )
}

/// An input whose one binding start connects to the box `first`; the start's id is the box's
/// with `5aaaaaaa` first, its connection's with `caaaaaaa`.
fn export_input(kind: &str, number: i64, first: &str) -> String {
    let start = format!("5aaaaaaa{}", &first[8..]);
    let connection = format!("caaaaaaa{}", &first[8..]);
    format!(
        "<input><device-id>{GUID_FILE}</device-id><input-type>{kind}</input-type><mode>Default</mode><input-id>{number}</input-id><binding id=\"{start}\"><behavior>{kind}</behavior><connect id=\"{connection}\" to=\"{first}\"/></binding></input>"
    )
}

/// A file as the program's own export writes it: an axis, a button through a Condition's true
/// point, and a hat; `value` is the Map to vJoy button number of the button.
fn export_pack(value: &str) -> Vec<u8> {
    let vjoy = |input: &str, kind: &str, number: &str| {
        format!(
            "<property type=\"int\"><name>vjoy-device-id</name><value>1</value></property><property type=\"int\"><name>vjoy-input-id</name><value>{number}</value></property><property type=\"input_type\"><name>vjoy-input-type</name><value>{kind}</value></property><property type=\"string\"><name>note</name><value>{input}</value></property>"
        )
    };
    let id = |n: u32| format!("aaaaaaaa-0000-4000-8000-{n:012x}");
    let actions = [
        export_action(&id(2), "map-to-vjoy", &[], &vjoy("axis", "axis", "3")),
        export_action(
            &id(4),
            "condition",
            &[("true", id(5).as_str())],
            "<property type=\"bool\"><name>invert</name><value>False</value></property>",
        ),
        export_action(&id(5), "map-to-vjoy", &[], &vjoy("button", "button", value)),
        export_action(&id(7), "map-to-vjoy", &[], &vjoy("hat", "hat", "1")),
    ];
    let inputs = [
        export_input("axis", 1, &id(2)),
        export_input("button", 1, &id(4)),
        export_input("hat", 1, &id(7)),
    ];
    let wires = serde_json::json!({
        "modes": [{"name": "Default", "inputs": inputs}],
        "actions": actions,
        "tree": {"Default": ""},
    })
    .to_string();
    simple_pack(SIMPLE_MODULE, &wires)
}

/// The profile as a saved file gives it back: written pretty-printed, read again.
fn saved_and_loaded(profile: &ProfileModel) -> ProfileModel {
    let text = profile.xml_text();
    assert!(
        text.contains("\n    <"),
        "the saved text is indented: {text}"
    );
    ProfileModel::load(&text, None, &LoadContext::default()).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn the_same_exported_file_twice_changes_nothing_on_a_profile_read_from_its_saved_text() {
    // Gripe 11 (found on the running program): the second import of a complete file asked
    // "Replace with This File?". The comparison now writes both profiles with the profile's
    // own writer and reads them again, so only what a Save would change counts.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let mine = "12345678-1234-1234-1234-1234567890ab";
    let bytes = export_pack("5");
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    assert_eq!(profile.inputs().filter(|i| i.device_id == mine).count(), 3);
    let mut reloaded = saved_and_loaded(&profile);
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&reloaded))
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
    // Twice more, the second time on a profile that went through another save and load.
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut reloaded),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    let third = saved_and_loaded(&reloaded);
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&third))
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
}

#[test]
fn a_changed_value_inside_one_action_makes_the_exported_file_ask_again() {
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let bytes = export_pack("5");
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["wire:Default"]);
    let mut profile = empty_profile();
    let out = imp.apply_zip(
        &bytes,
        "Right stick",
        &sel,
        Some(&mut profile),
        false,
        RIGHT,
    );
    assert!(out.ok, "{}", out.error);
    // The user changes the button number inside the container, then saves and reloads.
    let text = profile.xml_text();
    let edited = text.replace("<value>5</value>", "<value>6</value>");
    assert_ne!(text, edited, "the value 5 is in the saved text");
    let reloaded = ProfileModel::load(&edited, None, &LoadContext::default())
        .unwrap_or_else(|e| panic!("{e}"));
    let changed = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, Some(&reloaded))
        .unwrap();
    assert_eq!(changed["unchanged"], Value::Bool(false), "{changed:?}");
}

#[test]
fn a_device_photo_the_import_would_not_write_does_not_make_it_a_change() {
    // The import writes pictures/device-photo.png only for a visible background whose key
    // matches (08 S75); the store here never matches, so the photo isn't written, and the
    // file's photo must not make "would change nothing" false.
    let dir = Dir::new();
    let store = FakeStore::new(&dir.0);
    let imp = PackImport::new(&store, &NoWorld);
    let module = r#"{"kind":"control.hardware","device":"Left stick","claim":{"buttons":[1,2],"axes":[],"hats":[],"keys":[],"friendly":{"button:1":"Fire"}}}"#;
    let bytes = pack_bytes(&[
        ("gmap.json", LABEL),
        ("module.json", module),
        ("pictures/device-photo.png", "PHOTO"),
    ]);
    let (_d, path) = write_pack_file(&bytes);
    let sel = selection(&["in.checks"]);
    let out = imp.apply_zip(&bytes, "Right stick", &sel, None, false, RIGHT);
    assert!(out.ok, "{}", out.error);
    let again = imp
        .preview_import(&path, "Right stick", &sel, RIGHT, None)
        .unwrap();
    assert_eq!(again["unchanged"], Value::Bool(true), "{again:?}");
}

#[test]
fn file_problems_are_said_in_plain_words_gripe_92() {
    use xml_error::{
        plain_read_reason,
        FileKind::{DeviceFile, Profile},
    };
    let empty = xml_error::parse_error_text("").unwrap();
    assert_eq!(plain_read_reason(Profile, &empty), "The file is empty.");
    let junk = xml_error::parse_error_text("garbage").unwrap();
    assert_eq!(
        plain_read_reason(Profile, &junk),
        "This isn't a profile file."
    );
    let newer = "'This profile is of version 18; only version 17 can be read.'";
    assert_eq!(
        plain_read_reason(Profile, newer),
        "This profile was made by a newer version of Gremlin-Platforms. Update the program to open it."
    );
    // An older version, or any other loader sentence, is "can't be read".
    let older = "'This profile is of version 3; only version 17 can be read.'";
    assert_eq!(
        plain_read_reason(Profile, older),
        "This file can't be read. Check that it's the right file and try again."
    );
    assert_eq!(
        plain_read_reason(Profile, "the number 'abc' in the file isn't a whole number"),
        "This file can't be read. Check that it's the right file and try again."
    );
    assert_eq!(
        plain_read_reason(DeviceFile, "it has no gmap.json"),
        "This isn't a device file."
    );
    assert_eq!(
        plain_read_reason(DeviceFile, "Not a valid zip."),
        "This isn't a device file."
    );
    for text in [
        "The file is empty.",
        "This isn't a profile file.",
        "This file can't be read. Check that it's the right file and try again.",
    ] {
        assert!(!text.contains("line ") && !text.contains("zip"));
    }
}
