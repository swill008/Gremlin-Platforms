// SPDX-License-Identifier: GPL-3.0-only

//! Mirrors `test/unit/test_ssm_core.py` (names kept where a test is ported) under a
//! VirtualClock stepped one second per tick.

use super::*;
use crate::clock::VirtualClock;
use std::time::Duration;

#[derive(Default)]
struct ApiState {
    path: String,
    saver_wait: i64,
    display_wait: i64,
    idle: f64,
    display_flag: bool,
    busy: bool,
    locked: bool,
    started: Vec<String>,
    powered_off: usize,
    foreground: String,
    saver_running: bool,
    own_in_front: bool,
    names: HashMap<u64, String>,
    name_calls: Vec<u64>,
    physical: HashMap<u64, String>,
    physical_calls: Vec<u64>,
    wait_reads: usize,
    start_fails: bool,
    off_error: Option<String>,
    raw_parts: Vec<(u64, String)>,
    raw_parts_error: Option<String>,
    paths: HashMap<u64, String>,
}

struct FakeApi(Mutex<ApiState>);

impl FakeApi {
    fn new() -> Self {
        Self(Mutex::new(ApiState {
            path: r"C:\Windows\System32\Mystify.scr".into(),
            saver_wait: 60,
            display_wait: 120,
            idle: 0.5,
            ..ApiState::default()
        }))
    }
    fn s(&self) -> std::sync::MutexGuard<'_, ApiState> {
        lock(&self.0)
    }
    fn off(&self) -> usize {
        self.s().powered_off
    }
    fn started(&self) -> usize {
        self.s().started.len()
    }
    fn actions(&self) -> usize {
        let s = self.s();
        s.started.len() + s.powered_off
    }
}

impl WindowsApi for FakeApi {
    fn screen_saver_path(&self) -> Result<String, String> {
        Ok(self.s().path.clone())
    }
    fn screen_saver_wait_s(&self) -> Result<i64, String> {
        let s = self.s();
        Ok(if s.path.is_empty() { 0 } else { s.saver_wait })
    }
    fn display_off_wait_s(&self) -> Result<i64, String> {
        let mut s = self.s();
        s.wait_reads += 1;
        Ok(s.display_wait)
    }
    fn windows_idle_s(&self) -> f64 {
        self.s().idle
    }
    fn display_required(&self) -> bool {
        self.s().display_flag
    }
    fn screen_saver_running(&self) -> bool {
        self.s().saver_running
    }
    fn foreground_is_own(&self) -> bool {
        self.s().own_in_front
    }
    fn fullscreen_busy(&self) -> bool {
        self.s().busy
    }
    fn locked(&self) -> bool {
        self.s().locked
    }
    fn start_screen_saver(&self, path: &str) -> Result<bool, String> {
        let mut s = self.s();
        s.started.push(path.into());
        Ok(!s.start_fails)
    }
    fn power_off_displays(&self) -> Result<(), String> {
        let mut s = self.s();
        if let Some(error) = s.off_error.clone() {
            return Err(error);
        }
        s.powered_off += 1;
        Ok(())
    }
    fn foreground_program(&self) -> String {
        self.s().foreground.clone()
    }
    fn device_name(&self, handle: u64) -> String {
        let mut s = self.s();
        s.name_calls.push(handle);
        s.names.get(&handle).cloned().unwrap_or_default()
    }
    fn device_physical_id(&self, handle: u64) -> String {
        let mut s = self.s();
        s.physical_calls.push(handle);
        s.physical.get(&handle).cloned().unwrap_or_default()
    }
    fn raw_input_parts(&self) -> Result<Vec<(u64, String)>, String> {
        let s = self.s();
        match &s.raw_parts_error {
            Some(e) => Err(e.clone()),
            None => Ok(s.raw_parts.clone()),
        }
    }
    fn device_path(&self, handle: u64) -> String {
        self.s().paths.get(&handle).cloned().unwrap_or_default()
    }
}

#[derive(Default)]
struct ListenerState {
    started: usize,
    stopped: usize,
    fail: bool,
    armed: Vec<f64>,
    polls: Vec<f64>,
    watching: bool,
    reason: String,
    notify: String,
    /// Called at each start and stop, with the listener's own lock let go.
    probe: Option<Arc<dyn Fn() + Send + Sync>>,
}

#[derive(Default)]
struct FakeListener(Mutex<ListenerState>);

impl FakeListener {
    fn call_probe(&self) {
        let probe = lock(&self.0).probe.clone();
        if let Some(probe) = probe {
            probe();
        }
    }
}

impl Listener for FakeListener {
    fn start(&self) -> Result<(), String> {
        self.call_probe();
        let mut s = lock(&self.0);
        s.started += 1;
        if s.fail {
            Err(if s.reason.is_empty() {
                "input hooks are off".into()
            } else {
                s.reason.clone()
            })
        } else {
            Ok(())
        }
    }
    fn stop(&self) {
        self.call_probe();
        lock(&self.0).stopped += 1;
    }
    fn listening(&self) -> bool {
        let s = lock(&self.0);
        !s.fail && s.started > s.stopped
    }
    fn notify_error(&self) -> String {
        lock(&self.0).notify.clone()
    }
    fn arm_timer(&self, delay_s: f64) -> bool {
        lock(&self.0).armed.push(delay_s);
        true
    }
    fn arm_poll_timer(&self, delay_s: f64) -> bool {
        lock(&self.0).polls.push(delay_s);
        true
    }
    fn watch_controllers(&self, on: bool) -> bool {
        lock(&self.0).watching = on;
        true
    }
}

#[derive(Default)]
struct TrackerState {
    used: bool,
    name: String,
    configured: Vec<(i64, i64)>,
    ignored: Vec<String>,
    attached: bool,
    cleared: usize,
}

#[derive(Default)]
struct FakeTracker(Mutex<TrackerState>);

impl ControllerTracker for FakeTracker {
    fn configure(&self, movement_pct: i64, hold_s: i64) {
        lock(&self.0).configured.push((movement_pct, hold_s));
    }
    fn set_ignored(&self, ids: &[String]) {
        lock(&self.0).ignored = ids.to_vec();
    }
    fn in_use(&self) -> (bool, String) {
        let s = lock(&self.0);
        (s.used, s.name.clone())
    }
    fn attach(&self) {
        lock(&self.0).attached = true;
    }
    fn detach(&self) {
        lock(&self.0).attached = false;
    }
    fn clear(&self) {
        lock(&self.0).cleared += 1;
    }
}

type Lines = Arc<Mutex<Vec<(String, Option<SystemTime>)>>>;

struct Env {
    mode: ScreenSaverMode,
    api: Arc<FakeApi>,
    listener: Arc<FakeListener>,
    input: Arc<InputClock>,
    tracker: Arc<FakeTracker>,
    clock: VirtualClock,
    lines: Lines,
}

impl Env {
    fn new() -> Self {
        Self::with_trace(None)
    }

    /// `trace`: where the mode's trace calls go (none: the `lines` sink).
    fn with_trace(trace: Option<SsmTrace>) -> Self {
        // The process log must be installed before the mode logs (tests read it).
        crate::log::tests::test_log();
        let clock = VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(5000),
            Duration::from_secs(1000),
        );
        let shared: Arc<dyn Clock> = Arc::new(clock.clone());
        let api = Arc::new(FakeApi::new());
        let listener = Arc::new(FakeListener::default());
        let input = Arc::new(InputClock::new(shared.clone()));
        let tracker = Arc::new(FakeTracker::default());
        let lines: Lines = Arc::default();
        let sink = lines.clone();
        let trace = trace.unwrap_or_else(|| SsmTrace {
            line: Box::new(move |text, _ring, t| lock(&sink).push((text.to_owned(), t))),
            snapshot_changed: Box::new(|| {}),
        });
        let mode = ScreenSaverMode::new(
            shared,
            api.clone(),
            input.clone(),
            listener.clone(),
            Some(tracker.clone()),
            Arc::new(NoOutput),
            trace,
        );
        Self {
            mode,
            api,
            listener,
            input,
            tracker,
            clock,
            lines,
        }
    }

    fn run(&self, seconds: usize) {
        for _ in 0..seconds {
            self.clock.step(Duration::from_secs(1));
            self.mode.tick();
        }
    }

    fn adv(&self, seconds: f64) {
        self.clock.step(Duration::from_secs_f64(seconds));
    }

    fn st(&self) -> Status {
        self.mode.status()
    }

    fn has(&self, text: &str) -> bool {
        lock(&self.lines).iter().any(|(l, _)| l.contains(text))
    }

    fn input(&self) {
        self.input.note_input(false, None, "", false, false);
    }

    fn device(&self, handle: u64, kind: &str) {
        self.input
            .note_input(false, Some(handle), kind, false, false);
    }
}

fn on(saver: bool, saver_wait: i64, off: bool, off_wait: i64) -> Settings {
    Settings {
        enabled: true,
        screen_saver_on: saver,
        screen_saver_wait_s: saver_wait,
        power_off_on: off,
        power_off_wait_s: off_wait,
        ..Settings::default()
    }
}

fn both() -> Settings {
    on(true, 0, true, 0)
}

fn off_only(off_wait: i64) -> Settings {
    on(false, 0, true, off_wait)
}

fn approx(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-6
}

#[test]
fn test_off_starts_nothing() {
    let e = Env::new();
    e.mode.apply(&Settings::default());
    e.run(500);
    assert_eq!(lock(&e.listener.0).started, 0);
    assert!(!e.mode.running());
    assert_eq!(e.api.actions(), 0);
    assert!(!e.st().enabled);
}

#[test]
fn test_fires_once_per_idle_period() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    assert_eq!(lock(&e.listener.0).started, 1);
    assert!(e.mode.running());
    e.run(119);
    assert_eq!(e.api.off(), 0);
    assert!(approx(e.st().off_remaining_s, 1.0));
    e.run(1);
    assert_eq!(e.api.off(), 1);
    e.run(1000);
    assert_eq!(e.api.off(), 1);
    assert!(e.st().off_fired);
    assert!(e.api.s().started.is_empty());
}

#[test]
fn test_input_resets_the_countdown_and_fired() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(100);
    e.input();
    e.run(100);
    assert_eq!(e.api.off(), 0);
    e.run(20);
    assert_eq!(e.api.off(), 1);
    e.input();
    e.run(119);
    assert_eq!(e.api.off(), 1);
    e.run(1);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_own_input_does_not_reset() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(100);
    e.input.note_input(true, None, "", false, false);
    e.run(20);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_hold_blocks_and_restarts_countdown() {
    for (which, hold) in [
        (0, HOLD_LOCKED),
        (1, HOLD_FULLSCREEN),
        (2, HOLD_DISPLAY_REQUEST),
    ] {
        let e = Env::new();
        let set = |v: bool| {
            let mut s = e.api.s();
            match which {
                0 => s.locked = v,
                1 => s.busy = v,
                _ => s.display_flag = v,
            }
        };
        e.mode.apply(&both());
        e.run(50);
        set(true);
        e.run(300);
        assert_eq!(e.api.actions(), 0, "{hold}");
        let st = e.st();
        assert_eq!(st.hold, hold);
        assert!(st.off_remaining_s == 0.0 && st.saver_remaining_s == 0.0);
        set(false);
        e.run(59);
        assert_eq!(e.api.actions(), 0);
        e.run(1);
        assert_eq!((e.api.started(), e.api.off()), (1, 0));
        e.run(59);
        assert_eq!(e.api.off(), 0);
        e.run(1);
        assert_eq!(e.api.off(), 1);
    }
}

