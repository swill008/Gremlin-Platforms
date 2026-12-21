// SPDX-License-Identifier: GPL-3.0-only

//! The window's state over a fake backend: the program-thread results arrive in a chosen order
//! (the races the old program model had to survive), the fake clock moves by hand.

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use gremlin_core::screen_saver::Status;
use serde_json::{json, Value};

use super::*;
use crate::screen_saver_window::{InputDevice, ProgramInfo, PROGRAMS};

#[derive(Default)]
struct Fake {
    values: Mutex<HashMap<String, Value>>,
    traces: Mutex<Vec<String>>,
    logs: Mutex<Vec<(String, String)>>,
    calls: Mutex<Vec<String>>,
    now: Mutex<f64>,
    status: Mutex<Option<Status>>,
    /// `set` raises this ("Type: message") when it is set.
    set_error: Mutex<Option<String>>,
    wake_save_ok: Mutex<Option<bool>>,
    manager_missing: Mutex<bool>,
}

impl Fake {
    fn traces(&self) -> Vec<String> {
        self.traces.lock().unwrap().clone()
    }
    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
    fn put(&self, name: &str, value: Value) {
        self.values.lock().unwrap().insert(name.into(), value);
    }
    fn advance(&self, s: f64) {
        *self.now.lock().unwrap() += s;
    }
    fn call(&self, what: &str) {
        self.calls.lock().unwrap().push(what.into());
    }
}

impl ScreenSaverBackend for Fake {
    fn setup(&self) {
        self.call("setup");
    }
    fn value(&self, name: &str) -> Value {
        self.values
            .lock()
            .unwrap()
            .get(name)
            .cloned()
            .unwrap_or(Value::Null)
    }
    fn set(&self, name: &str, value: &Value) -> Result<(), String> {
        self.call(&format!("set {name}"));
        let set_error = self.set_error.lock().unwrap().clone();
        if let Some(error) = set_error {
            return Err(error);
        }
        self.put(name, value.clone());
        Ok(())
    }
    fn save_wake(&self, stored: &Value) -> bool {
        self.call("save_wake");
        if *self.wake_save_ok.lock().unwrap() == Some(false) {
            return false;
        }
        self.put(crate::screen_saver_window::WAKE_PC, stored.clone());
        true
    }
    fn changed(&self) {
        self.call("changed");
    }
    fn snapshot_changed(&self) {
        self.call("snapshot_changed");
    }
    fn set_ignored_names(&self, which: &str, names: &[String]) {
        self.call(&format!("ignored {which} {names:?}"));
    }
    fn trace(&self, text: &str) {
        self.traces.lock().unwrap().push(text.into());
    }
    fn log(&self, level: &str, text: &str) {
        self.logs.lock().unwrap().push((level.into(), text.into()));
    }
    fn status(&self) -> Option<Status> {
        self.call("status");
        self.status.lock().unwrap().clone()
    }
    fn test_remaining(&self) -> i64 {
        0
    }
    fn pending_device_names(&self) -> Vec<String> {
        Vec::new()
    }
    fn helper_message(&self) -> String {
        String::new()
    }
    fn log_exception(&self, text: &str, error: &str) {
        self.logs
            .lock()
            .unwrap()
            .push(("exception".into(), format!("{text} | {error}")));
    }
    fn trace_lines(&self) -> Option<Vec<String>> {
        self.call("trace_lines");
        Some(Vec::new())
    }
    fn second_of_day(&self, _t: f64) -> i64 {
        self.call("second_of_day");
        0
    }
    fn now_local(&self) -> LocalTime {
        LocalTime {
            year: 2026,
            month: 12,
            day: 11,
            hour: 16,
            minute: 27,
            second: 5,
        }
    }
    fn monotonic(&self) -> f64 {
        *self.now.lock().unwrap()
    }
    fn start_test(&self) {
        self.call("start_test");
    }
    fn cancel_test(&self) {
        self.call("cancel_test");
    }
    fn retry_devices(&self) {
        self.call("retry_devices");
    }
    fn try_again(&self) {
        self.call("try_again");
    }
    fn ensure_helper(&self) {
        self.call("ensure_helper");
    }
    fn save_devices(&self, rows: &[Value]) -> bool {
        self.put(
            crate::screen_saver_window::DEVICES,
            Value::Array(rows.to_vec()),
        );
        true
    }
    fn wake_manager(&self) -> bool {
        self.call("wake_manager");
        if *self.manager_missing.lock().unwrap() {
            self.logs
                .lock()
                .unwrap()
                .push(("exception".into(), "no manager for Wake PC".into()));
            self.traces.lock().unwrap().push("<log: no manager>".into());
            return false;
        }
        true
    }
    fn wake_tab(&self, open: bool) {
        self.call(&format!("wake_tab {open}"));
    }
    fn scan_devices(&self, _stop: Arc<AtomicBool>) -> DevicesResult {
        DevicesResult::Found(Vec::new())
    }
    fn input_devices(&self) -> Option<Vec<InputDevice>> {
        Some(Vec::new())
    }
    fn list_requests(&self, _which: &str) -> RequestsResult {
        RequestsResult::Rows(Vec::new())
    }
    fn set_ignored(&self, _name: &str, _ignored: bool, _kind: &str) -> (bool, String) {
        (true, String::new())
    }
}

