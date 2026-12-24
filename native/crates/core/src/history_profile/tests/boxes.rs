// SPDX-License-Identifier: GPL-3.0-only

//! History reads an input as boxes and connections (08 S2, S3, S141, S142, S143; 16 S97). Each
//! test says why it fails on the code before the Binding Flow Editor: that code resolved
//! `<action-id>` references to a depth of 50 and kept every attribute but `id`, so a place
//! counted as a change, a binding's boxes were not found and a long path was cut.

use super::*;

const DEVICE: &str = "11111111-1111-4111-8111-111111111111";

/// One input on button 3 in Default with the given starts (`<binding>` elements).
fn input(id: u32, starts: &str) -> String {
    format!(
        "<input><device-id>{DEVICE}</device-id><input-type>button</input-type>\
         <mode>Default</mode><input-id>{id}</input-id>{starts}</input>"
    )
}

fn start(id: &str, place: &str, connects: &str) -> String {
    format!("<binding id=\"{id}\"><behavior>button</behavior>{place}{connects}</binding>")
}

fn to(id: &str, to: &str) -> String {
    format!("<connect id=\"{id}\" to=\"{to}\"/>")
}

fn at(x: i32, y: i32) -> String {
    format!("<place x=\"{x}\" y=\"{y}\"/>")
}

/// A box of type `kind` with one setting, then `rest` (place, connections, lane).
fn boxed(id: &str, kind: &str, value: &str, rest: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"{kind}\"><property type=\"string\"><name>text</name>\
         <value>{value}</value></property>{rest}</action>"
    )
}

fn profile(inputs: &str, library: &str) -> String {
    format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><library>{library}</library></profile>"
    )
}

fn titles(before: &str, after: &str) -> Vec<String> {
    changes(Some(before), after, &rule)
        .into_iter()
        .filter(|c| c.kind == "input")
        .map(|c| c.title)
        .collect()
}

/// What `record_save` wrote to the profile area, one line per entry.
fn written(before: Option<&str>, after: &str) -> Vec<Value> {
    let files = Arc::new(Files::default());
    let history = History::new(
        Box::new(SharedFiles(Arc::clone(&files))),
        Arc::new(Host),
        Arc::new(VirtualClock::starting_now()),
    );
    record_save(&history, "p.xml", "p.xml", before, after, &rule, &[]);
    files
        .read_area("profile")
        .map(|d| String::from_utf8(d).unwrap())
        .unwrap_or_default()
        .lines()
        .map(|l| crate::pyjson::parse(l).expect("line"))
        .collect()
}

fn one_box(place: &str) -> String {
    profile(
        &input(3, &start("s1", &at(1, 1), &to("c1", "b1"))),
        &boxed("b1", "map-to-keyboard", "a", place),
    )
}

/// 08 S141, 16 S97. Fails today: the comparison kept `place`'s attributes, so a moved box was a
/// change, an entry and a "Saved" line.
#[test]
fn a_save_in_which_only_places_changed_records_no_entry() {
    let (before, after) = (one_box(&at(10, 10)), one_box(&at(900, 40)));
    assert!(titles(&before, &after).is_empty());
    assert!(only_places_changed(Some(&before), &after));
    assert!(written(Some(&before), &after).is_empty());
    // A first place, and a start's own place, are places too.
    let placed = profile(
        &input(3, &start("s1", &at(7, 7), &to("c1", "b1"))),
        &boxed("b1", "map-to-keyboard", "a", ""),
    );
    let bare = profile(
        &input(3, &start("s1", "", &to("c1", "b1"))),
        &boxed("b1", "map-to-keyboard", "a", ""),
    );
    assert!(titles(&bare, &placed).is_empty());
    assert!(written(Some(&bare), &placed).is_empty());
}

/// 08 S3, S2. Fails today: the old reader found no boxes under `<binding>`, so a changed
/// setting was no change.
#[test]
fn a_changed_setting_is_one_entry_and_new_ids_alone_are_none() {
    let before = one_box("");
    let after = profile(
        &input(3, &start("s1", &at(1, 1), &to("c1", "b1"))),
        &boxed("b1", "map-to-keyboard", "b", ""),
    );
    assert_eq!(
        titles(&before, &after),
        ["Changed the actions of Unnamed device Button 3 in Default"]
    );
    let renamed = profile(
        &input(3, &start("s9", &at(1, 1), &to("c9", "b9"))),
        &boxed("b9", "map-to-keyboard", "a", ""),
    );
    assert!(titles(&before, &renamed).is_empty());
    let entries = written(Some(&before), &after);
    assert_eq!(entries.len(), 2, "the input's entry and the save's own");
}

