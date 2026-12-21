// SPDX-License-Identifier: GPL-3.0-only

//! The host's services: keyboard and periodic callbacks, mode requests, the old clock module,
//! the old macro module, the top-level time limit and saved variable values.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use gremlin_core::clock::{Clock, VirtualClock};
use gremlin_core::sync::Event;
use gremlin_scripting::{
    CallbackInfo, InputKind, KeyCallbackInfo, MacroDescription, MacroRepeat, MacroStep,
    PeriodicInfo, ScriptApp, ScriptEvent, ScriptHost, ScriptServices, ScriptValue, StepValue,
};

/// Python starts once per process; tests take turns.
static TURN: Mutex<()> = Mutex::new(());

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join(name)
}

/// What the script asked the app to do.
#[derive(Debug, Clone, PartialEq)]
enum Request {
    Switch(String),
    Previous,
    Cycle(Vec<String>),
    Run(MacroDescription, f64),
    Toggle(MacroDescription, f64),
    Stop(i64),
}

#[derive(Default)]
struct RecordingApp {
    requests: Mutex<Vec<Request>>,
}

impl RecordingApp {
    fn push(&self, request: Request) {
        self.requests
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(request);
    }

    fn take(&self) -> Vec<Request> {
        std::mem::take(&mut *self.requests.lock().unwrap_or_else(|e| e.into_inner()))
    }
}

impl ScriptApp for RecordingApp {
    fn switch_mode(&self, name: &str) {
        self.push(Request::Switch(name.into()));
    }
    fn previous_mode(&self) {
        self.push(Request::Previous);
    }
    fn cycle_modes(&self, names: &[String]) {
        self.push(Request::Cycle(names.to_vec()));
    }
    fn run_macro(&self, description: MacroDescription, default_delay: f64) {
        self.push(Request::Run(description, default_delay));
    }
    fn toggle_macro(&self, description: MacroDescription, default_delay: f64) {
        self.push(Request::Toggle(description, default_delay));
    }
    fn stop_macro(&self, id: i64) {
        self.push(Request::Stop(id));
    }
}

fn services(app: &Arc<RecordingApp>, clock: Arc<dyn Clock>) -> ScriptServices {
    ScriptServices {
        app: app.clone(),
        clock,
        key_layout: Arc::new(ALayout),
        ..ScriptServices::default()
    }
}

fn periodic_id(host: &ScriptHost, name: &str) -> usize {
    host.periodic_callbacks()
        .iter()
        .position(|p| p.name == name)
        .unwrap_or_else(|| panic!("no periodic callback {name}"))
}

fn key_event(is_pressed: bool) -> ScriptEvent {
    ScriptEvent {
        input_type: "Keyboard".into(),
        identifier: 30,
        mode: "Default".into(),
        value: None,
        hat: None,
        is_pressed: Some(is_pressed),
    }
}

#[test]
fn keyboard_and_periodic_callbacks_are_listed_and_called() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let app = Arc::new(RecordingApp::default());
    let host = ScriptHost::load_services(
        &fixture("keys_periodic_modes.py"),
        &[],
        services(&app, Arc::new(VirtualClock::starting_now())),
    )
    .unwrap();
    assert_eq!(host.callbacks(), Vec::<CallbackInfo>::new());
    assert_eq!(
        host.key_callbacks(),
        vec![KeyCallbackInfo {
            // Resolved by `key_from_name` when the decorator was applied.
            key: "A".into(),
            mode: "Default".into(),
            scan_code: Some(0x1E),
            is_extended: false,
        }]
    );
    assert_eq!(
        host.periodic_callbacks(),
        vec![
            PeriodicInfo {
                name: "tick".into(),
                interval: 0.5
            },
            // 0 is raised to the shortest interval.
            PeriodicInfo {
                name: "too_fast".into(),
                interval: 0.01
            },
        ]
    );

    host.call_key(0, &key_event(true)).unwrap();
    host.call_periodic(0).unwrap();
    host.call_periodic(1).unwrap();
    assert_eq!(
        host.global_repr("log").unwrap(),
        "[('a', True, False), 'tick', 'fast']"
    );
    assert_eq!(
        app.take(),
        vec![
            Request::Switch("Combat".into()),
            Request::Previous,
            Request::Cycle(vec!["A".into(), "B".into()]),
        ]
    );
    assert!(host.call_key(1, &key_event(true)).is_err());
    assert!(host.call_periodic(2).is_err());
}

