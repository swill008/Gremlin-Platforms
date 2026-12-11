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
        self.s().started.push(path.into());
        Ok(true)
    }
    fn power_off_displays(&self) -> Result<(), String> {
        self.s().powered_off += 1;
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
}

#[derive(Default)]
struct ListenerState {
    started: usize,
    stopped: usize,
    fail: bool,
    armed: Vec<f64>,
    polls: Vec<f64>,
    watching: bool,
}

#[derive(Default)]
struct FakeListener(Mutex<ListenerState>);

impl Listener for FakeListener {
    fn start(&self) -> Result<(), String> {
        let mut s = lock(&self.0);
        s.started += 1;
        if s.fail {
            Err("input hooks are off".into())
        } else {
            Ok(())
        }
    }
    fn stop(&self) {
        lock(&self.0).stopped += 1;
    }
    fn listening(&self) -> bool {
        let s = lock(&self.0);
        !s.fail && s.started > s.stopped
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
        let trace = SsmTrace {
            line: Box::new(move |text, _ring, t| lock(&sink).push((text.to_owned(), t))),
            snapshot_changed: Box::new(|| {}),
        };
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

#[test]
fn test_both_timers_fire_in_order_once_per_idle_period() {
    let e = Env::new();
    e.mode.apply(&both());
    e.run(59);
    assert_eq!(e.api.actions(), 0);
    e.run(1);
    assert_eq!((e.api.started(), e.api.off()), (1, 0));
    e.run(60);
    assert_eq!((e.api.started(), e.api.off()), (1, 1));
    e.run(500);
    assert_eq!(e.api.actions(), 2);
}

#[test]
fn test_a_switched_off_timer_never_fires() {
    let e = Env::new();
    e.mode.apply(&on(false, 0, false, 0));
    e.run(1000);
    assert_eq!(e.api.actions(), 0);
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
fn test_screen_saver_in_front_does_not_hold_the_power_off_timer() {
    let e = Env::new();
    e.mode.apply(&off_only(0));
    {
        let mut s = e.api.s();
        s.busy = true;
        s.foreground = "Mystify.scr".into();
    }
    e.run(120);
    assert_eq!(e.api.off(), 1);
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
fn test_ssm2_listener_poll_sends_the_power_off_without_a_tick() {
    let e = Env::new();
    let dev = devices(&e, 1, None);
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(lock(&e.listener.0).polls, vec![DEVICES_POLL_S]);
    e.adv(0.1);
    assert_eq!(e.mode.on_power_wait_timer(), Some(DEVICES_POLL_S));
    *lock(&dev.busy) = false;
    assert_eq!(e.mode.on_power_wait_timer(), None);
    assert!(e.api.off() == 1 && e.st().keeping_off);
    // Its trace lines wait for the main thread.
    assert!(!e.has("devices switched off in "));
    e.mode.tick();
    assert!(e.has("devices switched off in 0.1 s: power off sent"));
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
fn test_s40_movement_within_2_s_after_power_off_does_not_wake() {
    let e = Env::new();
    e.mode.apply(&on(true, 3600, true, 7200));
    e.run(2);
    e.mode.turn_off_now();
    e.adv(1.5);
    e.device(0x1001, "mouse");
    e.mode.tick();
    assert!(e.st().keeping_off);
    e.adv(0.2);
    e.mode.on_display_state(true);
    assert_eq!(e.api.off(), 2);
    e.run(10);
    assert!(e.st().keeping_off);
    e.device(0x1001, "mouse");
    e.run(1);
    assert!(!e.st().keeping_off);
}

#[test]
fn test_s40_press_within_2_s_after_power_off_wakes() {
    let e = Env::new();
    e.mode.apply(&on(true, 3600, true, 7200));
    e.run(2);
    e.mode.turn_off_now();
    e.adv(0.5);
    e.input
        .note_input(false, Some(0x1001), "mouse", true, false);
    e.mode.tick();
    assert!(!e.st().keeping_off);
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

#[test]
fn test_s40_movement_during_the_device_wait_does_not_cancel() {
    let e = Env::new();
    let dev = devices(&e, 1, None);
    e.mode.apply(&on(true, 3600, true, 7200));
    e.run(2);
    e.mode.turn_off_now();
    assert_eq!((*lock(&dev.starts), e.api.off()), (1, 0));
    e.adv(0.05);
    e.device(0x1001, "mouse");
    assert_eq!(e.mode.on_power_wait_timer(), Some(DEVICES_POLL_S));
    e.run(1);
    *lock(&dev.busy) = false;
    assert_eq!(e.mode.on_power_wait_timer(), None);
    assert!(e.api.off() == 1 && e.st().keeping_off);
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