#[test]
fn test_fullscreen_hold_can_be_switched_off() {
    let e = Env::new();
    e.mode.apply(&Settings {
        hold_fullscreen: false,
        ..both()
    });
    e.api.s().busy = true;
    e.run(120);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_screen_saver_uses_windows_wait_and_path() {
    let e = Env::new();
    e.mode.apply(&on(true, 0, false, 0));
    let st = e.st();
    assert!(st.saver_wait_s == 60 && st.saver_windows_wait_s == 60 && st.saver_from_windows);
    e.run(60);
    assert_eq!(
        e.api.s().started,
        vec![r"C:\Windows\System32\Mystify.scr".to_owned()]
    );
    e.run(500);
    assert_eq!(e.api.off(), 0);
}

#[test]
fn test_override_replaces_windows_wait() {
    let e = Env::new();
    e.mode.apply(&off_only(30));
    let st = e.st();
    assert!(st.off_wait_s == 30 && st.off_windows_wait_s == 120 && !st.off_from_windows);
    e.run(30);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_windows_wait_read_again_when_countdown_starts() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    e.run(10);
    e.api.s().display_wait = 40;
    e.input();
    e.run(40);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_windows_never_stops_only_that_row() {
    let e = Env::new();
    e.api.s().display_wait = 0;
    e.mode.apply(&both());
    e.run(5000);
    assert_eq!(e.api.off(), 0);
    assert_eq!(e.api.s().started.len(), 1);
    let st = e.st();
    assert_eq!(st.off_problem, PROBLEM_WINDOWS_NEVER);
    assert!(st.saver_problem.is_empty() && st.problem.is_empty());
}

#[test]
fn test_no_screen_saver_stops_only_that_row_even_with_a_typed_time() {
    let e = Env::new();
    e.api.s().path.clear();
    e.mode.apply(&on(true, 10, true, 0));
    e.run(500);
    assert!(e.api.s().started.is_empty());
    assert_eq!(e.api.off(), 1);
    assert_eq!(e.st().saver_problem, PROBLEM_NO_SCREEN_SAVER);
}

#[test]
fn test_not_listening_does_nothing() {
    let e = Env::new();
    lock(&e.listener.0).fail = true;
    e.mode.apply(&both());
    e.run(500);
    assert_eq!(e.api.actions(), 0);
    assert_eq!(e.st().problem, PROBLEM_NOT_LISTENING);
    assert!(!e.st().listening);
}

#[test]
fn test_switching_off_stops_the_clock() {
    let e = Env::new();
    e.mode.apply(&both());
    e.mode.apply(&Settings::default());
    assert_eq!(lock(&e.listener.0).stopped, 1);
    e.run(500);
    assert_eq!(e.api.actions(), 0);
}

#[test]
fn test_status_idle_times() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(42);
    let st = e.st();
    assert!(approx(st.idle_s, 42.0) && approx(st.windows_idle_s, 0.5));
}

#[test]
fn test_status_off_shows_both_windows_times_and_reads_at_most_once_a_second() {
    let e = Env::new();
    let st = e.st();
    assert!(!st.enabled && st.saver_wait_s == 60 && st.off_wait_s == 120);
    let reads = e.api.s().wait_reads;
    e.st();
    e.st();
    assert_eq!(e.api.s().wait_reads, reads);
    e.adv(1.0);
    e.st();
    assert_eq!(e.api.s().wait_reads, reads + 1);
}

#[test]
fn test_last_reset_by_device_kind_and_program_rate() {
    let e = Env::new();
    e.api
        .s()
        .names
        .insert(0x1001, "G502 HERO Gaming Mouse".into());
    e.mode.apply(&both());
    e.device(0x1001, "mouse");
    e.run(3);
    let st = e.st();
    assert_eq!(
        (st.last_reset_by.as_str(), st.last_reset_kind.as_str()),
        ("G502 HERO Gaming Mouse", "mouse")
    );
    assert!(approx(st.last_reset_age_s, 3.0));
    for _ in 0..5 {
        e.input();
        e.adv(1.0);
    }
    e.mode.tick();
    let st = e.st();
    assert_eq!(
        (st.last_reset_kind.as_str(), st.program_input_per_min),
        ("program", 5)
    );
    e.run(61);
    assert_eq!(e.st().program_input_per_min, 0);
}

#[test]
fn test_device_name_looked_up_once_per_handle() {
    let e = Env::new();
    e.api.s().names.insert(7, "Keyboard".into());
    e.mode.apply(&both());
    for _ in 0..5 {
        e.device(7, "keyboard");
        e.run(1);
    }
    assert_eq!(e.api.s().name_calls, vec![7]);
}

#[test]
fn test_hold_program_named_for_fullscreen() {
    let e = Env::new();
    e.mode.apply(&both());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "StarCitizen.exe".into();
    }
    e.run(1);
    let st = e.st();
    assert_eq!(
        (st.hold.as_str(), st.hold_program.as_str()),
        (HOLD_FULLSCREEN, "StarCitizen.exe")
    );
    assert_eq!(
        e.mode.hold_now(),
        (HOLD_FULLSCREEN.into(), "StarCitizen.exe".into())
    );
    assert!(e.has("hold began: fullscreen (StarCitizen.exe)"));
}

#[test]
fn test_restart_line_names_same_mouse_as_last_traced() {
    let e = Env::new();
    e.api.s().names.insert(0x1001, "Mouse".into());
    e.mode.apply(&off_only(5));
    e.device(0x1001, "mouse");
    e.run(6);
    assert_eq!(e.api.off(), 1);
    e.device(0x1001, "mouse");
    e.run(1);
    assert!(e.has("input after action: countdown restarts (by Mouse (mouse))"));
    e.run(5);
    e.input();
    e.run(1);
    assert!(e.has("input after action: countdown restarts (by input sent by a program)"));
}

fn keep_off(e: &Env) {
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(e.api.off(), 1);
    assert!(e.st().keeping_off);
}

#[test]
fn test_keep_off_answers_display_on_with_one_power_off() {
    let e = Env::new();
    keep_off(&e);
    e.mode.on_display_state(false);
    e.adv(1.5);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 2);
    assert_eq!(e.st().wakes, 1);
    e.mode.on_display_state(false);
    e.adv(2.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 3);
    let st = e.st();
    assert!(st.wakes == 2 && st.keeping_off);
}

#[test]
fn test_keep_off_respects_the_gap_and_retries_after_it() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.adv(0.1);
    e.mode.on_display_state(true);
    assert_eq!((e.api.off(), e.st().wakes), (1, 0));
    e.adv(0.8);
    e.mode.tick();
    assert_eq!((e.api.off(), e.st().wakes), (2, 1));
    e.adv(1.0);
    e.mode.tick();
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_held_back_resend_goes_out_from_the_timer_without_a_tick() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    let armed = lock(&e.listener.0).armed.clone();
    assert!(armed.len() == 1 && approx(armed[0], 0.8));
    e.adv(0.1);
    e.mode.on_display_state(true);
    assert_eq!(lock(&e.listener.0).armed.len(), 1);
    assert!(approx(e.mode.on_retry_timer().unwrap(), 0.7));
    assert_eq!(e.api.off(), 1);
    e.adv(0.7);
    assert_eq!(e.mode.on_retry_timer(), None);
    assert_eq!((e.api.off(), e.st().wakes), (2, 1));
    assert_eq!(e.mode.on_retry_timer(), None);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_timer_resend_dropped_on_input_or_display_off() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.input();
    e.adv(0.9);
    assert_eq!(e.mode.on_retry_timer(), None);
    assert_eq!((e.api.off(), e.st().wakes), (1, 0));
}

#[test]
fn test_timer_resend_trace_carries_the_send_time() {
    let e = Env::new();
    keep_off(&e);
    let t0 = e.clock.now();
    e.adv(0.2);
    let waited_at = e.clock.now();
    e.mode.on_display_state(true);
    e.adv(0.8);
    let sent_at = e.clock.now();
    e.mode.on_retry_timer();
    e.adv(29.0);
    lock(&e.lines).clear();
    e.mode.tick();
    let lines = lock(&e.lines).clone();
    let sent: Vec<_> = lines
        .iter()
        .filter(|(l, _)| l.contains("power off sent again (#1)"))
        .map(|(_, t)| *t)
        .collect();
    let waited: Vec<_> = lines
        .iter()
        .filter(|(l, _)| l.contains("sent again when the gap ends"))
        .map(|(_, t)| *t)
        .collect();
    assert_eq!(sent, vec![Some(sent_at)]);
    assert_eq!(waited, vec![Some(waited_at)]);
    assert!(t0 < waited_at);
    assert!(lines.iter().any(|(l, _)| l
        .contains(": no input seen before it; no vJoy/Xbox write yet")
        || l.contains("last input input sent by a program")));
}