fn wait_until(mut done: impl FnMut() -> bool) {
    let pause = Event::new();
    for _ in 0..400 {
        if done() {
            return;
        }
        pause.wait_timeout(Duration::from_millis(5));
    }
    panic!("the condition did not hold within 2 s");
}

#[test]
fn clock_functions_run_on_the_hosts_clock() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let app = Arc::new(RecordingApp::default());
    let clock = VirtualClock::starting_now();
    let host = ScriptHost::load_services(
        &fixture("clock_and_macro.py"),
        &[],
        services(&app, Arc::new(clock.clone())),
    )
    .unwrap();
    let nap = periodic_id(&host, "nap");
    thread::scope(|scope| {
        let call = scope.spawn(|| host.call_periodic(nap));
        // The script sleeps 2.5 s of the virtual clock: it ends only when stepped.
        wait_until(|| clock.sleeping() == 1);
        clock.step(Duration::from_secs(2));
        assert!(!call.is_finished());
        clock.step(Duration::from_millis(500));
        call.join().unwrap().unwrap();
    });
    let seen = host.global_repr("seen").unwrap();
    assert!(seen.starts_with("[('before', "), "{seen}");
    assert!(seen.contains("('after', "), "{seen}");
    // Both clocks moved by the 2.5 s of the sleep.
    assert!(seen.ends_with(", ('elapsed', 2.5, 2.5)]"), "{seen}");

    let negative = periodic_id(&host, "negative");
    let err = host.call_periodic(negative).unwrap_err();
    assert!(err.to_string().contains("non-negative"), "{err}");
}

#[test]
fn macros_are_described_for_the_app() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let app = Arc::new(RecordingApp::default());
    let host = ScriptHost::load_services(
        &fixture("clock_and_macro.py"),
        &[],
        services(&app, Arc::new(VirtualClock::starting_now())),
    )
    .unwrap();
    host.call_periodic(periodic_id(&host, "run_macros"))
        .unwrap();
    let requests = app.take();
    assert_eq!(requests.len(), 3, "{requests:?}");
    let guid = "00000000-0000-0000-0000-0000000000aa";
    let key = |name: &str, is_pressed| MacroStep::Key {
        key: name.into(),
        is_pressed,
    };
    let steps = vec![
        key("a", true),
        key("a", false),
        key("b", true),
        key("b", false),
        MacroStep::Pause { seconds: 0.25 },
        MacroStep::Joystick {
            device_guid: guid.into(),
            input_type: "JoystickButton".into(),
            input_id: 3,
            value: StepValue::Button(true),
        },
        MacroStep::Joystick {
            device_guid: guid.into(),
            input_type: "JoystickAxis".into(),
            input_id: 1,
            value: StepValue::Axis(0.5),
        },
        MacroStep::VJoy {
            vjoy_id: 2,
            input_type: "JoystickHat".into(),
            input_id: 1,
            value: StepValue::Hat(0, 1),
            axis_mode: "Absolute".into(),
        },
        MacroStep::VJoy {
            vjoy_id: 2,
            input_type: "JoystickHat".into(),
            input_id: 2,
            value: StepValue::Hat(1, -1),
            axis_mode: "Absolute".into(),
        },
        // Python cuts the distances to whole numbers.
        MacroStep::MouseMotion { dx: 3, dy: -2 },
    ];
    let Request::Run(run, delay) = &requests[0] else {
        panic!("{requests:?}")
    };
    assert_eq!(*delay, 0.05);
    assert_eq!(run.steps, steps);
    assert!(run.is_exclusive && !run.is_preempting);
    assert_eq!(
        run.repeat,
        Some(MacroRepeat::Count {
            count: 3,
            delay: 0.2
        })
    );
    // The same macro again, with the repeat the script gave it by then.
    let Request::Toggle(toggle, _) = &requests[1] else {
        panic!("{requests:?}")
    };
    assert_eq!(toggle.id, run.id);
    assert_eq!(toggle.repeat, Some(MacroRepeat::Hold { delay: 0.1 }));
    assert_eq!(requests[2], Request::Stop(run.id));
    assert_eq!(
        host.global_repr("seen").unwrap(),
        format!("[{}, 10]", run.id)
    );

    let err = host
        .call_periodic(periodic_id(&host, "bad_key"))
        .unwrap_err();
    assert!(err.to_string().contains("Invalid key"), "{err}");
}

