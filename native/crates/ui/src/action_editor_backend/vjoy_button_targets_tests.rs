// SPDX-License-Identifier: GPL-3.0-only

//! 05 S185, S186: the Map to vJoy editor's **Direction** (a hat output used on a button) and
//! **Button moves the axis to** (an Absolute axis output used on a button) are written into
//! the action as `vjoy-hat-direction` and `axis-button-end`, through the editor's write
//! (`simple_write`) and the action's `.gmap` writer, so a save, Export and the Library keep
//! them. "Not set" ("") writes nothing; Relative mode keeps the end aside.

#![allow(clippy::unwrap_used, reason = "test code")]

use serde_json::{json, Map, Value};

use gremlin_core::profile_model::actions::et_tostring;
use gremlin_core::profile_xml::{parse_element, Element};

use super::fields::{write, Hidden, WriteCx};

fn map(kind: &str, extra: &str) -> Element {
    let axis = if kind == "axis" {
        "<property type=\"axis_mode\"><name>axis-mode</name><value>absolute</value></property>\
         <property type=\"float\"><name>axis-scaling</name><value>1.0</value></property>"
    } else {
        ""
    };
    parse_element(&format!(
        "<action id=\"00000000-0000-4000-8000-0000000000a1\" type=\"map-to-vjoy\">\
         <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
         <property type=\"int\"><name>vjoy-input-id</name><value>2</value></property>\
         <property type=\"input_type\"><name>vjoy-input-type</name><value>{kind}</value></property>\
         {axis}{extra}\
         <property type=\"string\"><name>action-label</name><value>L</value></property>\
         <property type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>\
         </action>"
    ))
    .unwrap()
}

/// The editor's write of `values` onto `action`: the written action and what it kept aside.
fn edit(action: &Element, hidden: &[Element], values: &[(&str, Value)]) -> (String, Hidden) {
    let rules = gremlin_actions::validity::rules();
    let has = |_: &str| false;
    let cx = WriteCx {
        first_mode: "Default",
        has_action: &has,
    };
    let mut map = Map::new();
    for (k, v) in values {
        map.insert((*k).to_owned(), v.clone());
    }
    let (new, kept, _released, error) =
        write(Some(&rules), "map-to-vjoy", action, hidden, &map, &cx);
    assert!(error.is_none(), "{error:?}");
    (et_tostring(&new), kept)
}

const DIRECTION: &str = "<name>vjoy-hat-direction</name>";
const END: &str = "<name>axis-button-end</name>";

#[test]
fn a_hat_direction_is_written_and_not_set_writes_nothing() {
    let (xml, _) = edit(
        &map("hat", ""),
        &[],
        &[("vjoy_hat_direction", json!("south-west"))],
    );
    assert!(
        xml.contains("<name>vjoy-hat-direction</name><value>south-west</value>"),
        "{xml}"
    );
    let set = parse_element(&xml).unwrap();
    let (xml, _) = edit(&set, &[], &[("vjoy_hat_direction", json!(""))]);
    assert!(!xml.contains(DIRECTION), "{xml}");
}

#[test]
fn an_axis_end_is_written_in_absolute_mode_and_kept_aside_in_relative() {
    let (xml, _) = edit(
        &map("axis", ""),
        &[],
        &[("axis_button_end", json!("lower"))],
    );
    assert!(
        xml.contains("<name>axis-button-end</name><value>lower</value>"),
        "{xml}"
    );
    let set = parse_element(&xml).unwrap();
    let (xml, kept) = edit(&set, &[], &[("axis_mode", json!("relative"))]);
    assert!(!xml.contains(END), "{xml}");
    let relative = parse_element(&xml).unwrap();
    let (xml, _) = edit(&relative, &kept, &[("axis_mode", json!("absolute"))]);
    assert!(
        xml.contains("<name>axis-button-end</name><value>lower</value>"),
        "back in Absolute the end is there again: {xml}"
    );
}

#[test]
fn a_button_output_carries_neither() {
    let (xml, _) = edit(
        &map(
            "button",
            "<property type=\"bool\"><name>button-inverted</name><value>False</value></property>",
        ),
        &[],
        &[
            ("vjoy_hat_direction", json!("north")),
            ("axis_button_end", json!("upper")),
        ],
    );
    assert!(!xml.contains(DIRECTION) && !xml.contains(END), "{xml}");
}
