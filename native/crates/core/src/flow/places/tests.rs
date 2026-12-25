// SPDX-License-Identifier: GPL-3.0-only

//! Places are skipped by every comparison (16 S97, S98).

use super::*;
use crate::flow::{connections_of, place_of, settings_of};

const BOX: &str = r#"<action id="a" type="test-box">
    <property type="string"><name>action-label</name><value>Fire</value></property>
    <place x="40" y="120"/>
    <connect id="c1" point="out" to="b"/>
    <lane mode="Default"/>
</action>"#;

#[test]
fn strip_places_leaves_settings_and_connections() {
    let action = parse_element(BOX).unwrap();
    let stripped = strip_places(&action);
    assert_eq!(place_of(&stripped), None);
    assert!(stripped.elements().all(|e| e.tag != "place"));
    assert_eq!(settings_of(&stripped), settings_of(&action));
    assert_eq!(connections_of(&stripped), connections_of(&action));
    assert_eq!(stripped.child("lane"), action.child("lane"));
}

#[test]
fn strip_places_removes_them_at_any_depth() {
    let library = parse_element(&format!(
        r#"<profile><inputs><input><binding id="s1"><behavior>button</behavior><place x="1" y="2"/>
            <connect id="c0" to="a"/></binding></input></inputs><library>{BOX}</library></profile>"#
    ))
    .unwrap();
    let text = et_tostring(&strip_places(&library));
    assert!(!text.contains("<place"), "{text}");
    assert!(text.contains(r#"<connect id="c0" to="a" />"#), "{text}");
    assert!(
        text.contains(r#"<connect id="c1" point="out" to="b" />"#),
        "{text}"
    );
}

#[test]
fn two_texts_that_differ_only_by_places_compare_equal_once_stripped() {
    let moved = BOX.replace(r#"<place x="40" y="120"/>"#, r#"<place x="300" y="-8"/>"#);
    let never_placed = BOX.replace(r#"<place x="40" y="120"/>"#, "");
    assert_ne!(BOX, moved);
    assert_eq!(strip_places_text(BOX), strip_places_text(&moved));
    assert_eq!(strip_places_text(BOX), strip_places_text(&never_placed));

    let renamed = BOX.replace("Fire", "Burst");
    assert_ne!(strip_places_text(BOX), strip_places_text(&renamed));
    let rewired = BOX.replace(r#"to="b""#, r#"to="c""#);
    assert_ne!(strip_places_text(BOX), strip_places_text(&rewired));
}

#[test]
fn text_that_is_not_xml_comes_back_unchanged() {
    for text in ["", "not xml", "<action id=\"a\">"] {
        assert_eq!(strip_places_text(text), text);
    }
}

#[test]
fn a_leaders_look_and_the_loose_leaders_are_skipped_by_every_comparison() {
    // Fails on the old code: strip_places kept <look> and <leaders>, so a leader restyled or a
    // loose leader drawn made a History entry and a profile.diff line (16 S97).
    let plain = format!("<profile><library>{BOX}</library><modes/></profile>");
    let styled = plain.replace(
        r#"<connect id="c1" point="out" to="b"/>"#,
        r##"<connect id="c1" point="out" to="b"><look weight="20" color="#ffa500"><spine x="4" y="9" shape="curved"/></look></connect>"##,
    );
    let loose = plain.replace(
        "<modes/>",
        r#"<modes/><leaders><leader id="c9" from="a" point="out" in-x="610" in-y="350"/></leaders>"#,
    );
    assert_ne!(plain, styled);
    assert_eq!(strip_places_text(&plain), strip_places_text(&styled));
    assert_eq!(strip_places_text(&plain), strip_places_text(&loose));
    // Attaching or detaching changes a <connect>, so it still differs.
    let rewired = plain.replace(r#"to="b""#, r#"to="c""#);
    assert_ne!(strip_places_text(&plain), strip_places_text(&rewired));
}

#[test]
fn a_look_outside_a_connect_is_not_layout() {
    // Only a connection's <look> is a leader's; anything else named so is kept.
    let text = r#"<action id="a" type="x"><look keep="yes"/></action>"#;
    assert!(strip_places_text(text).contains("<look"));
}
