// SPDX-License-Identifier: GPL-3.0-only

//! The control calls of test mode (`register_calls`) and the control API built over them.

use super::*;

/// `test.read_outputs`' marker (13 S61): adds `next` {keyboard, mouse, vjoy: {id: n}} (the
/// lists' lengths) and, with `since`, cuts each list to what came after its marker.
pub(super) fn outputs_since(answer: &mut Value, since: Option<&Value>) {
    fn cut(list: &mut Value, from: Option<u64>) -> usize {
        let Value::Array(items) = list else {
            return 0;
        };
        let len = items.len();
        let from = from.and_then(|n| usize::try_from(n).ok()).unwrap_or(0);
        // Shorter than the marker: `test.reset` cleared it since; all of it is new.
        if from <= len {
            items.drain(..from);
        }
        len
    }
    let mark = |path: &[&str]| -> Option<u64> {
        let mut at = since?;
        for key in path {
            at = at.get(key)?;
        }
        at.as_u64()
    };
    let keyboard = cut(&mut answer["keyboard"], mark(&["keyboard"]));
    let mouse = cut(&mut answer["mouse"], mark(&["mouse"]));
    let mut vjoy = Map::new();
    if let Some(devices) = answer["vjoy"].as_object_mut() {
        for (id, device) in devices.iter_mut() {
            let n = cut(&mut device["changes"], mark(&["vjoy", id.as_str()]));
            vjoy.insert(id.clone(), json!(n));
        }
    }
    answer["next"] = json!({"keyboard": keyboard, "mouse": mouse, "vjoy": vjoy});
}

/// (dill input type, raw value) for test.send_input's value.
pub(super) fn raw_value(kind: &str, value: &Value) -> Result<(u8, i32), CallError> {
    let bad = |text: &str| CallError::new(format!("test.send_input: {text}"), Code::BadArgs);
    match kind {
        "axis" => {
            let v = value
                .as_f64()
                .filter(|_| value.is_number())
                .ok_or_else(|| bad("an axis value is a number."))?;
            Ok((INPUT_AXIS, gremlin_drivers::fakes::stick_axis_raw(v)))
        }
        "button" => {
            let pressed = match value {
                Value::Bool(b) => *b,
                Value::Number(n) if n.is_i64() || n.is_u64() => n.as_i64() != Some(0),
                _ => return Err(bad("a button value is true or false.")),
            };
            Ok((INPUT_BUTTON, i32::from(pressed)))
        }
        _ => {
            let xy = value
                .as_array()
                .filter(|a| a.len() == 2)
                .and_then(|a| {
                    let x = a[0].as_i64().filter(|v| (-1..=1).contains(v))?;
                    let y = a[1].as_i64().filter(|v| (-1..=1).contains(v))?;
                    DriverHat::from_xy(i8::try_from(x).ok()?, i8::try_from(y).ok()?)
                })
                .ok_or_else(|| bad("a hat value is [x, y], each -1, 0 or 1."))?;
            Ok((INPUT_HAT, xy.continuous()))
        }
    }
}

type Handler = fn(&Engine, &Map<String, Value>) -> Result<Value, CallError>;

