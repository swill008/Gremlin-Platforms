// SPDX-License-Identifier: GPL-3.0-only

//! The control API's live calls (13 S66-S71, control API batch 1): what the vJoy devices and
//! the input devices hold now (`vjoy.read`, `inputs.read`), what the program wrote to its
//! outputs (`outputs.recent`, `outputs.held`, `outputs.release_all`), a made-up input that
//! runs the bindings (`input.simulate`) and the Run's Pause (`run.pause`, `run.resume`).
//!
//! This file only declares the calls and checks their arguments; each forwards to the engine,
//! which owns the data (`test_mode/live.rs`). Safety classes: the reads are plain;
//! `logical.read`, `xbox.pads` and `xbox.read` (batch 2) only read what the Logical Device's
//! rows and the output module keep (they never probe the ViGEm bus or plug a pad).
//! `outputs.recent` switches its ring on at the first call (and says so); `outputs.release_all`
//! needs `confirm: true` outside test mode; `input.simulate` needs a Run and never reaches
//! hardware (it enters at the input module layer); `run.pause` / `run.resume` need a Run.

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use serde_json::{json, Map, Value};

use crate::outputs::RECENT_LIMIT;
use crate::test_mode::Engine;

/// The kinds `outputs.recent` keeps.
const KINDS: [&str; 4] = ["vjoy", "xbox", "keyboard", "mouse"];

/// Registers the live calls over the engine (called by the shell with the other calls, in
/// the normal program and in test mode).
#[allow(
    clippy::cast_precision_loss,
    reason = "the ring's size, a small whole number"
)]
pub(crate) fn register(api: &ControlApi, engine: &Arc<Engine>) {
    let add = |name: &str,
               spec: CallSpec,
               run: fn(&Engine, &Map<String, Value>) -> Result<Value, CallError>| {
        let engine = Arc::clone(engine);
        api.register(name, spec, Arc::new(move |args| run(&engine, args)));
    };
    add(
        "vjoy.read",
        CallSpec::new(
            "What each vJoy device holds as this program set it (axes, buttons, hats); a device \
             the running profile has not taken reports owned false and no values.",
        )
        .arg(
            "vjoy",
            Arg::new(ArgType::Int)
                .help("One vJoy device's number; none: every device.")
                .min(1.0)
                .max(16.0),
        ),
        |e, args| {
            e.live_vjoy_read(
                args.get("vjoy")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok()),
            )
        },
    );
    add(
        "inputs.read",
        CallSpec::new(
            "A device's current input values as the program reads them (axes, buttons down, \
             hats off centre, switched buttons); an input its module does not claim reads neutral.",
        )
        .arg(
            "device",
            Arg::new(ArgType::Str)
                .required()
                .help("The device's id or shown name."),
        ),
        |e, args| {
            e.live_inputs_read(
                args.get("device")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            )
        },
    );
    add(
        "logical.read",
        CallSpec::new(
            "The Logical Device's controls with their values now (axis a number, button true \
             or false, hat [x, y]); read only.",
        )
        .arg(
            "control",
            Arg::new(ArgType::Str).help("One control's uid or label; none: every control."),
        ),
        |e, args| e.live_logical_read(args.get("control").and_then(Value::as_str)),
    );
    add(
        "xbox.pads",
        CallSpec::new(
            "The Xbox pads the program sends to: each pad's name, whether it is plugged in now \
             and its XInput slot. `output` says whether Xbox output is on in Xbox Setup. Never \
             probes the ViGEm bus or plugs a pad.",
        ),
        |e, _| Ok(e.live_xbox_pads()),
    );
    add(
        "xbox.read",
        CallSpec::new(
            "A pad's last report as the program sent it (buttons, D-pad, sticks, triggers, raw \
             fields); a pad not plugged in reports plugged false. Never plugs a pad.",
        )
        .arg(
            "pad",
            Arg::new(ArgType::Int)
                .help("The pad's number (default 1).")
                .min(1.0)
                .max(4.0),
        ),
        |e, args| {
            e.live_xbox_read(
                args.get("pad")
                    .and_then(Value::as_u64)
                    .and_then(|n| u32::try_from(n).ok())
                    .unwrap_or(1),
            )
        },
    );
    add(
        "outputs.recent",
        CallSpec::new(
            "The program's recent outputs (vJoy, Xbox, keys, mouse), oldest first; keys by scan \
             code only. The first call switches the ring on (enabled_now); read on with after.",
        )
        .arg(
            "after",
            Arg::new(ArgType::Int)
                .help("Only entries numbered after this (the last answer's next).")
                .min(0.0),
        )
        .arg(
            "limit",
            Arg::new(ArgType::Int)
                .help("At most this many entries (default 200).")
                .min(1.0)
                .max(RECENT_LIMIT as f64),
        )
        .arg(
            "kinds",
            Arg::new(ArgType::List).help("Only these kinds: vjoy, xbox, keyboard, mouse."),
        )
        .arg(
            "clear",
            Arg::new(ArgType::Bool).help("Forget what is kept first."),
        ),
        recent,
    );
    add(
        "outputs.held",
        CallSpec::new(
            "The keys, mouse buttons and vJoy buttons the running profile holds down now.",
        ),
        |e, _| e.live_held(),
    );
    add(
        "outputs.release_all",
        CallSpec::new(
            "Lets go of every key and mouse button the running profile holds down (what Stop does for \
             them; vJoy is not held state). Needs confirm: true.",
        )
        .arg("confirm", Arg::new(ArgType::Bool).help("true to go ahead.")),
        |e, args| e.live_release_all(args.get("confirm").and_then(Value::as_bool) == Some(true)),
    );
    add(
        "input.simulate",
        CallSpec::new(
            "Only while the profile is running: a made-up input from a plugged-in device, run through the \
             bindings as if the device sent it (never reaches the device). A press stays until \
             its release is simulated.",
        )
        .arg(
            "device",
            Arg::new(ArgType::Str)
                .required()
                .help("The device's id or shown name."),
        )
        .arg(
            "kind",
            Arg::new(ArgType::Str)
                .required()
                .help("axis, button or hat.")
                .choices(vec![json!("axis"), json!("button"), json!("hat")]),
        )
        .arg(
            "id",
            Arg::new(ArgType::Int)
                .required()
                .help("The input's number.")
                .min(1.0)
                .max(255.0),
        )
        .arg(
            "value",
            Arg::new(ArgType::Any)
                .required()
                .help("axis: -1 to 1; button: true or false; hat: [x, y] (-1, 0, 1)."),
        ),
        Engine::live_simulate,
    );
    add(
        "run.pause",
        CallSpec::new(
            "Pauses the running profile: only always-execute bindings run until run.resume.",
        ),
        |e, _| e.live_set_paused(true),
    );
    add(
        "run.resume",
        CallSpec::new("Resumes a paused profile."),
        |e, _| e.live_set_paused(false),
    );
}

