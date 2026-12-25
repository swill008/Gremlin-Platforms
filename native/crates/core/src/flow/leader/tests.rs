// SPDX-License-Identifier: GPL-3.0-only

//! Leaders' looks and loose leaders in the file (to-do 272, 16 S3, S68). Every test fails on the
//! old code: there was no `<look>`, no `<leaders>` section and no `leader` module, so a
//! connection's style and a free-ended line could not be saved at all.

use super::*;
use crate::flow::{connections_of, set_look};
use crate::profile_xml::{parse_element, read, write, Profile};

fn styled() -> LeaderLook {
    LeaderLook {
        first: Shape::Straight,
        spines: vec![Spine {
            x: 420,
            y: 160,
            shape: Shape::RightAngle,
        }],
        weight: 20,
        color: "#ffa500".to_owned(),
        outline: Outline::Dashed,
        head_start: Head::None,
        head_end: Head::Solid,
    }
}

#[test]
fn the_default_look_writes_nothing_and_a_style_writes_only_what_differs() {
    assert_eq!(look_element(&LeaderLook::default()), None);
    let node = look_element(&styled()).unwrap();
    assert_eq!(
        crate::profile_model::actions::et_tostring(&node),
        r##"<look shape="straight" weight="20" color="#ffa500" outline="dashed" head-end="solid"><spine x="420" y="160" shape="right-angle" /></look>"##
    );
}

#[test]
fn a_connections_look_reads_back_from_its_connect() {
    let mut action = parse_element(
        r#"<action id="a3" type="tempo"><connect id="c4" point="short" to="a7"/></action>"#,
    )
    .unwrap();
    assert_eq!(connections_of(&action)[0].look, LeaderLook::default());
    assert!(set_look(&mut action, "c4", &styled()));
    assert_eq!(connections_of(&action)[0].look, styled());
    // Back to the default: the <look> goes.
    assert!(set_look(&mut action, "c4", &LeaderLook::default()));
    assert!(action
        .elements()
        .all(|e| e.elements().all(|l| l.tag != LOOK)));
    assert!(!set_look(&mut action, "nope", &styled()));
}

#[test]
fn a_look_with_bad_parts_reads_them_as_the_default() {
    let connect = parse_element(
        r#"<connect id="c" to="b"><look shape="wiggly" weight="17" color="orange" outline="dotted"><spine x="1" y="two"/><spine x="5" y="6"/></look></connect>"#,
    )
    .unwrap();
    let look = look_of(&connect);
    assert_eq!(look.first, Shape::RightAngle);
    assert_eq!(look.weight, 15, "17 is taken to the nearest weight");
    assert_eq!(look.color, "");
    assert_eq!(look.outline, Outline::Dotted);
    assert_eq!(
        look.spines,
        vec![Spine {
            x: 5,
            y: 6,
            shape: Shape::RightAngle
        }]
    );
}

#[test]
fn loose_leaders_and_a_starts_look_survive_a_save_and_open() {
    let text = r#"<?xml version="1.0" ?>
<profile version="17">
    <inputs>
        <input>
            <device-id>{4DCB3090-97EC-11EB-8003-444553540000}</device-id>
            <input-type>button</input-type>
            <input-id>1</input-id>
            <mode>Default</mode>
            <binding id="s1">
                <behavior>button</behavior>
                <connect id="c1" to="a1"><look weight="30"/></connect>
            </binding>
            <binding id="s2">
                <behavior>button</behavior>
            </binding>
        </input>
    </inputs>
    <library>
        <action id="a1" type="map-to-keyboard"/>
    </library>
    <modes><mode>Default</mode></modes>
    <leaders>
        <leader id="c9" from="s2" point="out" in-x="610" in-y="350"><look outline="dashed"/></leader>
        <leader id="c8" out-x="5" out-y="6" to="a1"/>
        <leader id="c7" from="gone" point="out" in-x="1" in-y="1"/>
    </leaders>
</profile>
"#;
    let profile = read(text).unwrap();
    let start = &profile.inputs[0].bindings[0];
    assert_eq!(start.connections[0].look.weight, 30);
    assert_eq!(
        profile
            .leaders
            .iter()
            .map(|l| l.id.as_str())
            .collect::<Vec<_>>(),
        ["c9", "c8"],
        "a leader naming a box the profile lacks is left out"
    );
    assert_eq!(
        profile.leaders[0].into,
        InEnd::Free(Place { x: 610, y: 350 })
    );
    assert_eq!(profile.leaders[0].look.outline, Outline::Dashed);
    let again = read(&write(&profile)).unwrap();
    assert_eq!(again.leaders, profile.leaders);
    assert_eq!(again.inputs[0].bindings[0].connections, start.connections);
    // The start s2 has no connection: it is written because a loose leader leaves it.
    assert_eq!(again.inputs[0].bindings.len(), 2);
    let written = write(&again);
    assert!(
        written.contains(r#"<leader id="c9" from="s2" point="out" in-x="610" in-y="350">"#),
        "{written}"
    );
}

#[test]
fn a_profile_with_no_loose_leader_writes_no_section() {
    let text = write(&Profile::default());
    assert!(!text.contains("<leaders"), "{text}");
}

#[test]
fn shift_spines_moves_every_spine_under_the_element() {
    let mut library = parse_element(
        r#"<library><action id="a"><connect id="c" to="b"><look><spine x="10" y="20" shape="curved"/></look></connect></action></library>"#,
    )
    .unwrap();
    shift_spines(&mut library, 5, -5);
    let action = library.elements().next().unwrap();
    assert_eq!(
        connections_of(action)[0].look.spines,
        vec![Spine {
            x: 15,
            y: 15,
            shape: Shape::Curved
        }]
    );
}

#[test]
fn a_look_change_applies_and_refuses_what_a_leader_cant_have() {
    let mut look = LeaderLook::default();
    let change = LookChange {
        weight: Some(21),
        color: Some("#AABBCC".to_owned()),
        head_start: Some(Head::Hollow),
        swap_heads: true,
        shape: Some((None, Shape::Curved)),
        ..LookChange::default()
    };
    change.apply(&mut look).unwrap();
    assert_eq!(look.weight, 20);
    assert_eq!(look.color, "#aabbcc");
    assert_eq!((look.head_start, look.head_end), (Head::None, Head::Hollow));
    assert_eq!(look.first, Shape::Curved);
    let bad = LookChange {
        color: Some("red".to_owned()),
        ..LookChange::default()
    };
    assert!(bad.apply(&mut look).is_err());
    let no_segment = LookChange {
        shape: Some((Some(3), Shape::Straight)),
        ..LookChange::default()
    };
    assert_eq!(
        no_segment.apply(&mut look),
        Err("That leader has no segment 3.".to_owned())
    );
}