#[test]
fn test_keep_off_stops_on_input() {
    let e = Env::new();
    keep_off(&e);
    e.adv(2.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 2);
    e.device(0x1001, "keyboard");
    e.adv(2.0);
    e.mode.on_display_state(true); // a person woke it: stays on
    assert_eq!(e.api.off(), 2);
    e.run(1);
    let st = e.st();
    assert!(!st.keeping_off && st.wakes == 1);
    assert!(e.has("keep off ended: keyboard or mouse input; 1 wakes"));
    e.adv(5.0);
    e.mode.on_display_state(true);
    e.run(5);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_keep_off_ignores_gremlins_own_input() {
    let e = Env::new();
    keep_off(&e);
    for _ in 0..10 {
        e.input.note_input(true, None, "", false, false);
    }
    e.run(2);
    assert!(e.st().keeping_off);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_keep_off_stops_when_switched_off_or_power_off_row_off() {
    let e = Env::new();
    keep_off(&e);
    e.mode.apply(&Settings::default());
    e.adv(5.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 1);
    assert!(!e.st().keeping_off);
    let e = Env::new();
    keep_off(&e);
    e.mode.apply(&on(true, 0, false, 0));
    e.adv(5.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 1);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_screen_saver_alone_does_not_keep_off() {
    let e = Env::new();
    e.mode.apply(&on(true, 0, false, 0));
    e.run(60);
    e.adv(2.0);
    e.mode.on_display_state(true);
    assert!(e.api.off() == 0 && !e.st().keeping_off);
}

#[test]
fn test_wakes_restart_with_the_next_keep_off() {
    let e = Env::new();
    keep_off(&e);
    for _ in 0..3 {
        e.adv(1.5);
        e.mode.on_display_state(true);
    }
    assert_eq!(e.st().wakes, 3);
    e.input();
    e.run(119);
    assert_eq!(e.st().wakes, 3);
    e.run(1);
    let st = e.st();
    assert!(st.keeping_off && st.wakes == 0);
}

#[test]
fn test_timer_power_off_also_respects_the_gap() {
    let e = Env::new();
    e.mode.apply(&off_only(5));
    e.run(4);
    // A re-send moments before the wait ends.
    lock(&e.mode.inner).last_power_off = e.clock.monotonic().as_secs_f64() + 0.5;
    e.run(1);
    assert!(e.api.off() == 0 && !e.st().off_fired);
    e.run(1);
    assert!(e.api.off() == 1 && e.st().off_fired);
}

#[test]
fn test_no_second_screen_saver_while_one_runs() {
    let e = Env::new();
    e.api.s().saver_running = true;
    e.mode.apply(&on(true, 0, false, 0));
    e.run(60);
    assert!(e.api.s().started.is_empty());
    assert!(e.st().saver_fired);
    assert!(e.has("screen saver already running: not started again"));
}

#[test]
fn test_ssm2_own_window_never_holds() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    {
        let mut s = e.api.s();
        s.busy = true;
        s.own_in_front = true;
    }
    e.run(120);
    assert_eq!(e.api.off(), 1);
}

// ----- device hooks and the S21 wait

struct Dev {
    busy: Mutex<bool>,
    asked: usize,
    starts: Mutex<usize>,
    counts: Mutex<(usize, usize)>,
}

struct Rec(Arc<Dev>);

impl PowerOffWait for Rec {
    fn asked(&self) -> usize {
        self.0.asked
    }
    fn busy(&self) -> bool {
        *lock(&self.0.busy)
    }
    fn counts(&self) -> (usize, usize) {
        *lock(&self.0.counts)
    }
}

fn devices(e: &Env, asked: usize, after: Option<Arc<Mutex<Vec<&'static str>>>>) -> Arc<Dev> {
    let dev = Arc::new(Dev {
        busy: Mutex::new(true),
        asked,
        starts: Mutex::new(0),
        counts: Mutex::new((0, 0)),
    });
    let d = dev.clone();
    let hook: BeforePowerOff = Box::new(move || {
        *lock(&d.starts) += 1;
        Some(Arc::new(Rec(d.clone())) as Arc<dyn PowerOffWait>)
    });
    let after_hook: Option<AfterInput> =
        after.map(|calls| Box::new(move || lock(&calls).push("after")) as AfterInput);
    e.mode.set_device_hooks(Some(hook), after_hook);
    dev
}

#[test]
fn test_s21_power_off_waits_until_the_devices_are_done() {
    let e = Env::new();
    let dev = devices(&e, 2, None);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!((*lock(&dev.starts), e.api.off()), (1, 0));
    assert!(e.has("switching devices off first (2)"));
    assert!(!e.st().keeping_off && e.st().waiting_for_devices);
    e.run(5);
    assert_eq!(e.api.off(), 0);
    *lock(&dev.busy) = false;
    e.run(1);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    assert!(e.has("devices switched off in "));
    let lines: Vec<String> = lock(&e.lines).iter().map(|(l, _)| l.clone()).collect();
    let first = lines
        .iter()
        .position(|l| l == "switching devices off first (2)")
        .unwrap();
    let sent = lines
        .iter()
        .position(|l| l == "action fired: power off displays: sent")
        .unwrap();
    assert!(first < sent);
    e.run(30);
    assert_eq!((e.api.off(), *lock(&dev.starts)), (1, 1));
}

#[test]
fn test_s21_power_off_sent_after_ten_seconds_when_never_done() {
    let e = Env::new();
    devices(&e, 1, None);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.run(9);
    assert_eq!(e.api.off(), 0);
    e.run(1);
    assert_eq!(e.api.off(), 1);
    assert!(e.has("devices still being switched off after 10 s: power off sent"));
}

#[test]
fn test_ssm2_devices_wait_setting_is_the_limit_and_clamped() {
    let e = Env::new();
    devices(&e, 1, None);
    e.mode.apply(&Settings {
        devices_wait_s: 3,
        ..off_only(0)
    });
    e.run(122);
    assert_eq!(e.api.off(), 0);
    e.run(1);
    assert_eq!(e.api.off(), 1);
    e.mode.apply(&Settings {
        devices_wait_s: 0,
        ..off_only(0)
    });
    assert_eq!(e.mode.settings().devices_wait_s, 1);
    e.mode.apply(&Settings {
        devices_wait_s: 999,
        ..off_only(0)
    });
    assert_eq!(e.mode.settings().devices_wait_s, 60);
    assert_eq!(Settings::default().devices_wait_s, 10);
}

#[test]
fn test_s21_input_during_the_wait_cancels_the_power_off() {
    let e = Env::new();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let dev = devices(&e, 1, Some(calls.clone()));
    e.mode.apply(&off_only(0));
    e.run(120);
    e.device(0x1001, "keyboard");
    e.run(1);
    assert_eq!(*lock(&calls), vec!["after"]);
    *lock(&dev.busy) = false;
    e.run(15);
    assert!(e.api.off() == 0 && !e.st().keeping_off);
}

#[test]
fn test_after_input_once_at_the_input_that_ends_keep_off() {
    let e = Env::new();
    let calls = Arc::new(Mutex::new(Vec::new()));
    let dev = devices(&e, 1, Some(calls.clone()));
    *lock(&dev.busy) = false;
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(e.api.off(), 1);
    e.input.note_input(true, None, "", false, false); // Gremlin's own: nothing
    e.run(3);
    assert!(lock(&calls).is_empty());
    e.device(0x1001, "mouse");
    e.run(3);
    e.device(0x1001, "mouse");
    e.run(3);
    assert_eq!(*lock(&calls), vec!["after"]);
}

// ----- Wake PC (S3, S28-S31)

const KB: u64 = 0x2001;
const MOUSE: u64 = 0x2002;
const KB_ID: &str = "USB\\VID_1532&PID_024E\\5&1";
const MOUSE_ID: &str = "USB\\VID_046D&PID_C08B\\6&2";

fn wake_env() -> Env {
    let e = Env::new();
    {
        let mut s = e.api.s();
        s.physical.insert(KB, KB_ID.into());
        s.physical.insert(MOUSE, MOUSE_ID.into());
        s.names.insert(KB, "Razer BlackWidow V3".into());
        s.names.insert(MOUSE, "G502 HERO Gaming Mouse".into());
    }
    e
}

#[test]
fn test_unticked_device_input_does_not_count() {
    let e = wake_env();
    e.mode.set_wake_devices(&[KB_ID.to_lowercase()]);
    e.mode.apply(&on(true, 30, false, 0));
    e.run(20);
    e.device(MOUSE, "mouse");
    e.run(1);
    let st = e.st();
    assert!(approx(st.idle_s, 21.0) && st.last_reset_kind.is_empty());
    e.run(9);
    assert!(!e.api.s().started.is_empty());
    e.device(KB, "keyboard");
    e.run(1);
    let st = e.st();
    assert!(approx(st.idle_s, 1.0));
    assert_eq!(
        (st.last_reset_by.as_str(), st.last_reset_kind.as_str()),
        ("Razer BlackWidow V3", "keyboard")
    );
    assert!(e.has("not counted: G502 HERO Gaming Mouse (mouse) is not ticked"));
}

#[test]
fn test_program_input_always_counts_with_a_wake_list() {
    let e = wake_env();
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.mode.apply(&both());
    e.run(20);
    e.input.note_input(false, None, "mouse", false, false);
    e.run(1);
    let st = e.st();
    assert!(approx(st.idle_s, 1.0) && st.last_reset_kind == "program");
}

#[test]
fn test_nothing_ticked_holds_both_timers() {
    let e = wake_env();
    e.mode.set_wake_devices(&[]);
    e.mode.apply(&both());
    e.run(300);
    assert_eq!(e.api.actions(), 0);
    let st = e.st();
    assert_eq!(st.hold, HOLD_NO_WAKE_DEVICE);
    assert!(st.saver_remaining_s == 0.0 && st.off_remaining_s == 0.0);
    e.api.s().locked = true;
    e.run(1);
    assert_eq!(e.st().hold, HOLD_LOCKED);
    e.api.s().locked = false;
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.run(1);
    assert_eq!(e.st().hold, "");
    e.run(60);
    assert!(!e.api.s().started.is_empty());
}

#[test]
fn test_physical_id_looked_up_once_per_handle() {
    let e = wake_env();
    e.mode.set_wake_devices(&[KB_ID.into()]);
    for _ in 0..5 {
        e.device(KB, "keyboard");
    }
    assert_eq!(e.api.s().physical_calls, vec![KB]);
}

#[test]
fn test_presses_and_activity_reach_the_listeners() {
    let e = wake_env();
    let presses: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let active: Arc<Mutex<Vec<String>>> = Arc::default();
    let p = presses.clone();
    let a = active.clone();
    e.mode
        .set_press_listener(Some(Arc::new(move |id: &str, kind: &str| {
            lock(&p).push((id.into(), kind.into()))
        })));
    e.mode
        .set_activity_listener(Some(Arc::new(move |id: &str| lock(&a).push(id.into()))));
    assert!(e.mode.wants_drain());
    e.input.note_input(false, Some(KB), "keyboard", true, false);
    e.input.note_input(false, Some(KB), "keyboard", true, false); // within a second
    e.input.note_input(false, Some(MOUSE), "mouse", false, true); // a wheel is not a press
    e.mode.drain();
    assert_eq!(
        *lock(&presses),
        vec![(KB_ID.to_uppercase(), "keyboard".to_owned())]
    );
    assert_eq!(
        *lock(&active),
        vec![KB_ID.to_uppercase(), MOUSE_ID.to_uppercase()]
    );
    e.adv(1.0);
    e.input.note_input(false, Some(KB), "keyboard", true, false);
    e.mode.drain();
    assert_eq!(lock(&presses).len(), 2);
}

#[test]
fn test_listener_may_call_back_into_the_mode() {
    let e = Arc::new(wake_env());
    let weak = Arc::downgrade(&e);
    e.mode
        .set_press_listener(Some(Arc::new(move |id: &str, _kind: &str| {
            if let Some(env) = weak.upgrade() {
                env.mode.set_wake_devices(&[id.to_owned()]);
            }
        })));
    e.input.note_input(false, Some(KB), "keyboard", true, false);
    e.mode.drain();
    e.mode.apply(&both());
    e.run(60);
    assert!(!e.api.s().started.is_empty());
}

#[test]
fn test_detection_starts_and_stops_the_listener_while_off() {
    let e = Env::new();
    assert!(e.mode.start_detection());
    assert_eq!(lock(&e.listener.0).started, 1);
    e.mode.stop_detection();
    assert_eq!(lock(&e.listener.0).stopped, 1);
    e.mode.start_detection();
    e.mode.apply(&both());
    e.mode.apply(&Settings::default());
    assert_eq!(lock(&e.listener.0).stopped, 1); // kept for Wake PC
}

// ----- Test now, Turn displays off now (S37, S40)

#[test]
fn test_ssm2_test_now_counts_down_then_runs_the_sequence() {
    let e = Env::new();
    let dev = devices(&e, 1, None);
    e.mode.apply(&on(true, 3600, true, 7200));
    e.run(2);
    e.mode.start_test(5.0);
    assert!(e.has("Test now: starting in 5 s"));
    assert_eq!(e.mode.test_remaining(), 5);
    e.run(4);
    assert_eq!((e.mode.test_remaining(), *lock(&dev.starts)), (1, 0));
    e.run(1);
    assert_eq!(e.mode.test_remaining(), 0);
    assert!(e.has("Test now: sequence started"));
    assert_eq!((*lock(&dev.starts), e.api.off()), (1, 0));
    *lock(&dev.busy) = false;
    e.run(1);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    assert!(e.api.s().started.is_empty());
    e.run(30);
    assert_eq!(e.api.off(), 1);
    e.device(0x1001, "mouse");
    e.run(1);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_ssm2_press_during_the_countdown_cancels() {
    for (kind, press, wheel) in [
        ("keyboard", true, false),
        ("mouse", true, false),
        ("mouse", false, true),
    ] {
        let e = Env::new();
        e.mode.apply(&on(true, 3600, true, 7200));
        e.mode.start_test(5.0);
        e.run(2);
        e.input.note_input(false, Some(0x1001), kind, press, wheel);
        e.run(1);
        assert!(e.has("Test now: cancelled") && e.mode.test_remaining() == 0);
        e.run(10);
        assert_eq!(e.api.off(), 0);
    }
}

#[test]
fn test_ssm2_movement_or_program_input_does_not_cancel() {
    let cases: [(Option<u64>, &str, bool, bool); 4] = [
        (Some(0x1001), "mouse", false, false),
        (Some(0x1001), "keyboard", false, false),
        (None, "keyboard", true, false),
        (None, "mouse", false, true),
    ];
    for (source, kind, press, wheel) in cases {
        let e = Env::new();
        let dev = devices(&e, 1, None);
        e.mode.apply(&on(true, 3600, true, 7200));
        e.mode.start_test(5.0);
        e.run(2);
        e.input.note_input(false, source, kind, press, wheel);
        e.run(1);
        assert!(!e.has("Test now: cancelled") && e.mode.test_remaining() == 2);
        e.run(2);
        assert!(e.has("Test now: sequence started") && *lock(&dev.starts) == 1);
    }
}

#[test]
fn test_ssm2_cancel_test() {
    let e = Env::new();
    e.mode.apply(&on(true, 3600, true, 7200));
    e.mode.start_test(5.0);
    e.mode.cancel_test();
    assert!(e.has("Test now: cancelled") && e.mode.test_remaining() == 0);
    e.run(10);
    assert_eq!(e.api.off(), 0);
}

#[test]
fn test_ssm2_turn_off_now_is_immediate() {
    let e = Env::new();
    e.mode.apply(&on(true, 3600, true, 7200));
    e.run(2);
    e.mode.turn_off_now();
    assert!(e.api.off() == 1 && e.st().keeping_off);
    e.run(5);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_s40_timers_still_wake_on_movement() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    e.run(120);
    e.adv(0.5);
    e.device(0x1001, "mouse");
    e.mode.tick();
    assert!(!e.st().keeping_off);
}

// ----- S38: the last time away

#[test]
fn test_ssm2_last_away_filled_when_input_ends_keep_off() {
    let e = Env::new();
    let dev = devices(&e, 2, None);
    e.mode.apply(&off_only(0));
    assert!(e.st().last_away.is_none());
    e.run(120);
    *lock(&dev.busy) = false;
    e.run(1);
    e.adv(1.5);
    e.mode.on_display_state(true);
    e.run(60);
    e.device(0x1001, "mouse");
    e.run(1);
    let away = e.st().last_away.unwrap();
    assert!(away.wakes == 1 && away.devices_off == 0);
    assert!((61.0..=63.0).contains(&away.off_s));
    assert!(away.end >= away.start && approx(away.start, 5121.0));
    *lock(&dev.counts) = (2, 1);
    let away = e.st().last_away.unwrap(); // counts read at each status
    assert_eq!((away.devices_off, away.devices_back), (2, 1));
    e.mode.apply(&Settings::default());
    assert_eq!(e.st().last_away.unwrap().devices_off, 2);
}

// ----- S7b: hold off while a game controller is in use

#[test]
fn test_controller_hold_holds_both_timers() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(50);
    {
        let mut t = lock(&e.tracker.0);
        t.used = true;
        t.name = "Thrustmaster T.16000M".into();
    }
    e.run(300);
    assert_eq!(e.api.actions(), 0);
    let st = e.st();
    assert_eq!(st.hold, HOLD_CONTROLLER);
    assert_eq!(st.hold_device, "Thrustmaster T.16000M");
    assert!(st.hold_program.is_empty());
    assert_eq!(
        e.mode.hold_now(),
        ("controller".into(), "Thrustmaster T.16000M".into())
    );
    assert!(e.has("hold began: controller (Thrustmaster T.16000M)"));
    lock(&e.tracker.0).used = false;
    e.run(59);
    assert_eq!(e.api.actions(), 0);
    e.run(1);
    assert_eq!(e.api.s().started.len(), 1);
    assert!(e.has("hold ended: controller (Thrustmaster T.16000M)"));
    assert!(e.st().hold_device.is_empty());
}

#[test]
fn test_hold_order_fullscreen_then_controller_then_flag() {
    let e = Env::new();
    e.mode.apply(&both());
    {
        let mut t = lock(&e.tracker.0);
        t.used = true;
        t.name = "Pad".into();
    }
    {
        let mut s = e.api.s();
        s.busy = true;
        s.display_flag = true;
    }
    e.run(1);
    assert_eq!(e.st().hold, HOLD_FULLSCREEN);
    e.api.s().busy = false;
    e.run(1);
    assert_eq!(e.st().hold, HOLD_CONTROLLER);
    lock(&e.tracker.0).used = false;
    e.run(1);
    assert_eq!(e.st().hold, HOLD_DISPLAY_REQUEST);
}

#[test]
fn test_settings_apply_configures_and_attaches_tracker() {
    let e = Env::new();
    e.mode
        .set_controller_ignored(&["HID\\VID_28DE&PID_1142&MI_02\\7&1".into(), String::new()]);
    assert_eq!(
        lock(&e.tracker.0).ignored,
        vec!["HID\\VID_28DE&PID_1142&MI_02\\7&1".to_owned()]
    );
    e.mode.apply(&Settings {
        controller_movement_pct: 10,
        controller_hold_s: 600,
        ..both()
    });
    assert_eq!(lock(&e.tracker.0).configured.last(), Some(&(10, 600)));
    assert!(lock(&e.tracker.0).attached);
    assert!(e.has("hold game controller on, movement 10%, hold 10 min"));
    e.mode.apply(&Settings {
        hold_controller: false,
        ..both()
    });
    assert!(!lock(&e.tracker.0).attached);
    assert!(e.has("hold game controller off, movement 5%, hold 5 min"));
    e.mode.apply(&both());
    assert!(lock(&e.tracker.0).attached);
    e.mode.shutdown();
    assert!(!lock(&e.tracker.0).attached);
    assert!(lock(&e.tracker.0).cleared >= 2);
}

// ----- the control API's state

#[test]
fn test_status_json_has_pythons_fields() {
    let e = Env::new();
    let keys: Vec<String> = match e.st().to_json() {
        Value::Object(map) => map.keys().cloned().collect(),
        _ => Vec::new(),
    };
    // dataclasses.asdict(Status()) in gremlin/screen_saver_mode.py, in order.
    let want = [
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
    assert_eq!(keys, want);
    keep_off(&e);
    let v = e.st().to_json();
    assert_eq!(v["keeping_off"], Value::Bool(true));
    assert_eq!(v["off_wait_s"], json!(120));
    assert_eq!(v["last_away"], Value::Null);
}

#[test]
fn test_age_and_wait_texts() {
    assert_eq!(age_text(0.84), "0.8 s");
    assert_eq!(age_text(14.9), "14 s");
    assert_eq!(age_text(150.0), "2 min"); // round half to even, as Python
    assert_eq!(age_text(7500.0), "2 h 5 min");
    assert_eq!(wait_text(0), "none");
    assert_eq!(minutes_text(90), "90 s");
    assert_eq!(fmt_g(5.0), "5");
    assert_eq!(fmt_g(2.5), "2.5");
}

// ===== Ports of the rest of `test/unit/test_ssm_core.py` (Python names kept) =====
//
// Python's `now[0] += x` is `e.adv(x)`; its `clk.note_input(...)` is `e.input.note_input(...)`;
// its `_trace` capture is `e.lines`, and `caplog` is the process test log (`logged`).

const PATH: &str = r"C:\Windows\System32\Mystify.scr";
const KB1: u64 = 0x1001;
const MOUSE2: u64 = 0x2002;

impl Env {
    fn lines(&self) -> Vec<String> {
        lock(&self.lines).iter().map(|(l, _)| l.clone()).collect()
    }

    /// How many trace lines equal `text`.
    fn count(&self, text: &str) -> usize {
        self.lines().iter().filter(|l| l.as_str() == text).count()
    }

    fn clear(&self) {
        lock(&self.lines).clear();
    }

    fn note(&self, source: Option<u64>, kind: &str, press: bool, wheel: bool) {
        self.input.note_input(false, source, kind, press, wheel);
    }
}

/// The process log (Python's `caplog`): lines from every test, so only distinctive text.
fn logged(text: &str) -> bool {
    crate::log::tests::test_log()
        .lines()
        .iter()
        .any(|l| l.contains(text))
}

fn enabled() -> Settings {
    Settings {
        enabled: true,
        ..Settings::default()
    }
}

fn before(
    f: impl Fn() -> Option<Arc<dyn PowerOffWait>> + Send + 'static,
) -> Option<BeforePowerOff> {
    Some(Box::new(f))
}

fn after(f: impl Fn() + Send + 'static) -> Option<AfterInput> {
    Some(Box::new(f))
}

/// Python `_hooks`: each hook call and the power-offs sent before it.
fn hooks(e: &Env) -> Arc<Mutex<Vec<String>>> {
    let calls: Arc<Mutex<Vec<String>>> = Arc::default();
    let (b, a) = (calls.clone(), calls.clone());
    let (api_b, api_a) = (e.api.clone(), e.api.clone());
    e.mode.set_device_hooks(
        before(move || {
            lock(&b).push(format!("before:{}", api_b.off()));
            None
        }),
        after(move || lock(&a).push(format!("after:{}", api_a.off()))),
    );
    calls
}

fn calls_of(calls: &Arc<Mutex<Vec<String>>>) -> Vec<String> {
    lock(calls).clone()
}

type Probe = Arc<dyn Fn() -> bool + Send + Sync>;
type Counts = Arc<Mutex<(usize, usize)>>;

/// Python `_Devices`: a fake disabler; each hook call makes a new record.
struct Multi {
    count: usize,
    busy: Mutex<bool>,
    starts: Mutex<usize>,
    records: Mutex<Vec<Counts>>,
    /// Must be true while `counts()` runs (the mode's lock is free).
    probe: Mutex<Option<Probe>>,
}

struct MultiRec {
    dev: Arc<Multi>,
    counts: Arc<Mutex<(usize, usize)>>,
}

impl PowerOffWait for MultiRec {
    fn asked(&self) -> usize {
        self.dev.count
    }
    fn busy(&self) -> bool {
        *lock(&self.dev.busy)
    }
    fn counts(&self) -> (usize, usize) {
        let probe = lock(&self.dev.probe).clone();
        if let Some(probe) = probe {
            assert!(probe(), "counts() ran under the mode's lock");
        }
        *lock(&self.counts)
    }
}

impl Multi {
    fn record(&self, i: usize) -> Arc<Mutex<(usize, usize)>> {
        lock(&self.records)[i].clone()
    }
    fn starts(&self) -> usize {
        *lock(&self.starts)
    }
    fn set_busy(&self, busy: bool) {
        *lock(&self.busy) = busy;
    }
}

fn multi(e: &Env, count: usize) -> Arc<Multi> {
    let dev = Arc::new(Multi {
        count,
        busy: Mutex::new(true),
        starts: Mutex::new(0),
        records: Mutex::default(),
        probe: Mutex::default(),
    });
    let d = dev.clone();
    e.mode.set_device_hooks(
        before(move || {
            *lock(&d.starts) += 1;
            let counts = Arc::new(Mutex::new((0, 0)));
            lock(&d.records).push(counts.clone());
            Some(Arc::new(MultiRec {
                dev: d.clone(),
                counts,
            }) as Arc<dyn PowerOffWait>)
        }),
        None,
    );
    dev
}

// ---- batch 2: Windows' wait while off (S5), tracing (S16)

#[test]
fn test_status_off_shows_windows_wait() {
    let e = Env::new();
    // Before any apply and before the first tick: Windows' 120 s, not "never".
    let st = e.st();
    assert!(!st.enabled);
    assert!(st.off_windows_wait_s == 120 && st.off_wait_s == 120);
    assert!(st.off_from_windows);
    e.mode.apply(&Settings {
        enabled: false,
        power_off_wait_s: 45,
        ..Settings::default()
    });
    let st = e.st();
    assert!(st.off_windows_wait_s == 120 && st.off_wait_s == 45);
    assert!(!st.off_from_windows);
    assert!(st.saver_windows_wait_s == 60 && st.saver_wait_s == 60);
    assert!(st.saver_from_windows);
}

#[test]
fn test_status_off_shows_both_windows_times_and_row_problems() {
    let e = Env::new();
    let st = e.st();
    assert_eq!((st.saver_windows_wait_s, st.off_windows_wait_s), (60, 120));
    e.mode.apply(&Settings {
        enabled: false,
        screen_saver_wait_s: 30,
        ..Settings::default()
    });
    let st = e.st();
    assert_eq!((st.saver_wait_s, st.saver_windows_wait_s), (30, 60));
    assert!(!st.saver_from_windows && st.off_from_windows);
    assert!(st.saver_problem.is_empty() && st.off_problem.is_empty());
    {
        let mut s = e.api.s();
        s.path.clear();
        s.display_wait = 0;
    }
    e.mode.apply(&Settings::default());
    let st = e.st();
    assert_eq!(st.saver_problem, PROBLEM_NO_SCREEN_SAVER);
    assert_eq!(st.off_problem, PROBLEM_WINDOWS_NEVER);
    assert!(st.saver_windows_wait_s == 0 && st.off_windows_wait_s == 0);
}

#[test]
fn test_status_off_after_switching_off() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(5);
    e.mode.apply(&Settings::default());
    let st = e.st();
    assert!(!st.enabled && st.off_windows_wait_s == 120);
    assert_eq!(st.saver_windows_wait_s, 60);
}

#[test]
fn test_status_off_reads_windows_at_most_once_a_second() {
    let e = Env::new();
    for _ in 0..20 {
        e.st();
    }
    assert_eq!(e.api.s().wait_reads, 1);
    e.api.s().display_wait = 300;
    assert_eq!(e.st().off_windows_wait_s, 120); // cached within the second
    e.adv(1.0);
    assert_eq!(e.st().off_windows_wait_s, 300);
    assert_eq!(e.api.s().wait_reads, 2);
}

#[test]
fn test_trace_settings_listener_and_countdown() {
    let e = Env::new();
    e.mode.apply(&both());
    assert!(e.has(
        "settings applied: on, screen saver on (wait from Windows), \
         power off displays on (wait from Windows)"
    ));
    assert!(e.has("listener started"));
    assert!(e.has(
        "countdown started: screen saver 60 s (from Windows; Windows 60 s), \
         power off displays 120 s (from Windows; Windows 120 s)"
    ));
    e.clear();
    e.mode.apply(&on(false, 0, true, 30));
    assert!(e.has("screen saver off, power off displays on (wait 30 s)"));
    assert!(e.has(
        "countdown started: screen saver off, \
         power off displays 30 s (typed; Windows 120 s)"
    ));
    e.mode.apply(&Settings::default());
    assert!(e.has("listener stopped"));
}

#[test]
fn test_trace_listener_failed() {
    let e = Env::new();
    {
        let mut l = lock(&e.listener.0);
        l.fail = true;
        l.reason = "raw input not registered (Windows error 87)".into();
    }
    e.mode.apply(&both());
    assert!(e.has("listener failed: raw input not registered (Windows error 87)"));
    assert!(logged("raw input not registered (Windows error 87)"));
    assert!(e.has("problem: not_listening"));
}

#[test]
fn test_trace_hold_action_and_input() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(10);
    e.api.s().busy = true;
    e.run(3);
    e.api.s().busy = false;
    e.run(1);
    assert!(e.has("hold began: fullscreen"));
    assert!(e.has("hold ended: fullscreen"));
    assert_eq!(
        e.lines()
            .iter()
            .filter(|t| t.contains("hold began"))
            .count(),
        1
    );
    e.run(120);
    assert!(e.has("action fired: power off displays: sent"));
    e.clear();
    e.input();
    e.run(1);
    assert_eq!(
        e.lines()[0],
        "input after action: countdown restarts (by input sent by a program)"
    );
    assert!(e.has("countdown started"));
    e.clear();
    // Ordinary input in a running countdown is never traced.
    for _ in 0..5 {
        e.input();
        e.run(1);
    }
    assert!(e.lines().is_empty());
}

#[test]
fn test_trace_problem_changed() {
    let e = Env::new();
    e.api.s().display_wait = 0;
    e.mode.apply(&both());
    e.run(3);
    assert_eq!(e.count("power off displays problem: windows_never"), 1);
    assert!(!e.has("screen saver problem"));
    e.api.s().display_wait = 50;
    e.mode.apply(&Settings {
        hold_fullscreen: false,
        ..both()
    });
    assert!(e.has("power off displays problem cleared"));
}

#[test]
fn test_failed_screen_saver_start_is_logged() {
    let e = Env::new();
    e.api.s().start_fails = true;
    e.mode.apply(&on(true, 0, false, 0));
    e.run(60);
    assert!(e.has("could not start"));
    assert!(logged("could not start"));
}

#[test]
fn test_action_exception_is_logged() {
    let e = Env::new();
    e.api.s().off_error = Some("no displays".into());
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(e.has("action fired: power off displays: failed (no displays)"));
    assert!(!e.st().keeping_off);
    assert!(logged("action failed: no displays"));
}

// ---- batch 3: last reset by (S18), hold program (S19), tracing (S16)

#[test]
fn test_last_reset_by_device_kind_and_age() {
    let e = Env::new();
    {
        let mut s = e.api.s();
        s.names.insert(KB1, "Razer BlackWidow V3".into());
        s.names.insert(MOUSE2, "G502 HERO Gaming Mouse".into());
    }
    e.mode.apply(&both());
    let st = e.st();
    assert!(st.last_reset_kind.is_empty() && st.last_reset_by.is_empty());
    e.note(Some(KB1), "keyboard", false, false);
    e.run(1);
    let st = e.st();
    assert_eq!(st.last_reset_by, "Razer BlackWidow V3");
    assert_eq!(st.last_reset_kind, "keyboard");
    assert!(approx(st.last_reset_age_s, 1.0));
    e.run(4);
    assert!(approx(e.st().last_reset_age_s, 5.0));
    e.note(Some(MOUSE2), "mouse", false, false);
    e.run(2);
    let st = e.st();
    assert_eq!(
        (st.last_reset_by.as_str(), st.last_reset_kind.as_str()),
        ("G502 HERO Gaming Mouse", "mouse")
    );
    assert!(approx(st.last_reset_age_s, 2.0));
}

#[test]
fn test_last_reset_by_program_input() {
    let e = Env::new();
    e.mode.apply(&both());
    e.note(None, "mouse", false, false);
    e.run(1);
    let st = e.st();
    assert!(st.last_reset_kind == "program" && st.last_reset_by.is_empty());
    assert_eq!(st.program_input_per_min, 1);
    assert!(e.api.s().name_calls.is_empty());
}

#[test]
fn test_program_input_rate_over_60_s() {
    let e = Env::new();
    e.mode.apply(&both());
    for _ in 0..30 {
        // 30 s, 10 program inputs a second
        for _ in 0..10 {
            e.input();
        }
        e.run(1);
    }
    assert_eq!(e.st().program_input_per_min, 300);
    e.run(15); // 45 s after the first: all still in the minute
    assert_eq!(e.st().program_input_per_min, 300);
    e.run(15); // 60 s after the first: the first second has left
    assert_eq!(e.st().program_input_per_min, 290);
    e.run(30); // all out of the minute
    assert_eq!(e.st().program_input_per_min, 0);
    // Device input never counts as program input.
    e.note(Some(KB1), "keyboard", false, false);
    e.run(1);
    assert_eq!(e.st().program_input_per_min, 0);
}

#[test]
fn test_program_input_memory_is_bounded() {
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::ZERO);
    let c = InputClock::new(Arc::new(clock.clone()));
    for _second in 0..500 {
        for _ in 0..50 {
            c.note_input(false, None, "", false, false);
        }
        clock.step(Duration::from_secs(1));
    }
    assert!(lock(&c.state).program.len() <= 61);
    let now = clock.monotonic().as_secs_f64();
    assert_eq!(c.program_input_per_min(now), 59 * 50);
}