/// `outputs.recent`'s arguments checked, then the engine's ring.
fn recent(engine: &Engine, args: &Map<String, Value>) -> Result<Value, CallError> {
    let kinds: Vec<String> = match args.get("kinds") {
        None => Vec::new(),
        Some(Value::Array(list)) => {
            let mut kinds = Vec::new();
            for item in list {
                match item.as_str().filter(|k| KINDS.contains(k)) {
                    Some(kind) => kinds.push(kind.to_owned()),
                    None => {
                        return Err(CallError::new(
                            format!("kinds: {item} is not one of {}.", KINDS.join(", ")),
                            Code::BadArgs,
                        ))
                    }
                }
            }
            kinds
        }
        Some(_) => return Err(CallError::new("kinds is a list.", Code::BadArgs)),
    };
    let limit = args
        .get("limit")
        .and_then(Value::as_u64)
        .and_then(|n| usize::try_from(n).ok())
        .unwrap_or(200);
    Ok(engine.live_recent_outputs(
        args.get("after").and_then(Value::as_u64),
        limit,
        &kinds,
        args.get("clear").and_then(Value::as_bool) == Some(true),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::fs;

    use crate::test_mode::tests::{behaviour_engine, KEY_LOOPBACK};
    use gremlin_core::clock::{Clock, SystemClock};
    use gremlin_core::event::{InputType, InputValue};
    use gremlin_drivers::abi::XusbReport;

    fn api(engine: &Arc<Engine>) -> Arc<ControlApi> {
        let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
        register(&api, engine);
        api
    }

    /// Every live call is registered and answers through the API; without the registration
    /// each is `unknown_call` (the old code). `outputs.recent` rejects a kind it does not
    /// keep, and the argument check refuses an unknown argument.
    #[test]
    fn the_live_calls_answer_through_the_api() {
        let (engine, dir) = behaviour_engine("live-calls", KEY_LOOPBACK);
        let blank = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
        for name in [
            "vjoy.read",
            "inputs.read",
            "logical.read",
            "xbox.pads",
            "xbox.read",
            "outputs.recent",
            "outputs.held",
            "outputs.release_all",
            "input.simulate",
            "run.pause",
            "run.resume",
        ] {
            assert_eq!(
                blank.dispatch(name, None)["code"],
                json!("unknown_call"),
                "{name}"
            );
        }
        let api = api(&engine);
        let help = api.dispatch("help", None).to_string();
        for name in [
            "vjoy.read",
            "outputs.release_all",
            "input.simulate",
            "run.pause",
        ] {
            assert!(help.contains(name), "{name} is listed by help");
        }
        let vjoy = api.dispatch("vjoy.read", None);
        assert_eq!(vjoy["ok"], json!(true), "{vjoy}");
        let inputs = api.dispatch("inputs.read", Some(&json!({"device": "Test Stick"})));
        assert_eq!(inputs["ok"], json!(true), "{inputs}");
        let bad = api.dispatch("outputs.recent", Some(&json!({"kinds": ["osc"]})));
        assert_eq!(bad["code"], json!("bad_args"), "{bad}");
        let first = api.dispatch("outputs.recent", None);
        assert_eq!(first["result"]["enabled_now"], json!(true), "{first}");
        let held = api.dispatch("outputs.held", None);
        assert_eq!(held["result"]["keys"], json!([]), "{held}");
        let no_run = api.dispatch("run.pause", None);
        assert_eq!(no_run["code"], json!("not_ready"), "{no_run}");
        let simulate = api.dispatch(
            "input.simulate",
            Some(&json!({"device": "Test Stick", "kind": "button", "id": 1, "value": true})),
        );
        assert_eq!(simulate["code"], json!("not_ready"), "{simulate}");
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// `logical.read` lists the Logical Device's controls with the values the Run's device
    /// holds, one control by label, and refuses a control that is not there. Without the
    /// call (the old code) every answer is `unknown_call`.
    #[test]
    fn logical_read_shows_the_controls_and_their_values() {
        let (engine, dir) = behaviour_engine("live-logical", KEY_LOOPBACK);
        let api = api(&engine);
        engine
            .logical_now()
            .update(InputType::JoystickButton, 1, InputValue::Button(true));
        engine
            .logical_now()
            .update(InputType::JoystickAxis, 2, InputValue::Axis(0.5));
        let all = api.dispatch("logical.read", None);
        assert_eq!(all["ok"], json!(true), "{all}");
        let controls = all["result"]["controls"].as_array().unwrap().clone();
        assert_eq!(all["result"]["count"], json!(controls.len()), "{all}");
        let value_of = |label: &str| {
            controls
                .iter()
                .find(|c| c["label"] == json!(label))
                .unwrap_or_else(|| panic!("{label} in {all}"))["value"]
                .clone()
        };
        assert_eq!(value_of("Button 1"), json!(true));
        assert_eq!(value_of("Button 2"), json!(false));
        assert_eq!(value_of("Axis 2"), json!(0.5));
        assert_eq!(value_of("Axis 1"), json!(0.0));
        let one = api.dispatch("logical.read", Some(&json!({"control": "Button 1"})));
        assert_eq!(one["result"]["count"], json!(1), "{one}");
        let missing = api.dispatch("logical.read", Some(&json!({"control": "Nope"})));
        assert_eq!(missing["code"], json!("not_found"), "{missing}");
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// `xbox.pads` lists pad 1 unplugged; `xbox.read` of it says so and shows no values;
    /// once the bus holds a report (the fake pad plugged by the test), `xbox.read` decodes
    /// the buttons, D-pad, sticks and triggers; neither call plugs a pad or changes what is
    /// plugged. A pad number out of range is `bad_args`. On the old code every call is
    /// `unknown_call`.
    #[test]
    fn xbox_calls_read_the_pads_and_never_plug_one() {
        let (engine, dir) = behaviour_engine("live-xbox", KEY_LOOPBACK);
        let api = api(&engine);
        let bus = engine.xbox_bus();
        let before = bus.read().len();
        let pads = api.dispatch("xbox.pads", None);
        assert_eq!(pads["ok"], json!(true), "{pads}");
        assert_eq!(pads["result"]["pads"][0]["pad"], json!(1), "{pads}");
        assert_eq!(pads["result"]["pads"][0]["plugged"], json!(false), "{pads}");
        let none = api.dispatch("xbox.read", Some(&json!({"pad": 1})));
        assert_eq!(
            none["result"],
            json!({"pad": 1, "plugged": false}),
            "{none}"
        );
        let default = api.dispatch("xbox.read", None);
        assert_eq!(default["result"]["pad"], json!(1), "{default}");
        assert_eq!(bus.read().len(), before, "reading plugged nothing");
        assert!(bus.report(1).is_none(), "pad 1 is still not plugged in");
        let bad = api.dispatch("xbox.read", Some(&json!({"pad": 5})));
        assert_eq!(bad["code"], json!("bad_args"), "{bad}");
        bus.update(
            1,
            XusbReport {
                w_buttons: 0x1000 | 0x0100 | 0x0008 | 0x0001,
                b_left_trigger: 255,
                b_right_trigger: 0,
                s_thumb_lx: 32767,
                s_thumb_ly: -32767,
                s_thumb_rx: 0,
                s_thumb_ry: 0,
            },
        )
        .unwrap();
        let pads = api.dispatch("xbox.pads", None);
        assert_eq!(pads["result"]["pads"][0]["plugged"], json!(true), "{pads}");
        let read = api.dispatch("xbox.read", Some(&json!({"pad": 1})));
        let r = &read["result"];
        assert_eq!(r["plugged"], json!(true), "{read}");
        assert_eq!(r["buttons"], json!(["LeftShoulder", "A"]), "{read}");
        assert_eq!(r["dpad"], json!([1, 1]), "{read}");
        assert_eq!(r["left_stick"], json!([1.0, -1.0]), "{read}");
        assert_eq!(r["left_trigger"], json!(1.0), "{read}");
        assert_eq!(r["raw"]["wButtons"], json!(0x1109), "{read}");
        let other = api.dispatch("xbox.read", Some(&json!({"pad": 2})));
        assert_eq!(other["result"]["plugged"], json!(false), "{other}");
        assert_eq!(
            bus.read().len(),
            before + 1,
            "only the test's own pad is in"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }

    /// 13: `xbox.pads` answers `output`, Xbox output as pad 1's module file holds it (03 S161):
    /// on with no file, off once the file says so and the output module has read it. Fails on
    /// the old code: the answer had no `output`.
    #[test]
    fn xbox_pads_says_whether_xbox_output_is_on() {
        let (engine, dir) = behaviour_engine("live-xbox-output", KEY_LOOPBACK);
        let api = api(&engine);
        let on = api.dispatch("xbox.pads", None);
        assert_eq!(on["result"]["output"], json!(true), "{on}");
        let pad_one = dir.join("modules").join("Xbox 360 Controller");
        fs::create_dir_all(&pad_one).unwrap();
        // A device folder with a module file has its device.json id (03 S130).
        let key = gremlin_core::fingerprint::id_key("Xbox 360 Controller", "", &|_| false);
        assert!(!key.is_empty(), "pad 1 has a fixed id");
        let id = json!({"format": 1, "id": key, "name": "Xbox 360 Controller"});
        fs::write(pad_one.join(gremlin_core::modules::ID_FILE), id.to_string()).unwrap();
        let mut module = json!({"device": "Xbox 360 Controller", "direction": "dest"});
        module[gremlin_core::modules::XBOX_OUTPUT_KEY] = json!(false);
        fs::write(pad_one.join("module.json"), module.to_string()).unwrap();
        engine.refresh_output();
        let off = api.dispatch("xbox.pads", None);
        assert_eq!(off["ok"], json!(true), "{off}");
        assert_eq!(off["result"]["output"], json!(false), "{off}");
        assert_eq!(off["result"]["pads"][0]["pad"], json!(1), "{off}");
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}
