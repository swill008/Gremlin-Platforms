// SPDX-License-Identifier: GPL-3.0-only

//! Test mode's seed files, the rule checks, listeners, hooks and keys, host services and the input monitor.

use super::*;
use crate::test_mode::calls::raw_value;

// D-CTL-API-ADDITIONS 5: the seeded module claims the fake stick's own inputs and is bound to
// its id, so the Test Stick has a module in test mode.
#[test]
fn the_test_stick_gets_a_module_at_test_mode_start() {
    let dir = std::env::temp_dir().join(format!("gremlin-seed-stick-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    seed_test_stick_module(&dir).unwrap();
    let modules = gremlin_core::modules::read_modules(&dir.join("modules"));
    let stick = modules
        .iter()
        .find(|m| m.name == "Test Stick")
        .expect("the Test Stick's module");
    assert!(!stick.is_output());
    let claim = &stick.claim;
    assert!(claim.allows(Kind::Axis, 6));
    assert!(claim.allows(Kind::Button, 64));
    assert!(!claim.allows(Kind::Axis, 4), "the stick has no axis 4");
    // A second start keeps what is there.
    let path = dir.join("modules/Test Stick/module.json");
    fs::write(&path, "{}").unwrap();
    seed_test_stick_module(&dir).unwrap();
    assert_eq!(fs::read_to_string(&path).unwrap(), "{}");
    let _ = fs::remove_dir_all(&dir);
}

// 03 S130, 10 S64 (decision 6a): one folder per device. A Test Stick renamed in the Device
// Library ("Ace Stick": folder renamed, device.json's name the alias, same id) keeps that
// folder at the next start; the seed finds it by id and makes no second "Test Stick".
#[test]
fn a_renamed_test_stick_keeps_its_one_folder_at_the_next_start() {
    let dir = std::env::temp_dir().join(format!("gremlin-seed-ace-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    seed_test_stick_module(&dir).unwrap();
    let modules = dir.join("modules");
    let ace = modules.join("Ace Stick");
    fs::rename(modules.join("Test Stick"), &ace).unwrap();
    let id = gremlin_core::modules::stored_guid_key(&guid_text(&stick_guid()));
    let device = json!({"format": 1, "id": id, "name": "Ace Stick"});
    fs::write(ace.join("device.json"), device.to_string()).unwrap();
    let module_before = fs::read_to_string(ace.join("module.json")).unwrap();

    seed_test_stick_module(&dir).unwrap();

    let mut names: Vec<String> = fs::read_dir(&modules)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    assert_eq!(names, vec!["Ace Stick".to_owned()], "no second folder");
    assert_eq!(
        fs::read_to_string(ace.join("module.json")).unwrap(),
        module_before
    );
    assert_eq!(
        fs::read_to_string(ace.join("device.json")).unwrap(),
        device.to_string(),
        "the renamed folder keeps its own name"
    );
    // Its folder without a module file (only pictures kept) gets the module there.
    fs::remove_file(ace.join("module.json")).unwrap();
    seed_test_stick_module(&dir).unwrap();
    assert!(ace.join("module.json").is_file());
    assert!(!modules.join("Test Stick").exists());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_switch_is_the_flag_or_the_variable() {
    assert!(requested(&["--test-api".into()], None));
    assert!(requested(&[], Some("1")));
    assert!(!requested(&[], Some("0")));
    assert!(!requested(&[], None));
}

#[test]
fn the_logical_device_file_loads_by_pythons_rules_and_a_damaged_one_loads_nothing() {
    let dir = std::env::temp_dir().join(format!("gremlin-app-ld-load-{}", std::process::id()));
    let file = LOGICAL_DEVICE_FILE
        .iter()
        .fold(dir.clone(), |p, part| p.join(part));
    fs::create_dir_all(file.parent().expect("folder")).expect("folder");
    fs::write(
        &file,
        r#"{"logical-device": {"controls": [
                {"type": "button", "id": 3, "label": "Fire"},
                {"type": "button", "id": 3, "label": "Fire"},
                {"type": "button", "id": "1_0"},
                {"type": "button", "id": 3}]}}"#,
    )
    .expect("write");
    let ld = read_logical_device(&dir);
    let kept: Vec<(InputType, u32)> = ld.controls().iter().map(|c| (c.input_type, c.id)).collect();
    assert_eq!(
        kept,
        vec![
            (InputType::JoystickButton, 3),
            (InputType::JoystickButton, 10),
            (InputType::JoystickButton, 1)
        ]
    );
    fs::write(&file, "{ not json").expect("write");
    assert!(read_logical_device(&dir).controls().is_empty());
    fs::write(&file, [0xff_u8, 0xfe, 0x00]).expect("write");
    assert!(read_logical_device(&dir).controls().is_empty());
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_stick_guid_reads_as_the_harness_writes_it() {
    assert_eq!(
        guid_text(&stick_guid()),
        "7e570001-0001-7e57-7e57-000000000001"
    );
}

#[test]
fn axis_values_without_a_curve_use_the_default() {
    let modules = InputModules::new();
    let data = |value| JoystickInputData {
        device_guid: stick_guid(),
        input_type: INPUT_AXIS,
        input_index: 1,
        value,
    };
    let axis = |value| to_event(&data(value), &modules).map(|e| e.value);
    assert_eq!(axis(0), Some(InputValue::Axis(0.0)));
    assert_eq!(axis(32767), Some(InputValue::Axis(1.0)));
    assert_eq!(axis(-32768), Some(InputValue::Axis(-1.0)));
    assert!((default_calibration(16384) - 0.5).abs() < 1e-4);
}

#[test]
fn send_input_values_are_checked() {
    assert_eq!(
        raw_value("button", &json!(true)).unwrap(),
        (INPUT_BUTTON, 1)
    );
    assert!(raw_value("button", &json!(0.5)).is_err());
    assert_eq!(raw_value("hat", &json!([0, 1])).unwrap(), (INPUT_HAT, 0));
    assert!(raw_value("hat", &json!([2, 0])).is_err());
    assert_eq!(raw_value("axis", &json!(1)).unwrap(), (INPUT_AXIS, 32767));
    assert!(raw_value("axis", &json!("x")).is_err());
}

pub(super) fn key(scan_code: u32) -> Key {
    Key {
        scan_code,
        extended: false,
        virtual_code: 0,
    }
}

/// TEST-RULES: the engine world's end-of-test checks see a Run still on (what a Run
/// leaves behind) and a damaged module file, and stay quiet on a good world.
#[test]
fn the_rule_checks_see_a_run_left_on_and_a_damaged_module_file() {
    let codes = |found: &[String]| -> Vec<String> {
        found
            .iter()
            .map(|p| gremlin_core::rules::code_of(p).to_owned())
            .collect()
    };
    let (engine, dir) = behaviour_engine("rules", KEY_LOOPBACK);
    assert_eq!(engine.rules_problems(), Vec::<String>::new());
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let found = codes(&engine.rules_run_problems());
    for code in ["RUN-OPEN", "RUN-ACTIVE", "RUN-VJOY-HELD"] {
        assert!(found.contains(&code.to_owned()), "{code} in {found:?}");
    }
    // The check stops the Run, then finds nothing left.
    assert_eq!(engine.rules_problems(), Vec::<String>::new());
    fs::write(
        dir.join("modules").join("Test Stick").join("module.json"),
        "{bad",
    )
    .unwrap();
    assert_eq!(
        engine.rules_problems(),
        ["MODULES-DAMAGED: Test Stick/module.json can't be read"]
    );
    engine.rules_off();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// TEST-RULES: a test that leaves its world damaged fails when the world ends.
#[test]
#[should_panic(expected = "MODULES-NO-ID")]
fn an_engine_world_left_damaged_fails_at_its_end() {
    let (engine, dir) = behaviour_engine("rules-fail", KEY_LOOPBACK);
    let _ = fs::remove_file(dir.join("modules").join("Test Stick").join("device.json"));
    // Removed after the test (the panic skips the line below, the folder is a temp one).
    let _clean = RemoveDir(dir);
    engine.shutdown();
}

struct RemoveDir(PathBuf);

impl Drop for RemoveDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// RUST-APP-SETTLED (13 S33, `test_api._send_input`): `settled` is `handled` and no
/// macro still playing; an input answered while a macro step is mid-play is handled
/// but not settled, and settled again once that step ends.
#[test]
fn send_input_is_not_settled_while_a_macro_is_playing() {
    let (engine, dir) = behaviour_engine("settled", KEY_LOOPBACK);
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let args = |value: bool| {
        let mut map = Map::new();
        map.insert("device".into(), json!("Test Stick"));
        map.insert("kind".into(), json!("button"));
        map.insert("id".into(), json!(3));
        map.insert("value".into(), json!(value));
        map
    };
    let answer = engine.send_input(&args(true)).unwrap();
    assert_eq!(answer["handled"], json!(true));
    assert_eq!(answer["settled"], json!(true), "nothing was playing");
    let playing = gremlin_actions::macro_action::Playing::enter();
    let answer = engine.send_input(&args(false)).unwrap();
    assert_eq!(answer["handled"], json!(true));
    assert_eq!(answer["settled"], json!(false), "a macro was still playing");
    drop(playing);
    let answer = engine.send_input(&args(true)).unwrap();
    assert_eq!(answer["settled"], json!(true));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// 46: an OSC input's press reaches the listeners of OSC's inputs (Home's OSC card, so its
/// "last:" line moves) and not the module feed's screens. Fails on old code: OSC's events
/// went to the input thread alone (and, as first fixed, to every module feed screen).
#[test]
fn an_osc_press_in_a_run_reaches_the_module_feed() {
    let (engine, dir) = behaviour_engine("osc-feed", KEY_LOOPBACK);
    let heard: Arc<Mutex<Vec<(String, InputType)>>> = Arc::default();
    let sink = Arc::clone(&heard);
    engine.follow_osc_events(Arc::new(move |event: &Event| {
        lock(&sink).push((event.device_guid.clone(), event.event_type));
    }));
    // The module feed's screens (Device Bindings rows, Xbox, curves, Sensitivity) never hear it.
    let feed: Arc<Mutex<usize>> = Arc::default();
    let counted = Arc::clone(&feed);
    engine.follow_module_events(Arc::new(move |_: &Event| *lock(&counted) += 1));
    engine.osc_host().set_rows_source(Arc::new(|| {
        Some(json!({"inputs": [{"uid": "o1", "type": "button", "label": "/o1"}]}))
    }));
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert!(engine.osc_host().play("o1", "button", 1.0));
    {
        let heard = lock(&heard);
        assert_eq!(heard.len(), 1, "{heard:?}");
        assert_eq!(
            gremlin_core::event::normalize_guid(&heard[0].0),
            gremlin_core::event::normalize_guid(UUID_OSC)
        );
        assert_eq!(heard[0].1, InputType::JoystickButton);
    }
    assert_eq!(
        *lock(&feed),
        0,
        "the module feed is for the driver's events"
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// LISTEN-TRAY: a stick button sent through the control API's path ends a listener's
/// listening, a key reaches it, and the program's own vJoy is one of its outputs.
#[test]
fn a_listener_hears_what_send_input_and_the_key_hook_deliver() {
    use crate::listener_host::{HighlightHolds, ProgramSource};
    use gremlin_ui::input_listener::relay::InputListener;
    let (engine, dir) = behaviour_engine("listen", KEY_LOOPBACK);
    let source = ProgramSource::new(
        engine.program_bus(),
        Arc::new(HighlightHolds::new(Arc::clone(&engine.time))),
        Arc::clone(&engine) as Arc<dyn crate::listener_host::Program>,
    );
    let heard: Arc<Mutex<Vec<Vec<gremlin_ui::input_listener::Heard>>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let listener = InputListener::new(
        Arc::new(source),
        Arc::clone(&engine.time),
        Arc::new(move |inputs| lock(&sink).push(inputs)),
    );
    listener
        .set_event_types(&["button".to_owned(), "key".to_owned()])
        .unwrap();
    listener.set_enabled(true);
    let mut map = Map::new();
    map.insert("device".into(), json!("Test Stick"));
    map.insert("kind".into(), json!("button"));
    map.insert("id".into(), json!(3));
    map.insert("value".into(), json!(true));
    engine.send_input(&map).unwrap();
    let first = lock(&heard).clone();
    assert_eq!(first.len(), 1, "{first:?}");
    assert_eq!(first[0][0].event_type, "button");
    assert_eq!(first[0][0].identifier, vec![3]);
    // Listening ended (the page switches it off and on to listen again), then a key.
    listener.set_enabled(false);
    listener.set_enabled(true);
    engine.key_heard(&KeyEvent {
        scan_code: 30,
        is_extended: false,
        is_pressed: true,
        is_injected: false,
        is_own: false,
    });
    let both = lock(&heard).clone();
    assert_eq!(both.len(), 2);
    assert_eq!(both[1][0].event_type, "key");
    assert_eq!(both[1][0].identifier, vec![30, 0]);
    assert!(engine.is_output_device(&guid_text(&gremlin_drivers::fakes::vjoy_guid(1))));
    assert!(!engine.is_output_device(&guid_text(&gremlin_drivers::fakes::stick_guid())));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// HOOKS: the input listener (Record Inputs, Search's Listen) and the Macro recorder's
/// connections hear the joystick and the keyboard through the engine's one bus, and the
/// joystick event is emitted BEFORE the input module's gate (as the driver callback did in
/// Python): a button no module forwards still reaches them.
#[test]
fn listeners_and_the_recorder_hear_through_one_bus_before_the_module_gate() {
    use crate::listener_host::{HighlightHolds, ProgramSource};
    use crate::program_bus::Kind;
    use gremlin_ui::input_listener::relay::InputListener;
    let (engine, dir) = behaviour_engine("one-bus", KEY_LOOPBACK);
    let bus = engine.program_bus();
    let source = ProgramSource::new(
        Arc::clone(&bus),
        Arc::new(HighlightHolds::new(Arc::clone(&engine.time))),
        Arc::clone(&engine) as Arc<dyn crate::listener_host::Program>,
    );
    let listened: Arc<Mutex<Vec<Vec<gremlin_ui::input_listener::Heard>>>> = Arc::default();
    let sink = Arc::clone(&listened);
    let listener = InputListener::new(
        Arc::new(source),
        Arc::clone(&engine.time),
        Arc::new(move |inputs| lock(&sink).push(inputs)),
    );
    listener
        .set_event_types(&["button".to_owned(), "key".to_owned()])
        .unwrap();
    listener.set_enabled(true);
    // The recorder's two connections (`AppMacroWorld::listener`).
    let recorded: Arc<Mutex<Vec<String>>> = Arc::default();
    let tap = |name: &'static str| -> crate::program_bus::EventSink {
        let recorded = Arc::clone(&recorded);
        Arc::new(move |event| lock(&recorded).push(format!("{name} {}", event.identifier)))
    };
    let _joystick = bus.connect_kind(Kind::Joystick, tap("joystick"));
    let _keyboard = bus.connect_kind(Kind::Keyboard, tap("keyboard"));
    // Button 250 is outside anything the Test Stick's module claims: the gate drops it.
    assert!(!engine.modules.forward_joystick(
        &gremlin_core::event::normalize_guid(&guid_text(&gremlin_drivers::fakes::stick_guid())),
        InputType::JoystickButton,
        &InputId::Index(250)
    ));
    let mut gated = Map::new();
    gated.insert("device".into(), json!("Test Stick"));
    gated.insert("kind".into(), json!("button"));
    gated.insert("id".into(), json!(250));
    gated.insert("value".into(), json!(true));
    engine.send_input(&gated).unwrap();
    engine.key_heard(&KeyEvent {
        scan_code: 30,
        is_extended: false,
        is_pressed: true,
        is_injected: false,
        is_own: false,
    });
    assert_eq!(
        *lock(&recorded),
        ["joystick 250".to_owned(), "keyboard (30, False)".to_owned()]
    );
    let heard = lock(&listened).clone();
    assert_eq!(
        heard.len(),
        1,
        "the listener hears the first input: {heard:?}"
    );
    assert_eq!(heard[0][0].event_type, "button");
    assert_eq!(heard[0][0].identifier, vec![250]);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// A Logical Device loop raises the "Logical Device Loop" notice once per Run, however
/// often the loop repeats, and again after a Stop and a new Run.
#[test]
fn a_logical_device_loop_raises_its_notice_once_per_run() {
    const LOGICAL_ROOT: &str = "df3f0bc6-58f0-5d76-bd01-c995c2e7dc6d";
    let profile =
        include_str!("../../../../../../test/behaviour/profiles/amore_map_to_logical_device.xml");
    // The Logical Device's button 1 sends to its own button 1 again.
    let at = profile
        .find(&format!("<action id=\"{LOGICAL_ROOT}\""))
        .unwrap();
    let old = "<action-id>ead41f50-8f44-58d0-b090-489bd0bade19</action-id>";
    let from = at + profile[at..].find(old).unwrap();
    let new = "<action-id>929a1b35-bde1-5a55-8486-4e86d7ef75ab</action-id>";
    let looped = format!("{}{new}{}", &profile[..from], &profile[from + old.len()..]);
    let (engine, dir) = behaviour_engine("ldloop", &looped);
    let stick = stick_guid();
    for run in 1..=2 {
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        for pressed in [1, 0, 1] {
            assert!(engine.deliver(stick, INPUT_BUTTON, 1, pressed));
        }
        assert!(
            eventually(&engine, || engine.told.shown().len() >= run),
            "run {run}: the notice was raised"
        );
        let shown = engine.told.shown();
        assert_eq!(shown.len(), run, "once per Run: {shown:?}");
        assert_eq!(shown[run - 1].0, "Logical Device Loop");
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    }
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// RUST-KBHOOK-DRAIN, end to end: stick button 1 sends key 37 through the key sender,
/// the fake hook queues it, the input thread drains it, and the key 37 binding sets
/// vJoy button 2 (`test_own_keys_and_stop_rest.py`).
#[test]
fn keys_the_program_sends_come_back_as_keyboard_input() {
    let (engine, dir) = behaviour_engine("loopback", KEY_LOOPBACK);
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let stick = stick_guid();
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
    let buttons = |engine: &Engine| engine.vjoy_out.read()["1"]["buttons"].clone();
    assert_eq!(buttons(&engine), json!([2]), "the key came back as input");
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
    assert_eq!(buttons(&engine), json!([]));
    assert_eq!(
        engine.sent.keys().as_array().map(Vec::len),
        Some(2),
        "the press and the release were sent"
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// LOG (06 S190): a Run's trace lines: "Profile started (mode X)", a restart says
/// "restarted" and writes no "Profile stopped" for the Run it ends, a mode change says
/// "Mode changed to X", and the Stop writes "Profile stopped". Old code wrote none.
#[test]
fn a_run_writes_its_start_restart_mode_and_stop_trace_lines() {
    let (engine, dir) = behaviour_engine("runlog", KEY_LOOPBACK);
    let tracer =
        gremlin_core::trace::Tracer::new(Arc::new(engine.test_fakes().clock.clone()), None);
    engine.use_tracer(&tracer);
    tracer.set_enabled(true);
    let events = |tracer: &gremlin_core::trace::Tracer| -> Vec<String> {
        tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == gremlin_core::trace::EVENT)
            .map(|l| l.detail)
            // Turning tracing on writes its own header lines; keep the Run's.
            .filter(|d| d.starts_with("Profile "))
            .collect()
    };
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let mode = engine.run_mode();
    assert_eq!(
        events(&tracer),
        vec![format!("Profile started (mode {mode})")]
    );
    // The window's Run pressed again: the Run going ends first, then starts again.
    engine.run_snapshot(KEY_LOOPBACK.to_owned(), None, mode.clone());
    assert!(engine.wait_input(RUN_WAIT));
    assert_eq!(
        events(&tracer),
        vec![
            format!("Profile started (mode {mode})"),
            format!("Profile restarted (mode {mode})")
        ]
    );
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    assert_eq!(
        events(&tracer).last().map(String::as_str),
        Some("Profile stopped")
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// An unfinished action (a Map to Keyboard with no keys chosen) is left out of the Run
/// as Python does (05 Q3, `base_classes.is_unfinished`); the finished action beside it
/// still runs.
#[test]
fn an_unfinished_action_is_left_out_of_the_run() {
    // A checkout may give the profile file Windows line endings; the search below
    // spans a line break.
    let loopback = KEY_LOOPBACK.replace("\r\n", "\n");
    let start = loopback
        .find(
            "<input>
                <property type=\"int\">",
        )
        .unwrap();
    let end = start + loopback[start..].find("</input>").unwrap() + "</input>".len();
    let mut profile = format!("{}{}", &loopback[..start], &loopback[end..]);
    let kb = "<action-id>5bc484b8-5afd-499d-98fb-d655bf1453d7</action-id>";
    profile = profile.replacen(
        kb,
        &format!("{kb}<action-id>f9becf57-1f9a-4076-bee9-56dcf159c045</action-id>"),
        1,
    );
    let (engine, dir) = behaviour_engine("unfinished", &profile);
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
    assert_eq!(
        engine.vjoy_out.read()["1"]["buttons"],
        json!([2]),
        "the finished action ran"
    );
    assert_eq!(
        engine.sent.keys().as_array().map(Vec::len),
        Some(0),
        "the unfinished Map to Keyboard sent nothing"
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// RUST-KBHOOK-DRAIN: the program's own keys (marked in the hook) are not input while a
/// Run is on, and are handed on, marked synthetic, when none is.
#[test]
fn own_keys_in_the_hook_queue_are_skipped_in_a_run() {
    let (engine, dir) = behaviour_engine("own", KEY_LOOPBACK);
    let own = KeyEvent {
        scan_code: 37,
        is_extended: false,
        is_pressed: true,
        is_injected: true,
        is_own: true,
    };
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert!(engine.hook_queue.push(own));
    engine.on_input(Engine::drain_hooks, INPUT_WAIT).unwrap();
    assert!(!engine.table.key_pressed(37, false), "skipped in a Run");
    assert!(lock(&engine.key_times).is_empty());
    assert!(engine.vjoy_out.read()["1"]["buttons"] == json!([]));
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    // No Run: the key is heard (and would be marked synthetic).
    assert!(engine.hook_queue.push(own));
    engine.on_input(Engine::drain_hooks, INPUT_WAIT).unwrap();
    assert!(engine.table.key_pressed(37, false));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// The engine over a `FakeHooks` port (never a real hook), and the fake to drive it.
fn hooked_engine(tag: &str, no_hooks: bool) -> (Arc<Engine>, crate::hook_host::FakeHooks, PathBuf) {
    let dir = std::env::temp_dir().join(format!("gremlin-app-hooked-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let fake = crate::hook_host::FakeHooks::default();
    let engine = Engine::with_hook_port(&dir, Box::new(fake.clone()), no_hooks).unwrap();
    (engine, fake, dir)
}

/// Polls (real time, at most 5 s) until `check` holds.
fn wait_for(check: impl Fn() -> bool) -> bool {
    let tick = Signal::new();
    for _ in 0..1000 {
        if check() {
            return true;
        }
        tick.wait_timeout(Duration::from_millis(5));
    }
    check()
}

pub(super) fn hook_key(scan_code: u32, is_pressed: bool) -> KeyEvent {
    KeyEvent {
        scan_code,
        is_extended: false,
        is_pressed,
        is_injected: false,
        is_own: false,
    }
}

/// HOOK-E: a key the keyboard hook queues wakes the input thread, which drains it into
/// `key_heard` and so onto the program bus (the callback sets the wake, no pump thread).
#[test]
fn a_hook_key_wakes_the_input_thread_and_reaches_the_bus() {
    use crate::program_bus::Kind;
    let (engine, fake, dir) = hooked_engine("key", false);
    engine.start_listener();
    let heard: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let _guard = engine.program_bus().connect_kind(
        Kind::Keyboard,
        Arc::new(move |event| lock(&sink).push(format!("{}", event.identifier))),
    );
    assert!(fake.press_key(hook_key(30, true)));
    assert!(wait_for(|| lock(&heard).len() == 1));
    assert!(engine.table.key_pressed(30, false));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// HOOK-E: a mouse event the mouse hook queues reaches the bus's mouse stream (device
/// `UUID_KEYBOARD`, the button as the id); one with no known button is dropped.
#[test]
fn a_hook_mouse_event_reaches_the_bus() {
    use crate::program_bus::Kind;
    use gremlin_core::output::MouseButton;
    use gremlin_os_win::event_hook::MouseEvent;
    let (engine, fake, dir) = hooked_engine("mouse", false);
    let heard: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink = Arc::clone(&heard);
    let _guard = engine.program_bus().connect_kind(
        Kind::Mouse,
        Arc::new(move |event| lock(&sink).push(event.clone())),
    );
    engine.hook_host().mouse_acquire();
    assert!(fake.click(MouseEvent {
        button: None,
        is_pressed: true
    }));
    assert!(fake.click(MouseEvent {
        button: Some(MouseButton::Right),
        is_pressed: true
    }));
    assert!(wait_for(|| !lock(&heard).is_empty()));
    let got = lock(&heard).clone();
    assert_eq!(got.len(), 1, "the unknown button was dropped: {got:?}");
    assert_eq!(got[0].event_type, InputType::Mouse);
    assert_eq!(got[0].device_guid, UUID_KEYBOARD);
    assert_eq!(got[0].identifier, InputId::Index(2));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// HOOK-E: `no_hooks` starts nothing: no keyboard hook at the listener step, no mouse hook
/// for a Listen.
#[test]
fn no_hooks_starts_nothing() {
    let (engine, fake, dir) = hooked_engine("off", true);
    engine.start_listener();
    engine.hook_host().mouse_acquire();
    assert!(fake.calls().is_empty(), "{:?}", fake.calls());
    assert!(!fake.press_key(hook_key(30, true)));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// HOOK-E: the keyboard hook starts once at the listener step and stops at S3 (and the
/// engine's shutdown after it stops nothing twice).
#[test]
fn the_keyboard_hook_starts_once_and_stops_at_the_listener_step() {
    let (engine, fake, dir) = hooked_engine("once", false);
    assert!(fake.calls().is_empty(), "nothing starts at build");
    engine.start_listener();
    engine.start_listener();
    assert_eq!(fake.calls(), ["start_keys"]);
    engine.close_listener();
    engine.shutdown();
    assert_eq!(fake.calls(), ["start_keys", "stop_keys"]);
    let _ = fs::remove_dir_all(&dir);
}

/// HOOK-E: a slow input thread does not block the hook side: the callback's push and wake
/// return at once, only one drain job is queued however many keys come, and the hook's own
/// queue is bounded (the overflow is dropped, as Python's `put_nowait` did).
#[test]
fn a_slow_input_thread_does_not_block_the_hook_side() {
    use crate::program_bus::Kind;
    let (engine, fake, dir) = hooked_engine("slow", false);
    engine.start_listener();
    let count = Arc::new(AtomicUsize::new(0));
    let sink = Arc::clone(&count);
    let _guard = engine.program_bus().connect_kind(
        Kind::Keyboard,
        Arc::new(move |_| {
            sink.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let gate = Arc::new(Signal::new());
    let hold = Arc::clone(&gate);
    engine
        .input
        .call(move || {
            hold.wait_timeout(Duration::from_secs(10));
        })
        .unwrap();
    let capacity = gremlin_os_win::event_hook::QUEUE_CAPACITY;
    let accepted = (0..capacity + 500)
        .filter(|i| fake.press_key(hook_key(30, i % 2 == 0)))
        .count();
    // Every push and wake returned with the input thread held: the hook side never waited.
    assert_eq!(accepted, capacity, "the queue is bounded");
    gate.set();
    assert!(
        wait_for(|| count.load(Ordering::SeqCst) == capacity),
        "heard {}",
        count.load(Ordering::SeqCst)
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// Windows repeating a held key is not new input; a press after the gap is.
#[test]
fn a_press_after_the_repeat_gap_is_a_new_press() {
    let (engine, dir) = engine("gap");
    let mut keys = engine.keys.clone();
    gremlin_core::output::KeySender::send_key(&mut keys, key(31), true);
    engine.settle_keys();
    let first = lock(&engine.key_times).get(&(31, false)).copied();
    gremlin_core::output::KeySender::send_key(&mut keys, key(31), true);
    engine.settle_keys();
    assert_eq!(
        lock(&engine.key_times).get(&(31, false)).copied(),
        first,
        "a repeat inside the gap is dropped before it is noted"
    );
    engine
        .test_fakes()
        .clock
        .step(REPEAT_GAP + Duration::from_millis(1));
    gremlin_core::output::KeySender::send_key(&mut keys, key(31), true);
    engine.settle_keys();
    assert_ne!(lock(&engine.key_times).get(&(31, false)).copied(), first);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// RUST-SENDINPUT-WAIT: Stop waits for the key sender after releasing the held keys, so
/// the releases are sent when `run.stop` answers.
#[test]
fn stop_waits_for_the_key_sender_after_releasing_held_keys() {
    let (engine, dir) = behaviour_engine("stopwait", KEY_LOOPBACK);
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
    let held = engine.sent.keys().as_array().map(Vec::len);
    assert_eq!(held, Some(1), "key 37 is down");
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    assert_eq!(
        engine.keys.0.pending(),
        0,
        "nothing left in the sender queue"
    );
    let keys = engine.sent.keys();
    assert_eq!(
        keys.as_array().map(Vec::len),
        Some(2),
        "Stop released the key"
    );
    assert_eq!(keys[1]["pressed"], json!(false));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// RUST-HOST-TRAITS, end to end: Play Sound, Run Command and Text to Speech on three stick
/// buttons reach the recording host services; speech is recorded on the main thread; with
/// the Run stopped sound and speech are dropped (06 Q8).
#[test]
fn host_services_are_recorded_during_a_run_and_speech_goes_to_the_main_thread() {
    use gremlin_core::output::{
        HostCall, PlaybackMode, SoundRequest, SpeechQueueMode, SpeechRequest,
    };
    let stick = "7e570001-0001-7e57-7e57-000000000001";
    let prop = |kind: &str, name: &str, value: &str| {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    };
    let input = |id: u32, root: &str| {
        format!(
                "<input><device-id>{stick}</device-id><input-type>button</input-type>                 <mode>Default</mode><input-id>{id}</input-id><action-configuration>                 <root-action>{root}</root-action><behavior>button</behavior>                 </action-configuration></input>"
            )
    };
    let root = |id: &str, child: &str| {
        format!(
                "<action id=\"{id}\" type=\"root\"><actions><action-id>{child}</action-id>                 </actions>{}</action>",
                prop("string", "activation-mode", "disallowed")
            )
    };
    let dir = std::env::temp_dir().join(format!("gremlin-app-sound-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let sound = dir.join("beep.wav");
    fs::write(&sound, b"x").unwrap();
    let sound_path = sound.to_str().unwrap().replace('\\', "/");
    let xml = format!(
            "<profile version=\"16\"><inputs>{}{}{}</inputs><library>             <action id=\"s\" type=\"play-sound\">{}{}{}</action>{}             <action id=\"c\" type=\"run-command\">{}{}{}</action>{}             <action id=\"t\" type=\"text-to-speech\">{}{}{}{}{}{}</action>{}             </library><modes><mode>Default</mode></modes></profile>",
            input(1, "rs"),
            input(2, "rc"),
            input(3, "rt"),
            prop("string", "filename", &sound_path),
            prop("int", "volume", "35"),
            prop("string", "activation-mode", "press"),
            root("rs", "s"),
            prop("string", "executable", "tool.exe"),
            prop("string", "arguments", "a b"),
            prop("string", "activation-mode", "press"),
            root("rc", "c"),
            prop("string", "text", "hello"),
            prop("string", "queue-mode", "queue-back"),
            prop("float", "playback-rate", "0.25"),
            prop("float", "playback-volume", "0.5"),
            prop("float", "playback-pitch", "-0.5"),
            prop("string", "activation-mode", "press"),
            root("rt", "t"),
        );
    let (engine, dir) = behaviour_engine("host", &xml);
    let stick_id = stick_guid();
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    for button in 1..=3 {
        assert!(engine.deliver(stick_id, INPUT_BUTTON, button, 1));
        assert!(engine.deliver(stick_id, INPUT_BUTTON, button, 0));
    }
    let speech = |text: &str| {
        HostCall::Speech(
            SpeechRequest {
                text: text.into(),
                rate: 0.25,
                volume: 0.5,
                pitch: -0.5,
            },
            SpeechQueueMode::QueueBack,
        )
    };
    let before_main = engine.recorder.calls();
    assert_eq!(
        before_main,
        vec![
            HostCall::Sound(
                SoundRequest {
                    file: sound_path.clone(),
                    volume: 35
                },
                PlaybackMode::Sequential
            ),
            HostCall::Command("tool.exe".into(), vec!["a".into(), "b".into()]),
        ],
        "speech waits for the main thread"
    );
    assert_eq!(engine.main_thread().run_pending(), 1);
    assert_eq!(engine.recorder.calls()[2], speech("hello"));
    assert_eq!(
        lock(&engine.spoken_on).clone(),
        vec![std::thread::current().id()]
    );
    // Stopped: sound and speech are dropped; a command is still started.
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    let mut host = engine.host.clone();
    gremlin_core::output::SoundPlayer::play(
        &mut host,
        SoundRequest {
            file: sound_path,
            volume: 1,
        },
    )
    .unwrap();
    gremlin_core::output::SpeechService::speak(
        &mut host,
        SpeechRequest {
            text: "late".into(),
            rate: 0.0,
            volume: 1.0,
            pitch: 0.0,
        },
        SpeechQueueMode::QueueBack,
    );
    assert_eq!(engine.main_thread().run_pending(), 0);
    assert_eq!(engine.recorder.calls().len(), 3);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// `hardware.device_connected` asks the driver's device list: an unplugged stick reads
/// as gone.
#[test]
fn device_connected_follows_the_device_list() {
    let (engine, dir) = engine("connected");
    let stick = stick_guid();
    let inputs = engine.app_inputs();
    assert!(inputs.device_connected(&guid_text(&stick).to_uppercase()));
    assert!(
        !inputs.device_connected(UUID_KEYBOARD),
        "not a driver device"
    );
    let summary = engine
        .source
        .devices()
        .into_iter()
        .find(|d| d.device_guid == stick)
        .unwrap();
    engine.device_changed(summary, gremlin_drivers::events::DEVICE_DISCONNECTED);
    assert!(!inputs.device_connected(&guid_text(&stick)));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_pump_thread_hands_each_input_on_before_the_call_answers() {
    let (engine, dir) = engine("pump");
    let guid = gremlin_drivers::fakes::stick_guid();
    let name = guid_text(&guid);
    // Press, release, press ...: each call answers once the pump has the input in the
    // input state (the stick has no input module here, so none reaches the handler).
    for n in 0..5 {
        let pressed = n % 2 == 0;
        assert!(engine.deliver(guid, INPUT_BUTTON, 1, i32::from(pressed)));
        assert_eq!(
            engine.table.button_pressed(&name, &ControlId::Index(1)),
            pressed
        );
    }
    assert_eq!(engine.pump_done.load(Ordering::SeqCst), 5);
    let pump = lock(&engine.pump_thread).clone().unwrap();
    assert!(pump.is_alive());
    engine.shutdown();
    assert!(
        pump.wait(Duration::from_secs(2)),
        "the pump ends at shutdown"
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn the_idle_input_thread_does_not_sleep_on_the_test_clock() {
    let (engine, dir) = engine("idle");
    engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
    assert_eq!(
        engine.test_fakes().clock.sleeping(),
        0,
        "idle waits are real time"
    );
    // Other threads' waits still follow the test clock.
    let event = Signal::new();
    let clock = engine.test_fakes().clock.clone();
    let waiter = std::thread::spawn(move || clock.wait_timeout(&event, Duration::from_secs(60)));
    let pause = Signal::new();
    for _ in 0..400 {
        if engine.test_fakes().clock.sleeping() > 0 {
            break;
        }
        pause.wait_timeout(Duration::from_millis(5));
    }
    assert_eq!(engine.test_fakes().clock.sleeping(), 1);
    engine.test_fakes().clock.step(Duration::from_secs(61));
    assert!(!waiter.join().unwrap());
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// test/behaviour/test_health.py: the Health count in `state` is the open profile's
/// bindings whose output isn't found, worked out from the vJoy 1 output module's claim
/// cut to the fake driver (the behaviour suite's user folder).
#[test]
fn health_counts_the_bindings_whose_output_is_not_found() {
    const PROFILE: &str =
        include_str!("../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
    const MODULE: &str = include_str!(
        "../../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json"
    );
    const DEVICE: &str = include_str!(
        "../../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json"
    );
    let (engine, dir) = engine("health");
    let module = dir.join("modules").join("vJoy 1");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("module.json"), MODULE).unwrap();
    fs::write(module.join("device.json"), DEVICE).unwrap();
    let health = |engine: &Engine| engine.state()["health"].clone();
    assert_eq!(health(&engine), json!(0), "no profile open");
    let open = |name: &str, text: &str| {
        let path = dir.join(name);
        fs::write(&path, text).unwrap();
        engine.open_here(path.to_str().unwrap()).unwrap();
    };
    open("good.xml", PROFILE);
    assert_eq!(health(&engine), json!(0), "every output is there");
    // Button 1 -> vJoy 9 button 5: no such vJoy.
    let at = PROFILE.find("000000a71019\" type=\"map-to-vjoy\"").unwrap();
    let value = at + PROFILE[at..].find("<value>1</value>").unwrap();
    let mut other_vjoy = PROFILE.to_owned();
    other_vjoy.replace_range(value..value + "<value>1</value>".len(), "<value>9</value>");
    open("vjoy9.xml", &other_vjoy);
    assert_eq!(health(&engine), json!(1), "vJoy 9 is not there");
    // Button 1 -> vJoy 1 button 99: the fake driver has 64.
    let at = PROFILE.find("000000a71019\" type=\"map-to-vjoy\"").unwrap();
    let value = at + PROFILE[at..].find("<value>5</value>").unwrap();
    let mut high_button = PROFILE.to_owned();
    high_button.replace_range(value..value + "<value>5</value>".len(), "<value>99</value>");
    open("button99.xml", &high_button);
    assert_eq!(health(&engine), json!(1), "button 99 is not there");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// The Input Monitor (Live Log Reader): while it is on, each input the Run handles is
/// recorded with the actions its binding ran, Map to vJoy with where it sends
/// (`EventHandler.process_event` -> `input_monitor.record`).
#[test]
fn the_input_monitor_records_each_input_with_its_bindings_actions() {
    const PROFILE: &str =
        include_str!("../../../../../../test/behaviour/profiles/avjoy_map_to_vjoy.xml");
    const MODULE: &str = include_str!(
        "../../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/module.json"
    );
    const DEVICE: &str = include_str!(
        "../../../../../../test/behaviour/user/Gremlin Platforms/modules/vJoy 1/device.json"
    );
    const STICK_MODULE: &str = include_str!(
        "../../../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/module.json"
    );
    const STICK_DEVICE: &str = include_str!(
        "../../../../../../test/behaviour/user/Gremlin Platforms/modules/Test Stick/device.json"
    );
    let (engine, dir) = engine("monitor");
    for (folder, module_json, device_json) in [
        ("vJoy 1", MODULE, DEVICE),
        ("Test Stick", STICK_MODULE, STICK_DEVICE),
    ] {
        let module = dir.join("modules").join(folder);
        fs::create_dir_all(&module).unwrap();
        fs::write(module.join("module.json"), module_json).unwrap();
        fs::write(module.join("device.json"), device_json).unwrap();
    }
    let path = dir.join("p.xml");
    fs::write(&path, PROFILE).unwrap();
    engine.open_here(path.to_str().unwrap()).unwrap();
    engine.ctl_run_start().unwrap();
    let send = |pressed: bool| {
        let args: Map<String, Value> = serde_json::from_value(json!({
            "device": "Test Stick", "kind": "button", "id": 1, "value": pressed
        }))
        .unwrap();
        engine.send_input(&args).unwrap();
    };
    // Off: nothing is recorded.
    send(true);
    send(false);
    assert!(engine.input_monitor().entries().is_empty());
    engine.input_monitor().set_enabled(true);
    send(true);
    let entries = engine.input_monitor().entries();
    assert_eq!(entries.len(), 1, "{entries:?}");
    assert!(
        entries[0].1.contains("Map to vJoy (vJoy 1 B5"),
        "{:?}",
        entries[0].1
    );
    engine.ctl_run_stop().unwrap();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}
