// SPDX-License-Identifier: GPL-3.0-only

//! The main window's own glue over the owners (fakes only).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use std::sync::atomic::{AtomicUsize, Ordering};

use gremlin_core::notices::MainThread;
use gremlin_core::search_index::Callback;

use super::*;
use crate::main_health::tests::{index_over, replace_open, rows, FakeFacts, Queue};

/// Health: the engine's `state.health` reads the program's count, and a change of Health's
/// results is queued to the main thread and told as `healthChanged` once per change.
#[test]
fn health_count_reaches_the_engine_and_a_change_reaches_the_backend() {
    let dir =
        std::env::temp_dir().join(format!("gremlin-app-mainwin-health-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let engine = crate::test_mode::Engine::with(
        &dir,
        Arc::new(crate::runtime::main_jobs::MainJobs::default()),
        None,
    )
    .unwrap();
    let facts = FakeFacts::new(true);
    let made = index_over(&facts, rows(facts.as_ref(), "open"), Vec::new());
    let broken = made.count.count();
    assert!(
        broken > 0,
        "the fixture has bindings whose output is not found"
    );
    let main = Arc::new(Queue::default());
    let told = Arc::new(AtomicUsize::new(0));
    let emit: Callback = {
        let told = Arc::clone(&told);
        Arc::new(move || {
            told.fetch_add(1, Ordering::SeqCst);
        })
    };
    wire_health(
        &made.count,
        Some(&engine),
        Arc::clone(&main) as Arc<dyn MainThread>,
        emit,
    );
    assert_eq!(engine.state()["health"], broken);
    replace_open(&made, Vec::new());
    assert_eq!(
        engine.state()["health"],
        0,
        "the engine reads the live count"
    );
    assert_eq!(
        told.load(Ordering::SeqCst),
        0,
        "queued, not told on the changing thread"
    );
    main.drain();
    assert!(
        told.load(Ordering::SeqCst) >= 1,
        "healthChanged reached the window"
    );
    engine.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}

/// `input_devices` (the old program's `device_initialization.input_devices`): the physical devices and the
/// vJoy devices the open profile marks as inputs; a device that is not plugged in is named by
/// the one naming rule, not "".
#[test]
fn input_devices_follow_the_profiles_vjoy_as_input_and_unplugged_names_are_looked_up() {
    let w = crate::program_screens::tests::world("mainwin-devices");
    let list = Arc::clone(w.runtime.devices().unwrap());
    let host = crate::profile_host::tests::world("mainwin-devices", 0);
    let devices = AppDevices {
        list: Arc::clone(&list),
        profile: Arc::clone(&host.host),
        controls: None,
    };
    let vjoy_ids = |rows: &[DeviceRow]| -> Vec<i64> {
        rows.iter()
            .filter(|r| r.vjoy_id > 0)
            .map(|r| r.vjoy_id)
            .collect()
    };
    let physical = devices.physical_devices().unwrap().len();
    let plain = devices.input_devices().unwrap();
    assert_eq!(
        plain.len(),
        physical,
        "a new profile marks no vJoy as input"
    );
    assert!(vjoy_ids(&plain).is_empty());
    host.host
        .with_open(|model| model.edit_settings(|s| s.set_vjoy_as_input(1, true)));
    let marked = devices.input_devices().unwrap();
    assert_eq!(vjoy_ids(&marked), [1], "vJoy 1 is an input now");
    assert_eq!(marked.len(), physical + 1);
    // An unplugged device is named by the one naming rule (02 S151) for the open profile, the
    // same as every screen shows; nothing knows this one, so "Unnamed device" (the rule's last step).
    let unknown = "{AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE}";
    assert_eq!(
        devices.shown_name(unknown).unwrap(),
        host.host.device_name(unknown, "")
    );
    assert_eq!(devices.shown_name(unknown).unwrap(), "Unnamed device");
    w.finish();
}

/// The window's side of a device change (`Backend`), the Backend object's own signals
/// unheard: only the rules and the Run matter here.
struct Object;

impl gremlin_ui::main_window::hosts::BackendObject for Object {
    fn js_callable(&self, _: &str) -> bool {
        false
    }
    fn js_call_list(&self) -> gremlin_ui::main_window::backend::JsResult {
        gremlin_ui::main_window::backend::JsResult::default()
    }
    fn js_call_run(&self, _: &str, _: &str) -> gremlin_ui::main_window::backend::JsResult {
        gremlin_ui::main_window::backend::JsResult::default()
    }
    fn emit_own(&self, _: &str, _: &[String]) {}
    fn emit_ui(&self, _: &str) {}
    fn set_ui_mode(&self, _: &str) {}
    fn call(&self, _: &str, _: &Value) -> Value {
        serde_json::json!({"ok": null})
    }
}

/// 02 S32 (the old device-change listener): a stick
/// plugged in or unplugged through the fake driver reaches the hot-plug, which tells the window
/// on the main thread once per change; the Backend's rule then follows Options > Device change
/// behavior over the real Run: Reload stops the Run and runs it again, Ignore leaves it, Stop
/// (stored "Disable") stops it.
#[test]
fn a_plug_or_unplug_reaches_the_window_and_the_run_follows_device_change_behavior() {
    use gremlin_ui::backends::main_backend::{RunPort, RustBackendLink};
    use gremlin_ui::main_window::backend::BackendRules;
    use gremlin_ui::main_window::hosts::BackendLink;

    const WAIT: std::time::Duration = std::time::Duration::from_secs(10);
    let w = crate::program_screens::tests::world("mainwin-devchange");
    // Options > Device change behavior is a registered option; the test world doesn't register it.
    let here = w.dir.display().to_string();
    gremlin_core::settings_registry::register_with(&w.config, &here, &here).unwrap();
    let engine = Arc::clone(w.runtime.engine().unwrap());
    let host = crate::profile_host::tests::world("mainwin-devchange", 0);
    host.host.open_new();
    let window = Arc::new(crate::main_run::tests::FakeWindow::default());
    let run = crate::main_run::MainRun::new(crate::main_run::MainRunParts {
        engine: Some(Arc::clone(&engine)),
        profile: Arc::clone(&host.host),
        holds: Arc::new(HighlightHolds::new(Arc::clone(&w.clock))),
        window: Arc::clone(&window) as _,
        waits: Arc::default(),
        clock: Arc::clone(&w.clock),
        significance: Arc::default(),
        notices: Arc::clone(&w.notices),
        modes: crate::mode_manager::tests::manager("mainwin-devchange"),
        run_watch: Arc::new(|| {}),
        shown_name: Arc::new(|_, name| name.to_owned()),
    });
    let link = RustBackendLink::new(MainPorts {
        profile: Arc::new(AppProfile(Arc::clone(&host.host))),
        run: Arc::clone(&run) as _,
        program: Arc::new(AppProgram {
            version: String::new(),
            exe: String::new(),
            root: w.dir.clone(),
            data_folder: w.dir.display().to_string(),
            profiles_dir: w.dir.join("profiles"),
            scripts_dir: w.dir.join("scripts"),
            config: Arc::clone(&w.config),
            profile: Arc::clone(&host.host),
            script_path: Mutex::new(Vec::new()),
            restart_on_exit: Arc::default(),
            held: crate::layout_pages::HeldSlot::default(),
            test_mode: false,
        }),
        config: Arc::clone(&w.config) as Arc<dyn ConfigOwner>,
        notices: Arc::clone(&w.notices),
        facts: gremlin_ui::main_window::hosts::facts(),
    });
    let rules = BackendRules::new();
    // What the Run told the window since the last look (`on_run_started`, `on_run_stopped`).
    let run_calls = || -> Vec<String> {
        assert!(engine.wait_input(WAIT), "the input thread is stuck");
        engine.main_thread().run_pending();
        std::mem::take(&mut *lock(&window.calls))
            .into_iter()
            .filter(|c| c.starts_with("on_run_"))
            .collect()
    };

    // The wiring under test: the main thread is this test's queue.
    let main = Arc::new(Queue::default());
    let told = Arc::new(AtomicUsize::new(0));
    let on_thread: Arc<Mutex<Vec<std::thread::ThreadId>>> = Arc::default();
    let change: Arc<dyn Fn(&str) + Send + Sync> = {
        let (told, on_thread) = (Arc::clone(&told), Arc::clone(&on_thread));
        Arc::new(move |_: &str| {
            lock(&on_thread).push(std::thread::current().id());
            told.fetch_add(1, Ordering::SeqCst);
        })
    };
    wire_device_change(
        Some(&engine),
        Arc::clone(&main) as Arc<dyn MainThread>,
        change,
    );
    // Waits (real time: the hot-plug's 0.2 s timer, bounded) for the window to be told, then
    // gives each change to the Backend's rule as `main_backend::device_change` does.
    let device_changed = |before: usize| {
        let pause = gremlin_core::sync::Event::new();
        for _ in 0..200 {
            main.drain();
            if told.load(Ordering::SeqCst) > before {
                break;
            }
            pause.wait_timeout(std::time::Duration::from_millis(25));
        }
        let now = told.load(Ordering::SeqCst);
        assert!(now > before, "the device change reached the window");
        for _ in before..now {
            rules
                .device_change(&mut *link.host(&Object), "")
                .expect("the Backend's _device_change");
        }
        now
    };
    let set_behavior = |value: &str| {
        w.config
            .set(
                "global",
                "general",
                "device-change-behavior",
                gremlin_core::config::Value::Text(value.to_owned()),
            )
            .unwrap();
    };

    rules
        .activate_gremlin(&mut *link.host(&Object), true)
        .unwrap();
    assert_eq!(run_calls(), [r#"on_run_started [true,""]"#]);
    assert!(run.is_running());

    // Reload (the default): stops and runs again.
    set_behavior("Reload");
    let fakes = engine.test_fakes();
    let second = fakes.source.plug("Second Stick", 7301, 2, 8, 0);
    let seen = device_changed(0);
    assert_eq!(
        run_calls(),
        ["on_run_stopped []", r#"on_run_started [true,""]"#],
        "Reload ran the profile again"
    );
    assert!(run.is_running());
    assert!(
        lock(&on_thread)
            .iter()
            .all(|id| *id == std::thread::current().id()),
        "the window hears it on the main thread, not the hot-plug's"
    );

    // Ignore: the Run goes on.
    set_behavior("Ignore");
    assert!(fakes.source.unplug(second));
    let seen = device_changed(seen);
    assert!(run_calls().is_empty(), "Ignore left the Run alone");
    assert!(run.is_running());

    // Stop (stored "Disable"): the Run stops.
    set_behavior("Disable");
    let _third = fakes.source.plug("Third Stick", 7302, 2, 8, 0);
    device_changed(seen);
    assert_eq!(run_calls(), ["on_run_stopped []"], "Stop stopped the Run");
    assert!(!run.is_running());

    w.finish();
}

/// A profile that isn't XML reads as "not XML" (so the "could not start" details say "unreadable
/// file", 20 a #2), and a disk error as the profile's data, not a program error. Fails on the
/// old code: both were `MainError::Internal` ("internal").
#[test]
fn a_broken_or_unreadable_profile_is_not_a_program_error() {
    use gremlin_core::profile_model::ProfileLoadError;
    assert_eq!(
        issue(ProfileLoadError::NotXml("x".into())).what(),
        "not XML"
    );
    assert_eq!(
        issue(ProfileLoadError::Disk("x".into())).what(),
        "profile data"
    );
    assert_eq!(
        issue(ProfileLoadError::Other("x".into())).what(),
        "internal"
    );
}

/// PLG-RUNNING: the Run's start/stop hook tells the plugins' windows (`RunningChanged`), so a
/// plugin window's `profileRunning` signals. Fails on the old code: the hook only told the live
/// device states, so no `RunningChanged` was ever sent.
#[test]
fn a_run_start_or_stop_tells_the_plugin_windows() {
    use gremlin_ui::plugins_port::{listen, PortEvent};
    let told = Arc::new(AtomicUsize::new(0));
    let weak = Arc::downgrade(&told);
    listen(Box::new(move |event| {
        let Some(told) = weak.upgrade() else {
            return false;
        };
        if event == PortEvent::RunningChanged {
            told.fetch_add(1, Ordering::SeqCst);
        }
        true
    }));
    program_run_watch()();
    assert!(told.load(Ordering::SeqCst) >= 1, "RunningChanged was told");
}

/// EDBACK gap (C cleanup): the main window's mode pick is told on the hub as `ModeShown`, once
/// per change, on the main thread after the call that made it (not inside it). Fails on the
/// old code: nothing told it.
#[test]
fn the_shown_mode_is_told_on_the_hub_after_the_call_that_changed_it() {
    use gremlin_core::notices::hub::Hub;
    use gremlin_core::notices::{Delivery, Notice, Topic};
    let main = Arc::new(Queue::default());
    let hub: Arc<dyn NoticeHub> = Arc::new(Hub::new(
        Arc::clone(&main) as Arc<dyn gremlin_core::notices::MainThread>
    ));
    let told = Arc::new(AtomicUsize::new(0));
    let heard = Arc::clone(&told);
    hub.subscribe(
        Topic::ModeShown,
        Delivery::Direct,
        Arc::new(move |_: &Notice| {
            heard.fetch_add(1, Ordering::SeqCst);
        }),
    );
    let follower = mode_shown_follower(
        Arc::clone(&hub),
        Arc::clone(&main) as Arc<dyn gremlin_core::notices::MainThread>,
    );
    follower();
    assert_eq!(
        told.load(Ordering::SeqCst),
        0,
        "queued, not inside the call"
    );
    main.drain();
    assert_eq!(told.load(Ordering::SeqCst), 1);
}

// ---- the start's recovery dialog (04 S94; the damaged-file study's R1 and R2) ------------------

/// An earlier session's copy of the Untitled profile, written as `bytes`, in the world's recovery
/// folder.
fn untitled_copy(w: &crate::profile_host::tests::World, bytes: &[u8]) -> PathBuf {
    let key =
        gremlin_core::fingerprint::profile_recovery_key("", &crate::profile_host::tests::cwd());
    let folder = w.dir.0.join("recovery");
    std::fs::create_dir_all(&folder).unwrap();
    let file = folder.join(format!("{key}.json"));
    std::fs::write(&file, bytes).unwrap();
    file
}

/// R1 (the lead's words; W3's `Offer.warning`): a copy read with a byte that isn't UTF-8 reaches
/// the window's offer with the shared sentence, which the dialog shows; a copy that read cleanly
/// has none. FAILS on ea1c74c7f: the offer the window got held path, name and savedAt only.
#[test]
fn a_recovery_copy_read_with_a_replaced_byte_reaches_the_window_with_the_shared_warning() {
    let w = crate::profile_host::tests::world("mainwin-offer-warning", 0);
    let port = AppProfile(Arc::clone(&w.host));
    untitled_copy(
        &w,
        b"{\"path\": \"\", \"savedAt\": \"2026-12-24T07:00:00\", \"xml\": \"<profile>Caf\xE9</profile>\"}",
    );
    assert_eq!(
        port.recovery_offer_for(None),
        Some(serde_json::json!({
            "path": "",
            "name": "Untitled",
            "savedAt": "2026-12-24T07:00:00",
            "warning": gremlin_core::error::CHARACTERS_REPLACED_SENTENCE,
        }))
    );
    untitled_copy(
        &w,
        b"{\"path\": \"\", \"savedAt\": \"2026-12-24T07:00:00\", \"xml\": \"<profile/>\"}",
    );
    assert_eq!(
        port.recovery_offer_for(None),
        Some(serde_json::json!({"path": "", "name": "Untitled", "savedAt": "2026-12-24T07:00:00"}))
    );
}

/// R2 (the lead's words; W3's `take_set_aside`): an unreadable copy is kept aside, and the
/// window's check says so with W3's sentence, once: `{setAside}` alone when there is no copy to
/// offer, so the start's dialog shows it. FAILS on ea1c74c7f: the check gave nothing, and the
/// sentence went to the log only.
#[test]
fn an_unreadable_recovery_copy_kept_aside_reaches_the_window_once() {
    let w = crate::profile_host::tests::world("mainwin-offer-aside", 0);
    let port = AppProfile(Arc::clone(&w.host));
    let damaged = untitled_copy(&w, b"{not json");
    let got = port.recovery_offer_for(None);
    let aside: Vec<PathBuf> = std::fs::read_dir(damaged.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    assert_eq!(aside.len(), 1, "{aside:?}");
    assert!(
        aside[0].to_string_lossy().contains(" (couldn't be read "),
        "{aside:?}"
    );
    assert_eq!(
        got,
        Some(serde_json::json!({"setAside": [format!(
            "A recovery copy couldn't be read and was kept as {}.",
            aside[0].display()
        )]}))
    );
    assert_eq!(port.recovery_offer_for(None), None, "said once");
}
