// SPDX-License-Identifier: GPL-3.0-only

//! Press to find and the editor following a moved control (16 S105, S106; 05 S131; G7,
//! question 68): `press_found` over the fake program side, whose Options "Input
//! highlighting", highlighting holds, Run and Options › Switch the Map to the Control You
//! Move a test sets.

use std::sync::atomic::Ordering;

use serde_json::json;

use super::tests::{editor, fake, parsed, set_running, STICK};
use super::{Out, View};

fn shown_alone(control: &str) -> View {
    View::Control {
        device: STICK.to_owned(),
        control: control.to_owned(),
    }
}

/// 16 S105; USER 11 a): a press finds a shown control (everything is shown); a key finds
/// nothing.
#[test]
fn press_found_sets_found_json() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.press_found(STICK, "button 1"), "");
    assert_eq!(
        parsed(&ed.found_json()),
        json!({"device": STICK, "control": "button 1"})
    );
    assert!(ed.take_out().contains(&Out::Found));
    ed.press_found(gremlin_core::device_class::UUID_KEYBOARD, "key 30");
    assert!(
        ed.take_out().is_empty(),
        "a key is the editor's own shortcut"
    );
}

/// G7 (question 68 a), 16 S106: with one control shown, moving another switches the map to
/// it (the option is on by default), finds its Setup row and outlines it, and names nothing
/// in the status bar. Fails on the old code: Follow Presses was clear by default, so the map
/// stayed on X Axis, found_json stayed empty and the status bar said "(not shown)".
#[test]
fn a_moved_control_switches_the_map_to_it_and_finds_its_row() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.show_control(STICK, "axis 1", ""), "");
    ed.take_out();
    assert!(ed.follow_presses(), "on by default");

    assert_eq!(ed.press_found(STICK, "button 2"), "");
    assert_eq!(*ed.view(), shown_alone("button 2"));
    assert_eq!(
        parsed(&ed.found_json()),
        json!({"device": STICK, "control": "button 2", "switched": true})
    );
    assert_eq!(
        parsed(&ed.setup_json())["selected"],
        format!("{STICK}/button 2")
    );
    assert!(ed.take_out().contains(&Out::Found));
    assert!(parsed(&ed.status_json()).get("pressed").is_none());
}

/// G7 (question 68: "an option ... for the map switching or not"): with the option off the
/// map stays, but the moved control's Setup row is still found (picked, opened, scrolled to)
/// and the status bar names it. Fails on the old code: nothing was found (found_json stayed
/// "{}") and the Setup tree kept X Axis picked.
#[test]
fn with_the_switch_off_the_map_stays_and_the_row_is_still_found() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.set_follow_presses(false), "");
    assert!(
        !env.follow_switch.load(Ordering::SeqCst),
        "the program's option is set"
    );
    ed.show_control(STICK, "axis 1", "");
    ed.take_out();

    ed.press_found(STICK, "button 2");
    assert_eq!(*ed.view(), shown_alone("axis 1"), "the map stays");
    assert_eq!(
        parsed(&ed.found_json()),
        json!({"device": STICK, "control": "button 2"})
    );
    assert_eq!(
        parsed(&ed.setup_json())["selected"],
        format!("{STICK}/button 2")
    );
    assert!(ed.take_out().contains(&Out::Found));
    assert_eq!(
        parsed(&ed.status_json())["pressed"],
        "Pressed: Stick · Button 2 (not shown)"
    );
}

/// 05 S131, 03 S114 (the Device Bindings page's rule): while something holds input
/// highlighting, while the profile runs, or with Options "Input highlighting" off, a control
/// that isn't shown is only named in the status bar, even with the option on; a shown one is
/// still found (16 S105). Fails on the old code: with Follow Presses on, the map switched
/// whatever held highlighting.
#[test]
fn nothing_follows_while_highlighting_is_held_or_off_or_the_profile_runs() {
    for why in ["held", "Input highlighting off", "running"] {
        let env = fake();
        let mut ed = editor(&env);
        ed.set_follow_presses(true);
        ed.show_control(STICK, "axis 1", "");
        match why {
            "held" => env.held.store(true, Ordering::SeqCst),
            "running" => set_running(&env, true),
            _ => env.highlighting.store(false, Ordering::SeqCst),
        }
        ed.take_out();

        ed.press_found(STICK, "button 2");
        assert_eq!(*ed.view(), shown_alone("axis 1"), "{why}: the map stays");
        assert_eq!(ed.found_json(), "{}", "{why}: nothing found");
        assert_eq!(
            parsed(&ed.setup_json())["selected"],
            format!("{STICK}/axis 1"),
            "{why}: the Setup tree stays"
        );
        assert_eq!(
            parsed(&ed.status_json())["pressed"],
            "Pressed: Stick · Button 2 (not shown)",
            "{why}"
        );

        ed.press_found(STICK, "axis 1");
        assert_eq!(
            parsed(&ed.found_json())["control"],
            "axis 1",
            "{why}: the shown control is still found"
        );
    }
}
