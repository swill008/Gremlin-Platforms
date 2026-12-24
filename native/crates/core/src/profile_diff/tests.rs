// SPDX-License-Identifier: GPL-3.0-only

//! The profile compare (13 S150, 08 S146). The first block names boxes and connections and
//! leaves places and ids out; each of those tests fails on the old code, which followed
//! `<action-id>` references of the old layout (a version 17 profile has none, so it saw nothing
//! of a binding) and compared a `place` as an ordinary attribute.

use super::*;

const STICK: &str = "stick";

fn input(id: u32, start: &str) -> String {
    format!(
        "<input><device-id>{STICK}</device-id><input-type>button</input-type>\
         <mode>Default</mode><input-id>{id}</input-id>{start}</input>"
    )
}

fn start(id: &str, connects: &str) -> String {
    format!("<binding id=\"{id}\"><behavior>button</behavior>{connects}</binding>")
}

fn to(id: &str, point: &str, to: &str) -> String {
    format!("<connect id=\"{id}\" point=\"{point}\" to=\"{to}\"/>")
}

/// A start connect (no point) to `to`.
fn from_start(id: &str, to: &str) -> String {
    format!("<connect id=\"{id}\" to=\"{to}\"/>")
}

fn boxed(id: &str, kind: &str, button: &str, rest: &str) -> String {
    format!("<action id=\"{id}\" type=\"{kind}\"><button>{button}</button>{rest}</action>")
}

fn profile(inputs: &str, library: &str, modes: &str, settings: &str) -> String {
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings>{settings}</settings>\
         <library>{library}</library><modes>{modes}</modes></profile>"
    )
}

const SETTINGS: &str = "<startup-mode>Default</startup-mode>";
const MODES: &str = "<mode>Default</mode>";

/// A start joined to one box `a1` whose button is `button`, the box placed at `place`.
fn simple_at(button: &str, place: &str) -> String {
    profile(
        &input(20, &start("s", &from_start("c", "a1"))),
        &boxed("a1", "map-to-keyboard", button, place),
        MODES,
        SETTINGS,
    )
}

fn simple(button: &str) -> String {
    simple_at(button, "")
}

fn paths(diff: &Diff) -> Vec<&str> {
    diff.differences.iter().map(|d| d.path.as_str()).collect()
}

const FIELD: &str = "modes.Default.bindings[stick/button/20].configs[0].boxes[0].button";

#[test]
fn two_profiles_differing_in_one_box_field_answer_that_one_field() {
    let diff = diff_texts(&simple("1"), &simple("2")).unwrap();
    assert_eq!(
        diff.differences,
        vec![Difference {
            path: FIELD.to_owned(),
            a: Some("1".to_owned()),
            b: Some("2".to_owned()),
        }]
    );
    assert!(diff.same > 0);
}

#[test]
fn the_same_profile_has_no_differences() {
    let diff = diff_texts(&simple("1"), &simple("1")).unwrap();
    assert!(diff.differences.is_empty());
    assert!(diff.same > 0);
}

/// 08 S146: a box that only moved is no difference, and neither are the ids of boxes, starts and
/// connections.
#[test]
fn a_moved_box_and_new_ids_are_never_a_difference() {
    let moved = simple_at("1", "<place x=\"400\" y=\"90\"/>");
    let diff = diff_texts(&simple("1"), &moved).unwrap();
    assert!(diff.differences.is_empty(), "{:?}", diff.differences);
    let other_ids = profile(
        &input(20, &start("s9", &from_start("c9", "z"))),
        &boxed("z", "map-to-keyboard", "1", ""),
        MODES,
        SETTINGS,
    );
    let diff = diff_texts(&simple("1"), &other_ids).unwrap();
    assert!(diff.differences.is_empty(), "{:?}", diff.differences);
}

/// 08 S146: a change of order on one point is a difference. The boxes are named by their place in
/// reach order, so the two boxes swap and their buttons differ, while the connections still read
/// start -> boxes[0], start -> boxes[1].
#[test]
fn a_changed_order_on_one_point_is_a_difference() {
    let two = |first: &str, second: &str| {
        profile(
            &input(
                20,
                &start("s", &(from_start("c1", first) + &from_start("c2", second))),
            ),
            &(boxed("x", "map-to-keyboard", "1", "") + &boxed("y", "map-to-keyboard", "2", "")),
            MODES,
            SETTINGS,
        )
    };
    let diff = diff_texts(&two("x", "y"), &two("y", "x")).unwrap();
    let prefix = "modes.Default.bindings[stick/button/20].configs[0]";
    assert_eq!(
        paths(&diff),
        vec![
            format!("{prefix}.boxes[0].button"),
            format!("{prefix}.boxes[1].button")
        ]
    );
    assert!(diff_texts(&two("x", "y"), &two("x", "y"))
        .unwrap()
        .differences
        .is_empty());
}

