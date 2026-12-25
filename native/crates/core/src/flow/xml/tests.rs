// SPDX-License-Identifier: GPL-3.0-only

//! The reader and writer of `<place>`, `<connect>` and `<lane>` (16 S2, S19, S20, S21, S96),
//! on a box (`<action>`) and on a start (`<binding>`). `test-box` is an undeclared kind: its
//! points are its connections' points in file order. `tempo` is read from the registry's frozen
//! table (its points are short, then long).

use std::collections::HashMap;

use super::*;
use crate::profile_xml::parse_element;

fn element(xml: &str) -> Element {
    parse_element(xml).unwrap()
}

/// Each connection as (id, point, to, order).
fn listed(action: &Element) -> Vec<(String, String, String, u32)> {
    connections_of(action)
        .into_iter()
        .map(|c| (c.id, c.point, c.to, c.order))
        .collect()
}

fn row(id: &str, point: &str, to: &str, order: u32) -> (String, String, String, u32) {
    (id.to_owned(), point.to_owned(), to.to_owned(), order)
}

/// The tags of the element's children, in order.
fn tags(action: &Element) -> Vec<String> {
    action.elements().map(|e| e.tag.clone()).collect()
}

const BOX: &str = r#"<action id="a" type="test-box">
    <property type="string"><name>action-label</name><value>Fire</value></property>
    <place x="40" y="120"/>
    <connect id="c1" point="first" to="b"/>
    <connect id="c2" point="first" to="c"/>
    <connect id="c3" point="second" to="d"/>
    <connect id="c4" point="first" to="e"/>
    <lane mode="Combat" binding="s1"/>
</action>"#;

#[test]
fn connections_read_back_in_file_order_numbered_from_one_without_gaps_after_a_removal() {
    let mut action = element(BOX);
    assert_eq!(
        listed(&action),
        vec![
            row("c1", "first", "b", 1),
            row("c2", "first", "c", 2),
            row("c3", "second", "d", 1),
            row("c4", "first", "e", 3),
        ]
    );
    assert!(connections_of(&action).iter().all(|c| c.from == "a"));

    assert!(remove_connection(&mut action, "c2"));
    assert!(!remove_connection(&mut action, "c2"));
    assert_eq!(
        listed(&action),
        vec![
            row("c1", "first", "b", 1),
            row("c3", "second", "d", 1),
            row("c4", "first", "e", 2),
        ]
    );
}

#[test]
fn on_a_binding_a_connect_without_point_reads_as_out_and_add_connection_writes_none() {
    let mut start = element(
        r#"<binding id="s1"><behavior>button</behavior><note>Fire</note>
            <connect id="c1" to="a"/></binding>"#,
    );
    assert_eq!(listed(&start), vec![row("c1", OUT, "a", 1)]);
    assert_eq!(connections_of(&start)[0].from, "s1");

    add_connection(&mut start, "c2", "ignored", "b", None);
    add_connection(&mut start, "c0", OUT, "z", Some(1));
    assert_eq!(
        listed(&start),
        vec![
            row("c0", OUT, "z", 1),
            row("c1", OUT, "a", 2),
            row("c2", OUT, "b", 3),
        ]
    );
    for connect in start.elements().filter(|e| e.tag == "connect") {
        assert_eq!(connect.attribute("point"), None, "{connect:?}");
    }
    assert_eq!(
        tags(&start),
        ["behavior", "note", "connect", "connect", "connect"]
    );
}

#[test]
fn add_connection_on_a_box_writes_its_point_and_numbers_it_last_or_at_its_place() {
    let mut action = element(BOX);
    add_connection(&mut action, "c5", "first", "f", None);
    add_connection(&mut action, "c6", "first", "g", Some(2));
    add_connection(&mut action, "c7", "second", "h", Some(9));
    add_connection(&mut action, "c8", "first", "i", Some(0));
    assert_eq!(
        listed(&action),
        vec![
            row("c8", "first", "i", 1),
            row("c1", "first", "b", 2),
            row("c6", "first", "g", 3),
            row("c2", "first", "c", 4),
            row("c3", "second", "d", 1),
            row("c7", "second", "h", 2),
            row("c4", "first", "e", 5),
            row("c5", "first", "f", 6),
        ]
    );
    let c5 = action
        .elements()
        .find(|e| e.attribute("id") == Some("c5"))
        .unwrap();
    assert_eq!(
        c5.attributes,
        [("id", "c5"), ("point", "first"), ("to", "f")].map(|(k, v)| (k.to_owned(), v.to_owned()))
    );
    assert_eq!(tags(&action).last().map(String::as_str), Some("lane"));
}