#[test]
fn test_own_input_is_not_shown_or_counted() {
    let e = Env::new();
    e.api.s().names.insert(KB1, "Razer BlackWidow V3".into());
    e.mode.apply(&both());
    e.note(Some(KB1), "keyboard", false, false);
    e.run(3);
    for _ in 0..20 {
        e.input.note_input(true, None, "", false, false);
    }
    e.run(1);
    let st = e.st();
    assert_eq!(st.last_reset_kind, "keyboard");
    assert_eq!(st.last_reset_by, "Razer BlackWidow V3");
    assert!(approx(st.last_reset_age_s, 4.0));
    assert_eq!(st.program_input_per_min, 0);
}

#[test]
fn test_unnamed_device_is_looked_up_once_too() {
    let e = Env::new();
    e.mode.apply(&both());
    for _ in 0..10 {
        e.note(Some(KB1), "keyboard", false, false);
        e.run(1);
    }
    assert_eq!(e.api.s().name_calls, vec![KB1]);
    assert_eq!(e.st().last_reset_by, "");
    assert_eq!(e.st().last_reset_kind, "keyboard");
}

#[test]
fn test_trace_reset_source_on_change_only() {
    let e = Env::new();
    {
        let mut s = e.api.s();
        s.names.insert(KB1, "Razer BlackWidow V3".into());
        s.names.insert(MOUSE2, "G502".into());
    }
    e.mode.apply(&both());
    e.clear();
    for _ in 0..10 {
        e.note(Some(KB1), "keyboard", false, false);
        e.run(1);
    }
    assert_eq!(
        e.lines(),
        vec!["last reset by: Razer BlackWidow V3 (keyboard)"]
    );
    for _ in 0..5 {
        e.input();
        e.run(1);
    }
    e.note(Some(MOUSE2), "mouse", false, false);
    e.run(3);
    assert_eq!(
        e.lines(),
        vec![
            "last reset by: Razer BlackWidow V3 (keyboard)",
            "last reset by: input sent by a program",
            "last reset by: G502 (mouse)",
        ]
    );
}