/// The calls the behaviour suite uses (spec 13): Run, profile, state and the test.* calls.
pub fn register_calls(api: &ControlApi, engine: &Arc<Engine>) {
    let add = |name: &str, spec: CallSpec, handler: Handler| {
        let engine = Arc::clone(engine);
        api.register(name, spec, Arc::new(move |args| handler(&engine, args)));
    };
    add(
        "state",
        CallSpec::new("Version, profile, whether it is running, mode, tracing, Health count."),
        |e, _| Ok(e.state()),
    );
    add(
        "run.start",
        CallSpec::new("Starts the open profile."),
        |e, _| e.ctl_run_start(),
    );
    add("run.stop", CallSpec::new("Stops the profile."), |e, _| {
        e.ctl_run_stop()
    });
    add(
        "profile.load",
        CallSpec::new("Opens a profile file {path}.")
            .timeout(LONG_TIMEOUT)
            .arg(
                "path",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The profile file's full path."),
            ),
        Engine::profile_load,
    );
    // The test calls exist only over the fakes (test mode, 13 S32).
    if engine.fakes.is_none() {
        return;
    }
    // The wall clock and the test home's snapshots (13 S58, S59).
    rig_calls::register(api, engine);
    // 13 S144: the fire drills (test.stall, test.panic, test.log_flood, test.power_event,
    // test.display).
    super::drill_calls::register(api, engine);
    add(
        "test.send_input",
        CallSpec::new(
            "Test mode: a stick input {device, kind, id, value}, as the joystick driver \
             reports it, or a key or mouse button {kind, id, value, extended?}, as the \
             program's hooks hear it.",
        )
        .arg(
            "device",
            Arg::new(ArgType::Str).help("The device's id or shown name (axis, button, hat)."),
        )
        .arg(
            "kind",
            Arg::new(ArgType::Str)
                .required()
                .help("axis, button, hat, key or mouse.")
                .choices(vec![
                    json!("axis"),
                    json!("button"),
                    json!("hat"),
                    json!("key"),
                    json!("mouse"),
                ]),
        )
        .arg(
            "id",
            Arg::new(ArgType::Int)
                .required()
                .help("The input's number; a key's scan code; a mouse button 1-5.")
                .min(1.0)
                .max(255.0),
        )
        .arg(
            "value",
            Arg::new(ArgType::Any)
                .required()
                .help("axis: -1 to 1; button, key, mouse: true or false; hat: [x, y] (-1, 0, 1)."),
        )
        .arg(
            "extended",
            Arg::new(ArgType::Bool).help("key: an extended key (right Ctrl, arrows)."),
        ),
        Engine::send_input,
    );
    add(
        "test.read_outputs",
        CallSpec::new(
            "Test mode: vJoy, Xbox pads, keys and mouse input sent {since?}; next is the \
             marker for since.",
        )
        .arg(
            "since",
            Arg::new(ArgType::Object)
                .help("An earlier answer's next: only what was sent after it."),
        ),
        |e, args| Ok(e.read_outputs(args)),
    );
    add(
        "test.step_clock",
        CallSpec::new("Test mode: moves the program's clock on {ms}.")
            .timeout(LONG_TIMEOUT)
            .arg(
                "ms",
                Arg::new(ArgType::Int)
                    .required()
                    .help("Milliseconds.")
                    .min(0.0)
                    .max(3_600_000.0),
            ),
        |e, args| Ok(e.step_clock(args)),
    );
    add(
        "test.reset",
        CallSpec::new("Test mode: forgets sent keys and mouse input; fake devices at rest."),
        |e, _| Ok(e.reset()),
    );
    add(
        "test.osc_loopback",
        CallSpec::new(
            "Test mode: OSC's listener on 127.0.0.1 with an OS-picked port {on}; the answer \
             is {port} when on, {} when off.",
        )
        .arg(
            "on",
            Arg::new(ArgType::Bool)
                .required()
                .help("true: open the port; false: close it."),
        ),
        |e, args| e.osc_loopback(args.get("on").and_then(Value::as_bool) == Some(true)),
    );
    // The test rig (13 S47, D-RUST-J-WINDOW-TOOLS). The window ones (S45, S46, S48, S49)
    // come with the program's windows (13 gap RUST-WINDOW-TOOLS).
    let count = |help: &str, max: f64| {
        Arg::new(ArgType::Int)
            .required()
            .help(help)
            .min(0.0)
            .max(max)
    };
    add(
        "test.plug",
        CallSpec::new(
            "Test mode: plugs in a fake stick {name, axes, buttons, hats, device, settle?}.",
        )
        .arg(
            "name",
            Arg::new(ArgType::Str).required().help("Its shown name."),
        )
        .arg("axes", count("Axes, 0-8.", 8.0))
        .arg("buttons", count("Buttons, 0-128.", 128.0))
        .arg("hats", count("Hats, 0-4.", 4.0))
        .arg(
            "device",
            Arg::new(ArgType::Str).help("The id of a fake stick unplugged before: it comes back."),
        )
        .arg(
            "settle",
            Arg::new(ArgType::Bool)
                .help("true: answer once the program's main thread has followed the change."),
        ),
        Engine::plug,
    );
    add(
        "test.unplug",
        CallSpec::new("Test mode: unplugs a device {device, settle?} (the Test Stick too).")
            .arg(
                "device",
                Arg::new(ArgType::Str)
                    .required()
                    .help("The device's id or shown name."),
            )
            .arg(
                "settle",
                Arg::new(ArgType::Bool)
                    .help("true: answer once the program's main thread has followed the change."),
            ),
        Engine::unplug,
    );
    add(
        "test.set_driver",
        CallSpec::new("Test mode: a driver's state as the driver checks read it {driver, state}.")
            .arg(
                "driver",
                Arg::new(ArgType::Str)
                    .required()
                    .help("hidhide, vjoy or vigem.")
                    .choices(vec![json!("hidhide"), json!("vjoy"), json!("vigem")]),
            )
            .arg(
                "state",
                Arg::new(ArgType::Str)
                    .required()
                    .help("installed, missing or old.")
                    .choices(vec![json!("installed"), json!("missing"), json!("old")]),
            ),
        |_, args| set_driver(args),
    );
    // Screen Saver Mode's Windows side and scans (13 S51, W7).
    add("test.set_windows", windows_spec(), |e, args| {
        match e.screen_saver().fakes() {
            Some(fakes) => fakes.windows.set(args),
            None => Err(CallError::new(NO_FAKES.to_owned(), Code::Failed)),
        }
    });
    add(
        "test.set_scans",
        CallSpec::new(
            "Test mode: what the Screen Saver Mode window's Refresh buttons find \
             {devices, requests, set_ignored, helper, remembered}.",
        )
        .arg(
            "devices",
            Arg::new(ArgType::List).help("[{name, rate, virtual?, id?}]: Refresh Devices' rows."),
        )
        .arg(
            "requests",
            Arg::new(ArgType::List).help(
                "[{name, kind, display?, system?, detail?, ignored?, path?}]: Windows' power requests.",
            ),
        )
        .arg(
            "set_ignored",
            Arg::new(ArgType::Str)
                .help("Whether Windows lets a program be ignored.")
                .choices(vec![json!("accepted"), json!("refused")]),
        )
        .arg(
            "helper",
            Arg::new(ArgType::Str)
                .help("The Device Helper: refused (test mode never starts it).")
                .choices(vec![json!("refused")]),
        )
        .arg(
            "remembered",
            Arg::new(ArgType::List)
                .help("[{id, mode, name?}]: the Devices tab's saved rows, mode automatic or manual."),
        ),
        |e, args| {
            let Some(fakes) = e.screen_saver().fakes() else {
                return Err(CallError::new(NO_FAKES.to_owned(), Code::Failed));
            };
            let answer = fakes.scans.set(args)?;
            if let Some(rows) = args.get("remembered") {
                save_remembered(e, crate::ssm::fakes::remembered_rows(rows)?)?;
            }
            Ok(answer)
        },
    );
    add(
        "test.plug_keyboard",
        CallSpec::new(
            "Test mode: plugs in a fake keyboard or mouse {name, kinds} on Screen Saver Mode's \
             Wake PC list.",
        )
        .arg(
            "name",
            Arg::new(ArgType::Str).required().help("The device's name."),
        )
        .arg(
            "kinds",
            Arg::new(ArgType::Str)
                .help("keyboard, mouse or \"keyboard, mouse\" (default keyboard)."),
        ),
        |e, args| match e.screen_saver().fakes() {
            Some(fakes) => fakes.windows.plug_keyboard(args),
            None => Err(CallError::new(NO_FAKES.to_owned(), Code::Failed)),
        },
    );
}

