// SPDX-License-Identifier: GPL-3.0-only

//! The Setup tree lists only the controls an input module claims (03 S13, 16 S62): a stick that
//! reports 128 buttons and claims 29 has 29 button rows; a bound control its module does not
//! claim is not listed, as the Device Bindings page lists claimed controls only.

use gremlin_core::event::InputType;

use super::tests::{editor, fake_from, gate_claiming, parsed, PROFILE, STICK};
use crate::backends::flow_editor::{SetupControl, SetupDevice, SetupSource};

fn ctl(kind: InputType, index: u32) -> SetupControl {
    SetupControl {
        input_type: kind,
        index,
        label: format!("{} {index}", kind.name()),
    }
}

/// A stick reporting 6 axes, `buttons` buttons and 1 hat, as the program's device list gives it.
fn reported(buttons: u32) -> Vec<SetupControl> {
    let mut all: Vec<SetupControl> = (1..=6).map(|n| ctl(InputType::JoystickAxis, n)).collect();
    all.extend((1..=buttons).map(|n| ctl(InputType::JoystickButton, n)));
    all.push(ctl(InputType::JoystickHat, 1));
    all
}

fn source(reported: Vec<SetupControl>, claimed: &[SetupControl]) -> SetupSource {
    SetupSource {
        gate: gate_claiming(STICK, claimed),
        devices: vec![SetupDevice {
            guid: STICK.to_owned(),
            name: "Stick".to_owned(),
            plugged: true,
            controls: reported,
        }],
        logical: Vec::new(),
        outputs: Vec::new(),
    }
}

/// The tree's row counts per group title prefix ("Axes", "Buttons", "Hats") for the stick, and
/// the rows' control texts.
fn rows_of(tree: &serde_json::Value, group: &str) -> Vec<String> {
    tree["devices"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["device"] == STICK)
        .flat_map(|d| d["groups"].as_array().unwrap().iter())
        .filter(|g| g["title"].as_str().unwrap().starts_with(group))
        .flat_map(|g| g["rows"].as_array().unwrap().iter())
        .map(|r| r["control"].as_str().unwrap().to_owned())
        .collect()
}

/// Fails on the old code: the tree listed every button the device reported (128), claimed or
/// not; it now lists the 29 the input module claims, and only the claimed axes and hat.
#[test]
fn a_stick_reporting_128_buttons_and_claiming_29_has_29_button_rows() {
    let claimed: Vec<SetupControl> = (1..=29)
        .map(|n| ctl(InputType::JoystickButton, n))
        .chain((1..=6).map(|n| ctl(InputType::JoystickAxis, n)))
        .chain([ctl(InputType::JoystickHat, 1)])
        .collect();
    let env = fake_from(PROFILE, source(reported(128), &claimed), None);
    let ed = editor(&env);
    let tree = parsed(&ed.setup_json());
    assert_eq!(rows_of(&tree, "Buttons").len(), 29);
    assert_eq!(rows_of(&tree, "Axes").len(), 6);
    assert_eq!(rows_of(&tree, "Hats").len(), 1);
    assert!(!rows_of(&tree, "Buttons").contains(&"button 120".to_owned()));
}

/// Fails on the old code: the unclaimed axes 3 to 6 were listed.
#[test]
fn only_the_claimed_axes_are_listed() {
    let claimed = [
        ctl(InputType::JoystickAxis, 1),
        ctl(InputType::JoystickAxis, 2),
        ctl(InputType::JoystickButton, 1),
    ];
    let env = fake_from(PROFILE, source(reported(128), &claimed), None);
    let tree = parsed(&editor(&env).setup_json());
    assert_eq!(rows_of(&tree, "Axes"), ["axis 1", "axis 2"]);
    assert!(rows_of(&tree, "Hats").is_empty());
}

/// Fails on the old code: the profile binds button 2 (Combat) and the old tree added a bound
/// control the module does not claim; Bound, Find and the list all follow the claims now.
#[test]
fn a_bound_control_its_module_does_not_claim_is_not_listed_and_filters_follow() {
    let claimed = [
        ctl(InputType::JoystickAxis, 1),
        ctl(InputType::JoystickButton, 1),
        ctl(InputType::JoystickButton, 3),
    ];
    let env = fake_from(PROFILE, source(reported(128), &claimed), None);
    let mut ed = editor(&env);
    let all = parsed(&ed.setup_json());
    assert_eq!(rows_of(&all, "Buttons"), ["button 1", "button 3"]);
    ed.setup_filter("bound", "");
    let bound = parsed(&ed.setup_json());
    assert_eq!(rows_of(&bound, "Buttons"), ["button 1"]);
    ed.setup_filter("notBound", "");
    let free = parsed(&ed.setup_json());
    assert_eq!(rows_of(&free, "Buttons"), ["button 3"]);
    ed.setup_filter("all", "button 12");
    let found = parsed(&ed.setup_json());
    assert!(rows_of(&found, "Buttons").is_empty());
}