/// A point's name is part of the connection.
#[test]
fn a_connection_moved_to_another_point_is_a_difference() {
    let on = |point: &str| {
        profile(
            &input(20, &start("s", &from_start("c0", "t"))),
            &(boxed("t", "tempo", "", &to("c1", point, "k"))
                + &boxed("k", "map-to-keyboard", "1", "")),
            MODES,
            SETTINGS,
        )
    };
    let diff = diff_texts(&on("short"), &on("long")).unwrap();
    assert!(paths(&diff)
        .iter()
        .any(|p| p.ends_with("connections[boxes[0].short#1]")));
    assert!(paths(&diff)
        .iter()
        .any(|p| p.ends_with("connections[boxes[0].long#1]")));
}

/// A loop through a Wait box is read once (08 S143).
#[test]
fn a_loop_is_compared_without_end() {
    let looped = |button: &str| {
        profile(
            &input(20, &start("s", &from_start("c0", "a"))),
            &(boxed("a", "map-to-keyboard", button, &to("c1", "out", "w"))
                + &boxed("w", "wait", "", &to("c2", "out", "a"))),
            MODES,
            SETTINGS,
        )
    };
    let diff = diff_texts(&looped("1"), &looped("2")).unwrap();
    assert_eq!(
        paths(&diff),
        vec!["modes.Default.bindings[stick/button/20].configs[0].boxes[0].button"]
    );
}

#[test]
fn an_input_only_one_side_has_is_missing_on_the_other() {
    let two = profile(
        &(input(20, &start("s", &from_start("c", "a1")))
            + &input(21, &start("t", &from_start("d", "a2")))),
        &(boxed("a1", "map-to-keyboard", "1", "") + &boxed("a2", "map-to-keyboard", "7", "")),
        MODES,
        SETTINGS,
    );
    let diff = diff_texts(&simple("1"), &two).unwrap();
    let added = diff
        .differences
        .iter()
        .find(|d| d.path == "modes.Default.bindings[stick/button/21].configs[0].boxes[0].button")
        .expect("the new input's box is listed");
    assert_eq!((added.a.as_deref(), added.b.as_deref()), (None, Some("7")));
    assert!(
        diff.differences
            .iter()
            .all(|d| d.path.contains("button/21")),
        "{:?}",
        paths(&diff)
    );
}

#[test]
fn a_second_box_and_a_changed_setting_and_mode_are_listed() {
    let changed = profile(
        &input(
            20,
            &start("s", &(from_start("c", "a1") + &from_start("d", "a2"))),
        ),
        &(boxed("a1", "map-to-keyboard", "1", "") + &boxed("a2", "map-to-keyboard", "5", "")),
        "<mode>Default</mode><mode parent=\"Default\">Flight</mode>",
        "<startup-mode>Flight</startup-mode>",
    );
    let diff = diff_texts(&simple("1"), &changed).unwrap();
    let list = paths(&diff);
    assert!(list.contains(&"settings.startup-mode"), "{list:?}");
    assert!(list.contains(&"modes.Flight.parent"), "{list:?}");
    assert!(
        list.contains(&"modes.Default.bindings[stick/button/20].configs[0].boxes[1].button"),
        "{list:?}"
    );
}

#[test]
fn a_box_no_start_reaches_is_listed_under_the_library_by_its_place() {
    let loose = |button: &str| {
        profile(
            &input(20, &start("s", &from_start("c", "a1"))),
            &(boxed("a1", "map-to-keyboard", "1", "")
                + &boxed("x", "map-to-keyboard", button, "<lane mode=\"Default\"/>")),
            MODES,
            SETTINGS,
        )
    };
    let diff = diff_texts(&loose("3"), &loose("4")).unwrap();
    assert_eq!(paths(&diff), vec!["library[0].button"]);
}

/// 08 S146: a file in the old layout is converted in memory first; the text given is not changed.
/// Fails today: no converter, and a version 16 profile was read as it was.
#[test]
fn a_file_in_the_old_layout_is_converted_in_memory_first() {
    let old = |button: &str| {
        format!(
            "<profile version=\"16\"><inputs><input><device-id>{STICK}</device-id>\
             <input-type>button</input-type><mode>Default</mode><input-id>20</input-id>\
             <action-configuration><root-action>r</root-action><behavior>button</behavior>\
             </action-configuration></input></inputs><settings>{SETTINGS}</settings><library>\
             <action id=\"r\" type=\"root\"><actions><action-id>a1</action-id></actions></action>\
             <action id=\"a1\" type=\"map-to-keyboard\"><button>{button}</button></action>\
             </library><modes>{MODES}</modes></profile>"
        )
    };
    let diff = diff_texts(&old("1"), &simple("2")).unwrap();
    assert_eq!(paths(&diff), vec![FIELD]);
    let same = diff_texts(&old("1"), &simple("1")).unwrap();
    assert!(same.differences.is_empty(), "{:?}", same.differences);
}

#[test]
fn an_unreadable_profile_is_an_error_and_json_has_null_for_a_missing_side() {
    assert!(diff_texts("not xml", &simple("1")).is_err());
    assert!(diff_texts(&simple("1"), "<profile version=\"99\"/>").is_err());
    assert!(diff_texts("<settings/>", &simple("1")).is_err());
    let missing = Difference {
        path: "p".to_owned(),
        a: None,
        b: Some("x".to_owned()),
    };
    assert_eq!(missing.to_json(), json!({"path": "p", "a": null, "b": "x"}));
}