#[test]
fn top_level_code_over_the_limit_fails_the_load() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let app = Arc::new(RecordingApp::default());
    let limited = ScriptServices {
        top_level_limit: Duration::from_millis(300),
        ..services(&app, Arc::new(gremlin_core::clock::SystemClock))
    };
    let err = ScriptHost::load_services(&fixture("slow_top_level.py"), &[], limited)
        .err()
        .expect("the load must fail");
    assert_eq!(
        err.to_string(),
        "Script: Its top-level code didn't finish within 0.3 s. It may loop or wait."
    );
    // The program is not frozen: another script loads while the first one still runs, and
    // what the first registers when it ends is not in this one.
    let other = ScriptHost::load_services(
        &fixture("keys_periodic_modes.py"),
        &[],
        ScriptServices {
            key_layout: Arc::new(ALayout),
            ..ScriptServices::default()
        },
    )
    .unwrap();
    assert_eq!(other.periodic_callbacks().len(), 2);
    // With enough time the same script loads, callback and all.
    let patient = ScriptServices {
        top_level_limit: Duration::from_secs(20),
        ..services(&app, Arc::new(gremlin_core::clock::SystemClock))
    };
    let host = ScriptHost::load_services(&fixture("slow_top_level.py"), &[], patient).unwrap();
    assert_eq!(host.periodic_callbacks().len(), 1);
    assert_eq!(host.periodic_callbacks()[0].name, "late");
}

#[test]
fn saved_values_reach_the_variables_and_the_bindings() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let host = ScriptHost::load(&fixture("saved_values.py"), &[]).unwrap();
    assert_eq!(host.callbacks()[0].input_id, 1);
    assert_eq!(host.callbacks()[0].device_guid, None);

    let guid = "00000000-0000-0000-0000-0000000000aa";
    let values = HashMap::from([
        ("Flag".to_string(), ScriptValue::Bool(true)),
        // A float variable takes an int too, and clamps.
        ("Gain".to_string(), ScriptValue::Int(5)),
        ("Count".to_string(), ScriptValue::Int(7)),
        ("Label".to_string(), ScriptValue::Text("saved".into())),
        ("Choice".to_string(), ScriptValue::Selection(1)),
        ("Mode".to_string(), ScriptValue::Mode("Combat".into())),
        (
            "Button".to_string(),
            ScriptValue::Physical {
                device_guid: guid.into(),
                input_type: "JoystickAxis".into(),
                input_id: 4,
            },
        ),
        (
            "Target".to_string(),
            ScriptValue::VJoy {
                vjoy_id: 2,
                input_type: "JoystickButton".into(),
                input_id: 9,
            },
        ),
        (
            "Logical".to_string(),
            ScriptValue::Logical {
                uid: "u-1".into(),
                input_type: "JoystickAxis".into(),
                input_id: 2,
            },
        ),
        // A variable the script no longer has is skipped.
        ("Gone".to_string(), ScriptValue::Bool(true)),
    ]);
    host.apply_values(&values).unwrap();
    host.call_periodic(0).unwrap();
    let button = format!("'button': ('{guid}', 'JoystickAxis', 4)");
    assert_eq!(
        host.global_repr("seen").unwrap(),
        format!(
            "[{{'flag': True, 'gain': 2.0, 'count': 7, 'label': 'saved', 'choice': 'b', 'mode': 'Combat', {button}, 'target': (2, 'JoystickButton', 9), 'logical': 'u-1'}}]"
        )
    );
    assert_eq!(
        host.callbacks(),
        vec![CallbackInfo {
            variable: "Button".into(),
            kind: InputKind::Physical,
            input_type: "JoystickAxis".into(),
            input_id: 4,
            mode: "Combat".into(),
            device_guid: Some(guid.into()),
            uid: None,
        }]
    );

    // Wrong type for the variable: an error with Python's text.
    let wrong = HashMap::from([("Flag".to_string(), ScriptValue::Text("x".into()))]);
    let err = host.apply_values(&wrong).unwrap_err();
    assert_eq!(
        err.to_string(),
        "Script: Type mismatch, profile contains 'string' while script expects 'bool'"
    );
}

/// A keyboard with the A key on scan code 0x1E and nothing else.
struct ALayout;

impl gremlin_core::keys::KeyLayout for ALayout {
    fn scan_to_virtual(&self, value: u32) -> u32 {
        if value == 0x1E {
            0x41
        } else {
            0xFF
        }
    }
    fn virtual_to_scan(&self, virtual_code: u32) -> u32 {
        if virtual_code == 0x41 {
            0x1E
        } else {
            0
        }
    }
    fn vk_key_scan(&self, character: char) -> i16 {
        if character == 'a' {
            0x41
        } else {
            -1
        }
    }
    fn to_unicode(&self, virtual_code: u32) -> Option<String> {
        (virtual_code == 0x41).then(|| "a".to_string())
    }
}

