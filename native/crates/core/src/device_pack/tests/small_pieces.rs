// SPDX-License-Identifier: GPL-3.0-only

//! Small pieces of the Device Pack: module text, picture names, ids, vJoy names and limits.

use super::*;
use crate::library_copy::PackPort;
use crate::profile_model::Controls;

// ---- small pieces -----------------------------------------------------------------

#[test]
fn module_text_is_python_json() {
    let doc = serde_json::json!({"a": "é𝄞", "b": [1, 2]});
    assert_eq!(
        module_text(doc.as_object().unwrap()),
        "{\n  \"a\": \"\\u00e9\\ud834\\udd1e\",\n  \"b\": [\n    1,\n    2\n  ]\n}\n"
    );
}

#[test]
fn picture_names_and_refs() {
    assert_eq!(normal_ref(" pictures\\a.png "), "pictures/a.png");
    assert_eq!(normal_ref("qml/maps/b.png"), "pictures/b.png");
    assert_eq!(normal_ref("file:///x/c.png"), "file:///x/c.png");
    assert_eq!(normal_ref("C:\\x\\c.png"), "C:\\x\\c.png");
    assert_eq!(normal_ref(""), "");
    assert_eq!(gmap_ref("pictures\\a.png"), "a.png");
    assert_eq!(gmap_ref("other/a.png"), "other/a.png");
    assert_eq!(safe_picture_name("my pic!.PNG", "x.jpg"), "my_pic_.PNG");
    assert_eq!(safe_picture_name("..hidden", "x.jpg"), "hidden.jpg");
    assert_eq!(safe_picture_name("", "fallback.png"), "fallback.png");
    assert_eq!(safe_picture_name("a.txt", "x.jpg"), "a.txt.jpg");
}

#[test]
fn action_ids_are_swapped_whatever_their_case() {
    let moves = vec![(
        "aaaaaaaa-0000-4000-8000-000000000001".to_owned(),
        "NEW".to_owned(),
    )];
    let blocks = vec![
        "<a id=\"AAAAAAAA-0000-4000-8000-000000000001\"/>".to_owned(),
        "<b>aaaaaaaa-0000-4000-8000-000000000002</b>".to_owned(),
    ];
    assert_eq!(
        swap_ids(&blocks, &moves),
        [
            "<a id=\"NEW\"/>",
            "<b>aaaaaaaa-0000-4000-8000-000000000002</b>"
        ]
    );
}

#[test]
fn vjoy_names_and_moves() {
    assert_eq!(vjoy_number(" VJoy 2 "), 2);
    assert_eq!(vjoy_number("vJoy"), 0);
    assert_eq!(vjoy_number("vJoy 2b"), 0);
    let output = serde_json::json!({"device": "vJoy 1", "pack": {"slug": "vJoy 1", "exportedName": "vJoy 1"}});
    let targets = BTreeMap::from([("vJoy 1".to_owned(), "vJoy 3".to_owned())]);
    let moves = vjoy_moves(&[output.as_object().unwrap().clone()], &targets, &|n| {
        n.to_owned()
    });
    assert_eq!(moves, BTreeMap::from([(1, 3)]));
    let xml = vec![
        "<action id=\"x\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name><value>1</value></property></action>"
            .to_owned(),
    ];
    let moves = RefMoves {
        vjoys: moves,
        ..RefMoves::default()
    };
    let out = moved_blocks(&xml, &moves);
    assert!(out[0].contains("<value>3</value>"), "{}", out[0]);
}

#[test]
fn device_limits_use_the_axis_map_or_the_count() {
    let mut dev = LiveDevice {
        guid: "{AB}".into(),
        button_count: 2,
        hat_count: 1,
        axis_count: 3,
        axis_indices: vec![1, 0, 5],
        ..LiveDevice::default()
    };
    // An axis map with a 0 (unknown) falls back to 1..=count.
    let l = device_limits(std::slice::from_ref(&dev), "{ab}").unwrap();
    assert_eq!(l["axis"], HashSet::from([1, 2, 3]));
    assert_eq!(l["button"], HashSet::from([1, 2]));
    assert_eq!(l["hat"], HashSet::from([1]));
    dev.axis_indices = vec![1, 4, 5];
    let l = device_limits(std::slice::from_ref(&dev), " {AB} ").unwrap();
    assert_eq!(l["axis"], HashSet::from([1, 4, 5]));
    assert!(device_limits(std::slice::from_ref(&dev), "").is_none());
    assert!(device_limits(std::slice::from_ref(&dev), "{other}").is_none());
}

/// D-OFFLINE-EDIT: a stick that isn't plugged in has the owner's whole stored list as its
/// limits (so the "doesn't have these controls" note also comes for it); a plugged-in stick
/// keeps its live list; a stick with no whole list has none (no note). On the old code the live
/// list alone answered, so an unplugged stick always had no limits.
#[test]
fn the_target_limits_of_an_unplugged_stick_are_its_whole_stored_list() {
    let dir = Dir::new();
    let mut store = FakeStore::new(&dir.0);
    let away = "{44444444-4444-4444-4444-444444444444}";
    let stored = Controls::from([
        ("button".to_owned(), HashSet::from([1, 2, 3])),
        ("axis".to_owned(), HashSet::from([1, 7])),
        ("hat".to_owned(), HashSet::from([1])),
    ]);
    store.unplugged.push((away.to_owned(), stored.clone()));
    let imp = PackImport::new(&store, &NoWorld);
    assert_eq!(imp.target_limits(away), Some(stored.clone()));
    assert_eq!(
        imp.target_limits(&away.to_lowercase().replace(['{', '}'], "")),
        Some(stored)
    );
    assert!(imp
        .target_limits("{55555555-5555-5555-5555-555555555555}")
        .is_none());
    // Plugged in: the live list, unchanged.
    assert_eq!(
        imp.target_limits(RIGHT).unwrap()["button"],
        HashSet::from([1, 2, 3, 4])
    );
    assert_eq!(
        PackPort::device_limits(&imp, away).unwrap()["axis"],
        HashSet::from([1, 7])
    );
}

/// Gripe 37: the copy preview said "What X has isn't known" for a plugged-in stick, because the
/// live list's id has dashes and braces and the Library's has neither (only case and spaces
/// were ignored).
#[test]
fn device_limits_find_the_stick_whatever_the_id_is_spelled_like() {
    let dev = LiveDevice {
        guid: "{ABCD1234-0000-1111-2222-333344445555}".into(),
        button_count: 2,
        axis_count: 1,
        axis_indices: vec![1],
        ..LiveDevice::default()
    };
    for spelled in [
        "ABCD1234000011112222333344445555",
        "abcd1234-0000-1111-2222-333344445555",
    ] {
        assert!(
            device_limits(std::slice::from_ref(&dev), spelled).is_some(),
            "{spelled}"
        );
    }
}
