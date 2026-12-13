// SPDX-License-Identifier: GPL-3.0-only

//! The script host's parts a script can call: OSC inputs by uid, `JoystickDecorator` and
//! `create_decorator`, `MouseButton` and `AxisMode`, `MacroManager.playing_threads` and OSC
//! sends. The scripts only declare and call; nothing is sent, no hook is installed and no
//! device is touched (the host's services are recording fakes).

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use gremlin_scripting::{
    CallbackInfo, InputKind, OscArg, OscInput, OscInputs, OscOutput, ScriptApp, ScriptHost,
    ScriptServices, ScriptValue,
};

/// Python starts once per process; tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

const GUID: &str = "7e570001-0001-7e57-7e57-000000000001";
const UUID_OSC: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";

fn input(uid: &str, input_type: &str, id: i64, label: &str) -> OscInput {
    OscInput {
        uid: uid.into(),
        input_type: input_type.into(),
        input_id: id,
        label: label.into(),
        mode: "button".into(),
        cmd_mode: "message".into(),
        data: Vec::new(),
        source: 0,
        range_min: 0.0,
        range_max: 1.0,
        trigger: None,
        delay_ms: None,
        enc_format: "auto".into(),
        enc_step: 0.05,
        enc_output: "axis".into(),
        invert: false,
        deadzone: (0.0, 0.0),
        enc_accel: "off".into(),
    }
}

struct Inputs(Vec<OscInput>);

impl OscInputs for Inputs {
    fn rows(&self) -> Vec<OscInput> {
        self.0.clone()
    }
}

#[derive(Default)]
struct App {
    playing: Mutex<Vec<u64>>,
}

impl ScriptApp for App {
    fn playing_macros(&self) -> Vec<u64> {
        self.playing
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

type Sent = (String, String, Vec<OscArg>, Option<Vec<String>>);

#[derive(Default)]
struct Osc {
    sent: Mutex<Vec<Sent>>,
}

impl OscOutput for Osc {
    fn send(
        &self,
        target_name: &str,
        address: &str,
        values: &[OscArg],
        types: Option<&[String]>,
    ) -> bool {
        self.sent.lock().unwrap_or_else(|e| e.into_inner()).push((
            target_name.into(),
            address.into(),
            values.to_vec(),
            types.map(<[String]>::to_vec),
        ));
        target_name == "Lights"
    }
}

fn load(app: &Arc<App>, osc: &Arc<Osc>) -> ScriptHost {
    let services = ScriptServices {
        app: app.clone(),
        osc: osc.clone(),
        osc_inputs: Arc::new(Inputs(vec![
            input("osc-1", "JoystickButton", 1, "/Fire/*"),
            input("osc-2", "JoystickAxis", 2, "/throttle"),
        ])),
        saved_values: HashMap::from([("OscIn".to_string(), ScriptValue::Uid("osc-1".into()))]),
        ..ScriptServices::default()
    };
    ScriptHost::load_services(&fixture("host_parts.py"), &[], services)
        .unwrap_or_else(|e| panic!("the host_parts script must load: {e}"))
}

fn repr(host: &ScriptHost, name: &str) -> String {
    host.global_repr(name)
        .unwrap_or_else(|e| panic!("no repr for {name}: {e}"))
}

#[test]
fn an_osc_variable_resolves_its_uid_against_oscs_inputs() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let host = load(&Arc::new(App::default()), &Arc::new(Osc::default()));
    // The row (a dataclass of gremlin.osc_rows), the missing and valid answers, the choices
    // by address (any case), the axis variable's own choices and types, and a variable with
    // nothing chosen.
    assert_eq!(
        repr(&host, "at_load"),
        "('osc-1', ('osc-1', '/Fire/*', 'JoystickButton', 1, Identifier(type=<InputType.JoystickButton: 3>, id=1), '/Fire/*', True, ('/fire/*', 'message', (), 0), (0.0, 0.0)), False, True, ['/Fire/*', '/throttle'], ['/throttle'], ['JoystickAxis'], None, None, False, False)"
    );
    // Python: a row, a text and None set the uid; an empty text is none.
    assert_eq!(repr(&host, "by_row"), "'osc-1'");
    assert_eq!(repr(&host, "by_text"), "'osc-3'");
    assert_eq!(repr(&host, "by_none"), "None");
    assert_eq!(repr(&host, "by_empty"), "None");
}

#[test]
fn a_uid_oscs_inputs_no_longer_have_is_missing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    // The same script with OSC's inputs gone: the stored uid names nothing.
    let services = ScriptServices {
        saved_values: HashMap::from([("OscIn".to_string(), ScriptValue::Uid("osc-1".into()))]),
        ..ScriptServices::default()
    };
    // `choices()[0]` of the fixture needs an input, so only the declaration is loaded here.
    let path = std::env::temp_dir().join("script_host_osc_missing.py");
    std::fs::write(
        &path,
        "from gremlin import types, user_script\n\
         v = user_script.OscInputVariable('OscIn', 'x', True)\n\
         seen = (v.uid, v.value, v.is_missing(), v.is_valid(), v.choices())\n",
    )
    .unwrap();
    let host = ScriptHost::load_services(&path, &[], services).unwrap();
    assert_eq!(repr(&host, "seen"), "('osc-1', None, True, False, [])");
    std::fs::remove_file(&path).ok();
}