#[test]
fn key_from_code_and_name_use_the_core_tables_and_the_services_layout() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let services = ScriptServices {
        key_layout: Arc::new(ALayout),
        ..ScriptServices::default()
    };
    // The script asserts every result itself; a wrong one fails the load.
    ScriptHost::load_services(&fixture("key_lookup.py"), &[], services).unwrap();
}

#[test]
fn a_callback_registered_twice_follows_pythons_registry() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let services = ScriptServices {
        key_layout: Arc::new(ALayout),
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&fixture("registered_twice.py"), &[], services).unwrap();
    // `CallbackRegistry.add` gives each entry its own name (`user_script.py:117-127`): an
    // input or key callback registered twice is kept twice.
    assert_eq!(host.callbacks().len(), 2);
    assert_eq!(host.key_callbacks().len(), 2);
    // `PeriodicRegistry.add` keys on (script, name) (`user_script.py:195-205`): the later
    // function replaces the earlier one and the entry keeps its place.
    let periodics: Vec<(String, f64)> = host
        .periodic_callbacks()
        .into_iter()
        .map(|p| (p.name, p.interval))
        .collect();
    assert_eq!(
        periodics,
        vec![
            ("tick".to_string(), 3.0),
            ("other".to_string(), 2.0),
            ("stacked".to_string(), 0.5),
        ]
    );
    host.call_periodic(0).unwrap();
    host.call_periodic(2).unwrap();
    assert_eq!(host.global_repr("log").unwrap(), "['second', 'stacked']");
}

#[test]
fn keyboard_keys_are_resolved_when_the_decorator_is_applied() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let services = ScriptServices {
        key_layout: Arc::new(ALayout),
        ..ScriptServices::default()
    };
    let host = ScriptHost::load_services(&fixture("key_names.py"), &[], services).unwrap();
    assert_eq!(
        host.key_callbacks(),
        vec![
            KeyCallbackInfo {
                key: "F1".into(),
                mode: "Default".into(),
                scan_code: Some(0x3B),
                is_extended: false,
            },
            KeyCallbackInfo {
                key: "A".into(),
                mode: "Combat".into(),
                scan_code: Some(0x1E),
                is_extended: false,
            },
        ]
    );
    // A name the tables and the layout don't know fails the load with Python's message.
    let err = ScriptHost::load(&fixture("unknown_key.py"), &[])
        .err()
        .expect("an unknown key must fail the load");
    assert!(
        err.to_string()
            .contains("Invalid key name specified: no such key."),
        "{err}"
    );
}

#[test]
fn two_hosts_loading_at_once_read_their_own_saved_values() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let load = |count: i64| ScriptServices {
        saved_values: HashMap::from([("Count".to_string(), ScriptValue::Int(count))]),
        ..ScriptServices::default()
    };
    // Each script pauses 0.4 s before it builds its variable, so both are loading then.
    let (a, b) = thread::scope(|scope| {
        let a = scope.spawn(|| {
            ScriptHost::load_services(&fixture("late_variable.py"), &[], load(11)).unwrap()
        });
        let b = scope.spawn(|| {
            ScriptHost::load_services(&fixture("late_variable.py"), &[], load(22)).unwrap()
        });
        (a.join().unwrap(), b.join().unwrap())
    });
    assert_eq!(a.global_repr("seen").unwrap(), "11");
    assert_eq!(b.global_repr("seen").unwrap(), "22");
}

#[test]
fn a_thread_the_script_starts_reaches_the_running_hosts_services() {
    let _turn = TURN.lock().unwrap_or_else(|e| e.into_inner());
    let host = ScriptHost::load(&fixture("own_thread.py"), &[]).unwrap();
    // No Run is on: the thread has no host, and says so.
    host.call_periodic(0).unwrap();
    assert_eq!(
        host.global_repr("result").unwrap(),
        "['no script host is running']"
    );
    // While a Run is on, Python's globals reach that thread; so does the running host.
    host.set_running();
    host.call_periodic(0).unwrap();
    ScriptHost::clear_running();
    assert_eq!(
        host.global_repr("result").unwrap(),
        "['no script host is running', True]"
    );
}
