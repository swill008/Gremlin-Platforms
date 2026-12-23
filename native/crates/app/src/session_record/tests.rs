// SPDX-License-Identifier: GPL-3.0-only

//! 13 S148: the recording. Each test fails on the old code: `session_record` did not exist
//! (none of these compile there), so nothing was ever recorded.

use super::*;

use std::time::UNIX_EPOCH;

use gremlin_core::clock::{SystemClock, VirtualClock};
use gremlin_core::session_file::parse_line;
use serde_json::json;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("gp-session-record-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    dir
}

fn clock_at(secs: u64) -> Arc<VirtualClock> {
    Arc::new(VirtualClock::new(
        UNIX_EPOCH + Duration::from_secs(secs),
        Duration::from_secs(1000),
    ))
}

fn lines(path: &Path) -> Vec<Entry> {
    fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(|line| parse_line(line).unwrap())
        // Other tests' wirings may feed the global tap meanwhile: keep only this file's devices.
        .filter(|entry| match entry {
            Entry::Input { device, .. } => device == "{STICK}" || device == "{KEYBOARD}",
            _ => true,
        })
        .collect()
}

fn button(device: &str, index: u32, value: f64, keyboard: bool) -> EventSeen {
    EventSeen {
        t_ms: 0,
        device: device.into(),
        device_name: "Test Stick".into(),
        kind: "button".into(),
        index,
        value,
        keyboard,
    }
}

fn seen<'a>(call: &'a str, args: &'a Value) -> CallSeen<'a> {
    CallSeen {
        caller: "gremlin-ctl",
        call,
        args,
        took: Duration::from_micros(1500),
        result: "ok",
    }
}

/// Start opens a session file whose first line says what it holds; an input event, a call
/// and a window action are written with their times since the start; stop answers the
/// count and the seconds. A second start while one runs is `busy`; a stop with none
/// running is `not_ready`.
#[test]
fn a_recording_holds_the_inputs_calls_and_window_actions_in_order() {
    let _turn = lock(&TEST_TURN);
    let dir = folder("order");
    let clock = clock_at(1_766_417_400);
    let started = start_on(&dir, true, "2.0.7", Arc::clone(&clock) as Arc<dyn Clock>).unwrap();
    assert!(started.path.starts_with(&dir));
    assert_eq!(
        started.ends_at,
        UNIX_EPOCH + Duration::from_secs(1_766_417_400) + LIMIT
    );
    let again = start_on(&dir, true, "2.0.7", Arc::new(SystemClock)).unwrap_err();
    assert_eq!(again.code, Code::Busy);
    clock.step(Duration::from_millis(250));
    InputTap.event(&button("{STICK}", 3, 1.0, false));
    clock.step(Duration::from_millis(100));
    let args = json!({"id": "tools.options"});
    call_seen(&seen("window.open", &args));
    let none = json!({});
    call_seen(&seen("run.start", &none));
    call_seen(&seen("session.record", &json!({"stop": true})));
    clock.step(Duration::from_secs(2));
    let done = stop().unwrap();
    assert!(done.entries >= 3, "{done:?}");
    assert!((done.seconds - 2.35).abs() < 1e-9, "{done:?}");
    let entries = lines(&done.path);
    match &entries[0] {
        Entry::Header {
            format,
            note,
            test_mode,
            program_version,
            ..
        } => {
            assert_eq!(format, session_file::FORMAT);
            assert!(note.contains("what was pressed"));
            assert!(*test_mode);
            assert_eq!(program_version, "2.0.7");
        }
        other => panic!("the first line is the header: {other:?}"),
    }
    assert_eq!(
        entries[1],
        Entry::Input {
            t_ms: 250,
            device: "{STICK}".into(),
            control: "button 3".into(),
            value: 1.0
        }
    );
    assert_eq!(
        entries[2],
        Entry::Window {
            t_ms: 350,
            call: "window.open".into(),
            args
        }
    );
    match &entries[3] {
        Entry::Call {
            t_ms,
            call,
            caller,
            result,
            ms,
            ..
        } => {
            assert_eq!((*t_ms, call.as_str()), (350, "run.start"));
            assert_eq!((caller.as_str(), result.as_str()), ("gremlin-ctl", "ok"));
            assert!((ms - 1.5).abs() < 1e-9);
        }
        other => panic!("the call: {other:?}"),
    }
    assert_eq!(entries.len(), 4, "session.* calls are not recorded");
    assert_eq!(stop().unwrap_err().code, Code::NotReady);
    let _ = fs::remove_dir_all(&dir);
}

/// Nothing is recorded unless recording was started: events and calls write nothing and the
/// run observer is not hooked.
#[test]
fn nothing_is_recorded_unless_started() {
    let _turn = lock(&TEST_TURN);
    let dir = folder("idle");
    InputTap.event(&button("{STICK}", 1, 1.0, false));
    call_seen(&seen("run.start", &json!({})));
    assert!(lock(&STATE).is_none());
    assert!(!RECORDING.load(Ordering::SeqCst));
    assert!(!dir.exists(), "no file was made");
}