/// `test.set_scans` `remembered`: the Devices tab's saved list (the window's own option).
fn save_remembered(e: &Engine, rows: Vec<Value>) -> Result<(), CallError> {
    use gremlin_ui::backends::screen_saver::OptionRegistrar;
    use gremlin_ui::screen_saver_window as w;
    let config = e.sources.config();
    if !config.exists(w::SECTION, w::GROUP, w::DEVICES) {
        OptionRegistrar::register(config, &w::option_rows());
    }
    config
        .set(
            w::SECTION,
            w::GROUP,
            w::DEVICES,
            gremlin_core::config::Value::Json(Value::Array(rows)),
        )
        .map_err(|error| CallError::new(error.to_string(), Code::Failed))
}

const NO_FAKES: &str = "Screen Saver Mode is not on the test-mode fakes.";

/// `test.set_windows`'s call spec: every reading is optional.
fn windows_spec() -> CallSpec {
    let mut spec = CallSpec::new("Test mode: what Windows reports to Screen Saver Mode.");
    for (name, kind, help) in [
        (
            "screen_saver_path",
            ArgType::Str,
            "The chosen screen saver file, \"\" for none.",
        ),
        (
            "screen_saver_wait_s",
            ArgType::Int,
            "Windows' screen saver wait, 0 = none.",
        ),
        (
            "display_off_wait_s",
            ArgType::Int,
            "The power plan's display-off time, 0 = never.",
        ),
        (
            "windows_idle_s",
            ArgType::Float,
            "Windows' idle time in seconds.",
        ),
        (
            "display_required",
            ArgType::Bool,
            "A program keeps the display on.",
        ),
        (
            "screen_saver_running",
            ArgType::Bool,
            "The screen saver is showing.",
        ),
        (
            "fullscreen_busy",
            ArgType::Bool,
            "A full-screen program is in front.",
        ),
        ("locked", ArgType::Bool, "The PC is locked."),
        (
            "foreground_program",
            ArgType::Str,
            "The program in front, a file name.",
        ),
    ] {
        spec = spec.arg(name, Arg::new(kind).help(help));
    }
    spec
}

/// The control API in test mode: control counted as on, `hello` and the calls above.
/// `version` is the program's (from `version.json`, read once at start-up); `hello` and
/// `state` both report it.
pub fn control_api(engine: &Arc<Engine>, version: &str) -> Arc<ControlApi> {
    engine.set_version(version);
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, version);
    register_calls(&api, engine);
    api
}
