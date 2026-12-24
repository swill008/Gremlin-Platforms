// SPDX-License-Identifier: GPL-3.0-only

//! The loop check's lines (16 S25, S148; 01 S269-S272; 13 S74). Old code: no check, no label.

use super::*;
use crate::profile_xml::read;

fn profile(second_link: &str) -> Profile {
    read(&format!(
        r#"<profile version="17"><inputs>
<input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id>
<binding id="s1"><behavior>button</behavior><connect id="c1" to="a"/></binding></input>
<input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>2</input-id>
<binding id="s2"><behavior>button</behavior><connect id="c2" to="k"/></binding></input>
</inputs><library>
<action id="a" type="map-to-keyboard"><connect id="c3" point="out" to="b"/></action>
<action id="b" type="{second_link}"><connect id="c4" point="out" to="a"/></action>
<action id="k" type="map-to-keyboard"/>
</library><modes><mode>Default</mode></modes></profile>"#
    ))
    .unwrap()
}

/// A loaded loop gives one line for the binding that reaches it, naming its boxes once each;
/// the binding with no loop gets none. Fails on old code: there is no check.
#[test]
fn a_loop_without_a_wait_box_is_one_line_naming_its_boxes() {
    let file = profile("response-curve");
    let lines = loop_lines_of(&file);
    assert_eq!(lines.len(), 1);
    assert_eq!(lines[0].start.start, "s1");
    assert_eq!(lines[0].boxes, ["a", "b"]);
    assert_eq!(
        lines[0].names,
        [
            action_registry::shown_name("map-to-keyboard"),
            action_registry::shown_name("response-curve")
        ]
    );
}

/// A Wait box in the loop makes it allowed (16 S24): no line.
#[test]
fn a_loop_through_a_wait_box_is_no_line() {
    assert!(loop_lines_of(&profile("wait")).is_empty());
}

/// The check is listed last, with its label and the API's fix text (13 S74).
#[test]
fn the_check_has_its_label_and_fix() {
    assert_eq!(crate::health::CHECKS[5], "loop");
    assert_eq!(crate::health::label("loop"), "Loop without a Wait box");
    assert_eq!(
        crate::health::fix("loop"),
        "Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it."
    );
    // 01 S271: the Why panel's words end with the API's fix, one owner for the sentence
    // (the old code had the two worded apart: "route one connection" and "send one connection
    // of the loop").
    assert_eq!(
        panel(),
        "These boxes make a loop with no Wait box in it, so the profile doesn't run them. Open the Binding Flow Editor and send one connection of the loop through a Wait box, or remove it."
    );
    assert!(panel().ends_with(FIX));
    assert_eq!(
        WHY,
        "These boxes loop without a Wait box, so the profile leaves them out."
    );
}

/// `loop_findings` makes one finding per line with the hover text and the API's fix; the rows of
/// a looped file end (each box once) and the toolbar's count adds the loop. Old code: a looped
/// file could not be read, and no check counted it.
#[test]
fn a_looped_file_gives_one_finding_and_counts_in_the_toolbar_number() {
    let file = profile("response-curve");
    let lines = loop_lines_of(&file);
    let found = crate::health::loop_findings(&lines);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].check, "loop");
    assert_eq!(found[0].why, WHY);
    assert_eq!(found[0].fix, FIX);
    let facts = crate::health::tests::Fake::default();
    let rows = crate::health::rows_of(&file, "open", "p", "", &facts);
    assert_eq!(rows.len(), 3, "a, b once each, and k");
    let keys: std::collections::HashSet<String> = rows.iter().map(crate::health::row_key).collect();
    assert_eq!(keys.len(), 3, "each box's row has its own key (H-5)");
    assert_eq!(crate::health::broken_count_of(&file, &facts, &[]), 1);
    let fine = profile("wait");
    assert_eq!(crate::health::broken_count_of(&fine, &facts, &[]), 0);
}