fn program(name: &str, ignored: bool) -> ProgramInfo {
    ProgramInfo {
        name: name.into(),
        kind: "PROCESS".into(),
        ignored,
        ..ProgramInfo::default()
    }
}

fn keyboard(id: &str, name: &str) -> InputDevice {
    InputDevice {
        physical_id: id.into(),
        name: name.into(),
        kinds: vec!["keyboard".into()],
    }
}

#[test]
fn scan_finishing_after_the_window_closed_keeps_the_list() {
    let be = Fake::default();
    be.put(
        "devices",
        json!([{"key": "k1", "name": "Pad", "instance_ids": ["HID\\VID_1&PID_2\\1"],
                "rate": 5.0, "choice": "automatic", "last_seen": "2026-12-11T10:00:00"}]),
    );
    let mut st = ScreenSaverState::new(&be);
    st.set_open(&be, true);
    st.refresh_devices(&be);
    let jobs = st.take_jobs();
    let Job::Devices(stop) = &jobs[0] else {
        panic!("devices job")
    };
    assert!(!stop.load(Ordering::SeqCst));
    // The window closes while the scan reads: the thread sees the stop and hands back
    // Stopped (the old program: None), after the close.
    st.set_open(&be, false);
    assert!(stop.load(Ordering::SeqCst));
    st.take_emits();
    st.take(&be, Done::Devices(DevicesResult::Stopped));
    assert!(!st.scanning_devices());
    assert_eq!(st.devices_message(), "");
    assert_eq!(st.take_emits(), vec![Sig::Busy, Sig::Devices]);
    assert_eq!(be.traces().last().unwrap(), "Message shown: ");
    // The remembered row is still there.
    assert_eq!(st.device_views(&be).len(), 1);
}