#[test]
fn joystick_decorator_binds_callbacks_to_the_input_it_names() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let host = load(&Arc::new(App::default()), &Arc::new(Osc::default()));
    assert_eq!(repr(&host, "fields"), "('Stick', 'Combat', True)");
    // An unreadable guid is logged and becomes the invalid one.
    assert_eq!(
        repr(&host, "invalid_guid"),
        "'00000000-0000-0000-0000-000000000000'"
    );
    let bound = |input_type: &str, id: i64, mode: &str, guid: &str| CallbackInfo {
        variable: "JoystickDecorator".into(),
        kind: InputKind::Physical,
        input_type: input_type.into(),
        input_id: id,
        mode: mode.into(),
        device_guid: Some(guid.into()),
        uid: None,
    };
    assert_eq!(
        host.callbacks(),
        vec![
            bound("JoystickButton", 4, "Combat", GUID),
            bound("JoystickAxis", 2, "Combat", GUID),
            bound("JoystickHat", 1, "Combat", GUID),
            // `stick.create_decorator("Default")` after the value was set.
            bound("JoystickButton", 3, "Default", GUID),
        ]
    );
}

#[test]
fn create_decorator_names_the_variables_input() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let host = load(&Arc::new(App::default()), &Arc::new(Osc::default()));
    // A physical variable with no value gets the invalid decorator, then the stick's own.
    assert_eq!(
        repr(&host, "unset_fields"),
        "('', '', '00000000-0000-0000-0000-000000000000')"
    );
    assert_eq!(
        repr(&host, "set_fields"),
        format!("('device name', 'Default', '{GUID}')")
    );
    // OSC's own device whatever the variable names; none chosen is still OSC's.
    assert_eq!(
        repr(&host, "osc_fields"),
        format!("('OSC', 'Default', '{UUID_OSC}')")
    );
    assert_eq!(repr(&host, "none_fields"), format!("('OSC', '{UUID_OSC}')"));
}

#[test]
fn mouse_button_and_axis_mode_are_gremlin_types_enums() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let host = load(&Arc::new(App::default()), &Arc::new(Osc::default()));
    assert_eq!(
        repr(&host, "enums"),
        "(1, 'Wheel Up', 'WheelDown', 2, 'absolute', 'Relative')"
    );
    assert_eq!(repr(&host, "default_mode"), "'Absolute'");
    // Python's texts: MouseError for a name where a MouseButton is wanted, GremlinError for
    // a lookup that fails (`gremlin.error.GremlinError.__str__` is the repr of its text).
    assert_eq!(
        repr(&host, "errors"),
        "(('MouseError', \"'Invalid mouse button provided'\"), [('GremlinError', \"'Invalid type in lookup'\"), ('GremlinError', \"'Invalid type in lookup'\"), ('GremlinError', \"'Invalid AxisMode in lookup'\")])"
    );
}

#[test]
fn playing_threads_lists_the_macro_runs_the_app_is_playing() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let app = Arc::new(App::default());
    let host = load(&app, &Arc::new(Osc::default()));
    host.call_periodic(0).unwrap();
    assert_eq!(repr(&host, "log"), "[([], []), 0]");
    *app.playing.lock().unwrap() = vec![7, 9];
    host.call_periodic(0).unwrap();
    // Each run is listed with a thread's name and `is_alive`; `join(0.01)` gives up after
    // its timeout when the run is still going, so the list is the same afterwards.
    assert_eq!(
        repr(&host, "log"),
        "[([], []), 0, (['Gremlin-Platforms: macro', 'Gremlin-Platforms: macro'], [True, True]), 2]"
    );
}

#[test]
fn a_listed_run_is_a_thread_that_was_never_started() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let app = Arc::new(App::default());
    let host = load(&app, &Arc::new(Osc::default()));
    *app.playing.lock().unwrap() = vec![7];
    host.call_periodic(2).unwrap();
    // `isinstance(t, threading.Thread)`, ident and native_id None (a recorded difference:
    // no Python thread exists, Python's were integers), non-daemon, `run()` refused, a
    // `repr` that says whether the run is going, and not in `threading.enumerate()`.
    assert_eq!(
        repr(&host, "thread_facts"),
        "[(True, None, None, False, 'the app plays this macro run; it cannot be run from a script', '<PlayingMacro(Gremlin-Platforms: macro, started)>', False)]"
    );
}

#[test]
fn a_script_sends_osc_through_the_osc_object() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let osc = Arc::new(Osc::default());
    let host = load(&Arc::new(App::default()), &osc);
    host.call_periodic(1).unwrap();
    let sent = std::mem::take(&mut *osc.sent.lock().unwrap());
    assert_eq!(
        sent,
        vec![
            (
                "Lights".to_owned(),
                "/a".to_owned(),
                vec![
                    OscArg::Int(1),
                    OscArg::Float(2.5),
                    OscArg::Bool(true),
                    OscArg::Text("t".into())
                ],
                Some(vec!["int".to_owned(), "text".to_owned()])
            ),
            ("Nobody".to_owned(), "/b".to_owned(), vec![], None),
        ]
    );
    assert_eq!(repr(&host, "log"), "[(True, False)]");
}