fn restart_line(e: &Env, source: Option<u64>, kind: &str) -> String {
    e.mode.apply(&both());
    e.run(120);
    assert!(e.has("action fired: power off displays: sent"));
    e.clear();
    e.note(source, kind, false, false);
    e.run(1);
    e.lines()
        .into_iter()
        .find(|t| t.starts_with("input after action"))
        .unwrap()
}

#[test]
fn test_restart_line_names_program() {
    let e = Env::new();
    assert_eq!(
        restart_line(&e, None, ""),
        "input after action: countdown restarts (by input sent by a program)"
    );
}

#[test]
fn test_restart_line_unknown_device_name() {
    let e = Env::new();
    assert_eq!(
        restart_line(&e, Some(MOUSE2), "mouse"),
        "input after action: countdown restarts (by a device (mouse))"
    );
}

#[test]
fn test_trace_hold_program_when_hold_begins() {
    let e = Env::new();
    e.mode.apply(&both());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "StarCitizen.exe".into();
    }
    e.run(5);
    assert_eq!(e.count("hold began: fullscreen (StarCitizen.exe)"), 1);
    assert!(!e.has("hold program:"));
    e.api.s().foreground = "vlc.exe".into();
    e.run(3);
    assert_eq!(e.count("hold program: vlc.exe"), 1);
}

// ---- batch 4: two timers (S4, S5, S8), keeping the displays off (S6, S20)

#[test]
fn test_settings_and_status_shapes() {
    let s = Settings::default();
    assert_eq!(
        (s.enabled, s.screen_saver_on, s.screen_saver_wait_s),
        (false, true, 0)
    );
    assert_eq!(
        (s.power_off_on, s.power_off_wait_s, s.hold_fullscreen),
        (true, 0, true)
    );
    assert_eq!(POWER_OFF_GAP_S, 1.0);
}

#[test]
fn test_both_timers_fire_in_order_once_per_idle_period() {
    let e = Env::new();
    e.mode.apply(&both());
    let st = e.st();
    assert!(approx(st.saver_remaining_s, 60.0) && approx(st.off_remaining_s, 120.0));
    e.run(59);
    assert_eq!(e.api.actions(), 0);
    e.run(1);
    assert!(e.api.s().started == vec![PATH.to_owned()] && e.api.off() == 0);
    let st = e.st();
    assert!(st.saver_fired && !st.off_fired);
    assert!(st.saver_remaining_s == 0.0 && approx(st.off_remaining_s, 60.0));
    e.run(59);
    assert_eq!(e.api.off(), 0);
    e.run(1);
    assert_eq!(e.api.off(), 1);
    e.run(1000);
    assert!(e.api.started() == 1 && e.api.off() == 1);
    let st = e.st();
    assert!(st.saver_fired && st.off_fired);
    e.input();
    e.run(60);
    assert!(e.api.started() == 2 && e.api.off() == 1);
    e.run(60);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_each_timer_has_its_own_typed_or_windows_wait() {
    let e = Env::new();
    e.mode.apply(&on(true, 10, true, 0));
    let st = e.st();
    assert_eq!(
        (
            st.saver_wait_s,
            st.saver_windows_wait_s,
            st.saver_from_windows
        ),
        (10, 60, false)
    );
    assert_eq!(
        (st.off_wait_s, st.off_windows_wait_s, st.off_from_windows),
        (120, 120, true)
    );
    e.run(10);
    assert_eq!(e.api.started(), 1);
    // Windows' screen saver wait changes: only the typed row ignores it.
    {
        let mut s = e.api.s();
        s.saver_wait = 600;
        s.display_wait = 30;
    }
    e.input();
    e.run(1);
    let st = e.st();
    assert_eq!((st.saver_wait_s, st.saver_windows_wait_s), (10, 600));
    assert_eq!((st.off_wait_s, st.off_windows_wait_s), (30, 30));
    // Cleared: Windows' time again.
    e.mode.apply(&on(true, 0, true, 5));
    let st = e.st();
    assert!(st.saver_wait_s == 600 && st.saver_from_windows);
    assert!(st.off_wait_s == 5 && !st.off_from_windows);
}

#[test]
fn test_windows_never_on_the_screen_saver_row() {
    let e = Env::new();
    e.api.s().saver_wait = 0;
    e.mode.apply(&both());
    e.run(200);
    assert!(e.api.s().started.is_empty() && e.api.off() == 1);
    assert_eq!(e.st().saver_problem, PROBLEM_WINDOWS_NEVER);
    e.mode.apply(&on(true, 15, true, 0)); // a typed time fixes it
    assert_eq!(e.st().saver_problem, "");
}

#[test]
fn test_a_switched_off_timer_never_fires() {
    let e = Env::new();
    e.mode.apply(&on(false, 0, true, 0));
    e.run(500);
    assert!(e.api.s().started.is_empty() && e.api.off() == 1);
    assert_eq!(e.st().saver_remaining_s, 0.0);
    e.mode.apply(&on(true, 0, false, 0));
    e.input();
    e.run(500);
    assert!(e.api.started() == 1 && e.api.off() == 1);
    assert_eq!(e.st().off_remaining_s, 0.0);
}

#[test]
fn test_display_on_without_keep_off_does_nothing() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    e.run(10);
    e.mode.on_display_state(true);
    e.mode.on_display_state(false);
    e.mode.on_display_state(true);
    e.run(1);
    assert_eq!(e.api.off(), 0);
    let st = e.st();
    assert!(!st.keeping_off && st.wakes == 0);
}

#[test]
fn test_timer_resend_is_at_most_once_a_second() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.adv(0.8);
    e.mode.on_retry_timer();
    assert_eq!(e.api.off(), 2);
    e.adv(0.3); // another report 0.3 s after the re-send: held back again
    e.mode.on_display_state(true);
    assert!(e.api.off() == 2 && lock(&e.listener.0).armed.len() == 2);
    e.adv(0.7);
    e.mode.on_retry_timer();
    assert!(e.api.off() == 3 && e.st().wakes == 2);
}

#[test]
fn test_window_proc_timer_kills_it_and_sends() {
    // The window procedure itself is the listener thread's (OS); what it calls is the
    // mode's retry timer, which sends once the gap has ended.
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.adv(0.8);
    assert_eq!(e.mode.on_retry_timer(), None);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_keep_off_retry_dropped_when_windows_reports_off() {
    let e = Env::new();
    keep_off(&e);
    e.adv(0.2);
    e.mode.on_display_state(true);
    e.adv(0.1);
    e.mode.on_display_state(false); // went off by itself
    e.run(3);
    assert!(e.api.off() == 1 && e.st().wakes == 0);
}

#[test]
fn test_power_off_is_logged() {
    let e = Env::new();
    keep_off(&e);
    assert!(logged("displays powered off"));
}

#[test]
fn test_trace_each_resend_and_the_end() {
    let e = Env::new();
    keep_off(&e);
    assert!(e.has("keep off started"));
    e.clear();
    e.adv(0.3);
    e.mode.on_display_state(true); // inside the gap
    assert!(e.lines().is_empty()); // nothing traced on the listener thread
    e.run(1);
    assert!(e.has("sent again when the gap ends"));
    assert!(e.has("power off sent again (#1)"));
    e.adv(1.5);
    e.mode.on_display_state(true);
    e.run(1);
    assert!(e.has("power off sent again (#2)"));
    e.input();
    e.run(1);
    assert!(e.has("keep off ended: keyboard or mouse input; 2 wakes"));
}

#[test]
fn test_failed_resend_is_logged() {
    let e = Env::new();
    keep_off(&e);
    e.api.s().off_error = Some("no window".into());
    e.adv(2.0);
    e.mode.on_display_state(true);
    e.run(1);
    assert!(e.has("keep off: power off #1 failed"));
    assert!(logged("keep off power off #1 failed (no window)"));
}

#[test]
fn test_notify_failure_is_reported() {
    let e = Env::new();
    lock(&e.listener.0).notify =
        "display state notification not registered (Windows error 5)".into();
    e.mode.apply(&both());
    assert!(logged("the displays can't be kept off"));
    assert!(e.has("Windows error 5"));
}

#[test]
fn test_screen_saver_in_front_does_not_hold_the_power_off_timer() {
    // Found on the user's PC (2026-11-15): with the screen saver running, Windows reports
    // "busy" and the screen saver is in front; the power-off timer must still fire (S6, S7).
    let e = Env::new();
    e.mode.apply(&enabled()); // both timers: screen saver 60 s, power off 120 s
    e.run(60);
    assert!(!e.api.s().started.is_empty());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "scrnsave.scr".into();
    }
    e.run(61);
    assert_eq!(e.api.off(), 1);
    assert_eq!(e.st().hold, "");
}

#[test]
fn test_screen_saver_behind_another_window_does_not_hold_the_power_off() {
    // Found on the user's PC (2026-11-16, a TV as a second display): the screen saver runs,
    // Windows reports "busy", but the program in front stays claude.exe (S6, S7).
    let e = Env::new();
    e.mode.apply(&enabled());
    e.run(60);
    assert!(!e.api.s().started.is_empty());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.saver_running = true;
        s.foreground = "claude.exe".into();
    }
    e.run(61);
    assert_eq!(e.api.off(), 1);
    assert_eq!(e.st().hold, "");
}

#[test]
fn test_a_real_full_screen_program_still_holds_the_power_off() {
    let e = Env::new();
    e.mode.apply(&enabled());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "StarCitizen.exe".into();
    }
    e.run(200);
    assert!(e.api.off() == 0 && e.api.s().started.is_empty());
    assert_eq!(e.st().hold, HOLD_FULLSCREEN);
}

// ----- device hooks (S21, S23; contract-5 "Core hooks")

#[test]
fn test_before_power_off_runs_just_before_the_first_power_off() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(119);
    assert!(calls_of(&calls).is_empty());
    e.run(1);
    // Called with no power-off sent yet; the power-off follows at once.
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_before_power_off_once_per_idle_period_not_for_resends() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(120);
    for _ in 0..3 {
        e.adv(1.5);
        e.mode.on_display_state(true);
    }
    e.adv(0.2);
    e.mode.on_display_state(true); // inside the gap: retried by the tick
    e.run(5);
    assert_eq!(e.api.off(), 5);
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    e.note(Some(KB1), "mouse", false, false);
    e.run(120);
    assert_eq!(calls_of(&calls), vec!["before:0", "after:5", "before:5"]);
}

#[test]
fn test_after_input_not_for_gremlins_own_input() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(120);
    for _ in 0..10 {
        e.input.note_input(true, None, "", false, false);
        e.run(1);
    }
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    assert!(e.st().keeping_off);
}

#[test]
fn test_hooks_not_called_without_the_power_off_timer() {
    let e = Env::new();
    let calls = hooks(&e);
    // Input before the wait, the screen saver alone, then the mode off.
    e.mode.apply(&off_only(0));
    e.run(60);
    e.note(Some(KB1), "mouse", false, false);
    e.run(60);
    e.mode.apply(&on(true, 0, false, 0));
    e.run(200);
    e.note(Some(KB1), "mouse", false, false);
    e.run(1);
    assert_eq!(e.api.started(), 1);
    e.mode.apply(&Settings::default());
    e.run(500);
    e.mode.tick();
    assert!(calls_of(&calls).is_empty() && e.api.off() == 0);
}

#[test]
fn test_hooks_not_called_while_the_mode_is_off() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.mode.apply(&Settings::default());
    e.note(Some(KB1), "mouse", false, false);
    e.run(300);
    assert_eq!(calls_of(&calls), vec!["before:0"]);
}