#[test]
fn a_second_refresh_while_one_runs_is_refused_and_only_one_result_shows() {
    let be = Fake::default();
    let mut st = ScreenSaverState::new(&be);
    st.refresh_devices(&be);
    st.refresh_devices(&be);
    assert_eq!(st.take_jobs().len(), 1);
    assert!(be
        .traces()
        .contains(&"Refresh Devices pressed: a check is already running".to_string()));
    st.take(
        &be,
        Done::Devices(DevicesResult::Found(vec![(
            "Pad".into(),
            "HID\\VID_045E&PID_028E\\1".into(),
            120.0,
        )])),
    );
    assert_eq!(st.devices_message(), "Checked 16:27 \u{b7} 1 found");
    // Requests: the same for Refresh Programs.
    st.refresh(&be, PROGRAMS);
    st.refresh(&be, PROGRAMS);
    assert_eq!(st.take_jobs().len(), 1);
    assert!(be
        .traces()
        .contains(&"Refresh Programs pressed: a check is already running".to_string()));
    // Reopening while an old read still runs: one read, one more after it (the newest).
    st.wake_tab_open(&be, true);
    st.devices_changed();
    st.devices_changed();
    assert_eq!(st.take_jobs().len(), 1);
    st.take(&be, Done::InputDevices(Some(vec![keyboard("A", "Old")])));
    assert_eq!(st.take_jobs().len(), 1, "one more read after the first");
    st.take(&be, Done::InputDevices(Some(vec![keyboard("B", "New")])));
    assert!(st.take_jobs().is_empty());
    let names: Vec<String> = st
        .wake_views()
        .iter()
        .map(|v| v["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, vec!["New"]);
}

#[test]
fn the_status_poll_during_a_scan_leaves_the_scan_alone() {
    let be = Fake::default();
    let mut st = ScreenSaverState::new(&be);
    st.set_open(&be, true);
    st.refresh_devices(&be);
    st.refresh(&be, SYSTEM);
    let jobs = st.take_jobs();
    st.take_emits();
    // Three polls while both read.
    for _ in 0..3 {
        st.refresh_status(&be);
    }
    assert_eq!(st.take_emits(), vec![Sig::Status; 3]);
    assert!(st.scanning_devices() && st.scanning_system());
    assert!(st.take_jobs().is_empty());
    assert_eq!(jobs.len(), 2);
    st.take(&be, Done::Requests(SYSTEM, RequestsResult::Rows(vec![])));
    assert!(!st.scanning_system() && st.scanning_devices());
    assert_eq!(
        st.message(SYSTEM),
        "Checked 16:27 \u{b7} Nothing is asking Windows to keep the PC awake."
    );
}

#[test]
fn the_in_use_timer_racing_a_press() {
    let be = Fake::default();
    be.put(
        "wake-pc",
        json!([{"id": "K", "name": "Keys", "kinds": ["keyboard"], "ticked": true, "how": "you"}]),
    );
    let mut st = ScreenSaverState::new(&be);
    st.wake_tab_open(&be, true);
    st.take_timer();
    st.on_activity(&be, "K", be.monotonic());
    let first = st.take_timer();
    let TimerReq::Start { ms, generation } = first[0] else {
        panic!("armed")
    };
    assert_eq!(ms, 2001);
    // The timer fires just as a press comes in: the press is handled first and moves the
    // highlight's end; the queued tick then finds nothing ended and re-arms.
    be.advance(1.9);
    st.on_press(&be, "K", "keyboard", be.monotonic());
    assert!(st.take_timer().is_empty(), "the timer runs: no new arming");
    st.expire_in_use(&be, generation);
    assert!(st.wake_views()[0]["inUse"].as_bool().unwrap());
    let TimerReq::Start {
        ms: again,
        generation: g2,
    } = st.take_timer()[0]
    else {
        panic!("re-armed")
    };
    assert_eq!(again, 2001);
    // A stale tick (the first arming) does nothing.
    be.advance(3.0);
    st.expire_in_use(&be, generation);
    assert!(st.wake_views()[0]["inUse"].as_bool().unwrap());
    st.expire_in_use(&be, g2);
    assert!(!st.wake_views()[0]["inUse"].as_bool().unwrap());
    assert_eq!(st.take_timer(), vec![TimerReq::Stop]);
    // Closing the tab while armed: a late tick does nothing.
    st.on_activity(&be, "K", be.monotonic());
    let TimerReq::Start { generation: g3, .. } = st.take_timer()[0] else {
        panic!("armed")
    };
    st.wake_tab_open(&be, false);
    st.expire_in_use(&be, g3);
    assert!(!st.in_use_active());
}

#[test]
fn set_ignored_while_a_requests_read_runs() {
    let be = Fake::default();
    let mut st = ScreenSaverState::new(&be);
    st.refresh(&be, PROGRAMS);
    st.take(
        &be,
        Done::Requests(
            PROGRAMS,
            RequestsResult::Rows(vec![program("game.exe", false)]),
        ),
    );
    st.take_jobs();
    // A second read starts, then the switch is pressed.
    st.refresh(&be, PROGRAMS);
    st.set_ignored(&be, "game.exe", true, "");
    let jobs = st.take_jobs();
    assert_eq!(jobs.len(), 2);
    assert_eq!(st.pending_ignore(), "game.exe");
    // The read finishes first with what Windows had before the change...
    st.take(
        &be,
        Done::Requests(
            PROGRAMS,
            RequestsResult::Rows(vec![program("game.exe", false)]),
        ),
    );
    assert!(!st.is_ignored("game.exe", ""));
    // ... then the change lands and the row follows it.
    st.take(
        &be,
        Done::Ignore {
            name: "game.exe".into(),
            kind: "PROCESS".into(),
            ignored: true,
            ok: true,
            error: String::new(),
        },
    );
    assert!(st.is_ignored("game.exe", ""));
    assert!(st.is_ignored("game.exe", "PROCESS"));
    assert_eq!(
        st.message(PROGRAMS),
        "game.exe is ignored: it no longer keeps the display on."
    );
    // A second press while one change runs goes back at once.
    st.set_ignored(&be, "game.exe", false, "PROCESS");
    st.take_jobs();
    st.set_ignored(&be, "game.exe", true, "PROCESS");
    assert!(st.take_jobs().is_empty());
    assert!(be
        .traces()
        .contains(&"Ignore for game.exe (PROCESS) not sent: another change is running".into()));
    // The other order: the change first, then a read with Windows' new state.
    st.take(
        &be,
        Done::Ignore {
            name: "game.exe".into(),
            kind: "PROCESS".into(),
            ignored: false,
            ok: false,
            error: "Access denied".into(),
        },
    );
    assert_eq!(st.message(PROGRAMS), "Access denied");
    assert!(st.is_ignored("game.exe", ""));
}

#[test]
fn a_job_that_cannot_start_reads_as_python_said() {
    let be = Fake::default();
    let mut st = ScreenSaverState::new(&be);
    st.refresh_devices(&be);
    let job = st.take_jobs().remove(0);
    st.take(&be, job.no_start());
    assert_eq!(st.devices_message(), "The devices check couldn't start.");
    assert_eq!(job.thread_name(), "Screen Saver Mode devices");
    assert_eq!(
        Job::Requests(SYSTEM).thread_name(),
        "Screen Saver Mode system"
    );
}

#[test]
fn settings_go_through_the_backend_and_trace() {
    let be = Fake::default();
    let mut st = ScreenSaverState::new(&be);
    st.set_clamped(&be, crate::screen_saver_window::CONTROLLER_MOVEMENT, 80);
    assert_eq!(be.value("controller-movement-pct"), json!(50));
    assert_eq!(be.traces().last().unwrap(), "Movement needed: 50 %");
    st.take_emits();
    st.set_clamped(&be, crate::screen_saver_window::CONTROLLER_MOVEMENT, 99);
    assert_eq!(st.take_emits(), vec![Sig::Settings]);
    assert!(st.set_wait(
        &be,
        "setSaverWaitText",
        crate::screen_saver_window::SAVER_WAIT,
        "2"
    ));
    assert_eq!(ScreenSaverState::saver_wait_text(&be), "2");
    assert!(!st.set_wait(
        &be,
        "setSaverWaitText",
        crate::screen_saver_window::SAVER_WAIT,
        "soon"
    ));
    st.set_bool(&be, crate::screen_saver_window::ENABLED, true);
    assert!(ScreenSaverState::enabled(&be));
    assert!(be.calls().iter().filter(|c| *c == "changed").count() >= 3);
}

fn away_status() -> Status {
    Status {
        last_away: Some(gremlin_core::screen_saver::LastAway {
            off_s: 120.0,
            wakes: 1,
            start: 1000.0,
            end: 1100.0,
            devices_off: 0,
            devices_back: 0,
        }),
        ..Status::default()
    }
}

#[test]
fn last_time_away_reads_the_trace_and_the_local_time_each_time_the_row_is_read() {
    // The old program read `trace.recent_lines()` and `_second_of_day` whenever the row was built,
    // not once per status read.
    let be = Fake::default();
    *be.status.lock().unwrap() = Some(away_status());
    let mut st = ScreenSaverState::new(&be);
    st.refresh_status(&be);
    let reads = |be: &Fake| {
        let calls = be.calls();
        (
            calls.iter().filter(|c| *c == "trace_lines").count(),
            calls.iter().filter(|c| *c == "second_of_day").count(),
        )
    };
    assert_eq!(reads(&be), (0, 0), "the status read doesn't build the row");
    let _ = st.status_rows(&be);
    assert_eq!(reads(&be), (1, 2));
    let _ = st.status_rows(&be);
    assert_eq!(reads(&be), (2, 4), "each read of the rows reads them again");
}

#[test]
fn a_failed_save_logs_the_slot_and_changes_nothing_else() {
    let be = Fake::default();
    *be.set_error.lock().unwrap() = Some("file: disk full".into());
    let mut st = ScreenSaverState::new(&be);
    st.take_emits();
    let name = crate::screen_saver_window::ENABLED;
    st.set_bool(&be, name, true);
    st.set_hold_controller(&be, true);
    st.set_clamped(&be, crate::screen_saver_window::DEVICES_WAIT, 30);
    assert!(!st.set_wait(
        &be,
        "setSaverWaitText",
        crate::screen_saver_window::SAVER_WAIT,
        "2"
    ));
    let errors: Vec<String> = be
        .logs
        .lock()
        .unwrap()
        .iter()
        .filter(|(level, _)| level == "error")
        .map(|(_, text)| text.clone())
        .collect();
    assert_eq!(
        errors,
        vec![
            "setEnabled raised: file: disk full",
            "setHoldController raised: file: disk full",
            "setDevicesWaitS raised: file: disk full",
            "setSaverWaitText raised: file: disk full",
        ]
    );
    // The old program raised before `_changed`: no change call, no signal.
    assert!(!be.calls().contains(&"changed".to_string()));
    assert!(st.take_emits().is_empty());
}

#[test]
fn a_failed_wake_list_save_is_the_backends_to_log_and_sends_no_signal() {
    let be = Fake::default();
    *be.wake_save_ok.lock().unwrap() = Some(false);
    let mut st = ScreenSaverState::new(&be);
    st.wake_tab_open(&be, true);
    st.take(&be, Done::InputDevices(Some(vec![keyboard("A", "Kbd")])));
    st.take_emits();
    st.set_wake_ticked(&be, "A", true);
    assert!(be.calls().contains(&"save_wake".to_string()));
    assert!(!be.calls().contains(&"changed".to_string()));
    assert!(!st.take_emits().contains(&Sig::WakeRows));
    // The state logs nothing itself: `_log.exception` with its traceback is the backend's.
    assert!(be.logs.lock().unwrap().is_empty());
}

#[test]
fn the_wake_tab_looks_up_the_manager_before_its_trace_line() {
    let be = Fake::default();
    *be.manager_missing.lock().unwrap() = true;
    let mut st = ScreenSaverState::new(&be);
    st.wake_tab_open(&be, true);
    let traces = be.traces();
    assert_eq!(traces, vec!["<log: no manager>", "Wake PC tab opened"]);
    // Without a manager the listeners are not set.
    assert!(!be.calls().contains(&"wake_tab true".to_string()));
    st.wake_tab_open(&be, false);
    assert!(!be.calls().contains(&"wake_tab false".to_string()));
    assert_eq!(be.traces().last().unwrap(), "Wake PC tab closed");
}

#[test]
fn rows_that_cannot_be_built_raise_out_of_the_result_slot() {
    let be = Fake::default();
    let mut st = ScreenSaverState::new(&be);
    st.refresh(&be, PROGRAMS);
    st.take_emits();
    st.take(
        &be,
        Done::Requests(
            PROGRAMS,
            RequestsResult::Raised("bad value: bad row".into()),
        ),
    );
    assert!(!st.scanning_programs());
    assert_eq!(
        be.logs.lock().unwrap().last().unwrap(),
        &(
            "error".to_string(),
            "_take_requests raised: bad value: bad row".to_string()
        )
    );
    // The old program's slot raised after clearing the flag: no message, no trace, no signal.
    assert_eq!(st.message(PROGRAMS), "");
    assert!(st.take_emits().is_empty());
    assert_eq!(be.traces(), vec!["Refresh Programs pressed"]);
}
