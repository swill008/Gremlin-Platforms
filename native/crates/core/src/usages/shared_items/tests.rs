// SPDX-License-Identifier: GPL-3.0-only

//! The boxes that use a shared item (edit-on-chart contract 3.7, 5.2; 16 S325, picture C-2).
//! Fails on the old code: there is no `usages::shared_items`.

use std::collections::BTreeSet;

use super::*;
use crate::modules::{guid_key, Claim, Kind};
use crate::wiring::{LogicalControl, LogicalDevice};

const STICK: &str = "11111111-1111-4111-8111-111111111111";

/// What the program knows: the stick is "Test Stick"; the Logical Device has Button 1 (uid
/// "u1") and Button 2 ("u2"); the OSC targets "mixer" and "lights".
struct Fake;

impl Facts for Fake {
    fn plugged(&self, _guid: &str, _name: &str) -> bool {
        true
    }
    fn device_name(&self, guid: &str, _held: &str) -> String {
        if guid_key(guid) == guid_key(STICK) {
            "Test Stick".to_owned()
        } else {
            String::new()
        }
    }
    fn vjoy_off(&self, _vjoy_id: u32) -> bool {
        false
    }
    fn vjoy_claim(&self, _vjoy_id: u32) -> Claim {
        Claim::default()
    }
    fn vjoy_driver_ids(&self, _vjoy_id: u32, _kind: Kind) -> BTreeSet<u32> {
        BTreeSet::new()
    }
    fn xbox_pad_count(&self) -> u32 {
        1
    }
    fn xbox_pad_label(&self, _pad: u32) -> String {
        "Xbox 360 Controller".to_owned()
    }
    fn xbox_available(&self) -> bool {
        true
    }
    fn osc_target_ids(&self) -> Vec<String> {
        vec!["mixer".to_owned(), "lights".to_owned()]
    }
    fn osc_output_enabled(&self) -> bool {
        true
    }
    fn osc_input(&self, _uid: &str) -> Option<(InputType, i64)> {
        None
    }
    fn file_accessible(&self, _path: &str) -> bool {
        true
    }
    fn logical(&self) -> LogicalDevice {
        let button = |id: u32, uid: &str| LogicalControl {
            input_type: InputType::JoystickButton,
            id,
            uid: uid.to_owned(),
        };
        LogicalDevice::new(vec![button(1, "u1"), button(2, "u2")])
    }
    fn key_name(&self, _scan_code: u32, _extended: bool) -> String {
        String::new()
    }
}

impl UsageFacts for Fake {}

fn prop(kind: &str, name: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

fn send_osc(id: &str, target: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"send-osc\">{}{}</action>",
        prop("string", "target", target),
        prop("string", "address", "/fader/1"),
    )
}

/// Button 1 (Default): two Send OSC to Mixer. Button 2 (Default): a third, a Map to Logical
/// Device of the Logical Device's Button 1 and a Change Mode to Combat. Button 3 (Combat): the
/// first Send OSC again (reached from two bindings) and a Send OSC to Lights. A Send OSC to
/// Mixer that no binding reaches.
fn profile() -> Profile {
    let input = |n: u32, mode: &str, to: &[&str]| {
        let connects: String = to
            .iter()
            .enumerate()
            .map(|(k, to)| format!("<connect id=\"c{n}-{k}\" to=\"{to}\"/>"))
            .collect();
        format!(
            "<input><device-id>{STICK}</device-id><input-type>button</input-type><mode>{mode}</mode>\
             <input-id>{n}</input-id><binding id=\"s{n}\"><behavior>button</behavior>{connects}\
             </binding></input>"
        )
    };
    let logical = format!(
        "<action id=\"ld1\" type=\"map-to-logical-device\">{}{}{}</action>",
        prop("int", "logical-input-id", "1"),
        prop("input_type", "logical-input-type", "button"),
        prop("string", "logical-input-uid", "u1"),
    );
    let change_mode = format!(
        "<action id=\"cm1\" type=\"change-mode\">{}<target-mode>{}</target-mode></action>",
        prop("string", "change-type", "Switch"),
        prop("string", "name", "Combat"),
    );
    let text = format!(
        "<profile version=\"17\"><inputs>{}{}{}</inputs><library>{}{}{}{}{}{}{}</library>\
         <modes><mode>Default</mode><mode parent=\"Default\">Combat</mode></modes></profile>",
        input(1, "Default", &["osc1", "osc2"]),
        input(2, "Default", &["osc3", "ld1", "cm1"]),
        input(3, "Combat", &["osc1", "osc4"]),
        send_osc("osc1", "mixer"),
        send_osc("osc2", "mixer"),
        send_osc("osc3", "mixer"),
        send_osc("osc4", "lights"),
        send_osc("lone", "mixer"),
        logical,
        change_mode,
    );
    crate::profile_xml::read(&text).unwrap()
}

fn uses(item: SharedRef) -> Vec<(String, String, String, String)> {
    boxes_using(&profile(), &Fake, &item)
        .into_iter()
        .map(|u| (u.box_id, u.kind, u.control, u.mode))
        .collect()
}

fn one(box_id: &str, kind: &str, button: u32, mode: &str) -> (String, String, String, String) {
    (
        box_id.to_owned(),
        kind.to_owned(),
        format!("Test Stick · Button {button}"),
        mode.to_owned(),
    )
}

/// 16 S325, C-2: three Send OSC boxes to Mixer are 3 (the one reached from two bindings once,
/// named by the first binding that reaches it; the one no binding reaches not at all); the Map
/// to Logical Device of Button 1 is 1; the Change Mode to Combat is 1 (Button 3's binding runs
/// in Combat, but a binding is no box); an input nothing uses is used by none.
#[test]
fn boxes_using_an_osc_target_a_logical_input_and_a_mode() {
    assert_eq!(
        uses(SharedRef::OscTarget("mixer".to_owned())),
        [
            one("osc1", "send-osc", 1, "Default"),
            one("osc2", "send-osc", 1, "Default"),
            one("osc3", "send-osc", 2, "Default"),
        ]
    );
    assert_eq!(
        uses(SharedRef::OscTarget("lights".to_owned())),
        [one("osc4", "send-osc", 3, "Combat")]
    );
    assert_eq!(
        uses(SharedRef::LogicalInput("u1".to_owned())),
        [one("ld1", "map-to-logical-device", 2, "Default")]
    );
    assert!(uses(SharedRef::LogicalInput("u2".to_owned())).is_empty());
    assert!(uses(SharedRef::LogicalInput("gone".to_owned())).is_empty());
    assert_eq!(
        uses(SharedRef::Mode("Combat".to_owned())),
        [one("cm1", "change-mode", 2, "Default")]
    );
    assert!(uses(SharedRef::Mode("Default".to_owned())).is_empty());
}
