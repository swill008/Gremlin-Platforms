// SPDX-License-Identifier: GPL-3.0-only

//! The control API's live calls (13 S66-S71, control API batch 1): what the vJoy devices and
//! the input devices hold now (`vjoy.read`, `inputs.read`), what the program wrote to its
//! outputs (`outputs.recent`, `outputs.held`, `outputs.release_all`), a made-up input that
//! runs the bindings (`input.simulate`) and the Run's Pause (`run.pause`, `run.resume`).
//!
//! This file only declares the calls and checks their arguments; each forwards to the engine,
//! which owns the data (`test_mode/live.rs`). Safety classes: the reads are plain;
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
             the Run has not taken reports owned false and no values.",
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
        CallSpec::new("The keys and mouse buttons the Run holds down now."),
        |e, _| e.live_held(),
    );
    add(
        "outputs.release_all",
        CallSpec::new(
            "Lets go of every key and mouse button the Run holds down (what Stop does for \
             them; vJoy is not held state). Needs confirm: true.",
        )
        .arg("confirm", Arg::new(ArgType::Bool).help("true to go ahead.")),
        |e, args| e.live_release_all(args.get("confirm").and_then(Value::as_bool) == Some(true)),
    );
    add(
        "input.simulate",
        CallSpec::new(
            "Only while a Run is on: a made-up input from a plugged-in device, run through the \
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
        CallSpec::new("Pauses the Run: only always-execute bindings run until run.resume."),
        |e, _| e.live_set_paused(true),
    );
    add(
        "run.resume",
        CallSpec::new("Resumes a paused Run."),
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
}