#[test]
fn test_hook_held_back_by_the_gap_runs_with_the_power_off() {
    let e = Env::new();
    let calls = hooks(&e);
    e.mode.apply(&off_only(5));
    e.run(4);
    lock(&e.mode.inner).last_power_off = e.clock.monotonic().as_secs_f64() + 0.5;
    e.run(1);
    assert!(calls_of(&calls).is_empty() && e.api.off() == 0);
    e.run(1);
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_none_hooks_are_fine() {
    let e = Env::new();
    e.mode.set_device_hooks(None, None);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.note(Some(KB1), "keyboard", false, false);
    e.run(120);
    assert_eq!(e.api.off(), 2);
}

#[test]
fn test_hooks_are_traced() {
    let e = Env::new();
    hooks(&e);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.note(Some(KB1), "keyboard", false, false);
    e.run(1);
    let lines = e.lines();
    let hook_lines: Vec<&String> = lines.iter().filter(|x| x.contains("device hook")).collect();
    assert_eq!(
        hook_lines,
        vec!["device hook: before power off", "device hook: after input"]
    );
    let hook = lines
        .iter()
        .position(|l| l == "device hook: before power off")
        .unwrap();
    let sent = lines
        .iter()
        .position(|l| l == "action fired: power off displays: sent")
        .unwrap();
    assert!(hook < sent);
}

#[test]
fn test_s21_nothing_to_wait_for_powers_off_at_once() {
    let e = Env::new();
    e.mode.set_device_hooks(before(|| None), None); // no devices / no helper
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(e.api.off(), 1);
    let done = multi(&e, 1);
    done.set_busy(false); // already done when asked
    e.note(Some(KB1), "keyboard", false, false);
    e.run(120);
    assert_eq!(e.api.off(), 2);
}

// --- Wake PC (S3, S28-S31): only ticked keyboards and mice count

#[test]
fn test_unticked_input_does_not_end_keep_off_or_call_after_input() {
    let e = wake_env();
    let calls = hooks(&e);
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    e.device(MOUSE, "mouse");
    e.run(2);
    assert_eq!(calls_of(&calls), vec!["before:0"]);
    assert!(e.st().keeping_off);
    e.device(KB, "keyboard");
    e.run(1);
    assert_eq!(calls_of(&calls), vec!["before:0", "after:1"]);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_no_wake_list_yet_counts_every_device() {
    let e = wake_env();
    e.mode.apply(&both());
    e.run(20);
    e.device(MOUSE, "mouse");
    e.run(1);
    assert!(approx(e.st().idle_s, 1.0));
    assert_eq!(e.st().hold, "");
    assert!(e.api.s().physical_calls.is_empty()); // no list, no listener: no lookup
}

#[test]
fn test_physical_id_lookup_failure_is_not_counted() {
    let e = wake_env();
    // A lookup that fails answers "": the device is never counted (Python's broken lookup).
    e.input.set_physical_lookup(Arc::new(|_| String::new()));
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.mode.apply(&both());
    e.run(20);
    e.device(KB, "keyboard");
    e.run(1);
    assert!(approx(e.st().idle_s, 21.0));
}

fn press_collector(e: &Env) -> Arc<Mutex<Vec<(String, String)>>> {
    let got: Arc<Mutex<Vec<(String, String)>>> = Arc::default();
    let g = got.clone();
    e.mode
        .set_press_listener(Some(Arc::new(move |i: &str, k: &str| {
            lock(&g).push((i.into(), k.into()))
        })));
    got
}

fn activity_collector(e: &Env) -> Arc<Mutex<Vec<String>>> {
    let got: Arc<Mutex<Vec<String>>> = Arc::default();
    let g = got.clone();
    e.mode
        .set_activity_listener(Some(Arc::new(move |i: &str| lock(&g).push(i.into()))));
    got
}

#[test]
fn test_presses_reach_the_listener_on_the_main_thread() {
    let e = wake_env();
    let got = press_collector(&e);
    assert!(e.mode.start_detection());
    assert_eq!(lock(&e.listener.0).started, 1);
    assert!(e.mode.wants_drain()); // the main thread drains while off
    e.note(Some(KB), "keyboard", true, false);
    e.note(Some(MOUSE), "mouse", true, false);
    assert!(lock(&got).is_empty()); // never called on the listener thread
    e.mode.drain();
    assert_eq!(
        *lock(&got),
        vec![
            (KB_ID.to_owned(), "keyboard".to_owned()),
            (MOUSE_ID.to_owned(), "mouse".to_owned())
        ]
    );
}

#[test]
fn test_moves_wheel_and_key_up_are_not_presses() {
    let e = wake_env();
    let got = press_collector(&e);
    e.mode.start_detection();
    e.note(Some(MOUSE), "mouse", false, false);
    e.note(Some(KB), "keyboard", false, false);
    e.note(None, "keyboard", true, false); // a program
    e.mode.drain();
    assert!(lock(&got).is_empty());
}

#[test]
fn test_presses_reported_once_a_second_per_device_and_kind() {
    let e = wake_env();
    let got = press_collector(&e);
    e.mode.start_detection();
    for _ in 0..5 {
        e.note(Some(KB), "keyboard", true, false);
    }
    e.note(Some(KB), "mouse", true, false);
    e.adv(0.5);
    e.note(Some(KB), "keyboard", true, false);
    e.adv(0.5);
    e.note(Some(KB), "keyboard", true, false);
    e.mode.drain();
    assert_eq!(
        *lock(&got),
        vec![
            (KB_ID.to_owned(), "keyboard".to_owned()),
            (KB_ID.to_owned(), "mouse".to_owned()),
            (KB_ID.to_owned(), "keyboard".to_owned())
        ]
    );
}

#[test]
fn test_press_from_an_unticked_device_is_reported_but_not_counted() {
    let e = wake_env();
    let got = press_collector(&e);
    e.mode.set_wake_devices(&[]);
    e.mode.apply(&both());
    e.run(20);
    e.note(Some(MOUSE), "mouse", true, false);
    e.run(1); // the tick drains while the mode is on
    assert_eq!(*lock(&got), vec![(MOUSE_ID.to_owned(), "mouse".to_owned())]);
    assert!(approx(e.st().idle_s, 21.0));
}

#[test]
fn test_no_press_listener_reports_nothing() {
    let e = wake_env();
    let got = press_collector(&e);
    e.mode.set_press_listener(None);
    e.mode.start_detection();
    e.note(Some(KB), "keyboard", true, false);
    e.mode.drain();
    assert!(lock(&got).is_empty());
    assert!(e.api.s().physical_calls.is_empty());
}

#[test]
fn test_activity_reaches_the_listener_on_the_main_thread() {
    let e = wake_env();
    let got = activity_collector(&e);
    assert!(e.mode.start_detection());
    assert!(e.mode.wants_drain()); // drained while off
    e.note(Some(MOUSE), "mouse", false, false); // movement, no press
    e.note(Some(KB), "keyboard", false, false); // key up
    assert!(lock(&got).is_empty()); // never called on the listener thread
    e.mode.drain();
    assert_eq!(*lock(&got), vec![MOUSE_ID.to_owned(), KB_ID.to_owned()]);
}

#[test]
fn test_activity_from_ticked_and_unticked_devices() {
    let e = wake_env();
    let got = activity_collector(&e);
    e.mode.set_wake_devices(&[KB_ID.into()]);
    e.mode.apply(&both());
    e.run(20);
    e.note(Some(MOUSE), "mouse", false, false);
    e.note(Some(KB), "keyboard", true, false);
    e.run(1); // the tick drains while the mode is on
    assert_eq!(*lock(&got), vec![MOUSE_ID.to_owned(), KB_ID.to_owned()]);
}

#[test]
fn test_activity_once_per_device_every_half_second() {
    let e = wake_env();
    let got = activity_collector(&e);
    e.mode.start_detection();
    for _ in 0..5 {
        e.note(Some(KB), "keyboard", false, false);
    }
    e.note(Some(KB), "mouse", false, false); // same device, other kind
    e.note(Some(MOUSE), "mouse", false, false);
    e.adv(0.4);
    e.note(Some(KB), "keyboard", false, false);
    e.adv(0.1);
    e.note(Some(KB), "keyboard", false, false);
    e.mode.drain();
    assert_eq!(
        *lock(&got),
        vec![KB_ID.to_owned(), MOUSE_ID.to_owned(), KB_ID.to_owned()]
    );
}

#[test]
fn test_activity_skips_program_and_own_input() {
    let e = wake_env();
    let got = activity_collector(&e);
    e.mode.start_detection();
    e.note(None, "keyboard", true, false);
    e.input.note_input(true, Some(KB), "keyboard", false, false);
    e.mode.drain();
    assert!(lock(&got).is_empty());
}

#[test]
fn test_activity_and_press_listeners_side_by_side() {
    let e = wake_env();
    let acts = activity_collector(&e);
    let presses = press_collector(&e);
    e.mode.start_detection();
    for _ in 0..3 {
        e.note(Some(KB), "keyboard", true, false);
        e.note(Some(MOUSE), "mouse", false, false);
    }
    e.mode.drain();
    assert_eq!(*lock(&acts), vec![KB_ID.to_owned(), MOUSE_ID.to_owned()]);
    assert_eq!(
        *lock(&presses),
        vec![(KB_ID.to_owned(), "keyboard".to_owned())]
    );
    assert_eq!(e.api.s().physical_calls, vec![KB, MOUSE]); // cached per handle
}

#[test]
fn test_no_activity_listener_reports_nothing() {
    let e = wake_env();
    let got = activity_collector(&e);
    e.mode.set_activity_listener(None);
    e.mode.start_detection();
    e.note(Some(KB), "keyboard", false, false);
    e.mode.drain();
    assert!(lock(&got).is_empty());
    assert!(e.api.s().physical_calls.is_empty());
}

#[test]
fn test_activity_is_not_traced() {
    let e = wake_env();
    e.mode.set_activity_listener(Some(Arc::new(|_: &str| {})));
    e.mode.start_detection();
    let before = e.lines();
    e.note(Some(KB), "keyboard", false, false);
    e.note(Some(MOUSE), "mouse", false, false);
    e.mode.drain();
    assert_eq!(e.lines(), before);
}

#[test]
fn test_detection_leaves_the_listener_to_the_mode() {
    let e = Env::new();
    e.mode.apply(&both());
    e.mode.start_detection();
    e.mode.stop_detection();
    assert_eq!(lock(&e.listener.0).stopped, 0); // the mode is on: it keeps listening
    e.mode.start_detection();
    e.mode.apply(&Settings::default());
    assert_eq!(lock(&e.listener.0).stopped, 0); // Wake PC is still detecting
    e.mode.stop_detection();
    assert_eq!(lock(&e.listener.0).stopped, 1);
}

#[test]
fn test_trace_wake_devices_not_counted_and_press() {
    let e = wake_env();
    e.mode.set_wake_devices(&[KB_ID.into()]);
    assert!(e.lines().iter().any(|l| l == "wake devices: 1 ticked"));
    e.mode
        .set_press_listener(Some(Arc::new(|_: &str, _: &str| {})));
    e.mode.apply(&both());
    for _ in 0..5 {
        e.note(Some(MOUSE), "mouse", false, false);
    }
    e.run(1);
    let line = "not counted: G502 HERO Gaming Mouse (mouse) is not ticked";
    assert_eq!(e.count(line), 1);
    e.note(Some(KB), "keyboard", true, false);
    e.run(1);
    assert!(e
        .lines()
        .iter()
        .any(|l| l == "press: Razer BlackWidow V3 (keyboard)"));
    e.mode.set_wake_devices(&[KB_ID.into()]); // the list changed: reported again
    e.note(Some(MOUSE), "mouse", false, false);
    e.run(1);
    assert_eq!(e.count(line), 2);
}

#[test]
fn test_ssm2_press_from_a_device_off_the_wake_list_is_not_a_press() {
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(5));
    let c = InputClock::new(Arc::new(clock));
    c.set_physical_lookup(Arc::new(|_| "OTHER".into()));
    c.set_wake_ids(Some(HashSet::from(["WAKE".to_owned()])));
    c.note_input(false, Some(0x1001), "keyboard", true, false);
    assert_eq!(c.last_press(), 0.0);
}

#[test]
fn test_input_clock_last_press() {
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(5));
    let c = InputClock::new(Arc::new(clock.clone()));
    let tick = || clock.step(Duration::from_secs(1));
    assert_eq!(c.last_press(), 0.0);
    tick(); // 6
    c.note_input(false, Some(0x1001), "mouse", false, false); // movement
    assert!(c.last_press() == 0.0 && c.last_input() == 6.0);
    tick(); // 7
    c.note_input(false, Some(0x1001), "mouse", false, true);
    assert_eq!(c.last_press(), 7.0);
    tick(); // 8
    c.note_input(false, None, "keyboard", true, false); // a program
    c.note_input(true, Some(0x1001), "keyboard", true, false);
    assert_eq!(c.last_press(), 7.0);
    tick(); // 9
    c.note_input(false, Some(0x1001), "keyboard", true, false);
    assert_eq!(c.last_press(), 9.0);
}

#[test]
fn test_input_clock_note_input() {
    let clock = VirtualClock::new(UNIX_EPOCH, Duration::from_secs(5));
    let c = InputClock::new(Arc::new(clock.clone()));
    clock.step(Duration::from_secs(4));
    c.note_input(true, None, "", false, false);
    assert_eq!(c.last_input(), 5.0);
    c.note_input(false, None, "", false, false);
    assert_eq!(c.last_input(), 9.0);
}

// --- SSM2 batch (contract-SSM2: items 5, 6, 7, 9, 10)

#[test]
fn test_ssm2_devices_wait_is_clamped_and_defaults_to_10() {
    let e = Env::new();
    assert_eq!(Settings::default().devices_wait_s, 10);
    e.mode.apply(&Settings {
        devices_wait_s: 0,
        ..Settings::default()
    });
    assert_eq!(e.mode.settings().devices_wait_s, 1);
    e.mode.apply(&Settings {
        devices_wait_s: 500,
        ..Settings::default()
    });
    assert_eq!(e.mode.settings().devices_wait_s, 60);
}