#[test]
fn a_first_connection_on_a_point_takes_its_place_in_the_kinds_point_order() {
    // Tempo's points are short, then long (the registry's order): a short connection added to a
    // box that has only long ones goes before them.
    let mut tempo = element(
        r#"<action id="t" type="tempo">
            <property type="int"><name>delay</name><value>300</value></property>
            <connect id="l1" point="long" to="x"/></action>"#,
    );
    add_connection(&mut tempo, "s1", "short", "y", None);
    add_connection(&mut tempo, "l2", "long", "z", None);
    assert_eq!(
        listed(&tempo),
        vec![
            row("s1", "short", "y", 1),
            row("l1", "long", "x", 1),
            row("l2", "long", "z", 2),
        ]
    );

    // A box with no connection yet: the connection goes after the settings and the place, before
    // the lane.
    let mut lone = element(
        r#"<action id="b" type="test-box">
            <property type="int"><name>n</name><value>1</value></property>
            <place x="1" y="2"/><lane mode="Default"/></action>"#,
    );
    add_connection(&mut lone, "c1", OUT, "a", None);
    assert_eq!(tags(&lone), ["property", "place", "connect", "lane"]);
}

#[test]
fn move_connection_moves_within_its_point_only_and_stops_at_the_ends() {
    let mut action = element(BOX);
    // c4 is the third on "first"; c3 on "second" sits between c2 and c4 in the file.
    assert!(move_connection(&mut action, "c4", true));
    assert_eq!(
        listed(&action),
        vec![
            row("c1", "first", "b", 1),
            row("c4", "first", "e", 2),
            row("c3", "second", "d", 1),
            row("c2", "first", "c", 3),
        ]
    );
    assert!(move_connection(&mut action, "c4", true));
    assert!(!move_connection(&mut action, "c4", true), "already first");
    assert!(
        !move_connection(&mut action, "c3", false),
        "alone on its point"
    );
    assert!(
        !move_connection(&mut action, "c3", true),
        "alone on its point"
    );
    assert!(!move_connection(&mut action, "nope", false));
    assert!(move_connection(&mut action, "c1", false));
    let first: Vec<String> = connections_of(&action)
        .into_iter()
        .filter(|c| c.point == "first")
        .map(|c| c.id)
        .collect();
    assert_eq!(first, ["c4", "c2", "c1"]);
    assert!(!move_connection(&mut action, "c1", false), "already last");
}

