// SPDX-License-Identifier: GPL-3.0-only

//! OSC in a run, action state, the macro delay option, OSC Feedback, the test clock, snapshots and the other control calls.

use super::runtime_and_pump::runtime_engine;
use super::*;
use crate::test_mode::calls::outputs_since;

// ---- OSC, action state and the macro delay (RUST-OSCMGR-HOST and friends) ----------

const OSC_GUID: &str = "a7c3e91b-4d2f-4e18-9b06-2f8c1d5a6e70";
const OSC_FILE: &str = r#"{"inputs": [
        {"uid": "fire", "type": "button", "label": "/fire", "trigger": false},
        {"uid": "level", "mode": "axis", "label": "/level"}
    ]}"#;

/// An action in the profile's library: the properties of a vJoy button mapping.
fn vjoy_button(id: &str, button: u32) -> String {
    format!(
            "<action id=\"{id}\" type=\"map-to-vjoy\"><property type=\"int\"><name>vjoy-device-id</name>\
             <value>1</value></property><property type=\"int\"><name>vjoy-input-id</name>\
             <value>{button}</value></property><property type=\"input_type\">\
             <name>vjoy-input-type</name><value>button</value></property><property type=\"bool\">\
             <name>button-inverted</name><value>False</value></property><property \
             type=\"activation-mode\"><name>activation-mode</name><value>both</value></property>\
             </action>"
        )
}

fn root_action(id: &str, child: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"root\"><actions><action-id>{child}</action-id></actions>\
             <property type=\"activation-mode\"><name>activation-mode</name>\
             <value>disallowed</value></property></action>"
    )
}

fn input_item(device: &str, kind: &str, id: u32, uid: Option<&str>, root: &str) -> String {
    let uid = uid.map_or_else(String::new, |u| format!("<osc-uid>{u}</osc-uid>"));
    format!(
        "<input><device-id>{device}</device-id><input-type>{kind}</input-type>\
             <mode>Default</mode><input-id>{id}</input-id>{uid}<action-configuration>\
             <root-action>{root}</root-action><behavior>{kind}</behavior>\
             </action-configuration></input>"
    )
}

/// 114 (06 Q10), the whole path with a vJoy driver that can't open the device: Map to
/// vJoy only logs it; a Condition that checks a vJoy output shows the error box and pauses
/// the Run, once for any number of events.
#[test]
fn a_failing_vjoy_driver_pauses_the_run_at_a_condition_and_not_at_map_to_vjoy() {
    let condition = "<action id=\"cond\" type=\"condition\"><property type=\"string\">\
             <name>logical-operator</name><value>all</value></property><condition>\
             <property type=\"string\"><name>condition-type</name><value>vjoy</value></property>\
             <comparator><property type=\"string\"><name>comparator-type</name>\
             <value>pressed</value></property><property type=\"bool\"><name>is-pressed</name>\
             <value>True</value></property></comparator><property type=\"int\">\
             <name>vjoy-id</name><value>1</value></property><property type=\"input_type\">\
             <name>input-type</name><value>button</value></property><property type=\"int\">\
             <name>input-id</name><value>1</value></property></condition><true-actions>\
             </true-actions><false-actions></false-actions><property type=\"activation-mode\">\
             <name>activation-mode</name><value>both</value></property></action>";
    let profile = format!(
        "<profile version=\"16\"><inputs>{}{}</inputs><settings><startup-mode>Default\
             </startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
             <library>{}{}{}{condition}</library><modes><mode>Default</mode></modes></profile>",
        input_item(
            "7e570001-0001-7e57-7e57-000000000001",
            "button",
            1,
            None,
            "r1"
        ),
        input_item(
            "7e570001-0001-7e57-7e57-000000000001",
            "button",
            2,
            None,
            "r2"
        ),
        vjoy_button("b1", 1),
        root_action("r1", "b1"),
        root_action("r2", "cond"),
    );
    let (engine, dir) = behaviour_engine("vjoy-failing", &profile);
    engine.test_fakes().vjoy.set_failing(1, true);
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let stick = stick_guid();
    let paused = |e: &Engine| lock(&e.state).paused;
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
    assert!(!paused(&engine) && engine.told.errors().is_empty());
    for raw in [1, 0, 1, 0] {
        assert!(engine.deliver(stick, INPUT_BUTTON, 2, raw));
    }
    assert!(paused(&engine));
    let errors = engine.told.errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].0, "Error encountered with vJoy.");
    assert!(errors[0].1.contains("Failed to acquire"), "{errors:?}");
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// 114 (06 Q10): a script whose vJoy write the driver refuses shows the error box and
/// pauses the Run, once while it goes on writing.
#[test]
fn a_script_write_the_vjoy_driver_refuses_pauses_the_run_once() {
    const WRITES: &str = "from gremlin import user_script\n\n\n\
            @user_script.periodic(0.05)\ndef tick(vjoy):\n    \
            vjoy[1].button(1).is_pressed = True\n";
    let scripts =
        std::env::temp_dir().join(format!("gremlin-app-vjoy-refuses-{}", std::process::id()));
    let _ = fs::remove_dir_all(&scripts);
    fs::create_dir_all(&scripts).unwrap();
    let script = scripts.join("writes_vjoy.py");
    fs::write(&script, WRITES).unwrap();
    let profile = format!(
        "<profile version=\"16\"><inputs/><settings><startup-mode>Default</startup-mode>\
             <macro-default-delay>0.05</macro-default-delay></settings><library/><modes>\
             <mode>Default</mode></modes><scripts>\
             <script id=\"2b3c4d5e-6f70-4a81-9b2c-3d4e5f607182\"><property type=\"path\">\
             <name>path</name><value>{}</value></property><property type=\"string\">\
             <name>name</name><value>Writes</value></property></script></scripts></profile>",
        script.display()
    );
    let (engine, dir) = behaviour_engine("vjoy-refuses", &profile);
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    // Held by the Run; from now on the driver refuses each write.
    engine.test_fakes().vjoy.set_failing(1, true);
    // It goes on writing while paused: no second box.
    for _ in 0..5 {
        engine.test_fakes().clock.step(Duration::from_millis(60));
        engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
    }
    let errors = engine.told.errors();
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert_eq!(errors[0].0, "Error encountered with vJoy.");
    assert!(
        errors[0].1.contains("Failed setting button value"),
        "{errors:?}"
    );
    assert!(lock(&engine.state).paused);
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&scripts);
}