/// Outside test mode the Keyboard's events are not recorded (setting 42) and a call off the
/// safe list keeps its argument names only; in test mode a key is recorded as `key N`.
#[test]
fn outside_test_mode_keys_and_unsafe_values_are_left_out() {
    let _turn = lock(&TEST_TURN);
    let dir = folder("privacy");
    let clock = clock_at(1_766_417_401);
    start_on(&dir, false, "2.0.7", Arc::clone(&clock) as Arc<dyn Clock>).unwrap();
    InputTap.event(&button("{KEYBOARD}", 30, 1.0, true));
    let typed = json!({"window": "Options", "text": "my secret"});
    call_seen(&seen("window.type", &typed));
    let normal = stop().unwrap();
    let entries = lines(&normal.path);
    assert_eq!(
        entries.len(),
        2,
        "header and the window action: {entries:?}"
    );
    let Entry::Window { args, .. } = &entries[1] else {
        panic!("{entries:?}");
    };
    assert!(!args.to_string().contains("my secret"), "{args}");
    clock.step(Duration::from_secs(1));
    start_on(&dir, true, "2.0.7", Arc::clone(&clock) as Arc<dyn Clock>).unwrap();
    InputTap.event(&button("{KEYBOARD}", 30, 1.0, true));
    let test = stop().unwrap();
    let entries = lines(&test.path);
    let Entry::Input { control, .. } = &entries[1] else {
        panic!("{entries:?}");
    };
    assert_eq!(control, "key 30");
    let _ = fs::remove_dir_all(&dir);
}

/// At most five recordings are kept: starting a sixth removes the oldest; other files in
/// the diagnostics folder stay.
#[test]
fn only_the_newest_five_recordings_are_kept() {
    let _turn = lock(&TEST_TURN);
    let dir = folder("kept");
    fs::create_dir_all(&dir).unwrap();
    let old: Vec<String> = (0..5)
        .map(|i| format!("session-20200101-00000{i}.jsonl"))
        .collect();
    for name in &old {
        fs::write(dir.join(name), "{}\n").unwrap();
    }
    fs::write(dir.join("Gremlin-diagnostics.zip"), "zip").unwrap();
    let started = start_on(
        &dir,
        true,
        "2.0.7",
        clock_at(1_766_417_402) as Arc<dyn Clock>,
    )
    .unwrap();
    stop().unwrap();
    assert!(!dir.join(&old[0]).exists(), "the oldest went");
    for name in &old[1..] {
        assert!(dir.join(name).exists(), "{name} stays");
    }
    assert!(started.path.exists());
    assert!(dir.join("Gremlin-diagnostics.zip").exists());
    let _ = fs::remove_dir_all(&dir);
}

/// Past the 30-minute limit nothing more is written, and stop answers at most 1,800 s.
#[test]
fn nothing_is_written_past_the_limit() {
    let _turn = lock(&TEST_TURN);
    let dir = folder("limit");
    let clock = clock_at(1_766_417_403);
    start_on(&dir, true, "2.0.7", Arc::clone(&clock) as Arc<dyn Clock>).unwrap();
    InputTap.event(&button("{STICK}", 1, 1.0, false));
    clock.step(LIMIT + Duration::from_secs(1));
    InputTap.event(&button("{STICK}", 1, 0.0, false));
    let done = stop().unwrap();
    assert!(done.entries >= 1, "{done:?}");
    assert!((done.seconds - 1800.0).abs() < 1e-9, "{done:?}");
    let _ = fs::remove_dir_all(&dir);
}

/// Through the control API: with `wire`'s observer a dispatched call is recorded while a
/// recording runs, and not once it stopped.
#[test]
fn wired_calls_are_recorded_through_the_api_observer() {
    let _turn = lock(&TEST_TURN);
    let dir = folder("wired");
    let api = ControlApi::new(Arc::new(SystemClock) as Arc<dyn Clock>, || true, "test");
    wire(&api);
    start_on(
        &dir,
        true,
        "2.0.7",
        clock_at(1_766_417_404) as Arc<dyn Clock>,
    )
    .unwrap();
    assert_eq!(api.dispatch("hello", None)["ok"], json!(true));
    let done = stop().unwrap();
    api.dispatch("hello", None);
    let entries = lines(&done.path);
    assert_eq!(entries.len(), 2, "{entries:?}");
    let Entry::Call { call, result, .. } = &entries[1] else {
        panic!("{entries:?}");
    };
    assert_eq!((call.as_str(), result.as_str()), ("hello", "ok"));
    let _ = fs::remove_dir_all(&dir);
}

// Fails on the old code (01 S225): the recording's observer was told of every call while
// nothing recorded, so each call read the clock; now it is not listening and none is read.
#[test]
fn an_idle_recording_costs_a_call_no_clock_reads() {
    use std::sync::atomic::AtomicUsize;
    struct Counting(AtomicUsize);
    impl Clock for Counting {
        fn now(&self) -> std::time::SystemTime {
            SystemClock.now()
        }
        fn monotonic(&self) -> Duration {
            self.0.fetch_add(1, Ordering::SeqCst);
            SystemClock.monotonic()
        }
        fn sleep(&self, duration: Duration) {
            SystemClock.sleep(duration);
        }
        fn wait_timeout(&self, event: &gremlin_core::sync::Event, duration: Duration) -> bool {
            SystemClock.wait_timeout(event, duration)
        }
        fn call_after(
            &self,
            name: &str,
            delay: Duration,
            f: gremlin_core::clock::TimerFn,
        ) -> gremlin_core::threads::TimerHandle {
            SystemClock.call_after(name, delay, f)
        }
    }
    let _turn = lock(&TEST_TURN);
    let reads_with = |add: bool| {
        let clock = Arc::new(Counting(AtomicUsize::new(0)));
        let api = ControlApi::new(clock.clone(), || true, "test");
        if add {
            wire(&api);
        }
        let before = clock.0.load(Ordering::SeqCst);
        api.dispatch("hello", None);
        clock.0.load(Ordering::SeqCst) - before
    };
    assert_eq!(reads_with(true), reads_with(false));
}