#[test]
fn a_place_is_read_set_and_removed_before_the_connections() {
    let mut action = element(BOX);
    assert_eq!(place_of(&action), Some(Place { x: 40, y: 120 }));

    set_place(&mut action, Some(Place { x: -5, y: 7 }));
    assert_eq!(place_of(&action), Some(Place { x: -5, y: 7 }));
    assert_eq!(
        tags(&action),
        ["property", "place", "connect", "connect", "connect", "connect", "lane"]
    );
    let place = action.child("place").unwrap();
    assert_eq!(
        place.attributes,
        [("x", "-5"), ("y", "7")].map(|(k, v)| (k.to_owned(), v.to_owned()))
    );

    set_place(&mut action, None);
    assert_eq!(place_of(&action), None);
    assert!(action.child("place").is_none());

    let mut start =
        element(r#"<binding id="s1"><behavior>axis</behavior><connect id="c1" to="a"/></binding>"#);
    set_place(&mut start, Some(Place { x: 0, y: 0 }));
    assert_eq!(tags(&start), ["behavior", "place", "connect"]);
}

#[test]
fn a_place_that_is_not_two_whole_numbers_counts_as_none() {
    for xml in [
        r#"<action id="a"><place x="1"/></action>"#,
        r#"<action id="a"><place x="1.5" y="2"/></action>"#,
        r#"<action id="a"><place x="one" y="2"/></action>"#,
        r#"<action id="a"/>"#,
    ] {
        assert_eq!(place_of(&element(xml)), None, "{xml}");
    }
}

#[test]
fn a_lane_is_read_set_last_and_removed() {
    let mut action = element(BOX);
    assert_eq!(
        lane_of(&action),
        Some(Lane {
            mode: "Combat".to_owned(),
            binding: Some("s1".to_owned()),
        })
    );

    set_lane(
        &mut action,
        Some(Lane {
            mode: "Default".to_owned(),
            binding: None,
        }),
    );
    assert_eq!(
        lane_of(&action),
        Some(Lane {
            mode: "Default".to_owned(),
            binding: None,
        })
    );
    assert_eq!(tags(&action).last().map(String::as_str), Some("lane"));
    assert_eq!(action.elements().filter(|e| e.tag == "lane").count(), 1);
    assert_eq!(action.child("lane").unwrap().attribute("binding"), None);

    set_lane(&mut action, None);
    assert_eq!(lane_of(&action), None);
    assert_eq!(
        lane_of(&element(
            r#"<action id="a"><lane mode="M" binding=""/></action>"#
        ))
        .unwrap()
        .binding,
        None
    );
}

#[test]
fn settings_are_read_and_written_without_touching_the_place_connections_or_lane() {
    let action = element(BOX);
    let settings = settings_of(&action);
    assert_eq!(tags(&settings), ["property"]);
    assert_eq!(settings.attributes, action.attributes);

    // A dialog's OK: new settings (from a template with its own id, and stray flow children),
    // written over the box.
    let new = element(
        r#"<action id="other" type="test-box">
            <property type="string"><name>action-label</name><value>Burst</value></property>
            <property type="int"><name>count</name><value>3</value></property>
            <connect id="stray" point="first" to="x"/>
            <place x="9" y="9"/>
        </action>"#,
    );
    let written = with_settings(&action, &new);
    assert_eq!(written.attribute("id"), Some("a"));
    assert_eq!(
        tags(&written),
        ["property", "property", "place", "connect", "connect", "connect", "connect", "lane"]
    );
    assert_eq!(
        settings_of(&written),
        Element {
            attributes: action.attributes.clone(),
            ..settings_of(&new)
        }
    );
    assert_eq!(connections_of(&written), connections_of(&action));
    assert_eq!(place_of(&written), Some(Place { x: 40, y: 120 }));
    assert_eq!(lane_of(&written), lane_of(&action));
}

/// RF-5, the one list of ids: a box's and a start's id, a connection's id and `to`, a lane's
/// start, at any depth; nothing else, even when it is written the same as an id.
#[test]
fn remap_ids_changes_box_start_and_connection_ids_and_nothing_else_at_any_depth() {
    let mut library = element(&format!(
        r#"<library>{BOX}<action id="b" type="test-box">
            <connect id="c9" point="out" to="a"/></action>
            <binding id="s1"><connect id="c5" to="a"/></binding></library>"#
    ));
    let map: HashMap<String, String> = [
        ("a", "A"),
        ("b", "B"),
        ("c1", "C1"),
        ("c5", "C5"),
        ("c9", "C9"),
        ("s1", "S1"),
        ("test-box", "wrong"),
        ("Fire", "wrong"),
        ("Combat", "wrong"),
        ("first", "wrong"),
        ("40", "wrong"),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_owned(), v.to_owned()))
    .collect();
    remap_ids(&mut library, &map);

    let boxes: Vec<&Element> = library.elements().collect();
    assert_eq!(boxes[0].attribute("id"), Some("A"));
    assert_eq!(boxes[1].attribute("id"), Some("B"));
    assert_eq!(boxes[2].attribute("id"), Some("S1"));
    assert_eq!(listed(boxes[2]), vec![row("C5", OUT, "A", 1)]);
    assert_eq!(
        listed(boxes[0]),
        vec![
            row("C1", "first", "B", 1),
            row("c2", "first", "c", 2),
            row("c3", "second", "d", 1),
            row("c4", "first", "e", 3),
        ]
    );
    assert_eq!(listed(boxes[1]), vec![row("C9", OUT, "A", 1)]);
    let lane = lane_of(boxes[0]).unwrap();
    assert_eq!(lane.binding.as_deref(), Some("S1"));
    // A box's kind, a lane's mode, a point, a place and the settings are never changed.
    assert_eq!(lane.mode, "Combat");
    assert_eq!(place_of(boxes[0]), Some(Place { x: 40, y: 120 }));
    assert_eq!(boxes[0].attribute("type"), Some("test-box"));
    assert_eq!(
        boxes[0]
            .child("property")
            .unwrap()
            .child("value")
            .unwrap()
            .text()
            .unwrap(),
        "Fire"
    );
}

