// SPDX-License-Identifier: GPL-3.0-only

//! What the Action Library tests share: boxes and flows.

use crate::action_library::{FlowLevel, OpenEnd, SavedFlow};
use crate::file_refs::Places;
use crate::profile_xml::{parse_element, Element};

/// An element from its XML text.
pub(super) fn element(xml: &str) -> Element {
    parse_element(xml).unwrap()
}

fn place_xml(place: Option<(i32, i32)>) -> String {
    place.map_or_else(String::new, |(x, y)| format!(r#"<place x="{x}" y="{y}"/>"#))
}

/// A Tempo box with the golden's settings, its place and its connections (`id`, `point`, `to`).
pub(super) fn tempo(
    id: &str,
    place: Option<(i32, i32)>,
    connects: &[(&str, &str, &str)],
) -> Element {
    let connects: String = connects
        .iter()
        .map(|(c, point, to)| format!(r#"<connect id="{c}" point="{point}" to="{to}"/>"#))
        .collect();
    element(&format!(
        r#"<action id="{id}" type="tempo"><property type="float"><name>threshold</name><value>0.5</value></property><property type="string"><name>activate-on</name><value>release</value></property>{}{connects}</action>"#,
        place_xml(place)
    ))
}

/// A Map to vJoy box sending vJoy 1 button `button`.
pub(super) fn vjoy(id: &str, button: u32, place: Option<(i32, i32)>) -> Element {
    element(&format!(
        r#"<action id="{id}" type="map-to-vjoy"><property type="int"><name>vjoy-device-id</name><value>1</value></property><property type="int"><name>vjoy-input-id</name><value>{button}</value></property><property type="input_type"><name>vjoy-input-type</name><value>button</value></property>{}</action>"#,
        place_xml(place)
    ))
}

/// A box of `kind` with no settings, connected on `out` to `to`.
pub(super) fn kind(id: &str, kind: &str, to: &[&str]) -> Element {
    let connects: String = to
        .iter()
        .enumerate()
        .map(|(i, to)| format!(r#"<connect id="{id}-c{i}" point="out" to="{to}"/>"#))
        .collect();
    element(&format!(
        r#"<action id="{id}" type="{kind}">{connects}</action>"#
    ))
}

/// A Simple flow of these boxes and open ends (`n`, `to`).
pub(super) fn flow(name: &str, boxes: Vec<Element>, open_ends: &[(u32, &str)]) -> SavedFlow {
    SavedFlow {
        name: name.to_owned(),
        description: format!("{name}, described."),
        level: FlowLevel::Simple,
        boxes,
        open_ends: open_ends
            .iter()
            .map(|(n, to)| OpenEnd {
                n: *n,
                to: (*to).to_owned(),
            })
            .collect(),
        osc_targets: Vec::new(),
        texts: None,
    }
}

/// A short / long press flow called `name` (its boxes already local and placed from 0).
pub(super) fn press(name: &str) -> SavedFlow {
    flow(
        name,
        vec![
            tempo(
                "b1",
                Some((0, 0)),
                &[("c1", "short", "b2"), ("c2", "long", "b3")],
            ),
            vjoy("b2", 1, Some((220, 0))),
            vjoy("b3", 2, None),
        ],
        &[(1, "b1")],
    )
}

/// The user's folders the tests hide (`Places`).
pub(super) fn places() -> Places {
    Places::new(r"C:\Users\Zed", r"C:\Users\Zed\Documents\Gremlin\profiles")
}