/// OSC button "fire" (saved as number 9, its uid finds number 1) maps to vJoy button 1;
/// an OSC button whose uid OSC's file doesn't have is dropped; stick button 1 runs a
/// Condition on the OSC button 1 and maps to vJoy button 5 while it is held.
fn osc_profile() -> String {
    let condition = format!(
            "<action id=\"cond\" type=\"condition\"><property type=\"string\"><name>logical-operator\
             </name><value>all</value></property><condition><property type=\"string\">\
             <name>condition-type</name><value>joystick</value></property><comparator>\
             <property type=\"string\"><name>comparator-type</name><value>pressed</value></property>\
             <property type=\"bool\"><name>is-pressed</name><value>True</value></property>\
             </comparator><input><property type=\"uuid\"><name>device-guid</name>\
             <value>{OSC_GUID}</value></property><property type=\"input_type\">\
             <name>input-type</name><value>button</value></property><property type=\"int\">\
             <name>input-id</name><value>1</value></property></input></condition><true-actions>\
             <action-id>b5</action-id></true-actions><false-actions></false-actions>\
             <property type=\"activation-mode\"><name>activation-mode</name><value>both</value>\
             </property></action>"
        );
    format!(
        "<profile version=\"16\"><inputs>{}{}{}</inputs><settings><startup-mode>Default\
             </startup-mode><macro-default-delay>0.05</macro-default-delay></settings>\
             <library>{}{}{}{}{}</library><modes><mode>Default</mode></modes></profile>",
        input_item(OSC_GUID, "button", 9, Some("fire"), "r1"),
        input_item(OSC_GUID, "button", 77, Some("gone"), "r1"),
        input_item(
            "7e570001-0001-7e57-7e57-000000000001",
            "button",
            1,
            None,
            "r2"
        ),
        vjoy_button("b1", 1),
        vjoy_button("b5", 5),
        root_action("r1", "b1"),
        root_action("r2", "cond"),
        condition,
    )
}