/// Post-C batch 1, F1-F3: the one duplicate-id owner. A second start with a start's id, a box
/// with a start's id (the `to` naming it follows, a lane's binding stays) and a repeated
/// connection id inside one box and one start each get a fresh id, in file order; two holders
/// that differ keep theirs. The fresh ids come from the file itself (N3): the same blocks give
/// the same ids every time, and a second run changes nothing. Old code: no such owner.
#[test]
fn the_duplicate_id_owner_gives_the_later_holder_a_fresh_id_and_keeps_both() {
    let blocks = || {
        let starts = vec![
            element(
                "<input><binding id=\"s\"><connect id=\"c\" to=\"a\"/><connect id=\"c\" to=\"b\"/>\
                 </binding></input>",
            ),
            element("<input><binding id=\"s\"><connect id=\"d\" to=\"s\"/></binding></input>"),
        ];
        let boxes = vec![
            element(
                "<action id=\"a\" type=\"test-box\"><connect id=\"e\" point=\"out\" to=\"s\"/>\
                 <connect id=\"e\" point=\"out\" to=\"b\"/></action>",
            ),
            element("<action id=\"s\" type=\"test-box\"/>"),
            element("<action id=\"b\" type=\"test-box\"><lane mode=\"Default\" binding=\"s\"/></action>"),
        ];
        (starts, boxes)
    };
    let (mut starts, mut boxes) = blocks();
    let done = fresh_duplicate_ids(&mut starts, &mut boxes);
    assert_eq!(done.count, 4);
    let first = starts[0].child("binding").unwrap().clone();
    let second = starts[1].child("binding").unwrap().clone();
    let fresh_c = connections_of(&first)[1].id.clone();
    let fresh_start = second.attribute("id").unwrap().to_owned();
    let fresh_e = connections_of(&boxes[0])[1].id.clone();
    let fresh_box = boxes[1].attribute("id").unwrap().to_owned();
    let all = [&fresh_c, &fresh_start, &fresh_e, &fresh_box];
    for (n, id) in all.iter().enumerate() {
        assert_eq!(id.len(), 36, "{id}");
        assert!(!["s", "a", "b", "c", "d", "e"].contains(&id.as_str()));
        assert!(all[n + 1..].iter().all(|other| other != id), "{all:?}");
    }
    assert_eq!(first.attribute("id"), Some("s"));
    assert_eq!(
        listed(&first),
        [row("c", OUT, "a", 1), row(&fresh_c, OUT, "b", 2)]
    );
    // The box `s` has a fresh id, so the connections that name it follow.
    assert_eq!(listed(&second), [row("d", OUT, &fresh_box, 1)]);
    assert_eq!(
        listed(&boxes[0]),
        [row("e", OUT, &fresh_box, 1), row(&fresh_e, OUT, "b", 2)]
    );
    assert_eq!(lane_of(&boxes[2]).unwrap().binding.as_deref(), Some("s"));
    assert_eq!(done.starts, ["s".to_owned(), fresh_start.clone()]);
    assert_eq!(done.boxes, ["a".to_owned(), fresh_box.clone()]);
    // N3: the same blocks give the same ids.
    let (mut again_starts, mut again_boxes) = blocks();
    assert_eq!(
        fresh_duplicate_ids(&mut again_starts, &mut again_boxes),
        done
    );
    assert_eq!(
        (again_starts.clone(), again_boxes.clone()),
        (starts.clone(), boxes.clone())
    );
    assert_eq!(
        fresh_ids_line(done.count, &["Button 1 (Default)".to_owned()]).unwrap(),
        "4 boxes or connections had the same id as others; they were given new ids and kept: \
         Button 1 (Default)."
    );
    assert_eq!(
        fresh_ids_line(1, &["Button 2 (Default)".to_owned()]).unwrap(),
        "1 box or connection had the same id as another; it was given a new id and kept: \
         Button 2 (Default)."
    );
    let again = fresh_duplicate_ids(&mut starts, &mut boxes);
    assert_eq!((again, fresh_ids_line(0, &[])), (FreshIds::default(), None));
}