#[test]
fn test_ssm2_devices_wait_setting_is_the_limit() {
    let e = Env::new();
    multi(&e, 1);
    e.mode.apply(&Settings {
        devices_wait_s: 3,
        ..off_only(0)
    });
    e.run(120);
    assert!(e.st().waiting_for_devices);
    e.run(2);
    assert_eq!(e.api.off(), 0);
    e.run(1);
    assert!(e.api.off() == 1 && !e.st().waiting_for_devices);
    assert!(e.has("devices still being switched off after 3 s: power off sent"));
}

#[test]
fn test_ssm2_listener_poll_sends_the_power_off_without_a_tick() {
    let e = Env::new();
    let dev = multi(&e, 2);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(!lock(&e.listener.0).polls.is_empty() && e.api.off() == 0);
    // Still busy: the poll asks for more time.
    e.adv(0.1);
    assert!(e.mode.on_power_wait_timer().is_some());
    dev.set_busy(false);
    e.adv(0.1);
    assert_eq!(e.mode.on_power_wait_timer(), None); // no tick in between
    assert!(e.api.off() == 1 && e.st().keeping_off);
    // Its trace lines wait for the main thread.
    assert!(!e.has("devices switched off in "));
    e.mode.tick();
    assert!(e.has("devices switched off in "));
    e.run(3);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_ssm2_listener_poll_sends_at_the_limit() {
    let e = Env::new();
    multi(&e, 1);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.adv(10.0);
    assert_eq!(e.mode.on_power_wait_timer(), None);
    assert_eq!(e.api.off(), 1);
}

#[test]
fn test_ssm2_listener_poll_never_sends_after_input() {
    let e = Env::new();
    let dev = multi(&e, 1);
    e.mode.apply(&off_only(0));
    e.run(120);
    e.note(Some(KB1), "keyboard", false, false);
    dev.set_busy(false);
    e.adv(0.1);
    assert_eq!(e.mode.on_power_wait_timer(), None);
    assert_eq!(e.api.off(), 0);
}

#[test]
fn test_ssm2_window_proc_poll_timer_kills_it_and_polls() {
    // The window procedure is the listener thread's; it calls the mode's poll timer.
    let e = Env::new();
    let dev = multi(&e, 1);
    e.mode.apply(&off_only(0));
    e.run(120);
    dev.set_busy(false);
    assert_eq!(e.mode.on_power_wait_timer(), None);
    assert_eq!(e.api.off(), 1);
}

// ----- S38: the device counts come from the time away's record

fn away_and_back(e: &Env, dev: &Multi) {
    dev.set_busy(false);
    e.run(130);
    assert!(e.st().keeping_off);
    e.note(Some(KB1), "mouse", false, false);
    e.run(1);
    assert!(!e.st().keeping_off);
}

fn device_counts(e: &Env) -> (usize, usize) {
    let status = e.st();
    let away = status.last_away.clone().unwrap();
    let Value::Object(map) = status.to_json()["last_away"].clone() else {
        panic!("last_away is not an object");
    };
    let mut keys: Vec<&str> = map.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        [
            "devices_back",
            "devices_off",
            "end",
            "off_s",
            "start",
            "wakes"
        ]
    );
    (away.devices_off, away.devices_back)
}

fn lock_probe(e: &Arc<Env>, dev: &Multi) {
    let weak = Arc::downgrade(e);
    *lock(&dev.probe) = Some(Arc::new(move || {
        weak.upgrade()
            .is_none_or(|env| env.mode.inner.try_lock().is_ok())
    }));
}

#[test]
fn test_s38_counts_are_read_at_each_status() {
    for mode_off in [false, true] {
        let e = Arc::new(Env::new());
        let dev = multi(&e, 3);
        e.mode.apply(&off_only(0));
        away_and_back(&e, &dev);
        if mode_off {
            e.mode.apply(&Settings::default()); // status() is the off status
        }
        let record = dev.record(0);
        lock_probe(&e, &dev); // counts() must run with the mode's lock free
        assert_eq!(device_counts(&e), (0, 0));
        lock(&record).0 = 2;
        assert_eq!(device_counts(&e), (2, 0));
        lock(&record).1 = 1;
        assert_eq!(device_counts(&e), (2, 1));
        lock(&record).1 = 2;
        assert_eq!(device_counts(&e), (2, 2));
    }
}

#[test]
fn test_s38_the_next_power_off_leaves_last_away_until_it_ends() {
    let e = Env::new();
    let dev = multi(&e, 2);
    e.mode.apply(&off_only(0));
    away_and_back(&e, &dev);
    *lock(&dev.record(0)) = (2, 1);
    dev.set_busy(true);
    e.run(125); // the next one is switching devices off
    assert!(lock(&dev.records).len() == 2 && e.st().waiting_for_devices);
    lock(&dev.record(1)).0 = 1;
    assert_eq!(device_counts(&e), (2, 1));
    // Cancelled by input: still the time before.
    e.note(Some(KB1), "mouse", false, false);
    e.run(1);
    assert_eq!(device_counts(&e), (2, 1));
    dev.set_busy(false);
    e.run(125);
    assert!(e.st().keeping_off && lock(&dev.records).len() == 3);
    lock(&dev.record(2)).0 = 1;
    assert_eq!(device_counts(&e), (2, 1));
    lock(&dev.record(0)).1 = 2; // plugged in later: still counts in its own time
    assert_eq!(device_counts(&e), (2, 2));
    e.note(Some(KB1), "mouse", false, false);
    e.run(1);
    assert_eq!(device_counts(&e), (1, 0));
    // Ended by the mode instead: nothing changes.
    e.run(125);
    assert!(e.st().keeping_off);
    e.mode.apply(&Settings::default());
    assert_eq!(device_counts(&e), (1, 0));
}

#[test]
fn test_s38_no_record_counts_nothing() {
    let e = Env::new();
    let dev = multi(&e, 2);
    e.mode.apply(&off_only(0));
    away_and_back(&e, &dev);
    lock(&dev.record(0)).0 = 2;
    e.mode.set_device_hooks(before(|| None), None); // no devices / no helper
    away_and_back(&e, &dev);
    assert_eq!(device_counts(&e), (0, 0));
}

#[test]
fn test_s38_a_repeated_power_off_without_devices_keeps_the_record() {
    let e = Env::new();
    let dev = multi(&e, 2);
    dev.set_busy(false);
    e.mode.apply(&off_only(0));
    e.run(125);
    lock(&dev.record(0)).0 = 2;
    e.mode.set_device_hooks(before(|| None), None);
    e.mode.turn_off_now(); // within the same time away
    e.run(5);
    e.note(Some(KB1), "keyboard", true, false);
    e.run(1);
    assert_eq!(device_counts(&e), (2, 0));
}

// ----- S40: Turn displays off now ignores movement and program input