fn osc_engine(tag: &str, profile: &str) -> (Arc<Engine>, PathBuf) {
    let dir = std::env::temp_dir().join(format!("gremlin-app-osc-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    for (name, module, device) in [
        ("Test Stick", TEST_STICK, TEST_STICK_DEVICE),
        ("vJoy 1", VJOY_1, VJOY_1_DEVICE),
        (
            "OSC",
            OSC_FILE,
            r#"{"format": 1, "id": "A7C3E91B4D2F4E189B062F8C1D5A6E70", "name": "OSC"}"#,
        ),
    ] {
        let folder = dir.join("modules").join(name);
        fs::create_dir_all(&folder).unwrap();
        fs::write(folder.join("module.json"), module).unwrap();
        fs::write(folder.join("device.json"), device).unwrap();
    }
    let engine = Engine::new(&dir).unwrap();
    let path = dir.join("profile.xml");
    fs::write(&path, profile).unwrap();
    engine.open_here(path.to_str().unwrap()).unwrap();
    (engine, dir)
}

fn osc_message(engine: &Engine, address: &str, args: Vec<gremlin_core::osc::Value>) {
    engine
        .osc_manager
        .dispatch(&gremlin_os_win::osc_net::Received {
            address: address.to_owned(),
            args,
            peer: "127.0.0.1:9000".parse().unwrap(),
            time: 0.0,
        });
    // The event is on the input thread's queue: wait for what was queued before it.
    engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
    engine.settle_keys();
}

/// RUST-OSCMGR-HOST, RUST-COND-OSC: a message through the manager reaches the binding
/// found by the input's uid (the profile saved number 9, the file says 1), a Condition
/// reads the OSC input's state, a binding whose input is gone does not run, and Stop
/// releases what is held (`code_runner._register_stop`, `osc._apply`).
#[test]
fn an_osc_message_runs_the_binding_found_by_uid_and_a_condition_reads_its_state() {
    let (engine, dir) = osc_engine("binding", &osc_profile());
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let buttons = |engine: &Engine| engine.vjoy_out.read()["1"]["buttons"].clone();
    let stick = stick_guid();
    let one = || vec![gremlin_core::osc::Value::Double(1.0)];
    let zero = || vec![gremlin_core::osc::Value::Double(0.0)];
    assert_eq!(buttons(&engine), json!([]));
    osc_message(&engine, "/fire", one());
    assert_eq!(buttons(&engine), json!([1]), "OSC button 1 is held");
    // The Condition reads the OSC input's last value (`OscState.button`).
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
    assert_eq!(buttons(&engine), json!([1, 5]));
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
    assert_eq!(buttons(&engine), json!([1]));
    osc_message(&engine, "/fire", zero());
    assert_eq!(buttons(&engine), json!([]));
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
    assert_eq!(
        buttons(&engine),
        json!([]),
        "OSC button 1 is up: the false branch"
    );
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
    // Held at Stop: the release runs through the wiring before it stops.
    osc_message(&engine, "/fire", one());
    assert_eq!(engine.osc.held_count_now(), 1);
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    assert_eq!(engine.osc.held_count_now(), 0);
    assert!(
        !engine.osc.button_by_number(1),
        "the Run's values are dropped"
    );
    // No Run: a message makes no event.
    osc_message(&engine, "/fire", one());
    assert_eq!(buttons(&engine), json!([]));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// RUST-MACRO-OSC: a macro's OSC step plays the input by its uid through the app's OSC
/// host (`OscAction.__call__`): the binding of that OSC input runs (held), a step on a
/// uid OSC's file lacks plays nothing, and a later step still plays (09 S159).
#[test]
fn a_macro_osc_step_plays_the_input_through_the_app() {
    let step = |uid: &str| {
        format!(
                "<macro-action type=\"osc\" uid=\"{uid}\"><property type=\"input_type\">                 <name>input-type</name><value>button</value></property><property type=\"bool\">                 <name>value</name><value>True</value></property></macro-action>"
            )
    };
    let macro_xml = format!(
            "<action id=\"m\" type=\"macro\"><property type=\"bool\"><name>is-exclusive</name>             <value>False</value></property><property type=\"bool\"><name>is-preemptive</name>             <value>False</value></property><property type=\"string\"><name>repeat-mode</name>             <value>Single</value></property><property type=\"int\"><name>repeat-count</name>             <value>1</value></property><property type=\"float\"><name>repeat-delay</name>             <value>0.1</value></property>{}{}<property type=\"activation-mode\">             <name>activation-mode</name><value>press</value></property></action>",
            step("nobody"),
            step("fire")
        );
    let xml = format!(
            "<profile version=\"16\"><inputs>{}{}</inputs><settings><startup-mode>Default             </startup-mode><macro-default-delay>0.05</macro-default-delay></settings>             <library>{}{macro_xml}{}{}</library><modes><mode>Default</mode></modes></profile>",
            input_item(OSC_GUID, "button", 9, Some("fire"), "r1"),
            input_item(
                "7e570001-0001-7e57-7e57-000000000001",
                "button",
                1,
                None,
                "r2"
            ),
            vjoy_button("b1", 1),
            root_action("r1", "b1"),
            root_action("r2", "m"),
        );
    let (engine, dir) = osc_engine("macro-osc", &xml);
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let buttons = |engine: &Engine| engine.vjoy_out.read()["1"]["buttons"].clone();
    assert_eq!(buttons(&engine), json!([]));
    assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
    // The first step (a uid OSC lacks) plays nothing; the macro then waits its delay.
    engine.settle_keys();
    assert_eq!(buttons(&engine), json!([]));
    engine.test_fakes().clock.step(Duration::from_millis(100));
    assert!(
        eventually(&engine, || buttons(&engine) == json!([1])),
        "the OSC input's binding ran: {:?}",
        buttons(&engine)
    );
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// RUST-ACTION-STATE-READER (the clear half): the action states are dropped at Run start
/// and at Stop (`action_state.clear`).
#[test]
fn the_action_states_are_cleared_at_run_start_and_stop() {
    struct On;
    impl gremlin_actions::action_state::StateSource for On {
        fn feedback_state(&self) -> bool {
            true
        }
    }
    let (engine, dir) = osc_engine("action-state", &osc_profile());
    let source: Arc<dyn gremlin_actions::action_state::StateSource> = Arc::new(On);
    gremlin_actions::action_state::register("state-test-1", Arc::downgrade(&source));
    assert_eq!(
        gremlin_actions::action_state::read("state-test-1"),
        Some(true)
    );
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert_eq!(
        gremlin_actions::action_state::read("state-test-1"),
        None,
        "this Run's actions report afresh"
    );
    gremlin_actions::action_state::register("state-test-1", Arc::downgrade(&source));
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    assert_eq!(gremlin_actions::action_state::read("state-test-1"), None);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// RUST-OPTIONS-MACRO-DELAY-APP: a macro with no delay of its own uses Options > Action >
/// Macro > Default delay (`profile.options_macro_delay`), read at the Run's start.
#[test]
fn the_options_macro_delay_reaches_the_macro() {
    let step = |button: u32| {
        format!(
            "<macro-action type=\"vjoy\"><property type=\"int\"><name>vjoy-id</name>\
                 <value>1</value></property><property type=\"input_type\"><name>input-type</name>\
                 <value>button</value></property><property type=\"int\"><name>input-id</name>\
                 <value>{button}</value></property><property type=\"bool\"><name>value</name>\
                 <value>True</value></property></macro-action>"
        )
    };
    let macro_xml = format!(
        "<action id=\"m\" type=\"macro\"><property type=\"bool\"><name>is-exclusive</name>\
             <value>False</value></property><property type=\"bool\"><name>is-preemptive</name>\
             <value>False</value></property><property type=\"string\"><name>repeat-mode</name>\
             <value>Single</value></property><property type=\"int\"><name>repeat-count</name>\
             <value>1</value></property><property type=\"float\"><name>repeat-delay</name>\
             <value>0.1</value></property>{}{}<property type=\"activation-mode\">\
             <name>activation-mode</name><value>press</value></property></action>",
        step(1),
        step(2)
    );
    let xml = format!(
        "<profile version=\"16\"><inputs>{}</inputs><settings><startup-mode>Default\
             </startup-mode><macro-delay-source>options</macro-delay-source>\
             <macro-default-delay>0.05</macro-default-delay></settings><library>{macro_xml}{}\
             </library><modes><mode>Default</mode></modes></profile>",
        input_item(
            "7e570001-0001-7e57-7e57-000000000001",
            "button",
            1,
            None,
            "r"
        ),
        root_action("r", "m"),
    );
    let (engine, dir) = osc_engine("macro-delay", &xml);
    engine
        .sources
        .config()
        .register(
            "action",
            "macro",
            "default-delay",
            gremlin_core::config::PropertyType::Float,
            gremlin_core::config::Value::Float(0.3),
            "",
            limits(),
            true,
        )
        .unwrap();
    assert!((macro_delay(engine.sources.config()) - 0.3).abs() < 1e-9);
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let buttons = |engine: &Engine| engine.vjoy_out.read()["1"]["buttons"].clone();
    assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
    // The macro runs on its own thread: wait for it to reach its first pause.
    assert!(eventually(&engine, || buttons(&engine) == json!([1])));
    engine.test_fakes().clock.step(Duration::from_millis(100));
    engine.settle_keys();
    // The old fixed 0.05 s is long past; the Options' 0.3 s is not.
    assert_eq!(buttons(&engine), json!([1]));
    engine.test_fakes().clock.step(Duration::from_millis(250));
    assert!(eventually(&engine, || buttons(&engine) == json!([1, 2])));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// `{"min": 0.0, "max": 10.0}`: the properties Python registers the option with.
fn limits() -> serde_json::Map<String, Value> {
    let Value::Object(map) = json!({"min": 0.0, "max": 10.0}) else {
        unreachable!()
    };
    map
}

/// The Options value is read as Python's `float(...)` with 0.05 for anything unreadable.
#[test]
fn the_macro_delay_option_reads_like_python() {
    let (engine, dir) = engine("macro-delay-read");
    let config = engine.sources.config();
    assert!((macro_delay(config) - 0.05).abs() < 1e-9, "not set: 0.05");
    let register = |value| {
        config
            .register(
                "action",
                "macro",
                "default-delay",
                gremlin_core::config::PropertyType::Float,
                value,
                "",
                limits(),
                true,
            )
            .unwrap();
    };
    register(gremlin_core::config::Value::Float(1.5));
    assert!((macro_delay(config) - 1.5).abs() < 1e-9);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// RUST-OSC-FEEDBACK-PORT: Feedback runs with the Run (`code_runner` start/stop,
/// `osc_feedback`): the start's resend, a vJoy change sent by the 10 ms poll, the mode
/// row, the sync address through the manager (consumed, every row again), and nothing
/// after Stop, a sync then included (09 S104-S106).
#[test]
fn osc_feedback_runs_with_the_run_and_answers_the_sync_address() {
    use gremlin_core::output::HostCall;
    let (engine, dir) = osc_engine("feedback", &osc_profile());
    let mut file: Value = serde_json::from_str(OSC_FILE).unwrap();
    file["feedback"] = json!([
        {"id": "f1", "source": {"kind": "vjoy_button", "device": 1, "input": 1},
         "address": "/fb/b1", "type": "int"},
        {"id": "f2", "source": {"kind": "mode"}, "address": "/fb/mode"}
    ]);
    fs::write(
        dir.join("modules").join("OSC").join("module.json"),
        file.to_string(),
    )
    .unwrap();
    let sent = |engine: &Engine| -> Vec<(String, String)> {
        engine
            .recorder
            .take()
            .into_iter()
            .filter_map(|call| match call {
                HostCall::Osc(r) => Some((r.address, format!("{:?}", r.args[0].value))),
                _ => None,
            })
            .collect()
    };
    let settle = |engine: &Engine, ms: u64| {
        engine.test_fakes().clock.step(Duration::from_millis(ms));
        engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
    };
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert_eq!(
        sent(&engine),
        vec![
            ("/fb/b1".to_owned(), "Number(0.0)".to_owned()),
            ("/fb/mode".to_owned(), "Text(\"Default\")".to_owned())
        ],
        "every row at Run start"
    );
    // OSC button 1 presses vJoy 1 button 1 (the profile's binding); the poll sends it.
    osc_message(
        &engine,
        "/fire",
        vec![gremlin_core::osc::Value::Double(1.0)],
    );
    settle(&engine, 30);
    assert_eq!(
        sent(&engine),
        vec![("/fb/b1".to_owned(), "Number(1.0)".to_owned())]
    );
    osc_message(&engine, "/GREMLIN/sync", vec![]);
    assert_eq!(sent(&engine).len(), 2, "the sync sends every row again");
    assert_eq!(engine.osc.held_count_now(), 1, "the sync reached no input");
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    sent(&engine);
    osc_message(&engine, "/gremlin/sync", vec![]);
    settle(&engine, 50);
    assert!(sent(&engine).is_empty(), "nothing after Stop");
    let notes = engine.osc_manager.shared().traffic().recent();
    assert_eq!(
        notes.last().map(|e| e.matched.clone()),
        Some(vec!["Sync".to_owned()]),
        "the Monitor shows the sync"
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// 09 S155 through the engine: OSC's file written mid-Run, then the change notice
/// (`Engine::osc_file_changed`): the new row sends at once, on the next poll.
#[test]
fn an_osc_file_edit_mid_run_reaches_feedback_at_once() {
    use gremlin_core::output::HostCall;
    let (engine, dir) = osc_engine("feedback-edit", &osc_profile());
    let path = dir.join("modules").join("OSC").join("module.json");
    let mut file: Value = serde_json::from_str(OSC_FILE).unwrap();
    file["feedback"] = json!([{"id": "f2", "source": {"kind": "mode"}, "address": "/fb/mode"}]);
    fs::write(&path, file.to_string()).unwrap();
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let addresses = |engine: &Engine| -> Vec<String> {
        engine
            .recorder
            .take()
            .into_iter()
            .filter_map(|call| match call {
                HostCall::Osc(r) => Some(r.address),
                _ => None,
            })
            .collect()
    };
    assert_eq!(addresses(&engine), vec!["/fb/mode".to_owned()]);
    // A row added (an edited row with the same value sends nothing, as in Python).
    file["feedback"] = json!([
        {"id": "f2", "source": {"kind": "mode"}, "address": "/fb/mode"},
        {"id": "f3", "source": {"kind": "mode"}, "address": "/fb/edited"}
    ]);
    fs::write(&path, file.to_string()).unwrap();
    engine.osc_file_changed();
    engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
    engine.test_fakes().clock.step(Duration::from_millis(30));
    engine.input.call_wait(|| (), INPUT_WAIT).unwrap();
    assert_eq!(
        addresses(&engine),
        vec!["/fb/edited".to_owned()],
        "the edited row went at once"
    );
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

// ---- Control API batch 1, test mode (13 S58-S62) ----------------------------------

use std::time::SystemTime;

/// `test.clock.set` (13 S58): the engine's wall clock and the program clock (saved dates,
/// History) read the set time; monotonic time and timers don't move; `real: true` clears
/// it. Fails on the old code: `test.clock.set` was `unknown_call`, and test mode's
/// program clock was a plain `SystemClock` nothing could set.
#[test]
fn the_wall_clock_is_set_without_moving_timers() {
    let (runtime, engine, dir) = runtime_engine("clockset");
    // The program clock as `AppProgram::new` makes it in test mode.
    let program: Arc<dyn Clock> = Arc::new(gremlin_core::clock::ShiftedClock::new(Arc::new(
        SystemClock,
    )));
    let fakes = engine.fakes.as_ref().unwrap();
    // The runtime's own program clock is the SystemClock the helper gave it.
    assert!(fakes.program_clock.as_ref().unwrap().wall_shift().is_none());
    let api = control_api(&engine, "test");
    let before_mono = fakes.clock.monotonic();
    let before_timers = fakes.clock.timers();
    let set = api.dispatch(
        "test.clock.set",
        Some(&json!({"iso": "2026-03-07T04:05:59Z"})),
    );
    assert_eq!(set["ok"], json!(true), "{set}");
    assert_eq!(set["result"]["now"], json!("2026-03-07T04:05:59Z"), "{set}");
    assert_eq!(set["result"]["epoch_ms"], json!(1_772_856_359_000_i64));
    assert_eq!(
        fakes.clock.now(),
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_772_856_359)
    );
    assert_eq!(fakes.clock.monotonic(), before_mono, "monotonic time stays");
    assert_eq!(fakes.clock.timers(), before_timers, "no timer fired");
    // The program clock follows the same set.
    assert!(gremlin_core::clock::set_wall(
        program.as_ref(),
        SystemTime::UNIX_EPOCH + Duration::from_secs(1_772_856_359)
    ));
    let read = program
        .now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!((1_772_856_359..1_772_856_369).contains(&read), "{read}");
    // Exactly one of iso, epoch_ms, real; a time needs its zone.
    for bad in [
        json!({}),
        json!({"iso": "2026-03-07T04:05:59"}),
        json!({"iso": "2026-03-07T04:05:59Z", "epoch_ms": 0}),
        // Audit lows: out-of-range times are refused, never an overflow panic. Fail on the
        // old code: `from_epoch_ms` and `parse_iso` used unchecked arithmetic.
        json!({"epoch_ms": i64::MAX}),
        json!({"epoch_ms": i64::MIN}),
        json!({"iso": "9223372036854775807-01-01T00:00:00Z"}),
        json!({"iso": "99999-01-01T00:00:00Z"}),
    ] {
        let got = api.dispatch("test.clock.set", Some(&bad));
        assert_eq!(got["code"], json!("bad_args"), "{bad} -> {got}");
    }
    let real = api.dispatch("test.clock.set", Some(&json!({"real": true})));
    assert_eq!(real["ok"], json!(true), "{real}");
    assert_eq!(fakes.clock.wall_shift().unwrap().nanos(), 0);
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// The test runtime gives the program clock to the fakes, so `test.clock.set` moves the
/// dates the program writes (History, the Library read `Program.clock`). Fails on the old
/// code: `Fakes` had no `program_clock`.
#[test]
fn the_test_runtime_hands_the_program_clock_to_the_fakes() {
    let dir = std::env::temp_dir().join(format!(
        "gremlin-app-runtime-progclock-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let main = Arc::new(MainJobs::default());
    let hub: Arc<dyn gremlin_core::notices::NoticeHub> = Arc::new(
        gremlin_core::notices::hub::Hub::new(Arc::clone(&main) as Arc<dyn MainThread>),
    );
    let program: Arc<dyn Clock> = Arc::new(gremlin_core::clock::ShiftedClock::new(Arc::new(
        SystemClock,
    )));
    let runtime = crate::runtime::Runtime::build_test_mode(
        crate::runtime::TestInputs {
            clock: Arc::clone(&program),
            config: Arc::new(Config::open(
                dir.join(CONFIG_FILE),
                Arc::new(SystemClock) as Arc<dyn Clock>,
            )),
            notices: hub,
            main,
        },
        &crate::runtime::Options {
            user_folder: dir.clone(),
            folders: None,
            version: "test".to_owned(),
        },
    )
    .unwrap();
    let engine = Arc::clone(runtime.engine().unwrap());
    let api = control_api(&engine, "test");
    let set = api.dispatch("test.clock.set", Some(&json!({"epoch_ms": 86_400_000})));
    assert_eq!(set["ok"], json!(true), "{set}");
    let secs = program
        .now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    assert!(
        (86_400..86_410).contains(&secs),
        "the program clock moved: {secs}"
    );
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// `test.snapshot` / `test.restore` (13 S59) through the calls: a setting, a file and a
/// plugged stick changed after the snapshot come back; outputs are at rest; the answer
/// names the owners not put back. Fails on the old code: both calls were `unknown_call`.
#[test]
fn a_snapshot_round_trip_through_the_calls() {
    let (runtime, engine, dir) = runtime_engine("snapshot");
    let api = control_api(&engine, "test");
    let config = engine.sources.config();
    fs::write(dir.join("kept.txt"), "before").unwrap();
    // Audit M1/Q4: without the harness's marker in the USERPROFILE root (the folder above
    // the program folder) both calls are refused. Fails on the old code, which only
    // compared the folder's name to the account's profile path.
    let marker = dir
        .parent()
        .unwrap()
        .join(crate::test_mode::snapshots::TEST_HOME_MARKER);
    let _ = fs::remove_file(&marker);
    for call in ["test.snapshot", "test.restore"] {
        let refused = api.dispatch(call, Some(&json!({"name": "start"})));
        assert_eq!(refused["code"], json!("refused"), "{call}: {refused}");
    }
    fs::write(&marker, b"").unwrap();
    let taken = api.dispatch("test.snapshot", Some(&json!({"name": "start"})));
    assert_eq!(taken["ok"], json!(true), "{taken}");
    assert!(taken["result"]["files"].as_u64().unwrap() >= 1, "{taken}");
    // The test changes things.
    fs::write(dir.join("kept.txt"), "after").unwrap();
    fs::write(dir.join("new.txt"), "new").unwrap();
    let plugged = api.dispatch(
        "test.plug",
        Some(&json!({"name": "Extra Stick", "axes": 2, "buttons": 4, "hats": 0})),
    );
    let extra = plugged["result"]["device"].as_str().unwrap().to_owned();
    let before = config.snapshot();
    config.restore(Vec::new());

    let back = api.dispatch("test.restore", Some(&json!({"name": "start"})));
    assert_eq!(back["ok"], json!(true), "{back}");
    assert_eq!(fs::read_to_string(dir.join("kept.txt")).unwrap(), "before");
    assert!(!dir.join("new.txt").exists());
    assert!(config.snapshot() == before, "settings put back");
    assert!(
        !engine
            .sources
            .devices()
            .iter()
            .any(|d| guid_text(&d.device_guid) == extra),
        "the stick plugged after the snapshot is gone"
    );
    let put_back = back["result"]["put_back"].as_array().unwrap();
    for owner in ["settings", "run", "devices", "outputs"] {
        assert!(put_back.contains(&json!(owner)), "{back}");
    }
    assert!(
        back["result"]["not_put_back"]
            .as_array()
            .unwrap()
            .contains(&json!("history")),
        "{back}"
    );
    let missing = api.dispatch("test.restore", Some(&json!({"name": "other"})));
    assert_eq!(missing["code"], json!("not_found"), "{missing}");
    let bad = api.dispatch("test.snapshot", Some(&json!({"name": "../x"})));
    assert_eq!(bad["code"], json!("bad_args"), "{bad}");
    let _ = fs::remove_file(&marker);
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// `test.send_input` `kind: key` (13 S60, the approved input.inject): the key reaches the
/// input listener the way the keyboard hook's does, with no device. Fails on the old code:
/// `key` was not one of the kinds (`bad_args`) and the device was required.
#[test]
fn send_input_gives_the_listener_a_heard_key_and_mouse_button() {
    use crate::program_bus::Kind;
    let (engine, dir) = behaviour_engine("heard", KEY_LOOPBACK);
    let api = control_api(&engine, "test");
    let keys: Arc<Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&keys);
    let _keys = engine.program_bus().connect_kind(
        Kind::Keyboard,
        Arc::new(move |event| lock(&sink).push(format!("{}", event.identifier))),
    );
    let mice: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink = Arc::clone(&mice);
    let _mice = engine.program_bus().connect_kind(
        Kind::Mouse,
        Arc::new(move |event| lock(&sink).push(event.clone())),
    );
    let key = api.dispatch(
        "test.send_input",
        Some(&json!({"kind": "key", "id": 30, "value": true})),
    );
    assert_eq!(key["ok"], json!(true), "{key}");
    assert_eq!(lock(&keys).len(), 1, "{:?}", lock(&keys));
    assert!(engine.table.key_pressed(30, false));
    let click = api.dispatch(
        "test.send_input",
        Some(&json!({"kind": "mouse", "id": 2, "value": true})),
    );
    assert_eq!(click["ok"], json!(true), "{click}");
    let got = lock(&mice).clone();
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].identifier, InputId::Index(2));
    let bad = api.dispatch(
        "test.send_input",
        Some(&json!({"kind": "mouse", "id": 9, "value": true})),
    );
    assert_eq!(bad["code"], json!("bad_args"), "{bad}");
    let no_device = api.dispatch(
        "test.send_input",
        Some(&json!({"kind": "button", "id": 1, "value": true})),
    );
    assert_eq!(no_device["code"], json!("bad_args"), "{no_device}");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// `settle_input` answers once the input thread has handled what was queued before it.
/// Fails on the old code: there was no `settle_input`.
#[test]
fn settle_input_waits_for_the_input_thread() {
    let (runtime, engine, dir) = runtime_engine("settleinput");
    // A key sent through the input thread, then the settle: the key is out.
    let sent = engine.on_input(
        |engine| {
            engine.key_heard(&KeyEvent {
                scan_code: 30,
                is_extended: false,
                is_pressed: true,
                is_injected: false,
                is_own: false,
            });
        },
        Duration::from_secs(2),
    );
    assert!(sent.is_ok());
    assert!(engine.settle_input(Duration::from_secs(2)));
    assert!(engine.table.key_pressed(30, false));
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// `test.read_outputs {since}` (13 S61): `next` marks the lists' ends; with it only what
/// came after is answered. Fails on the old code: no `next`, and `since` was `bad_args`.
#[test]
fn read_outputs_answers_only_what_came_after_the_marker() {
    let mut answer = json!({
        "vjoy": {"1": {"changes": [1, 2, 3]}},
        "xbox": {},
        "keyboard": ["a", "b"],
        "mouse": [],
    });
    outputs_since(&mut answer, None);
    assert_eq!(
        answer["next"],
        json!({"keyboard": 2, "mouse": 0, "vjoy": {"1": 3}})
    );
    assert_eq!(answer["keyboard"], json!(["a", "b"]), "no since: all of it");
    let mut later = json!({
        "vjoy": {"1": {"changes": [1, 2, 3, 4]}},
        "xbox": {},
        "keyboard": ["a", "b", "c"],
        "mouse": ["m"],
    });
    outputs_since(&mut later, Some(&answer["next"]));
    assert_eq!(later["keyboard"], json!(["c"]));
    assert_eq!(later["mouse"], json!(["m"]));
    assert_eq!(later["vjoy"]["1"]["changes"], json!([4]));
    // A list shorter than its marker was reset since: all of it is new.
    let mut reset = json!({"vjoy": {}, "xbox": {}, "keyboard": ["z"], "mouse": []});
    outputs_since(&mut reset, Some(&later["next"]));
    assert_eq!(reset["keyboard"], json!(["z"]));

    let (runtime, engine, dir) = runtime_engine("outsince");
    let api = control_api(&engine, "test");
    let first = api.dispatch("test.read_outputs", Some(&json!({})));
    assert!(first["result"]["next"].is_object(), "{first}");
    let again = api.dispatch(
        "test.read_outputs",
        Some(&json!({"since": first["result"]["next"]})),
    );
    assert_eq!(again["ok"], json!(true), "{again}");
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// `test.plug {settle: true}` (13 S62): `settled` once the main thread ran what the plug
/// queued; without `settle` the answer is as before. Fails on the old code: `settle` was
/// an unknown argument (`bad_args`).
#[test]
fn plug_settles_on_the_main_thread_when_asked() {
    let (runtime, engine, dir) = runtime_engine("settle");
    let api = control_api(&engine, "test");
    let main = engine.main_thread();
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let running = Arc::clone(&stop);
    // The main thread's loop (the headless program's `main`): runs the queued jobs.
    let pump = std::thread::spawn(move || {
        while !running.load(Ordering::SeqCst) {
            main.wait(Duration::from_millis(20));
            main.run_pending();
        }
    });
    let plain = api.dispatch(
        "test.plug",
        Some(&json!({"name": "Plain", "axes": 1, "buttons": 1, "hats": 0})),
    );
    assert!(plain["result"].get("settled").is_none(), "{plain}");
    let settled = api.dispatch(
        "test.plug",
        Some(&json!({"name": "Settled", "axes": 1, "buttons": 1, "hats": 0, "settle": true})),
    );
    assert_eq!(settled["result"]["settled"], json!(true), "{settled}");
    stop.store(true, Ordering::SeqCst);
    let _ = pump.join();
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}
