// SPDX-License-Identifier: GPL-3.0-only

//! Control targets, find uses, go to binding, remove and the device list.

use super::*;

/// 15 G7: a heard control is followed to the vJoy inputs it sends to; a keyboard binding or no
/// binding sends to none; two vJoy devices give both. Fails on the old code: `targets` did not
/// exist.
#[test]
fn targets_follow_a_control_to_its_vjoy_outputs() {
    let desk = desk();
    let one = json!([vjoy_button(2, 5)]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, one))
            .undo
    );
    let answer = desk.applier.targets(&heard(5), "");
    assert_eq!(answer["ok"], true, "{answer}");
    assert_eq!(
        answer["targets"],
        json!([{"vjoy": 2, "kind": "button", "id": 5}])
    );

    assert!(
        desk.applier
            .add("elite-dangerous", &request(6, false, keyboard()))
            .undo
    );
    assert_eq!(desk.applier.targets(&heard(6), "")["targets"], json!([]));
    assert_eq!(desk.applier.targets(&heard(9), "")["targets"], json!([]));

    let both = json!([vjoy_button(1, 3), vjoy_button(2, 4)]);
    assert!(
        desk.applier
            .add("elite-dangerous", &request(7, false, both))
            .undo
    );
    let targets = desk.applier.targets(&heard(7), "Default")["targets"].clone();
    assert_eq!(targets.as_array().unwrap().len(), 2, "{targets}");
}

/// 15 G7: an unknown mode is refused; the answer is given while the profile runs (the check
/// needs no Run). Fails on the old code: no `targets`.
#[test]
fn targets_refuse_an_unknown_mode_and_work_while_running() {
    let desk = desk();
    assert!(
        desk.applier
            .add(
                "elite-dangerous",
                &request(5, false, json!([vjoy_button(1, 5)]))
            )
            .undo
    );
    let refused = desk.applier.targets(&heard(5), "Nowhere");
    assert_eq!(refused["ok"], false);
    assert!(refused["refused"].as_str().unwrap().contains("Nowhere"));
    desk.running.store(true, Ordering::SeqCst);
    let answer = desk.applier.targets(&heard(5), "");
    assert_eq!(answer["targets"][0]["vjoy"], 1, "{answer}");
}

/// 15 G7: a mode with no binding for the control takes its parent's (the engine's lookup:
/// `wiring` fills the child's missing inputs from `mode_chain`); its own binding hides the
/// parent's. Fails on the old code: no `targets`.
#[test]
fn targets_fall_back_to_the_parent_mode_as_the_engine_does() {
    let desk = desk();
    {
        let mut guard = lock(&desk.slot.profile);
        let model = guard.as_mut().unwrap();
        model.add_mode("Landing").unwrap();
        model.set_parent("Landing", Some("Default")).unwrap();
    }
    assert!(
        desk.applier
            .add(
                "elite-dangerous",
                &request(5, false, json!([vjoy_button(1, 5)]))
            )
            .undo
    );
    let child = desk.applier.targets(&heard(5), "Landing");
    assert_eq!(child["fromMode"], "Default", "{child}");
    assert_eq!(child["targets"][0]["id"], 5);

    let own = json!({
        "input": {"device": STICK, "kind": "button", "id": 5}, "mode": "Landing",
        "replace": false, "note": "", "actions": [vjoy_button(2, 8)],
        "link": {"plugin": "elite-dangerous", "command": "X"},
    })
    .to_string();
    assert!(desk.applier.add("elite-dangerous", &own).undo);
    let child = desk.applier.targets(&heard(5), "Landing");
    assert_eq!(child["fromMode"], "Landing", "{child}");
    assert_eq!(
        child["targets"],
        json!([{"vjoy": 2, "kind": "button", "id": 8}])
    );
}

/// 15 G8: Find uses lists the bindings linked to a command with their binding index; Go to
/// Binding reaches the world as the notice's JSON. Fails on the old code: neither existed.
#[test]
fn find_uses_lists_the_commands_bindings_with_their_index() {
    let desk = desk();
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    let uses = desk.applier.uses("elite-dangerous", "LandingGearToggle");
    let rows = uses["bindings"].as_array().unwrap();
    assert_eq!(rows.len(), 2, "{uses}");
    assert_eq!(rows[1]["bindingIndex"], 1);
    assert_eq!(rows[0]["mode"], "Default");
    assert_eq!(rows[0]["device"], STICK);
    assert_eq!(rows[0]["inputType"], 3);
    assert_eq!(rows[0]["inputId"], 5);
    let none = desk.applier.uses("elite-dangerous", "Other");
    assert_eq!(none["bindings"], json!([]));
    assert_eq!(
        desk.applier.uses("someone-else", "LandingGearToggle")["bindings"],
        json!([])
    );
}

/// 15 G8: Remove Binding takes away only the plugin's linked bindings for that command (the
/// user's own stay) with the boxes only they reach, Undo puts them back, and it is refused
/// while the profile runs. Fails on the old code: the link was a root action's property and
/// removal went through `remove_binding` and `release`.
#[test]
fn remove_takes_only_the_linked_bindings_and_undo_puts_them_back() {
    let desk = desk();
    // The user's own binding on the same input.
    {
        let mut guard = lock(&desk.slot.profile);
        guard
            .as_mut()
            .unwrap()
            .add_start(&key(5), InputType::JoystickButton)
            .unwrap();
    }
    assert!(
        desk.applier
            .add("elite-dangerous", &request(5, false, keyboard()))
            .undo
    );
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2)
    });

    desk.running.store(true, Ordering::SeqCst);
    let refused = desk.applier.remove("elite-dangerous", "LandingGearToggle");
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["text"], RUNNING);
    desk.running.store(false, Ordering::SeqCst);

    assert_eq!(
        desk.applier.remove("someone-else", "LandingGearToggle")["ok"],
        false
    );
    let done = desk.applier.remove("elite-dangerous", "LandingGearToggle");
    assert_eq!(done["ok"], true, "{done}");
    assert_eq!(done["removed"], 1);
    with_model(&desk, |m| {
        let input = m.input(&key(5)).unwrap();
        assert_eq!(input.bindings.len(), 1);
        assert_eq!(input.bindings[0].plugin_command, None);
        assert!(
            m.library().is_empty(),
            "the box only the linked start reached went"
        );
    });
    assert_eq!(
        desk.applier.uses("elite-dangerous", "LandingGearToggle")["bindings"],
        json!([])
    );

    assert!(desk.applier.can_undo("elite-dangerous"));
    assert_eq!(desk.applier.undo("elite-dangerous")["ok"], true);
    with_model(&desk, |m| {
        assert_eq!(m.input(&key(5)).unwrap().bindings.len(), 2);
        assert_eq!(m.library().len(), 1);
    });
    assert_eq!(
        desk.applier.uses("elite-dangerous", "LandingGearToggle")["bindings"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    let nothing = desk.applier.remove("elite-dangerous", "NoSuchCommand");
    assert_eq!(nothing["ok"], false);
}

/// 15 G8, S23': the fake world's `go_to_binding` and `devices` are what the port forwards;
/// the device list carries VID and PID. Fails on the old code: the world had neither call.
#[test]
fn the_world_lists_devices_with_vid_pid_and_takes_go_to_binding() {
    let world = FakeWorld::default();
    let devices = HostWorld::devices(&world);
    assert_eq!(devices[0]["vid"], 0x231D);
    assert_eq!(devices[0]["plugged"], true);
    assert_eq!(world.device_ids(STICK), Some((0x231D, 0x0136)));
    world.go_to_binding("{}");
    assert_eq!(lock(&world.went).len(), 1);
}