type Input = (Option<u64>, &'static str, bool, bool);

const NOT_PRESSES: [Input; 3] = [
    (Some(0x1001), "mouse", false, false), // movement
    (None, "mouse", false, false),         // a program
    (None, "keyboard", true, false),       // a program
];
const PRESSES: [(&str, bool, bool); 3] = [
    ("keyboard", true, false),
    ("mouse", true, false),
    ("mouse", false, true),
];

/// Turn displays off now with a device still being switched off.
fn turn_off_waiting(e: &Env) -> Arc<Multi> {
    let dev = multi(e, 1);
    e.mode.apply(&on(true, 3600, true, 7200));
    e.run(2);
    e.mode.turn_off_now();
    assert!(dev.starts() == 1 && e.api.off() == 0);
    dev
}

#[test]
fn test_s40_movement_during_the_device_wait_does_not_cancel() {
    for (source, kind, press, wheel) in NOT_PRESSES {
        let e = Env::new();
        let dev = turn_off_waiting(&e);
        e.adv(0.05);
        e.note(source, kind, press, wheel); // right after the menu click
        assert_eq!(e.mode.on_power_wait_timer(), Some(DEVICES_POLL_S));
        e.run(1);
        dev.set_busy(false);
        assert_eq!(e.mode.on_power_wait_timer(), None);
        assert!(e.api.off() == 1 && e.st().keeping_off);
    }
}

#[test]
fn test_s40_press_during_the_device_wait_cancels() {
    for (kind, press, wheel) in PRESSES {
        let e = Env::new();
        let dev = turn_off_waiting(&e);
        e.adv(0.05);
        e.note(Some(0x1001), kind, press, wheel);
        assert_eq!(e.mode.on_power_wait_timer(), None);
        e.run(1);
        dev.set_busy(false);
        e.run(5);
        assert!(e.api.off() == 0 && !e.st().keeping_off);
    }
}

#[test]
fn test_s40_movement_within_2_s_after_power_off_does_not_wake() {
    for (source, kind, press, wheel) in NOT_PRESSES {
        let e = Env::new();
        e.mode.apply(&on(true, 3600, true, 7200));
        e.run(2);
        e.mode.turn_off_now();
        assert_eq!(e.api.off(), 1);
        e.adv(1.5);
        e.note(source, kind, press, wheel);
        e.mode.tick();
        assert!(e.st().keeping_off);
        e.adv(0.2);
        e.mode.on_display_state(true); // Windows woke them: keep off still re-sends
        assert_eq!(e.api.off(), 2);
        e.run(10);
        assert!(e.st().keeping_off); // the in-time movement never wakes later
        e.note(source, kind, press, wheel); // after the 2 s
        e.run(1);
        assert!(!e.st().keeping_off);
    }
}

#[test]
fn test_s40_press_within_2_s_after_power_off_wakes() {
    for (kind, press, wheel) in PRESSES {
        let e = Env::new();
        e.mode.apply(&on(true, 3600, true, 7200));
        e.run(2);
        e.mode.turn_off_now();
        e.adv(0.5);
        e.note(Some(0x1001), kind, press, wheel);
        e.mode.tick();
        assert!(!e.st().keeping_off);
    }
}

#[test]
fn test_s40_timer_device_wait_still_cancelled_by_movement() {
    let e = Env::new();
    let dev = multi(&e, 1);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(dev.starts() == 1 && e.api.off() == 0);
    e.adv(0.05);
    e.note(Some(0x1001), "mouse", false, false);
    assert_eq!(e.mode.on_power_wait_timer(), None);
    dev.set_busy(false);
    e.run(1);
    assert_eq!(e.api.off(), 0);
}

#[test]
fn test_s40_test_now_still_wakes_on_movement_after_power_off() {
    let e = Env::new();
    e.mode.apply(&on(true, 3600, true, 7200));
    e.mode.start_test(1.0);
    e.run(1);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    e.adv(0.5);
    e.note(Some(0x1001), "mouse", false, false);
    e.mode.tick();
    assert!(!e.st().keeping_off);
}

#[test]
fn test_s40_quiet_time_ends_with_the_next_wake() {
    let e = Env::new();
    e.mode.apply(&off_only(60));
    e.run(2);
    e.mode.turn_off_now();
    e.run(5);
    e.note(Some(0x1001), "mouse", false, false);
    e.run(1);
    assert!(!e.st().keeping_off);
    e.run(60); // the timer's own power-off: movement wakes at once again
    assert!(e.api.off() == 2 && e.st().keeping_off);
    e.adv(0.5);
    e.note(Some(0x1001), "mouse", false, false);
    e.mode.tick();
    assert!(!e.st().keeping_off);
}

// ----- S7b: hold off while a game controller is in use

#[test]
fn test_controller_hold_traces_a_new_device() {
    let e = Env::new();
    e.mode.apply(&both());
    {
        let mut t = lock(&e.tracker.0);
        t.used = true;
        t.name = "Pad A".into();
    }
    e.run(2);
    lock(&e.tracker.0).name = "Pad B".into();
    e.run(1);
    assert!(e.has("hold device: Pad B"));
    assert_eq!(
        e.lines()
            .iter()
            .filter(|t| t.contains("hold began"))
            .count(),
        1
    );
}

#[test]
fn test_controller_hold_off_when_switched_off() {
    let e = Env::new();
    e.mode.apply(&Settings {
        hold_controller: false,
        ..both()
    });
    {
        let mut t = lock(&e.tracker.0);
        t.used = true;
        t.name = "Pad".into();
    }
    e.run(120);
    assert_eq!(e.api.off(), 1);
    assert_eq!(e.st().hold, "");
    assert!(!lock(&e.tracker.0).attached);
}

#[test]
fn test_shutdown_detaches_tracker() {
    let e = Env::new();
    e.mode.apply(&both());
    assert!(lock(&e.tracker.0).attached);
    e.mode.shutdown();
    assert!(!lock(&e.tracker.0).attached);
}

// ----- Wake PC device list (S28; Python test_ssm_core.py)

fn part(physical: &str, name: &str, kind: &str) -> (String, String, String) {
    (physical.into(), name.into(), kind.into())
}

fn device(physical: &str, name: &str, kinds: &[&str]) -> InputDevice {
    InputDevice {
        physical_id: physical.into(),
        name: name.into(),
        kinds: kinds.iter().map(|k| (*k).to_owned()).collect(),
    }
}

#[test]
fn test_group_input_devices_one_row_per_physical_device() {
    let rows = group_input_devices(vec![
        part("USB\\SC", "", "mouse"),
        part("USB\\SC", "Steam Controller", "keyboard"),
        part("USB\\SC", "Other name", "mouse"),
        part("USB\\KB", "Keyboard", "keyboard"),
        part("", "Unknown", "mouse"),
    ]);
    assert_eq!(
        rows,
        vec![
            device("USB\\SC", "Steam Controller", &["keyboard", "mouse"]),
            device("USB\\KB", "Keyboard", &["keyboard"]),
        ]
    );
}

#[test]
fn test_input_devices_groups_parts_and_skips_pathless() {
    let api = FakeApi::new();
    {
        let mut s = api.s();
        s.raw_parts = vec![
            (1, "mouse".into()),
            (2, "keyboard".into()),
            (3, "mouse".into()),
            (4, "keyboard".into()),
        ];
        // Handle 4 has no path; 3 has one but a different physical device.
        for (h, p) in [
            (1u64, r"\\?\HID#SC&Col01#1#{g}"),
            (2, r"\\?\HID#SC&Col02#1#{g}"),
            (3, "x#y"),
        ] {
            s.paths.insert(h, p.into());
        }
        s.physical.insert(1, "USB\\SC".into());
        s.physical.insert(2, "USB\\SC".into());
        s.physical.insert(3, "USB\\OTHER".into());
        s.physical.insert(4, "USB\\GHOST".into());
        s.names.insert(2, "Steam Controller".into());
    }
    assert_eq!(
        api.input_devices(),
        vec![
            device("USB\\SC", "Steam Controller", &["keyboard", "mouse"]),
            device("USB\\OTHER", "", &["mouse"]),
        ]
    );
}

#[test]
fn test_input_devices_never_raises() {
    let api = FakeApi::new();
    api.s().raw_parts_error = Some("no list".into());
    assert_eq!(api.input_devices(), Vec::<InputDevice>::new());
}

// RUST-SSM-REST: the main timer, the hooks' and the record's failures (GAP-SSM).

#[derive(Default)]
struct FakeMainTimer {
    armed: Mutex<Vec<f64>>,
    cancelled: Mutex<usize>,
}

impl MainTimer for FakeMainTimer {
    fn arm(&self, delay_s: f64) {
        lock(&self.armed).push(delay_s);
    }
    fn cancel(&self) {
        *lock(&self.cancelled) += 1;
    }
}

#[test]
fn test_timer_rearms_while_on_and_stops_when_off() {
    let e = Env::new();
    let timers = Arc::new(FakeMainTimer::default());
    e.mode.set_main_timer(Some(timers.clone()));
    e.mode.apply(&both());
    assert_eq!(*lock(&timers.armed), vec![TICK_S]);
    e.adv(1.0);
    e.mode.on_timer();
    assert_eq!(lock(&timers.armed).len(), 2);
    e.mode.apply(&Settings::default());
    assert_eq!(*lock(&timers.cancelled), 1);
    e.mode.on_timer();
    assert_eq!(lock(&timers.armed).len(), 2);
}

#[test]
fn test_hold_program_unknown_is_empty() {
    // Rust's `foreground_program` answers "" where Python's raises.
    let e = Env::new();
    e.mode.apply(&both());
    e.api.s().busy = true;
    e.api.s().foreground = String::new();
    e.run(2);
    let st = e.st();
    assert_eq!(
        (st.hold.as_str(), st.hold_program.as_str()),
        (HOLD_FULLSCREEN, "")
    );
}

#[test]
fn test_keep_off_stops_when_switched_off() {
    let e = Env::new();
    keep_off(&e);
    e.mode.apply(&Settings::default());
    e.adv(5.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 1);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_keep_off_stops_when_power_off_row_switched_off() {
    let e = Env::new();
    keep_off(&e);
    e.mode.apply(&on(true, 0, false, 0));
    e.adv(5.0);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 1);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_a_failing_screen_saver_check_falls_back_to_the_window_in_front() {
    // Rust's `screen_saver_running` answers false where Python's raises.
    let e = Env::new();
    e.api.s().saver_running = false;
    e.mode.apply(&enabled());
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "StarCitizen.exe".into();
    }
    e.run(200);
    assert_eq!(e.api.off(), 0);
    assert_eq!(e.st().hold, HOLD_FULLSCREEN);
}

#[test]
fn test_hook_exceptions_are_logged_and_the_power_off_still_sent() {
    // Rust hooks can't raise: a panicking hook is the same outcome (logged, power-off sent).
    let e = Env::new();
    let before: BeforePowerOff = Box::new(|| panic!("helper gone (before power off)"));
    let after: AfterInput = Box::new(|| panic!("helper gone (after input)"));
    e.mode.set_device_hooks(Some(before), Some(after));
    e.mode.apply(&off_only(0));
    e.run(120);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    e.device(0x1001, "keyboard");
    e.run(1);
    assert!(!e.st().keeping_off);
    assert!(logged(
        "Screen Saver Mode: device hook before power off failed"
    ));
    assert!(logged("Screen Saver Mode: device hook after input failed"));
    assert!(e.has("device hook before power off failed (see the log)"));
    assert!(e.has("device hook after input failed (see the log)"));
}

struct Raising {
    busy_panics: Mutex<bool>,
    counts_panics: Mutex<bool>,
}

impl PowerOffWait for Raising {
    fn asked(&self) -> usize {
        2
    }
    fn busy(&self) -> bool {
        if *lock(&self.busy_panics) {
            panic!("no disabler");
        }
        true
    }
    fn counts(&self) -> (usize, usize) {
        if *lock(&self.counts_panics) {
            panic!("no counts");
        }
        (2, 0)
    }
}

#[test]
fn test_s38_a_raising_record_is_logged() {
    let e = Env::new();
    let record = Arc::new(Raising {
        busy_panics: Mutex::new(false),
        counts_panics: Mutex::new(false),
    });
    let r = record.clone();
    let hook: BeforePowerOff = Box::new(move || Some(r.clone() as Arc<dyn PowerOffWait>));
    e.mode.set_device_hooks(Some(hook), None);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(e.api.off(), 0); // busy
    *lock(&record.busy_panics) = true;
    e.run(1);
    assert_eq!(e.api.off(), 1); // a panicking busy() is not busy
    e.device(0x1001, "mouse");
    e.run(1);
    *lock(&record.counts_panics) = true;
    assert_eq!(device_counts(&e), (0, 0));
    assert!(logged("Screen Saver Mode: device wait probe failed"));
    assert!(logged("Screen Saver Mode: device counts could not be read"));
}

/// SSM-DEADLOCK (2026-12-13 freeze, verified from the dump): tracing on with Screen Saver Mode
/// ticked, a timer tick whose hold changes tells the tracer, and the tracer's Screen Saver Mode
/// snapshot provider reads the mode's hold (`hold_now`, as the UI backend's provider does).
/// The old tick called the tracer while it held the mode's lock: the provider waited on that
/// lock on the same thread, the thread never ended and the 5 s wait failed. Now the mode sends
/// its trace calls after letting go, so the snapshot reads the new hold, after its line.
#[test]
fn test_hold_change_with_tracing_on_does_not_deadlock() {
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(5000),
            Duration::from_secs(1000),
        )),
        None,
    );
    let (to_line, to_snapshot) = (tracer.clone(), tracer.clone());
    let e = Arc::new(Env::with_trace(Some(SsmTrace {
        line: Box::new(move |text, ring, t| to_line.screen_saver(text, ring, t)),
        snapshot_changed: Box::new(move || to_snapshot.snapshot_changed(SNAPSHOT_SECTION)),
    })));
    let weak = Arc::downgrade(&e);
    tracer.register_snapshot(SNAPSHOT_SECTION, move || {
        let Some(e) = weak.upgrade() else {
            return Vec::new();
        };
        let (hold, _by) = e.mode.hold_now();
        vec![format!("SSM hold: {hold}")]
    });
    tracer.set_screen_saver(true);
    tracer.set_enabled(true);
    e.mode.apply(&both());
    let worker = Arc::clone(&e);
    let handle = crate::threads::start(
        "ssm-deadlock-test",
        move || {
            worker.api.s().locked = true;
            worker.adv(1.0);
            worker.mode.on_timer();
        },
        None,
    )
    .expect("the test thread starts");
    assert!(
        handle.wait(Duration::from_secs(5)),
        "the tick called the tracer under the mode's lock (deadlock)"
    );
    let details: Vec<String> = tracer.lines().iter().map(|l| l.detail.clone()).collect();
    let at = |text: &str| details.iter().position(|d| d == text);
    let began = at("hold began: locked").expect("the hold line");
    let changed = at("State (Screen Saver Mode changed)").expect("the snapshot");
    assert!(began < changed);
    assert_eq!(
        details.get(changed + 1).map(String::as_str),
        Some("SSM hold: locked")
    );
}

/// LOCK-FIX (LOCK-AUDIT item 1), PROOF-SSM: Screen Saver Mode switched off, and the program
/// shut down, with tracing on and a hold active. The tracer half (`stop` telling the tracer
/// the snapshot changed) was already outboxed by SSM-DEADLOCK on the old code, which is why
/// this test used to pass there. What the old `stop` still did under the mode's lock was
/// `listener.stop()`: here the listener's stop reads the hold (`hold_now`, as the tracer's
/// provider does) once armed, so it waits on the lock `stop`'s own thread holds, the thread
/// never ends and the 5 s wait fails. Now `stop` defers `listener.stop()` until the lock is
/// let go, and the tracer calls go out then too. The probe is armed only just before each
/// switch-off or shutdown, so the listener's starts do not hide the stop's deadlock.
#[test]
fn test_switch_off_and_shutdown_with_a_hold_and_tracing_do_not_deadlock() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let tracer = Tracer::new(
        Arc::new(VirtualClock::new(
            UNIX_EPOCH + Duration::from_secs(5000),
            Duration::from_secs(1000),
        )),
        None,
    );
    let (to_line, to_snapshot) = (tracer.clone(), tracer.clone());
    let e = Arc::new(Env::with_trace(Some(SsmTrace {
        line: Box::new(move |text, ring, t| to_line.screen_saver(text, ring, t)),
        snapshot_changed: Box::new(move || to_snapshot.snapshot_changed(SNAPSHOT_SECTION)),
    })));
    let weak = Arc::downgrade(&e);
    tracer.register_snapshot(SNAPSHOT_SECTION, move || {
        let Some(e) = weak.upgrade() else {
            return Vec::new();
        };
        let (hold, _by) = e.mode.hold_now();
        vec![format!("SSM hold: {hold}")]
    });
    tracer.set_screen_saver(true);
    tracer.set_enabled(true);
    let armed = Arc::new(std::sync::atomic::AtomicBool::new(false));
    let (probe_env, probe_armed) = (Arc::downgrade(&e), Arc::clone(&armed));
    lock(&e.listener.0).probe = Some(Arc::new(move || {
        if probe_armed.load(Ordering::SeqCst) {
            if let Some(env) = probe_env.upgrade() {
                let _ = env.mode.hold_now();
            }
        }
    }));
    let done = Arc::new(AtomicUsize::new(0));
    let (worker, finished, arm) = (Arc::clone(&e), Arc::clone(&done), Arc::clone(&armed));
    let handle = crate::threads::start(
        "ssm-stop-lock-test",
        move || {
            for shut_down in [false, true] {
                worker.mode.apply(&both());
                worker.api.s().locked = true;
                worker.adv(1.0);
                worker.mode.tick();
                arm.store(true, Ordering::SeqCst);
                if shut_down {
                    worker.mode.shutdown();
                } else {
                    worker.mode.apply(&Settings::default());
                }
                arm.store(false, Ordering::SeqCst);
                worker.api.s().locked = false;
                finished.fetch_add(1, Ordering::SeqCst);
            }
        },
        None,
    )
    .expect("the test thread starts");
    assert!(
        handle.wait(Duration::from_secs(5)),
        "stop stopped the listener under the mode's lock (deadlock)"
    );
    assert_eq!(done.load(Ordering::SeqCst), 2);
    let details: Vec<String> = tracer.lines().iter().map(|l| l.detail.clone()).collect();
    let count = |text: &str| details.iter().filter(|d| *d == text).count();
    assert_eq!(count("hold began: locked"), 2);
    // Each hold began and each stop with the hold active told the tracer.
    assert_eq!(count("State (Screen Saver Mode changed)"), 4);
}

/// LOCK-FIX (LOCK-AUDIT item 3): the listener starts and stops with the mode's lock let go,
/// so a listener whose start or stop calls the mode back (its thread reading the mode) does
/// not deadlock. The old code started and stopped it inside `with`: the call back waited on
/// the mode's lock on the same thread, the thread never ended and the 5 s wait failed.
#[test]
fn test_listener_start_and_stop_may_call_the_mode() {
    use std::sync::atomic::{AtomicUsize, Ordering};
    let e = Arc::new(Env::new());
    let calls = Arc::new(AtomicUsize::new(0));
    let (weak, seen) = (Arc::downgrade(&e), Arc::clone(&calls));
    lock(&e.listener.0).probe = Some(Arc::new(move || {
        if let Some(env) = weak.upgrade() {
            let _ = env.mode.settings();
            seen.fetch_add(1, Ordering::SeqCst);
        }
    }));
    let worker = Arc::clone(&e);
    let handle = crate::threads::start(
        "ssm-listener-lock-test",
        move || {
            worker.mode.apply(&both()); // start
            worker.mode.apply(&Settings::default()); // stop
            worker.mode.start_detection(); // start
            worker.mode.stop_detection(); // stop
            worker.mode.apply(&both()); // start
            worker.mode.shutdown(); // stop
        },
        None,
    )
    .expect("the test thread starts");
    assert!(
        handle.wait(Duration::from_secs(5)),
        "the listener was started or stopped under the mode's lock (deadlock)"
    );
    assert_eq!(calls.load(Ordering::SeqCst), 6);
    let s = lock(&e.listener.0);
    assert_eq!((s.started, s.stopped), (3, 3));
}