/// 08 S3 (the order number is how the binding runs, 16 S19). Fails today: connections were not
/// read.
#[test]
fn a_different_order_on_one_point_is_a_change() {
    let two = |first: &str, second: &str| {
        profile(
            &input(3, &start("s1", "", &(to("c1", first) + &to("c2", second)))),
            &(boxed("b1", "map-to-keyboard", "a", "") + &boxed("b2", "play-sound", "z", "")),
        )
    };
    assert_eq!(titles(&two("b1", "b2"), &two("b2", "b1")).len(), 1);
    // Only a connection's id differs: no change.
    assert!(titles(
        &two("b1", "b2"),
        &two("b1", "b2").replace("\"c1\"", "\"k1\"")
    )
    .is_empty());
}

/// 08 S142, S2. Fails today: a start's boxes were not reached, so `actions` was empty. The text of
/// each box is kept with its place, so a restore puts it back (16 S97).
#[test]
fn an_entry_holds_each_box_the_input_reaches_once_with_its_place() {
    // start -> a -> (b, c); b -> c: c is one box, reached twice.
    let library = boxed(
        "a",
        "chain",
        "1",
        &(at(5, 6) + &to("k1", "b") + &to("k2", "c")),
    ) + &boxed("b", "play-sound", "2", &to("k3", "c"))
        + &boxed("c", "run-command", "3", "");
    let text = profile(&input(3, &start("s", "", &to("c0", "a"))), &library);
    let found = changes(None, &text, &rule);
    let actions = found[0].after["actions"].as_array().unwrap();
    assert_eq!(actions.len(), 3);
    assert!(actions[0].as_str().unwrap().contains("id=\"a\""));
    assert!(actions[0]
        .as_str()
        .unwrap()
        .contains("<place x=\"5\" y=\"6\" />"));
    assert!(actions[1].as_str().unwrap().contains("id=\"b\""));
    assert!(actions[2].as_str().unwrap().contains("id=\"c\""));
}

/// 08 S143. Fails today: the walkers stopped at a depth of 50, so a change at the end of a longer
/// path was missed; and a loop is read once.
#[test]
fn a_long_binding_and_a_loop_are_read_whole() {
    let chain = |last: &str| {
        let mut library = String::new();
        for n in 0..120 {
            let next = if n == 119 {
                String::new()
            } else {
                to(&format!("k{n}"), &format!("b{}", n + 1))
            };
            let value = if n == 119 { last } else { "x" };
            library += &boxed(&format!("b{n}"), "chain", value, &next);
        }
        profile(&input(3, &start("s", "", &to("c0", "b0"))), &library)
    };
    assert_eq!(titles(&chain("1"), &chain("2")).len(), 1);
    // start -> a -> wait -> a: a loop through a Wait box.
    let looped = |value: &str| {
        profile(
            &input(3, &start("s", "", &to("c0", "a"))),
            &(boxed("a", "map-to-keyboard", value, &to("k1", "w"))
                + &boxed("w", "wait", "200", &to("k2", "a"))),
        )
    };
    assert!(titles(&looped("1"), &looped("1")).is_empty());
    assert_eq!(titles(&looped("1"), &looped("2")).len(), 1);
    let found = changes(None, &looped("1"), &rule);
    assert_eq!(found[0].after["actions"].as_array().unwrap().len(), 2);
}

/// 08 S142. Fails today: a shared box was reached through `<action-id>` only.
#[test]
fn a_changed_shared_box_is_an_entry_for_each_control_that_reaches_it() {
    let both = |value: &str| {
        profile(
            &(input(3, &start("s1", "", &to("c1", "x")))
                + &input(4, &start("s2", "", &to("c2", "x")))),
            &boxed("x", "map-to-keyboard", value, ""),
        )
    };
    let found = titles(&both("a"), &both("b"));
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found[0].contains("Button 3") && found[1].contains("Button 4"));
}

/// 08 S142 and 04 S14: a box a deleted box left, which keeps its lane and binding, is recorded
/// with that binding; one with a lane and no binding is in no entry until a connection reaches it.
#[test]
fn a_box_kept_by_its_lane_is_recorded_under_its_binding_only() {
    let lane = |binding: &str| {
        let binding = if binding.is_empty() {
            String::new()
        } else {
            format!(" binding=\"{binding}\"")
        };
        format!("<lane mode=\"Default\"{binding}/>")
    };
    let with = |value: &str, binding: &str| {
        profile(
            &input(3, &start("s1", "", "")),
            &boxed("x", "play-sound", value, &lane(binding)),
        )
    };
    assert_eq!(titles(&with("a", "s1"), &with("b", "s1")).len(), 1);
    assert!(titles(&with("a", ""), &with("b", "")).is_empty());
    let found = changes(None, &with("a", "s1"), &rule);
    assert_eq!(found[0].after["actions"].as_array().unwrap().len(), 1);
}
