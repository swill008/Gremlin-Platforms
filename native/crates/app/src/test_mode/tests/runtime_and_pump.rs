// SPDX-License-Identifier: GPL-3.0-only

//! The program's runtime over test mode, the test calls, hot plug, the pump thread, tracing and the vJoy driver's refusals.

use super::seed_and_hooks::hook_key;
use super::*;

const VJOY_MODULE: &str = r#"{"device": "vJoy 1", "direction": "dest",
        "claim": {"buttons": [1, 2], "axes": [1, 3]}}"#;

/// The program's test mode, built as `main` builds it (through the runtime).
pub(super) fn runtime_engine(tag: &str) -> (crate::runtime::Runtime, Arc<Engine>, PathBuf) {
    let (runtime, engine, dir, _) = runtime_engine_with_hub(tag);
    (runtime, engine, dir)
}

/// [`runtime_engine`] and the notice hub the program was built over.
fn runtime_engine_with_hub(
    tag: &str,
) -> (
    crate::runtime::Runtime,
    Arc<Engine>,
    PathBuf,
    Arc<dyn gremlin_core::notices::NoticeHub>,
) {
    runtime_engine_versioned(tag, "test")
}

/// [`runtime_engine_with_hub`] with the program version given in `Options::version`.
fn runtime_engine_versioned(
    tag: &str,
    version: &str,
) -> (
    crate::runtime::Runtime,
    Arc<Engine>,
    PathBuf,
    Arc<dyn gremlin_core::notices::NoticeHub>,
) {
    let dir =
        std::env::temp_dir().join(format!("gremlin-app-runtime-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let main = Arc::new(MainJobs::default());
    let hub: Arc<dyn gremlin_core::notices::NoticeHub> = Arc::new(
        gremlin_core::notices::hub::Hub::new(Arc::clone(&main) as Arc<dyn MainThread>),
    );
    let runtime = crate::runtime::Runtime::build_test_mode(
        crate::runtime::TestInputs {
            clock: Arc::new(SystemClock),
            config: Arc::new(Config::open(
                dir.join(CONFIG_FILE),
                Arc::new(SystemClock) as Arc<dyn Clock>,
            )),
            notices: Arc::clone(&hub),
            main,
        },
        &crate::runtime::Options {
            user_folder: dir.clone(),
            folders: None,
            version: version.to_owned(),
        },
    )
    .unwrap();
    let engine = Arc::clone(runtime.engine().unwrap());
    (runtime, engine, dir, hub)
}

/// `_CantSendNotice.listen` and `display_error`: in the program the module layer's
/// notices go through the hub. A setting, the profile, OSC's settings or devices and the
/// Logical Device asking send `cantSendChanged` (once per burst); a vJoy another program
/// holds is the error box; the Logical Device Loop notice is a notification. On the old
/// code nothing was sent to the hub: the sinks only logged.
#[test]
fn the_module_layers_notices_and_the_programs_triggers_go_through_the_hub() {
    use gremlin_core::notices::{Delivery, Notice as HubNotice, Origin, Topic};
    let (runtime, engine, dir, hub) = runtime_engine_with_hub("hub-notices");
    let seen: Arc<Mutex<Vec<String>>> = Arc::default();
    for topic in [
        Topic::CantSendChanged,
        Topic::ShowError,
        Topic::ShowNotification,
    ] {
        let seen = Arc::clone(&seen);
        hub.subscribe(
            topic,
            Delivery::Direct,
            Arc::new(move |n: &HubNotice| lock(&seen).push(format!("{n:?}"))),
        );
    }
    let sent = |what: &str| lock(&seen).iter().filter(|n| n.contains(what)).count();
    for topic in [
        Topic::ConfigChanged,
        Topic::ProfileChanged,
        Topic::OscServerSettingsChanged,
        Topic::OscDeviceReloaded,
        Topic::LogicalDeviceModified,
        Topic::LogicalDeviceReloaded,
    ] {
        let before = sent("CantSendChanged");
        hub.send(HubNotice::Plain(topic), Origin::Rust);
        assert!(
            eventually(&engine, || sent("CantSendChanged") > before),
            "{topic:?} sends the can't-send notice"
        );
    }
    // A topic that decides nothing sends none.
    let before = sent("CantSendChanged");
    hub.send(HubNotice::Plain(Topic::DeviceNamesChanged), Origin::Rust);
    engine.wake_pump();
    engine
        .pump_done_signal
        .wait_timeout(Duration::from_millis(200));
    assert_eq!(sent("CantSendChanged"), before);
    // The module layer's error box and the wiring's notification.
    (engine.told.sink())(&gremlin_core::modules::Notice::Error {
        title: "vJoy 1 is in use by another program.".into(),
        detail: "Its outputs won't move until that program lets it go.".into(),
    });
    assert_eq!(sent("vJoy 1 is in use by another program."), 1);
    (engine.told.wiring_sink())("Logical Device Loop", "A loop.");
    assert_eq!(sent("Logical Device Loop"), 1);
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// The Keyboard input module, claiming only `keys` (`keysChosen`), saved in `dir`.
fn save_keyboard_module(dir: &Path, keys: &[u32]) {
    let module = dir.join("modules").join("Keyboard");
    fs::create_dir_all(&module).unwrap();
    fs::write(
        module.join("module.json"),
        json!({"device": "Keyboard", "direction": "source",
                   "boundGuidLocal": gremlin_core::modules::stored_guid_key(UUID_KEYBOARD),
                   "claim": {"keys": keys, "keysChosen": true}})
        .to_string(),
    )
    .unwrap();
    fs::write(
        module.join("device.json"),
        json!({"format": 1, "id": gremlin_core::modules::stored_guid_key(UUID_KEYBOARD),
                   "name": "Keyboard"})
        .to_string(),
    )
    .unwrap();
}

/// N7, behaviour walk A 02 S43/S48 (`InputModuleRuntime` reloads on
/// `configChanged`; the Run listens to it): a Keyboard module saved
/// during a Run counts once the save's config change is sent, without a restart; the
/// change reaches the engine through the program's notice hub.
#[test]
fn a_config_change_during_a_run_reads_the_input_modules_again() {
    let (runtime, engine, dir, hub) = runtime_engine_with_hub("config-run");
    let path = dir.join("profile.xml");
    fs::write(&path, KEY_LOOPBACK).unwrap();
    engine.open_here(path.to_str().unwrap()).unwrap();
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    let key = InputId::Key {
        scan_code: 37,
        extended: false,
    };
    let claimed = |e: &Engine| e.modules.allows(UUID_KEYBOARD, InputType::Keyboard, &key);
    assert!(claimed(&engine), "no Keyboard module: every key passes");
    save_keyboard_module(&dir, &[30]);
    hub.send(
        gremlin_core::notices::Notice::Plain(gremlin_core::notices::Topic::ConfigChanged),
        gremlin_core::notices::Origin::Rust,
    );
    assert!(engine.wait_input(RUN_WAIT));
    assert!(
        !claimed(&engine),
        "the saved module counts in the Run going on"
    );
    assert!(engine.run_active(), "the Run goes on");
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(&dir);
}

/// N5 (02 S41a; `Button.update`, `Keyboard.update`, `reset_switched` at Run
/// start): a stick button and a key heard during a Run switch on at a press and off at
/// the next; outside a Run nothing switches; each Run starts with every one off.
#[test]
fn presses_during_a_run_switch_buttons_and_keys_and_each_run_starts_them_off() {
    let (engine, dir) = behaviour_engine("switched", KEY_LOOPBACK);
    let stick = stick_guid();
    let name = guid_text(&stick);
    let button_on = |e: &Engine| e.table.button_switched_on(&name, &ControlId::Index(1));
    let key_on = |e: &Engine| e.table.key_switched_on(30, false);
    let press_key = |e: &Arc<Engine>, down: bool| {
        assert!(e.hook_queue.push(hook_key(30, down)));
        e.on_input(Engine::drain_hooks, INPUT_WAIT).unwrap();
    };
    // No Run: a press switches nothing.
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
    press_key(&engine, true);
    press_key(&engine, false);
    assert!(!button_on(&engine) && !key_on(&engine));
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
    press_key(&engine, true);
    assert!(
        button_on(&engine),
        "a press during the Run switches the button on"
    );
    assert!(key_on(&engine), "and the key");
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
    press_key(&engine, false);
    assert!(
        button_on(&engine) && key_on(&engine),
        "a release switches nothing"
    );
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 1));
    assert!(!button_on(&engine), "the next press switches it off");
    assert!(engine.deliver(stick, INPUT_BUTTON, 1, 0));
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    // The key stays on through Stop; the next Run starts with it off.
    assert!(key_on(&engine));
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert!(!key_on(&engine) && !button_on(&engine));
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// N6 (06 S54; `output.keep_alive_enabled` read when a device is opened): with
/// Keep vJoy devices awake on, the Run start's claimed vJoy device arms its keep-alive;
/// off (the default), none is armed.
#[test]
fn the_run_start_follows_the_keep_alive_option() {
    for on in [false, true] {
        let (engine, dir) = behaviour_engine(&format!("keep-alive-{on}"), KEY_LOOPBACK);
        let here = dir.display().to_string();
        gremlin_core::settings_registry::register_with(engine.sources.config(), &here, &here)
            .unwrap();
        engine
            .sources
            .config()
            .set(
                "global",
                "vjoy",
                "keep-alive",
                gremlin_core::config::Value::Bool(on),
            )
            .unwrap();
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        let armed = engine.output.keep_alive_armed();
        assert_eq!(armed, if on { vec![1] } else { vec![] }, "keep-alive {on}");
        engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}

/// 13 S10: `state` and `hello` report the version the caller gave (the program's, from
/// `version.json`), not the crate's `CARGO_PKG_VERSION` (0.0.0).
#[test]
fn state_and_hello_report_the_version_given_at_construction() {
    let (runtime, engine, dir, _) = runtime_engine_versioned("version", "1.2.3");
    assert_ne!(env!("CARGO_PKG_VERSION"), "1.2.3");
    // The program's own API (built by the runtime from `Options::version`).
    let api = runtime.control_api().expect("the runtime's control API");
    let state = api.dispatch("state", None);
    assert_eq!(state["result"]["version"], "1.2.3", "{state}");
    let hello = api.dispatch("hello", None);
    assert_eq!(hello["result"]["program_version"], "1.2.3", "{hello}");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// `GREMLIN_TEST_VJOYS` (13 S114, D-13-TEST-VJOYS): four vJoys with their own counts; unset
/// gives vJoy 1 only. Old code had one fixed vJoy and no such list.
#[test]
fn test_vjoys_list_gives_four_devices_and_default_is_one() {
    let default = vjoy_specs_from(None).unwrap();
    assert_eq!(default.iter().map(|s| s.id).collect::<Vec<_>>(), vec![1]);
    assert_eq!(vjoy_specs_from(Some("  ")).unwrap(), default);
    let four = vjoy_specs_from(Some("1:8:128:1,2:8:52:1,3:8:52:1,4:8:52:1")).unwrap();
    assert_eq!(four.len(), 4);
    let drivers = Drivers::fakes_with(&four);
    let fakes = drivers.fakes.as_ref().unwrap();
    assert_eq!(fakes.vjoy.ids(), vec![1, 2, 3, 4]);
    assert_eq!(fakes.vjoy.button_count(1), 128);
    assert_eq!(fakes.vjoy.button_count(3), 52);
    let list = fakes.source.devices();
    assert_eq!(list.len(), 5, "the Test Stick and four vJoys");
    assert_eq!(list[1].button_count, 128);
    assert_eq!(list[4].button_count, 52);
    let err = vjoy_specs_from(Some("1:9:8:1")).unwrap_err();
    assert!(err.starts_with(VJOYS_ENV), "{err}");
}

/// `test.osc_loopback` (13 S55, D-OSC-TEST-LOOPBACK): off by default; on opens the real OSC
/// listener on 127.0.0.1, a packet reaches the Monitor's receive path; off closes it.
#[test]
fn osc_loopback_call_opens_and_closes_the_real_port() {
    let (runtime, engine, dir) = runtime_engine("osc-loopback");
    let api = control_api(&engine, "test");
    assert!(!engine.osc_manager.is_open(), "off by default");
    let on = api.dispatch("test.osc_loopback", Some(&json!({"on": true})));
    let port = on["result"]["port"].as_u64().expect("a port") as u16;
    assert_ne!(port, 0, "{on}");
    assert_eq!(
        engine.osc_manager.bound_addr().map(|a| a.to_string()),
        Some(format!("127.0.0.1:{port}"))
    );
    let socket = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let bytes = gremlin_core::osc::encode_message(&gremlin_core::osc::Message {
        address: "/loop/test".to_owned(),
        args: vec![gremlin_core::osc::Value::Double(1.0)],
    })
    .unwrap();
    // The receive thread and the manager's own pump hand the packet on in real time (no
    // engine pump round moves them), so the test waits for the Monitor's note itself.
    let noted = Arc::new(Signal::new());
    let listener = {
        let noted = Arc::clone(&noted);
        engine
            .osc_manager
            .shared()
            .traffic()
            .add_listener(Arc::new(move |_| noted.set()))
    };
    socket.send_to(&bytes, ("127.0.0.1", port)).unwrap();
    assert!(
        noted.wait_timeout(Duration::from_secs(5)),
        "the packet reached the Monitor's receive path"
    );
    engine
        .osc_manager
        .shared()
        .traffic()
        .remove_listener(listener);
    let seen = engine.osc_manager.shared().traffic().recent();
    assert_eq!(
        seen.first().map(|e| e.address.clone()),
        Some("/loop/test".to_owned())
    );
    let off = api.dispatch("test.osc_loopback", Some(&json!({"on": false})));
    assert_eq!(off["result"], json!({}), "{off}");
    assert!(!engine.osc_manager.is_open(), "off closes the port");
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// `test.plug` / `test.unplug` (13 S47): a new stick is listed and takes input; unplugged,
/// it is gone. `test.set_driver` sets the state the driver checks read.
#[test]
fn plug_unplug_and_driver_states_through_the_test_calls() {
    let (runtime, engine, dir) = runtime_engine("plug");
    let api = control_api(&engine, "test");
    let plugged = api.dispatch(
        "test.plug",
        Some(&json!({"name": "Twin Stick", "axes": 3, "buttons": 12, "hats": 1})),
    );
    let id = plugged["result"]["device"].as_str().unwrap().to_owned();
    assert_eq!(plugged["result"]["listed"], json!(true), "{plugged}");
    let summary = engine
        .sources
        .devices()
        .into_iter()
        .find(|d| guid_text(&d.device_guid) == id)
        .unwrap();
    assert_eq!(device_name(&summary), "Twin Stick");
    assert_eq!(
        (summary.axis_count, summary.button_count, summary.hat_count),
        (3, 12, 1)
    );
    assert_eq!(summary.axis_map[2].axis_index, 3);
    assert_eq!(summary.axis_map[3].axis_index, 0);
    let sent = api.dispatch(
        "test.send_input",
        Some(&json!({"device": "Twin Stick", "kind": "button", "id": 2, "value": true})),
    );
    assert_eq!(sent["ok"], json!(true), "{sent}");
    let gone = api.dispatch("test.unplug", Some(&json!({"device": id})));
    assert_eq!(gone["result"]["listed"], json!(false), "{gone}");
    let again = api.dispatch("test.unplug", Some(&json!({"device": "Twin Stick"})));
    assert_eq!(again["code"], json!("not_found"), "{again}");
    let bad = api.dispatch(
        "test.plug",
        Some(&json!({"name": "X", "axes": 9, "buttons": 0, "hats": 0})),
    );
    assert_eq!(bad["code"], json!("bad_args"), "{bad}");
    let set = api.dispatch(
        "test.set_driver",
        Some(&json!({"driver": "vigem", "state": "old"})),
    );
    assert_eq!(set["result"], json!({"driver": "vigem", "state": "old"}));
    assert_eq!(
        gremlin_core::test_drivers::get("vigembus"),
        Some(gremlin_core::test_drivers::State::Old)
    );
    let wrong = api.dispatch(
        "test.set_driver",
        Some(&json!({"driver": "dill", "state": "old"})),
    );
    assert_eq!(wrong["code"], json!("bad_args"));
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// `test.plug` answers once the program's device list has the stick (13 S47, TRACE-PLUG-LIST):
/// right after the answer the list `devices.info` reads (`DeviceList::information_devices`)
/// has it by its name and by its id, with or without `settle`, and right after `test.unplug`
/// it is gone. The fake goes through the hot-plug's own 0.2 s update, as a real plug does.
/// With `settle` the answer is `settled: true` and comes after the main thread has run what
/// that update's device listeners queued there (a listener here posts a job that counts).
/// Fails on the old code: `listed` was the driver's list, which the device list follows only
/// after that update, so `devices.info` right after the answer was `not_found` and the
/// listener's job had not run.
#[test]
fn the_device_list_has_a_stick_as_soon_as_test_plug_answers() {
    use gremlin_core::modules::guid_key;
    let (runtime, engine, dir) = runtime_engine("plug-list");
    let api = control_api(&engine, "test");
    let devices = Arc::clone(runtime.devices().unwrap());
    // What `devices.info {device}` finds (shell/device_calls.rs): a row by its name or its id.
    let info = |asked: &str| {
        devices
            .information_devices()
            .into_iter()
            .filter(|(d, _)| d.name == asked || guid_key(&d.guid) == guid_key(asked))
            .map(|(d, _)| d.name)
            .collect::<Vec<_>>()
    };
    let main = engine.main_thread();
    // A device listener (as Health's, on the update's thread) whose work runs on the main
    // thread: each job it posts counts once it has run.
    let ran = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    {
        let (main, ran) = (Arc::clone(&main), Arc::clone(&ran));
        engine.follow_device_changes(Arc::new(move || {
            let ran = Arc::clone(&ran);
            main.post(Box::new(move || {
                // Slow on purpose: only a settle mark queued BEHIND this job sees the new count,
                // so an answer that stopped waiting for the main thread fails the check.
                SystemClock.sleep(Duration::from_millis(100));
                ran.fetch_add(1, Ordering::SeqCst);
            }));
        }));
    }
    // Everything posted so far has run (bounded): what counts after it is new.
    let drained = || {
        let mark = Arc::new(gremlin_core::sync::Event::new());
        let set = Arc::clone(&mark);
        main.post(Box::new(move || set.set()));
        assert!(
            mark.wait_timeout(Duration::from_secs(5)),
            "the main loop runs"
        );
        ran.load(Ordering::SeqCst)
    };
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let running = Arc::clone(&stop);
    let loop_jobs = Arc::clone(&main);
    // The main thread's loop (the headless program's `main`): `settle` waits for it.
    let pump = std::thread::spawn(move || {
        while !running.load(Ordering::SeqCst) {
            loop_jobs.wait(Duration::from_millis(20));
            loop_jobs.run_pending();
        }
    });
    // The update's work on the main thread had run when a `settle` answer came.
    let settled = |answer: &Value, before: usize| {
        assert_eq!(answer["result"]["settled"], json!(true), "{answer}");
        assert!(
            ran.load(Ordering::SeqCst) > before,
            "the update's main-thread work ran before {answer}"
        );
    };
    for (name, settle) in [("Listed Stick", false), ("Settled Stick", true)] {
        let before = drained();
        let plugged = api.dispatch(
            "test.plug",
            Some(&json!({"name": name, "axes": 2, "buttons": 4, "hats": 1, "settle": settle})),
        );
        assert_eq!(plugged["result"]["listed"], json!(true), "{plugged}");
        if settle {
            settled(&plugged, before);
        }
        let id = plugged["result"]["device"].as_str().unwrap().to_owned();
        for asked in [name, id.as_str()] {
            assert_eq!(
                info(asked),
                vec![name.to_owned()],
                "{asked} after {plugged}"
            );
        }
        let before = drained();
        let gone = api.dispatch(
            "test.unplug",
            Some(&json!({"device": id, "settle": settle})),
        );
        assert_eq!(gone["result"]["listed"], json!(false), "{gone}");
        if settle {
            settled(&gone, before);
        }
        for asked in [name, id.as_str()] {
            assert!(info(asked).is_empty(), "{asked} after {gone}");
        }
    }
    stop.store(true, Ordering::SeqCst);
    let _ = pump.join();
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// `test.set_windows` / `test.set_scans` (13 S51): what Windows reports and what the window's
/// scans find are what a test set, and a bad name or type is `bad_args`.
#[test]
fn set_windows_and_set_scans_through_the_test_calls() {
    let (runtime, engine, dir) = runtime_engine("set-windows");
    let api = control_api(&engine, "test");
    let windows = engine.screen_saver().windows();
    assert_eq!(windows.screen_saver_wait_s(), Ok(0));
    let set = api.dispatch(
        "test.set_windows",
        Some(&json!({
            "screen_saver_path": "C:\\Windows\\System32\\Mystify.scr",
            "screen_saver_wait_s": 120,
            "display_off_wait_s": 300,
            "locked": true,
        })),
    );
    assert_eq!(set["ok"], json!(true), "{set}");
    assert_eq!(set["result"]["screen_saver_wait_s"], json!(120));
    assert_eq!(windows.screen_saver_wait_s(), Ok(120));
    assert_eq!(windows.display_off_wait_s(), Ok(300));
    assert!(windows.locked());
    assert_eq!(
        windows.screen_saver_path(),
        Ok("C:\\Windows\\System32\\Mystify.scr".to_owned())
    );
    // Another call leaves the rest as it was.
    api.dispatch("test.set_windows", Some(&json!({"locked": false})));
    assert!(!windows.locked());
    assert_eq!(windows.screen_saver_wait_s(), Ok(120));
    let bad = api.dispatch("test.set_windows", Some(&json!({"locked": "yes"})));
    assert_eq!(bad["code"], json!("bad_args"), "{bad}");
    let unknown = api.dispatch("test.set_windows", Some(&json!({"nothing": 1})));
    assert_eq!(unknown["code"], json!("bad_args"), "{unknown}");
    let scans = api.dispatch(
        "test.set_scans",
        Some(&json!({
            "devices": [{"name": "PD200X", "rate": 18}],
            "requests": [{"name": "chrome.exe", "kind": "PROCESS", "display": true}],
            "set_ignored": "accepted",
        })),
    );
    assert_eq!(
        scans["result"],
        json!({"devices": 1, "requests": 1, "set_ignored": "accepted"}),
        "{scans}"
    );
    let fakes = engine.screen_saver().fakes().unwrap();
    assert_eq!(fakes.scans.devices()[0].0, "PD200X");
    assert!(fakes.scans.set_ignored_accepted());
    let wrong = api.dispatch("test.set_scans", Some(&json!({"set_ignored": "maybe"})));
    assert_eq!(wrong["code"], json!("bad_args"), "{wrong}");
    let rows = api.dispatch("test.set_scans", Some(&json!({"devices": [{"rate": 1}]})));
    assert_eq!(rows["code"], json!("bad_args"), "{rows}");
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// `test.plug_keyboard` and `test.set_scans` `helper` / `remembered` (13 S51): the plugged
/// keyboards and mice are what the Wake PC list reads, the remembered rows are the Devices
/// tab's saved list, and a bad value is `bad_args`. `display_request_program` is gone: the
/// mode names no program for a display request (`hold_program` is the full-screen
/// program only).
#[test]
fn plug_keyboard_and_the_remembered_devices_through_the_test_calls() {
    let (runtime, engine, dir) = runtime_engine("plug-keyboard");
    let api = control_api(&engine, "test");
    let windows = engine.screen_saver().windows();
    assert!(windows.input_devices().is_empty());
    let first = api.dispatch(
        "test.plug_keyboard",
        Some(&json!({"name": "Logitech G815"})),
    );
    assert_eq!(first["ok"], json!(true), "{first}");
    api.dispatch(
        "test.plug_keyboard",
        Some(&json!({"name": "Steam Controller", "kinds": "mouse, keyboard"})),
    );
    let found = windows.input_devices();
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].name, "Logitech G815");
    assert_eq!(found[0].kinds, ["keyboard"]);
    assert_eq!(found[1].kinds, ["keyboard", "mouse"]);
    assert_ne!(found[0].physical_id, found[1].physical_id);
    for bad in [
        json!({"kinds": "keyboard"}),
        json!({"name": "X", "kinds": "joystick"}),
        json!({"name": "X", "kinds": ""}),
    ] {
        let answer = api.dispatch("test.plug_keyboard", Some(&bad));
        assert_eq!(answer["code"], json!("bad_args"), "{bad}: {answer}");
    }
    let set = api.dispatch(
        "test.set_scans",
        Some(&json!({
            "helper": "refused",
            "remembered": [{"id": "HID\\VID_1&PID_2\\1", "mode": "automatic"}],
        })),
    );
    assert_eq!(set["ok"], json!(true), "{set}");
    let saved = engine
        .sources
        .config()
        .value("global", "screen-saver-mode", "devices");
    let rows = gremlin_ui::screen_saver_window::saved_devices(&match saved.unwrap() {
        gremlin_core::config::Value::Json(v) => v,
        other => panic!("{other:?}"),
    });
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].choice, "automatic");
    assert_eq!(rows[0].instance_ids, ["HID\\VID_1&PID_2\\1"]);
    for bad in [
        json!({"helper": "running"}),
        json!({"remembered": [{"id": "A", "mode": "sometimes"}]}),
        json!({"remembered": [{"mode": "manual"}]}),
    ] {
        let answer = api.dispatch("test.set_scans", Some(&bad));
        assert_eq!(answer["code"], json!("bad_args"), "{bad}: {answer}");
    }
    let gone = api.dispatch(
        "test.set_windows",
        Some(&json!({"display_request_program": "chrome.exe"})),
    );
    assert_eq!(gone["code"], json!("bad_args"), "{gone}");
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(dir);
}

/// The device-change event: the input modules read again and the
/// can't-send notice follow the hot-plug's update, once per burst of driver events and
/// only after its 0.2 s timer; the driver's own list follows each event at once.
#[test]
fn a_burst_of_device_changes_reads_the_modules_once_after_the_hot_plug_timer() {
    let (runtime, engine, dir) = runtime_engine("device-change");
    assert_eq!(engine.sources.gate_sources().sticks.len(), 1);
    let before = engine.told.cant_send_changes();
    let stick = engine
        .source
        .devices()
        .into_iter()
        .position(|d| d.device_guid == gremlin_drivers::fakes::stick_guid())
        .unwrap();
    use gremlin_drivers::events::{DEVICE_CONNECTED, DEVICE_DISCONNECTED};
    for action in [DEVICE_DISCONNECTED, DEVICE_CONNECTED, DEVICE_DISCONNECTED] {
        assert!(engine.test_fakes().source.send_device_change(stick, action));
    }
    assert!(eventually(&engine, || engine
        .sources
        .gate_sources()
        .sticks
        .is_empty()));
    assert_eq!(
        engine.told.cant_send_changes(),
        before,
        "nothing re-read before the hot-plug timer"
    );
    // Real time: the hot-plug timer runs on it (bounded, 3 s).
    let pause = gremlin_core::sync::Event::new();
    let mut waited = Duration::ZERO;
    while engine.told.cant_send_changes() == before && waited < Duration::from_secs(3) {
        engine.wake_pump();
        pause.wait_timeout(Duration::from_millis(25));
        waited += Duration::from_millis(25);
    }
    assert!(
        engine.told.cant_send_changes() > before,
        "what can't be sent may have changed"
    );
    let after = engine.told.cant_send_changes();
    // Well past another timer: the burst made one update.
    gremlin_core::sync::Event::new().wait_timeout(Duration::from_millis(500));
    engine.told.turn();
    assert_eq!(engine.told.cant_send_changes(), after);
    assert_eq!(after, before + 1);
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(&dir);
}

/// `_forget_unplugged` with the store's and HidHide's owners: at a scan that unplugs
/// devices, a HidHide link whose device has no module file and isn't plugged in is
/// forgotten; one whose device has a module file is kept (D-02-GL243-FORGET).
#[test]
fn an_unplugged_device_without_a_module_file_loses_its_hidhide_link() {
    let (runtime, engine, dir) = runtime_engine("forget");
    let folder = dir
        .join(MODULES_FOLDER)
        .join(gremlin_core::modules::folder_name_for("Test Stick"));
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join(MODULE_FILE), "{}").unwrap();
    fs::write(folder.join("device.json"), TEST_STICK_DEVICE).unwrap();
    let driver = gremlin_drivers::hidhide::FakeHidHide::default();
    let log = crate::runtime::device_env::HidHideLog::plain();
    let setup = gremlin_drivers::hidhide_setup::Setup::new(engine.sources.config(), &driver, &log);
    setup.save_links(&[
        ("HID_GONE".to_owned(), "Gone Stick".to_owned()),
        ("HID_KEPT".to_owned(), "Test Stick".to_owned()),
    ]);
    let stick = engine
        .source
        .devices()
        .into_iter()
        .position(|d| d.device_guid == gremlin_drivers::fakes::stick_guid())
        .unwrap();
    assert!(engine
        .test_fakes()
        .source
        .send_device_change(stick, gremlin_drivers::events::DEVICE_DISCONNECTED));
    let pause = gremlin_core::sync::Event::new();
    let mut waited = Duration::ZERO;
    while setup.load_links().unwrap().len() == 2 && waited < Duration::from_secs(3) {
        engine.wake_pump();
        engine.main_thread().run_pending();
        pause.wait_timeout(Duration::from_millis(25));
        waited += Duration::from_millis(25);
    }
    assert_eq!(
        setup.load_links().unwrap(),
        vec![("HID_KEPT".to_owned(), "Test Stick".to_owned())]
    );
    runtime.shutdown(Duration::from_secs(2));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_profile_load_passes_a_vjoy_read_back_as_input() {
    let (engine, dir) = engine("profile-changed");
    let vjoy = guid_text(&vjoy_guid(1));
    let gate = |engine: &Engine| {
        engine
            .modules
            .allows(&vjoy, InputType::JoystickButton, &InputId::Index(1))
    };
    assert!(!gate(&engine), "an unclaimed vJoy is dropped");
    let before = engine.told.cant_send_changes();
    let profile = profile_xml::read(
            "<profile version=\"16\"><inputs/><settings><startup-mode>Default</startup-mode>             <vjoy-input-id>1</vjoy-input-id></settings><library/>             <modes><mode>Default</mode></modes><devices/></profile>",
        )
        .unwrap();
    engine.profile_changed(&profile);
    assert!(gate(&engine), "a vJoy read back as an input passes");
    assert!(eventually(&engine, || engine.told.cant_send_changes() > before));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_config_change_reads_the_aliases_again() {
    let (engine, dir) = engine("config-changed");
    assert!(engine.sources.gate_sources().aliases.is_empty());
    let config = engine.sources.config();
    config
        .register(
            "devices",
            "display",
            "aliases",
            gremlin_core::config::PropertyType::List,
            gremlin_core::config::Value::Json(json!([["abc", "Mine"]])),
            "",
            serde_json::Map::new(),
            false,
        )
        .unwrap();
    let before = engine.told.cant_send_changes();
    engine.config_changed();
    assert_eq!(engine.sources.gate_sources().aliases.len(), 1);
    assert!(eventually(&engine, || engine.told.cant_send_changes() > before));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_burst_of_changes_sends_one_cant_send_notice() {
    let (engine, dir) = engine("burst");
    let before = engine.told.cant_send_changes();
    {
        // The pump thread can't take its turn while the driver queue is held.
        let _held = lock(&engine.receiver);
        for _ in 0..5 {
            engine.output.notify_cant_send();
        }
        assert_eq!(
            engine.told.cant_send_changes(),
            before,
            "none before the turn"
        );
    }
    assert!(eventually(&engine, || engine.told.cant_send_changes() > before));
    // Let any further turn happen, then count: five asks, one notice.
    engine.wake_pump();
    engine
        .pump_done_signal
        .wait_timeout(Duration::from_millis(200));
    assert_eq!(engine.told.cant_send_changes(), before + 1);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// PUMP-WAKE: the joystick events the program bus heard, and a signal set on each.
fn hear_joystick(
    engine: &Engine,
) -> (
    Arc<Mutex<Vec<Event>>>,
    Arc<Signal>,
    crate::program_bus::Guard,
) {
    let (seen, heard) = (Arc::<Mutex<Vec<Event>>>::default(), Arc::new(Signal::new()));
    let (sink, signal) = (Arc::clone(&seen), Arc::clone(&heard));
    let guard = engine.listen.connect_kind(
        crate::program_bus::Kind::Joystick,
        Arc::new(move |event: &Event| {
            lock(&sink).push(event.clone());
            signal.set();
        }),
    );
    (seen, heard, guard)
}

/// PUMP-WAKE: waits (real time, bounded) for the end of the pump's next pass, so the pump
/// thread is in its wait when the test sends.
fn pump_waiting(engine: &Engine) {
    engine.pump_done_signal.clear();
    assert!(
        engine.pump_done_signal.wait_timeout(Duration::from_secs(2)),
        "the pump made no pass"
    );
}

/// PUMP-WAKE (06 S100: each dill callback is handled at once): an
/// event the driver queues, with no wake from the engine, reaches the listeners at once,
/// not at the pump's next idle pass (up to 100 ms later on the old wait).
#[test]
#[allow(clippy::disallowed_methods, reason = "a test waits in real time")]
fn a_driver_event_reaches_the_listeners_without_waiting_for_the_idle_pass() {
    let (engine, dir) = engine("pump-wake");
    let (seen, heard, _guard) = hear_joystick(&engine);
    let stick = gremlin_drivers::fakes::stick_guid();
    let mut took = Vec::new();
    for round in 0..5u8 {
        pump_waiting(&engine);
        heard.clear();
        let sent = std::time::Instant::now();
        // The source's enqueue, as dill's callback does; no `wake_pump`.
        assert!(engine
            .test_fakes()
            .source
            .send_button(stick, 1, round % 2 == 0));
        assert!(heard.wait_timeout(Duration::from_secs(2)), "never heard");
        took.push(sent.elapsed());
    }
    took.sort();
    assert!(
        took[2] < Duration::from_millis(50),
        "the pump waited for its idle pass: {took:?}"
    );
    assert_eq!(lock(&seen).len(), 5);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// PUMP-WAKE: a burst the driver queues with no wake is handed on whole, in order, at once.
#[test]
#[allow(clippy::disallowed_methods, reason = "a test waits in real time")]
fn a_burst_of_driver_events_is_handed_on_in_order_at_once() {
    let (engine, dir) = engine("pump-burst");
    let (seen, _heard, _guard) = hear_joystick(&engine);
    let stick = gremlin_drivers::fakes::stick_guid();
    let values: Vec<i32> = (0..200).map(|i| i * 100 - 10_000).collect();
    pump_waiting(&engine);
    let sent = std::time::Instant::now();
    for &value in &values {
        assert!(engine
            .test_fakes()
            .source
            .deliver(stick, INPUT_AXIS, 1, value));
    }
    let pause = Signal::new();
    while lock(&seen).len() < values.len() && sent.elapsed() < Duration::from_secs(2) {
        pause.wait_timeout(Duration::from_millis(1));
    }
    let took = sent.elapsed();
    // The raw values rise, so the calibrated ones never fall when the order is kept.
    let got: Vec<f64> = lock(&seen)
        .iter()
        .map(|event| match event.value {
            InputValue::Axis(value) => value,
            ref other => panic!("not an axis value: {other:?}"),
        })
        .collect();
    assert_eq!(got.len(), values.len(), "every event handed on");
    assert!(
        got.windows(2).all(|w| w[0] <= w[1]),
        "out of order: {got:?}"
    );
    assert!(got[0] < got[got.len() - 1], "the values moved");
    assert!(
        took < Duration::from_millis(50),
        "the burst waited for the pump's idle pass: {took:?}"
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// PUMP-WAKE: shutdown ends the pump thread within its bound from the new wait, also when
/// the driver queue is full (the engine's wake is dropped; the queued events wake it).
#[test]
#[allow(clippy::disallowed_methods, reason = "a test waits in real time")]
fn shutdown_ends_the_pump_also_with_a_full_driver_queue() {
    let (engine, dir) = engine("pump-stop");
    let stick = gremlin_drivers::fakes::stick_guid();
    {
        // The pump can't take events while the queue is held: fill it.
        let _held = lock(&engine.receiver);
        let mut queued = 0;
        while engine
            .test_fakes()
            .source
            .deliver(stick, INPUT_BUTTON, 1, queued % 2)
        {
            queued += 1;
        }
        // Full now (an earlier wake may hold one place).
        assert!(queued >= 9_000, "the queue took only {queued}");
        let started = std::time::Instant::now();
        engine.pump_stop.store(true, Ordering::SeqCst);
        engine.wake_pump();
        assert!(
            started.elapsed() < Duration::from_millis(50),
            "the wake blocked"
        );
    }
    let started = std::time::Instant::now();
    assert!(engine.stop_pump(), "the pump did not end within its bound");
    assert!(started.elapsed() < PUMP_STOP_WAIT);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// `_on_key`: only the keys the Keyboard's input module claims enter the wiring (the key
/// loop-back profile's key 37 binding fires only when 37 is claimed).
#[test]
fn only_the_keys_the_keyboard_module_claims_enter_the_wiring() {
    for (claimed, fires) in [(30, false), (37, true)] {
        let (engine, dir) = behaviour_engine(&format!("key-gate-{claimed}"), KEY_LOOPBACK);
        // Saved after the engine read the modules: the Run start reads them again
        // (`module_bus.reload()`; behaviour walk A, 02 S43/S48).
        save_keyboard_module(&dir, &[claimed]);
        engine
            .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
            .unwrap()
            .unwrap();
        assert!(engine.deliver(stick_guid(), INPUT_BUTTON, 1, 1));
        let expected = if fires { json!([2]) } else { json!([]) };
        assert_eq!(
            engine.vjoy_out.read()["1"]["buttons"],
            expected,
            "key 37 with only key {claimed} claimed"
        );
        assert!(
            engine.table.key_pressed(37, false),
            "the input state still follows every key"
        );
        engine.shutdown();
        let _ = fs::remove_dir_all(&dir);
    }
}

#[test]
fn a_dropped_input_is_traced_with_the_devices_shown_name() {
    let (engine, dir) = engine("trace-label");
    let tracer =
        gremlin_core::trace::Tracer::new(Arc::new(engine.test_fakes().clock.clone()), None);
    engine.modules.trace_tap().set_tracer(tracer.clone());
    let stick =
        gremlin_core::trace::parse_uuid(&guid_text(&gremlin_drivers::fakes::stick_guid())).unwrap();
    tracer.set_tick(stick, gremlin_core::trace::Kind::Button, 5, true);
    tracer.set_enabled(true);
    assert!(engine.deliver(gremlin_drivers::fakes::stick_guid(), INPUT_BUTTON, 5, 1));
    let lines: Vec<(String, String)> = tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == gremlin_core::trace::WIRING)
        .map(|l| (l.control, l.detail))
        .collect();
    assert_eq!(
        lines,
        vec![(
            "Test Stick Button 5".to_owned(),
            "not claimed, dropped".to_owned()
        )]
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// 02 S151 (user 11a): the Input Monitor, Input Tester and Trace name a device by the one
/// rule through the open profile's owner: an unplugged stick by the name its profile
/// stored (not "Unknown device"), the Virtual button by its built-in name.
#[test]
fn the_monitor_names_an_unplugged_stick_by_the_one_rule() {
    const GONE: &str = "03357ca0-a6e3-11f1-8001-444553540000";
    let (engine, dir) = engine("monitor-rule");
    let w = crate::profile_host::tests::world("monitor-rule", 0);
    fs::write(
        w.dir.0.join("p.xml"),
        format!(
            "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs/><settings>\
                 <startup-mode>Last Active</startup-mode>\
                 <macro-default-delay>0.05</macro-default-delay></settings><library/>\
                 <modes><mode>Default</mode></modes><scripts/><devices><device>\
                 <device-id>{{{}}}</device-id><device-name> Stored Stick </device-name>\
                 </device></devices></profile>",
            GONE.to_uppercase()
        ),
    )
    .unwrap();
    w.host.load(&w.dir.0.join("p.xml")).unwrap();
    engine.set_open_profile(&w.host);
    let key = |guid: &str| gremlin_core::trace::parse_uuid(guid).unwrap();
    assert_eq!(engine.sources.shown_name(key(GONE)), "Stored Stick");
    assert_eq!(
        engine
            .sources
            .control_label(key(GONE), gremlin_core::trace::Kind::Axis, 2),
        "Stored Stick Y Axis"
    );
    assert_eq!(
        engine
            .sources
            .shown_name(key(gremlin_core::event::UUID_VIRTUAL)),
        "Virtual button"
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// The Monitor's and Trace's names are kept per device; the open profile's owner being
/// set, and a device list re-read, ask the rule again (a name shown before is not kept).
#[test]
fn the_open_profiles_owner_and_a_list_re_read_rename_a_shown_device() {
    const GONE: &str = "03357ca0-a6e3-11f1-8001-444553540000";
    let write_profile = |dir: &std::path::Path| {
        fs::write(
            dir.join("p.xml"),
            format!(
                "<?xml version=\"1.0\" ?><profile version=\"16\"><inputs/><settings>\
                     <startup-mode>Last Active</startup-mode>\
                     <macro-default-delay>0.05</macro-default-delay></settings><library/>\
                     <modes><mode>Default</mode></modes><scripts/><devices><device>\
                     <device-id>{{{}}}</device-id><device-name>Stored Stick</device-name>\
                     </device></devices></profile>",
                GONE.to_uppercase()
            ),
        )
        .unwrap();
        dir.join("p.xml")
    };
    let key = gremlin_core::trace::parse_uuid(GONE).unwrap();
    let id = gremlin_core::trace::uuid_text(key);
    // The owner set through the engine's own call.
    let (first, dir) = engine("names-owner");
    let w = crate::profile_host::tests::world("names-owner", 0);
    w.host.load(&write_profile(&w.dir.0)).unwrap();
    assert_eq!(first.sources.shown_name(key), id, "no owner yet: the id");
    first.set_open_profile(&w.host);
    assert_eq!(first.sources.shown_name(key), "Stored Stick");
    first.shutdown();
    let _ = fs::remove_dir_all(&dir);
    // The owner already there, a name kept from before: the hot-plug's re-read asks again.
    let (second, dir) = engine("names-hot-plug");
    let w = crate::profile_host::tests::world("names-hot-plug", 0);
    w.host.load(&write_profile(&w.dir.0)).unwrap();
    assert_eq!(second.sources.shown_name(key), id);
    let _ = second.open_profile.set(Arc::downgrade(&w.host));
    assert_eq!(
        second.sources.shown_name(key),
        id,
        "kept until a name can change"
    );
    EngineHotPlug(Arc::downgrade(&second)).device_change();
    assert_eq!(second.sources.shown_name(key), "Stored Stick");
    second.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// The engine's own tracer on the test clock, with the stick's axis 1 selected.
fn traced(engine: &Engine) -> (gremlin_core::trace::Tracer, gremlin_core::trace::DeviceKey) {
    let tracer =
        gremlin_core::trace::Tracer::new(Arc::new(engine.test_fakes().clock.clone()), None);
    engine.use_tracer(&tracer);
    let stick =
        gremlin_core::trace::parse_uuid(&guid_text(&gremlin_drivers::fakes::stick_guid())).unwrap();
    tracer.set_tick(stick, gremlin_core::trace::Kind::Axis, 1, true);
    (tracer, stick)
}

/// TRACE-WIRE (01 S179): an event the pump makes from a driver item carries the driver's
/// call time and the emit time while Timing is on, and none while it is off.
#[test]
fn the_pump_stamps_a_driver_event_only_while_timing_is_on() {
    let (engine, dir) = engine("timing-stamp");
    let (tracer, _) = traced(&engine);
    let seen: Arc<Mutex<Vec<Event>>> = Arc::default();
    let sink = Arc::clone(&seen);
    let _guard = engine.listen.connect_kind(
        crate::program_bus::Kind::Joystick,
        Arc::new(move |event: &Event| lock(&sink).push(event.clone())),
    );
    let stick = gremlin_drivers::fakes::stick_guid();
    assert!(engine.deliver(stick, INPUT_AXIS, 1, 1000));
    tracer.set_timing(true);
    tracer.set_enabled(true);
    assert!(engine.deliver(stick, INPUT_AXIS, 1, 2000));
    let events = lock(&seen).clone();
    assert_eq!(events.len(), 2);
    assert!(events[0].t_rx.is_none(), "Timing was off");
    let Some(gremlin_core::trace_timing::RxStamp(t0, t1)) = events[1].t_rx else {
        panic!("the pump gave the event no stamp");
    };
    assert!(t1 >= t0, "emit after the driver's call");
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// TRACE-WIRE (D-01-TRACE): a selected axis is traced RAW, the value as the driver sent it
/// with its calibrated value, before the claim gate (the watch compares with it).
#[test]
fn a_ticked_axis_is_traced_raw_with_its_driver_value() {
    let (engine, dir) = engine("trace-raw");
    let (tracer, _) = traced(&engine);
    tracer.set_enabled(true);
    let stick = gremlin_drivers::fakes::stick_guid();
    assert!(engine.deliver(stick, INPUT_AXIS, 1, 16000));
    assert!(
        engine.deliver(stick, INPUT_AXIS, 2, 16000),
        "axis 2 is not selected"
    );
    let lines: Vec<(String, String)> = tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == gremlin_core::trace::RAW)
        .map(|l| (l.control, l.detail))
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert_eq!(lines[0].0, "Test Stick X Axis");
    assert!(
        lines[0].1.starts_with("raw 16000  calibrated +0."),
        "{}",
        lines[0].1
    );
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// TRACE-WIRE (01 S150): the watch over the program's own devices, driver and input
/// module warns when the driver's poll and the last RAW value are apart for over a second.
#[test]
fn the_watch_over_the_program_warns_when_the_driver_and_the_events_are_apart() {
    let (engine, dir) = engine("trace-watch");
    let (tracer, stick_key) = traced(&engine);
    tracer.set_enabled(true);
    tracer.set_oos(stick_key, true);
    let stick = gremlin_drivers::fakes::stick_guid();
    let at_rest = gremlin_drivers::fakes::stick_axis_raw(0.1);
    assert!(engine.deliver(stick, INPUT_AXIS, 1, at_rest));
    let watch = gremlin_core::trace_watch::Watch::new(
        tracer.clone(),
        Arc::new(crate::trace_watch_env::AppWatchEnv {
            source: Arc::clone(&engine.source),
            sources: engine.sources.clone(),
            modules: engine.modules.clone(),
            output: engine.output.clone(),
        }),
    );
    let warnings = || -> Vec<(String, String)> {
        tracer
            .lines()
            .into_iter()
            .filter(|l| l.point == gremlin_core::trace::OUT_OF_STEP)
            .map(|l| (l.control, l.detail))
            .collect()
    };
    // The stick in step: the driver reads what the event said.
    engine
        .test_fakes()
        .source
        .set_axis_raw(stick, 1, gremlin_drivers::fakes::stick_axis_raw(0.1));
    watch.check(Some(0.0));
    watch.check(Some(3.0));
    assert!(warnings().is_empty(), "{:?}", warnings());
    // The driver now reads another value than the program was told.
    engine
        .test_fakes()
        .source
        .set_axis_raw(stick, 1, gremlin_drivers::fakes::stick_axis_raw(0.8));
    watch.check(Some(4.0));
    watch.check(Some(5.5));
    let got = warnings();
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, "Test Stick X Axis");
    assert!(got[0].1.starts_with("stick reads 0.8"), "{}", got[0].1);
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// TRACE-WIRE (01 S179): a Run start is a named phase on the tracer, so a stall that
/// ends the same way says what the input thread waited for.
#[test]
fn a_run_start_names_the_stall_it_caused() {
    use gremlin_core::trace_timing::{counter, RxStamp};
    let (engine, dir) = behaviour_engine("timing-phase", KEY_LOOPBACK);
    let (tracer, stick_key) = traced(&engine);
    tracer.set_timing(true);
    tracer.set_enabled(true);
    let before = counter();
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    SystemClock.sleep(Duration::from_millis(80));
    let device = guid_text(&gremlin_drivers::fakes::stick_guid());
    let mut event = Event::new(
        InputType::JoystickButton,
        InputId::Index(1),
        &device,
        InputValue::Button(true),
    );
    // Queued before the Run start, dispatched after it: the wait covers the phase.
    event.t_rx = Some(RxStamp(before, before + 1_000));
    tracer.timing_dispatch(&event);
    tracer.timing_begin(&event);
    tracer.timing_end();
    // A prompt event ends the stall episode, which writes its line.
    let mut next = event.clone();
    let now = counter();
    next.t_rx = Some(RxStamp(now, now));
    tracer.timing_dispatch(&next);
    tracer.timing_begin(&next);
    tracer.timing_end();
    let _ = stick_key;
    let lines: Vec<String> = tracer
        .lines()
        .into_iter()
        .filter(|l| l.point == gremlin_core::trace::TIMING && l.warning)
        .map(|l| l.detail)
        .collect();
    assert_eq!(lines.len(), 1, "{lines:?}");
    assert!(
        lines[0].ends_with("; waited for Run start)"),
        "{}",
        lines[0]
    );
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_vjoy_another_program_holds_is_told_once() {
    let (engine, dir) = engine("busy");
    let module = dir.join("modules").join("vJoy 1");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("module.json"), VJOY_MODULE).unwrap();
    fs::write(module.join("device.json"), VJOY_1_DEVICE).unwrap();
    engine.test_fakes().vjoy.set_busy(1, true);
    engine
        .output
        .run_started(gremlin_core::run_scope::RunScope::new());
    let errors = engine.told.errors();
    assert_eq!(errors.len(), 1, "told once: {errors:?}");
    assert!(errors[0].0.contains("vJoy 1"));
    engine.output.run_stopped();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}

/// SCRIPTS-FIN: a Run reads each script's load error from the one owner by the script's
/// id (the engine's own list here), retries one that failed (a start, then the Run's own
/// load: its top-level code runs twice), and writes a failure of its own back to it. The
/// same as the whole-program script test asks.
#[test]
fn a_run_reads_and_writes_a_scripts_load_error_by_id_in_the_one_owner() {
    const COUNTS_RUNS: &str =
        include_str!("../../../../../../test/behaviour/scripts/counts_runs.py");
    const FIRST: &str = "5d2e3f4a-6b7c-4d8e-9f0a-1b2c3d4e5f60";
    const SECOND: &str = "7f4a5b6c-8d9e-4fa0-b1c2-3d4e5f607182";
    let dir =
        std::env::temp_dir().join(format!("gremlin-app-script-errors-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let (counted, broken) = (dir.join("counted"), dir.join("broken"));
    for folder in [&counted, &broken] {
        fs::create_dir_all(folder).unwrap();
    }
    let script = counted.join("counts_runs.py");
    fs::write(&script, COUNTS_RUNS).unwrap();
    fs::write(counted.join("fail.flag"), "").unwrap();
    let still_broken = broken.join("broken.py");
    fs::write(&still_broken, "def (:\n").unwrap();
    let entry = |id: &str, path: &Path, name: &str| {
        format!(
            "<script id=\"{id}\"><property type=\"path\"><name>path</name><value>{}</value>\
                 </property><property type=\"string\"><name>name</name><value>{name}</value>\
                 </property></script>",
            path.display()
        )
    };
    let profile = format!(
            "<profile version=\"16\"><inputs/><settings><startup-mode>Default</startup-mode>\
             <macro-default-delay>0.05</macro-default-delay></settings><library/><modes><mode>Default</mode></modes><scripts>{}{}</scripts></profile>",
            entry(FIRST, &script, "Counted"),
            entry(SECOND, &still_broken, "Broken"),
        );
    let (engine, dir_again) = behaviour_engine("script-errors", &profile);
    let errors = Arc::clone(&lock(&engine.script_errors));
    // The profile load started both without anyone waiting; both say why they failed.
    let first_error = errors.load_error(FIRST);
    assert!(first_error.contains("RuntimeError"), "{first_error:?}");
    assert!(!errors.load_error(SECOND).is_empty());
    assert_eq!(errors.load_error("no-such-id"), "");
    // The first is fixed before the Run: retried (a run), then loaded (a second).
    fs::remove_file(counted.join("fail.flag")).unwrap();
    // The second is still broken at the Run: the Run does not start (gripe 22), the
    // reason is kept and told with the script's file name.
    let refused = engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap_err();
    assert!(
        refused.contains("Script 'broken.py' couldn't load: Syntax error"),
        "{refused}"
    );
    assert_eq!(fs::read_to_string(counted.join("runs.txt")).unwrap(), "xx");
    assert_eq!(errors.load_error(FIRST), "");
    assert!(errors.load_error(SECOND).contains("Syntax error"));
    // Mended, it loads and the Run starts.
    fs::write(&still_broken, "x = 1\n").unwrap();
    engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap();
    assert_eq!(errors.load_error(SECOND), "");
    // A failure of the Run's own load is written to the owner: the first fails at its
    // second load now.
    engine.on_input(Engine::stop_here, RUN_WAIT).unwrap();
    fs::write(counted.join("fail.flag"), "").unwrap();
    let refused = engine
        .on_input(|e: &Engine| e.start_here(None), RUN_WAIT)
        .unwrap()
        .unwrap_err();
    assert!(refused.contains("RuntimeError"), "{refused}");
    assert!(errors.load_error(FIRST).contains("RuntimeError"));
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
    let _ = fs::remove_dir_all(&dir_again);
}

#[test]
fn a_script_axis_by_linear_index_goes_through_the_output_module() {
    let (engine, dir) = engine("linear");
    let module = dir.join("modules").join("vJoy 1");
    fs::create_dir_all(&module).unwrap();
    fs::write(module.join("module.json"), VJOY_MODULE).unwrap();
    fs::write(module.join("device.json"), VJOY_1_DEVICE).unwrap();
    engine
        .output
        .run_started(gremlin_core::run_scope::RunScope::new());
    let script = gremlin_core::modules::ScriptVJoy::new(
        engine.output.clone(),
        Arc::new(|reason| panic!("the vJoy driver works: {reason}")),
    );
    // The third axis is claimed, the second is not.
    let third = script.device(1).axis(None, Some(3));
    third.set_value(0.5);
    script.device(1).axis(None, Some(2)).set_value(0.25);
    let out = engine.vjoy_out.read();
    assert!((out["1"]["axes"]["3"].as_f64().unwrap() - 0.5).abs() < 1e-3);
    assert!(out["1"]["axes"]["2"].as_f64().unwrap().abs() < 1e-3);
    assert!((third.value() - 0.5).abs() < 1e-3);
    engine.output.run_stopped();
    engine.shutdown();
    let _ = fs::remove_dir_all(&dir);
}
