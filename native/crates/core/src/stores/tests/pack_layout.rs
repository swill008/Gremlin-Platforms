// SPDX-License-Identifier: GPL-3.0-only

//! The pack's number and layout (08 S55, S60, S151; 16 S279, S303): number 3 from the Binding
//! Flow Editor on, and the old layout found by its shape, whatever number the pack says.

use super::*;

/// A pack of these members, as bytes.
fn pack_of(members: &[(&str, &str)]) -> Vec<u8> {
    PackMembers {
        members: members
            .iter()
            .map(|(n, d)| ((*n).to_owned(), d.as_bytes().to_vec()))
            .collect(),
    }
    .write()
    .unwrap()
}

fn label(version: Option<i64>) -> String {
    match version {
        Some(n) => format!(r#"{{"format":"gremlin-device","version":{n},"parts":["folder"]}}"#),
        None => r#"{"format":"gremlin-device","parts":["folder"]}"#.to_owned(),
    }
}

/// Wires whose one input block holds an old list (an `<action-configuration>`).
const OLD_WIRES: &str = r#"{"modes":[{"name":"Default","lines":["Button 1"],"inputs":["<input><device-id>d</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><action-configuration><root-action>aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa</root-action><behavior>button</behavior></action-configuration></input>"]}],"actions":["<action id=\"aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa\" type=\"root\"><actions><action-id>bbbbbbbb-bbbb-bbbb-bbbb-bbbbbbbbbbbb</action-id></actions></action>"],"tree":{"Default":""}}"#;

/// Wires in the new layout: a start whose connection reaches a placed box.
const NEW_WIRES: &str = r#"{"modes":[{"name":"Default","lines":["Button 1"],"inputs":["<input><device-id>d</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><binding id=\"s1\"><behavior>button</behavior><connect id=\"c1\" to=\"b1\"/></binding></input>"]}],"actions":["<action id=\"b1\" type=\"map-to-vjoy\"><place x=\"40\" y=\"80\"/></action>"],"tree":{"Default":""}}"#;

/// 16 S279, 08 S151: a pack with old lists is the old layout whatever number it says (none, 1,
/// 2 or 3) and gets the old-layout sentence. Old code: numbers 1 and 2 read, 3 was "newer".
#[test]
fn a_pack_with_old_lists_is_the_old_layout_whatever_its_number() {
    for version in [None, Some(1), Some(2), Some(3)] {
        let bytes = pack_of(&[
            ("gmap.json", &label(version)),
            ("module.json", "{}"),
            ("bindings/wires.json", OLD_WIRES),
        ]);
        let error = DevicePack::read(&bytes).unwrap_err();
        assert!(error.is_old_layout(), "{version:?}: {error}");
        assert_eq!(
            error.to_string(),
            crate::error::OLD_LAYOUT_SENTENCE,
            "{version:?}"
        );
        assert!(DevicePack::read_lenient(&bytes)
            .unwrap_err()
            .is_old_layout());
    }
}

/// 3.1: a pack of number 1 or 2 with no old list in it (no bindings) is read as it is, and a
/// pack of number 3 with boxes and connections reads. Old code: number 3 was refused as newer.
#[test]
fn a_pack_of_number_two_with_no_bindings_reads_and_number_three_reads() {
    for version in [None, Some(1), Some(2)] {
        let bytes = pack_of(&[("gmap.json", &label(version)), ("module.json", "{}")]);
        assert!(DevicePack::read(&bytes).is_ok(), "{version:?}");
        let bytes = pack_of(&[
            ("gmap.json", &label(version)),
            ("module.json", "{}"),
            (
                "bindings/wires.json",
                r#"{"modes":[],"actions":[],"tree":{}}"#,
            ),
        ]);
        assert!(DevicePack::read(&bytes).is_ok(), "{version:?}");
    }
    let bytes = pack_of(&[
        ("gmap.json", &label(Some(3))),
        ("module.json", "{}"),
        ("bindings/wires.json", NEW_WIRES),
    ]);
    let read = DevicePack::read(&bytes).unwrap();
    assert!(read.wires.unwrap()["actions"][0]
        .as_str()
        .unwrap()
        .contains("<place x=\"40\" y=\"80\"/>"));
    assert_eq!(GMAP_VERSION, 3);
}

/// Kept pin (08 S60): a reader of number 2 (the released 2.0.7) refuses a pack that says 3 with
/// "Update the program to import it.", and this program (a reader of 3) refuses 4 the same way.
#[test]
fn a_reader_of_number_two_refuses_a_pack_of_number_three() {
    let three: Value = serde_json::from_str(&label(Some(3))).unwrap();
    assert_eq!(
        newer_than(&three, 2).as_deref(),
        Some("This file was made by a newer Gremlin-Platforms. Update the program to import it.")
    );
    assert_eq!(newer_than(&three, GMAP_VERSION), None);
    let four: Value = serde_json::from_str(&label(Some(4))).unwrap();
    assert!(newer_than(&four, GMAP_VERSION).is_some());
    let bytes = pack_of(&[("gmap.json", &label(Some(4))), ("module.json", "{}")]);
    assert_eq!(
        DevicePack::read(&bytes).unwrap_err().to_string(),
        "This file was made by a newer Gremlin-Platforms. Update the program to import it."
    );
}
