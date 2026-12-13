// SPDX-License-Identifier: GPL-3.0-only

//! SSM-GAPS: what the engine feeds Screen Saver Mode, on the real path (the fake driver's
//! queue, the pump thread, the input modules, the output module): the game controller tracker
//! (Python `controller_activity.tracker()` on `joystick_event`) and the output module's facts
//! (`held_vjoy_ids`, `plugged_xbox_pads`, `last_write_age_s`).

use std::fs;

use gremlin_core::output::{XboxTarget, XboxValue};
use gremlin_core::screen_saver::Settings;
use gremlin_drivers::fakes::{stick_guid, vjoy_guid, STICK_NAME};

use super::tests::{behaviour_engine, eventually, KEY_LOOPBACK};
use super::*;

fn on(hold_s: i64) -> Settings {
    Settings {
        enabled: true,
        controller_hold_s: hold_s,
        ..Settings::default()
    }
}

fn hold(engine: &Engine) -> (String, String) {
    let mode = engine.screen_saver().mode();
    mode.tick();
    mode.hold_now()
}

fn step(engine: &Engine, s: u64) {
    if let Some(fakes) = &engine.fakes {
        fakes.clock.step(Duration::from_secs(s));
    }
}

/// A stick button through the driver's queue and the pump holds the mode, and 60 s later (Hold
/// for) the hold is gone; no Run is on, as Python's tracker listens to `joystick_event`, which
/// the event listener emits whether or not a Run is on.
#[test]
fn a_stick_press_holds_the_mode_through_the_real_pump_path() {
    let (engine, dir) = behaviour_engine("ssm_hold", KEY_LOOPBACK);
    engine.screen_saver().mode().apply(&on(60));
    assert_eq!(hold(&engine), (String::new(), String::new()));
    assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 5, 1));
    assert_eq!(hold(&engine), ("controller".into(), STICK_NAME.into()));
    step(&engine, 59);
    assert_eq!(hold(&engine).0, "controller");
    step(&engine, 1);
    assert_eq!(hold(&engine).0, "");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// Gremlin's own vJoy input (a profile reading vJoy 1 back, or the Test Stick sending to it)
/// is never a controller in use, but the stick that moved it is.
#[test]
fn a_vjoy_device_event_never_holds() {
    let (engine, dir) = behaviour_engine("ssm_vjoy", KEY_LOOPBACK);
    engine.screen_saver().mode().apply(&on(60));
    assert!(engine.deliver(vjoy_guid(1), INPUT_BUTTON, 1, 1));
    assert_eq!(hold(&engine).0, "", "vJoy is Gremlin's own output");
    assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
    assert_eq!(hold(&engine).0, "controller");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// The tracker hears an event before any input module's gate (Python's signal is emitted
/// before the claim gate): a button the stick's module doesn't forward still holds.
#[test]
fn an_input_the_modules_do_not_forward_still_holds() {
    let (engine, dir) = behaviour_engine("ssm_gate", KEY_LOOPBACK);
    engine.screen_saver().mode().apply(&on(60));
    // Button 250 is outside anything the Test Stick's module claims.
    assert!(!engine.modules.forward_joystick(
        &gremlin_core::event::normalize_guid(&guid_text(&stick_guid())),
        InputType::JoystickButton,
        &InputId::Index(250)
    ));
    assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 250, 1));
    assert_eq!(hold(&engine).0, "controller");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// A vJoy write and an Xbox write by the program reach the mode's output facts: the held vJoy
/// ids, the plugged pads and the age of the last write (virtual clock).
#[test]
fn own_vjoy_and_xbox_output_reaches_the_modes_facts() {
    let (engine, dir) = behaviour_engine("ssm_output", KEY_LOOPBACK);
    let info = Arc::clone(engine.screen_saver().output_info());
    assert_eq!(info.held_vjoy_ids(), Vec::<u32>::new());
    assert_eq!(info.plugged_xbox_pads(), Vec::<u32>::new());
    assert_eq!(info.last_write_age_s(), None, "nothing written yet");
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    // The stick's button 1 sends a key whose binding sets vJoy 1 button 2.
    assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
    assert!(eventually(&engine, || {
        engine.screen_saver().output_info().held_vjoy_ids() == vec![1]
    }));
    assert_eq!(info.last_write_age_s(), Some(0.0));
    step(&engine, 4);
    let age = info.last_write_age_s().expect("age");
    assert!((age - 4.0).abs() < 1e-6, "{age}");
    // An Xbox write plugs the pad in and counts as a write.
    assert!(engine
        .output
        .write_xbox_value(1, XboxTarget::A, XboxValue::Button(true)));
    assert_eq!(info.plugged_xbox_pads(), vec![1]);
    assert_eq!(info.last_write_age_s(), Some(0.0));
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    // Stop rests and gives back every held vJoy (Python `output.reset_drivers`).
    assert_eq!(info.held_vjoy_ids(), Vec::<u32>::new());
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}
