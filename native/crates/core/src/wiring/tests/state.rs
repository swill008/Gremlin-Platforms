// SPDX-License-Identifier: GPL-3.0-only

//! The state table of inputs and the last axis positions of a device.

use super::STICK;
use crate::event::{Event, HatDirection, InputId, InputType, InputValue};
use crate::wiring::{ControlId, InputState, InputStateTable};

/// `inputs.axis_value(guid, uid)`: an input named by its uid (OSC, Logical Device) reads
/// back what was set; another uid or type reads neutral.
#[test]
fn the_state_table_holds_inputs_named_by_uid() {
    let table = InputStateTable::new();
    let osc = "{AAAAAAAA-0000-0000-0000-000000000001}";
    let uid = ControlId::Uuid("{11111111-2222-3333-4444-555555555555}".to_owned());
    assert_eq!(table.axis_value(osc, &uid), 0.0);
    table.set_uuid(
        osc,
        InputType::JoystickAxis,
        "{11111111-2222-3333-4444-555555555555}",
        InputValue::Axis(0.4),
    );
    table.set_uuid(
        osc,
        InputType::JoystickButton,
        "{11111111-2222-3333-4444-555555555555}",
        InputValue::Button(true),
    );
    assert_eq!(table.axis_value(osc, &uid), 0.4);
    assert!(table.button_pressed(osc, &uid));
    assert!(table.device_connected(osc));
    let other = ControlId::Uuid("{11111111-2222-3333-4444-555555555556}".to_owned());
    assert_eq!(table.axis_value(osc, &other), 0.0);
    assert_eq!(table.hat_direction(osc, &uid), HatDirection::Center);
}

/// The old program's `OscState` is keyed by uid, the number tables by number: the two never answer
/// for each other, a uid matches in any case and with or without braces, and an input read
/// by uid has no "Switched on".
#[test]
fn a_uid_and_a_number_are_separate_and_a_uid_matches_in_any_spelling() {
    let table = InputStateTable::new();
    let osc = "{AAAAAAAA-0000-0000-0000-000000000001}";
    table.set_uuid(
        osc,
        InputType::JoystickButton,
        "{ABCDEF00-2222-3333-4444-555555555555}",
        InputValue::Button(true),
    );
    let spelled = ControlId::Uuid("abcdef00-2222-3333-4444-555555555555".to_owned());
    assert!(table.button_pressed(osc, &spelled));
    assert!(!table.button_switched_on(osc, &spelled));
    // The numbered input 1 of the same device is another input.
    assert!(!table.button_pressed(osc, &ControlId::Index(1)));
    table.set_value(&Event::new(
        InputType::JoystickButton,
        InputId::Index(1),
        osc,
        InputValue::Button(true),
    ));
    assert!(table.button_pressed(osc, &ControlId::Index(1)));
    let other = ControlId::Uuid("{ABCDEF00-2222-3333-4444-555555555556}".to_owned());
    assert!(!table.button_pressed(osc, &other), "a uid nobody set is up");
    // A uid set on one device is not on another.
    assert!(!table.button_pressed(STICK, &spelled));
    // Unplugging keeps the value, as the old program's OSC state does.
    table.set_connected(osc, false);
    assert!(table.button_pressed(osc, &spelled));
}

/// 21: the table gives back each axis's last value of one device (the vJoy Viewer's bars
/// start there); another device's axes and a device's buttons are not in it.
#[test]
fn the_table_gives_the_last_axis_positions_of_a_device() {
    let table = InputStateTable::new();
    let put = |guid: &str, kind: InputType, index: u32, value: InputValue| {
        table.set(&Event::new(kind, InputId::Index(index), guid, value));
    };
    put("{AAAA}", InputType::JoystickAxis, 1, InputValue::Axis(0.5));
    put("{AAAA}", InputType::JoystickAxis, 1, InputValue::Axis(0.75));
    put("{AAAA}", InputType::JoystickAxis, 2, InputValue::Axis(-1.0));
    put(
        "{AAAA}",
        InputType::JoystickButton,
        1,
        InputValue::Button(true),
    );
    put("{BBBB}", InputType::JoystickAxis, 1, InputValue::Axis(0.1));
    let mut got = table.axes_of("aaaa");
    got.sort_by_key(|(index, _)| *index);
    assert_eq!(got, vec![(1, 0.75), (2, -1.0)]);
}