/// Gates pass 31 a (16 S96): a box's size rides on its own `<place>` as `w` and/or `h`, each
/// only when given; moving the box keeps it (`set_place` rebuilt `<place>` and dropped them);
/// a size with no place is refused; removing the place drops the size. Fails on a9e14cddf:
/// there was no `size_of` or `set_size`, and `set_place` wrote `x` and `y` only.
#[test]
fn a_box_size_rides_on_its_place_and_a_move_keeps_it() {
    let mut action =
        element(r#"<action id="b1" type="test-box"><connect id="c1" to="b2"/></action>"#);
    assert!(
        !set_size(
            &mut action,
            SavedSize {
                w: Some(240),
                h: None
            }
        ),
        "no place, no size"
    );
    assert!(set_size(&mut action, SavedSize::default()));
    set_place(&mut action, Some(Place { x: 420, y: 160 }));
    assert!(set_size(
        &mut action,
        SavedSize {
            w: Some(240),
            h: None
        }
    ));
    assert_eq!(
        action.child("place").unwrap().attributes,
        [("x", "420"), ("y", "160"), ("w", "240")].map(|(n, v)| (n.to_owned(), v.to_owned()))
    );
    set_place(&mut action, Some(Place { x: 500, y: 0 }));
    assert_eq!(
        size_of(&action),
        SavedSize {
            w: Some(240),
            h: None
        },
        "the move keeps it"
    );
    assert_eq!(place_of(&action), Some(Place { x: 500, y: 0 }));
    assert_eq!(tags(&action), ["place", "connect"]);
    assert!(set_size(
        &mut action,
        SavedSize {
            w: None,
            h: Some(96)
        }
    ));
    assert_eq!(
        size_of(&action),
        SavedSize {
            w: None,
            h: Some(96)
        },
        "each side its own"
    );
    set_place(&mut action, None);
    assert_eq!(
        size_of(&action),
        SavedSize::default(),
        "dropped with its place"
    );
    // Read: a side that isn't a number is automatic; one below the floor is the floor.
    let odd =
        element(r#"<action id="b1" type="test-box"><place x="0" y="0" w="x" h="3"/></action>"#);
    assert_eq!(
        size_of(&odd),
        SavedSize {
            w: None,
            h: Some(MIN_SIZE.h)
        }
    );
}

/// Gates pass 31 a: a gate's size rides on its `<place gate>`; setting the gate places again
/// (a move) keeps it, and a start's own size is not a gate's. Fails on a9e14cddf: there was no
/// `gate_sizes_of` or `set_gate_sizes`, and `set_gate_places` rebuilt each `<place gate>`.
#[test]
fn a_gate_size_rides_on_its_gate_place_and_a_move_keeps_it() {
    let mut start = element(
        r#"<binding id="s1"><place x="0" y="0" w="200"/><connect id="c1" to="b1"/></binding>"#,
    );
    let mut places = GatePlaces {
        claim: Some(Place { x: 400, y: 0 }),
        ..GatePlaces::default()
    };
    set_gate_places(&mut start, places);
    let sizes = GateSizes {
        claim: SavedSize {
            w: None,
            h: Some(96),
        },
        ..GateSizes::default()
    };
    set_gate_sizes(&mut start, sizes);
    let claim = start.elements().nth(1).unwrap();
    assert_eq!(claim.attribute("gate"), Some("claim"));
    assert_eq!(claim.attribute("h"), Some("96"));
    places.claim = Some(Place { x: 440, y: 8 });
    set_gate_places(&mut start, places);
    assert_eq!(gate_sizes_of(&start), sizes, "the move keeps it");
    assert_eq!(gate_places_of(&start), places);
    assert_eq!(
        size_of(&start),
        SavedSize {
            w: Some(200),
            h: None
        }
    );
    assert_eq!(tags(&start), ["place", "place", "connect"]);
}

/// Gates pass 31 a (16 S63): a free control box's size is on its layout entry, read back as
/// written. Fails on a9e14cddf: `FreeControl` had no `size`.
#[test]
fn a_free_control_box_keeps_its_size() {
    let free = FreeControl {
        device_id: "d".to_owned(),
        input_type: "button".to_owned(),
        input_id: "9".to_owned(),
        mode: "Default".to_owned(),
        place: Place { x: 700, y: 64 },
        size: SavedSize {
            w: Some(300),
            h: Some(80),
        },
    };
    let node = free_control_element(&free);
    assert_eq!(node.attribute("w"), Some("300"));
    assert_eq!(free_control_of(&node), Some(free));
}
