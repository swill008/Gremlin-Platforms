// SPDX-License-Identifier: GPL-3.0-only
//! Ported tests (the old program's names kept where a test is ported) under a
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

fn keep_off(e: &Env) {
    e.mode.apply(&off_only(0));
    e.run(120);
    assert_eq!(e.api.off(), 1);
    assert!(e.st().keeping_off);
}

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

// ===== Ports of the rest of the old program's core tests (names kept) =====
//
// The old program's `now[0] += x` is `e.adv(x)`; its `clk.note_input(...)` is `e.input.note_input(...)`;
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

/// The process log (the old program's `caplog`): lines from every test, so only distinctive text.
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

/// The old program's `_hooks`: each hook call and the power-offs sent before it.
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

/// The old program's `_Devices`: a fake disabler; each hook call makes a new record.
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

mod countdown;
mod devices_wait;
mod holds;
mod keeping_off;
mod status_trace;
mod test_now;
mod wake;
