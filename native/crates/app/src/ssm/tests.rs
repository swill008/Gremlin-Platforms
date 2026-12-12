// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's one instance: what a test gets (always the fakes), the runtime's start
//! and quit calls, and the device-change slots under concurrent use. The program's calls
//! themselves (`start`, `shutdown`, the hooks, the tray) are golden-tested over Python in
//! `gremlin_ui::backends::screen_saver::program`.

use std::sync::atomic::AtomicUsize;
use std::time::Duration;

use gremlin_core::clock::VirtualClock;
use gremlin_core::sync::Event;

use super::*;
use crate::runtime::main_jobs::MainJobs;

const KEYS: [&str; 29] = [
    "enabled",
    "listening",
    "idle_s",
    "windows_idle_s",
    "saver_wait_s",
    "saver_windows_wait_s",
    "saver_from_windows",
    "saver_fired",
    "saver_remaining_s",
    "saver_problem",
    "off_wait_s",
    "off_windows_wait_s",
    "off_from_windows",
    "off_fired",
    "off_remaining_s",
    "off_problem",
    "keeping_off",
    "wakes",
    "wake_count",
    "waiting_for_devices",
    "last_away",
    "hold",
    "hold_program",
    "hold_device",
    "problem",
    "last_reset_by",
    "last_reset_kind",
    "last_reset_age_s",
    "program_input_per_min",
];

fn folder(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("ssm_app_{tag}_{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

fn build(live: Option<bool>, tag: &str) -> Arc<Ssm> {
    Ssm::build(
        Arc::new(VirtualClock::starting_now()),
        Arc::new(MainJobs::default()),
        live,
        &folder(tag),
    )
}

#[test]
fn state_has_pythons_keys_in_order_and_the_mode_is_off() {
    let ssm = build(None, "state");
    let v = ssm.state();
    let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
    assert_eq!(keys, KEYS.to_vec());
    assert_eq!(v["enabled"], false);
    assert_eq!(v["listening"], false);
    assert_eq!(v["last_away"], Value::Null);
}

/// The safety proof: whatever a test asks for, it gets the fakes. Normal mode's request
/// (`live`, with or without hooks) under a cargo test builds no `WinApi`, no `RawListener` and
/// no `RealDisablerSeams`: no display can be turned off, no screen saver started, no raw input
/// registered and no elevated helper launched.
#[test]
fn a_test_never_gets_the_real_windows_layer() {
    assert!(under_test());
    for live in [None, Some(false), Some(true)] {
        let ssm = build(live, "layer");
        assert_eq!(ssm.layer(), Layer::Fakes, "{live:?}");
        // The fakes' answers: nothing in front, no screen saver, a listener that never listens.
        assert!(!ssm.windows().foreground_is_own());
        assert_eq!(ssm.windows().screen_saver_path(), Ok(String::new()));
        assert_eq!(ssm.windows().start_screen_saver("x.scr"), Ok(false));
        // The helper is never launched: its start is refused at once.
        let got: Arc<Mutex<Option<(bool, String)>>> = Arc::default();
        let done = Arc::new(Event::new());
        let (g, d) = (Arc::clone(&got), Arc::clone(&done));
        ssm.disabler().start_helper(Box::new(move |ok, error| {
            *lock(&g) = Some((ok, error.to_owned()));
            d.set();
        }));
        assert!(done.wait_timeout(Duration::from_secs(10)));
        let (ok, error) = lock(&got).clone().expect("answered");
        assert!(!ok);
        assert!(error.contains(NO_HELPER), "{error}");
        assert!(!ssm.disabler().helper_running());
        ssm.stop_helper();
    }
}

#[derive(Default)]
struct Program {
    calls: Mutex<Vec<&'static str>>,
}

impl SsmProgram for Program {
    fn start(&self) {
        lock(&self.calls).push("start");
    }
    fn shutdown(&self) {
        lock(&self.calls).push("shutdown");
    }
}

#[test]
fn the_runtime_part_starts_and_ends_the_programs_calls() {
    let ssm = build(None, "part");
    let part = part(&ssm);
    // Without the program's calls (the headless test mode) start does nothing, stop ends the mode.
    part.start().expect("start");
    part.stop(Duration::from_secs(1)).expect("stop");
    let program = Arc::new(Program::default());
    ssm.set_program(Arc::clone(&program) as Arc<dyn SsmProgram>);
    part.start().expect("start");
    part.stop(Duration::from_secs(1)).expect("stop");
    assert_eq!(*lock(&program.calls), vec!["start", "shutdown"]);
}

#[test]
fn device_change_calls_the_connected_slots_in_order_until_disconnected() {
    let ssm = build(None, "slots");
    let seen: Arc<Mutex<Vec<u8>>> = Arc::default();
    let (a, b) = (Arc::clone(&seen), Arc::clone(&seen));
    let first = ssm.connect_device_change(Arc::new(move || lock(&a).push(1)));
    let _second = ssm.connect_device_change(Arc::new(move || lock(&b).push(2)));
    ssm.device_change();
    ssm.disconnect_device_change(first);
    ssm.device_change();
    assert_eq!(*lock(&seen), vec![1, 2, 2]);
}

/// Race: device changes arrive (the hot-plug timer thread) while slots connect and disconnect
/// (start and quit on the main thread). Nothing deadlocks, a slot may run itself (a slot that
/// connects another one), and once disconnected a slot is never called again.
#[test]
fn device_changes_during_connect_and_disconnect_never_deadlock() {
    let ssm = build(None, "race");
    let stop = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let fired = Arc::new(AtomicUsize::new(0));
    let emitter = {
        let (ssm, stop) = (Arc::clone(&ssm), Arc::clone(&stop));
        threads::start(
            "test device changes",
            move || {
                while !stop.load(Ordering::SeqCst) {
                    ssm.device_change();
                }
            },
            None,
        )
        .expect("thread")
    };
    for _ in 0..200 {
        let f = Arc::clone(&fired);
        let inner = Arc::clone(&ssm);
        let id = ssm.connect_device_change(Arc::new(move || {
            f.fetch_add(1, Ordering::SeqCst);
            // A slot that touches the slots itself (connect then disconnect) does not deadlock.
            let nested = inner.connect_device_change(Arc::new(|| {}));
            inner.disconnect_device_change(nested);
        }));
        ssm.disconnect_device_change(id);
    }
    stop.store(true, Ordering::SeqCst);
    assert!(emitter.wait(Duration::from_secs(10)), "the emitter ended");
    let after = fired.load(Ordering::SeqCst);
    ssm.device_change();
    assert_eq!(
        fired.load(Ordering::SeqCst),
        after,
        "no slot after disconnect"
    );
}
