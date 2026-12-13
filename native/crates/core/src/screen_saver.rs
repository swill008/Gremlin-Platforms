// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's logic (program map 12): Gremlin's own idle clock from the keyboard
//! and mouse only, the two timers (screen saver, displays off) that run from it, the holds,
//! keeping the displays off with its wake count, the device wait before the power-off,
//! Test now, Turn displays off now, the last time away and the status the control API
//! reports as `state.screen_saver_mode`. Python `gremlin/screen_saver_mode.py` (the logic
//! parts of `InputClock` and `ScreenSaverMode`).
//!
//! No Windows calls: [`WindowsApi`] (waits, idle, holds, actions, device names) and
//! [`Listener`] (the raw input thread, its timers and display-state reports) are traits the
//! program fills from `os_win`; tests pass fakes. Time is the [`Clock`]. The program's
//! 1 s main-thread timer ([`MainTimer`], armed by the mode as Python's `threads.main_timer`)
//! calls [`ScreenSaverMode::on_timer`], which ticks and re-arms while the mode is on;
//! the listener thread calls [`ScreenSaverMode::on_display_state`],
//! [`ScreenSaverMode::on_retry_timer`] and [`ScreenSaverMode::on_power_wait_timer`].

pub mod controller_activity;
pub mod device_disable;
pub mod disabler;

use std::collections::{HashMap, HashSet, VecDeque};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::{Arc, Mutex, TryLockError};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use crate::clock::Clock;
use crate::sync::lock;
use crate::trace::Tracer;

use controller_activity::ControllerTracker;

pub const HOLD_LOCKED: &str = "locked";
pub const HOLD_FULLSCREEN: &str = "fullscreen";
pub const HOLD_CONTROLLER: &str = "controller";
pub const HOLD_DISPLAY_REQUEST: &str = "display_request";
/// S31: Wake PC has nothing ticked; both timers wait.
pub const HOLD_NO_WAKE_DEVICE: &str = "no_wake_device";
/// The trace's state-snapshot section (01 S185).
pub const SNAPSHOT_SECTION: &str = "Screen Saver Mode";

pub const RESET_KEYBOARD: &str = "keyboard";
pub const RESET_MOUSE: &str = "mouse";
pub const RESET_PROGRAM: &str = "program";
/// Wake causes (trace only), never counted.
pub const SEEN_CONTROLLER: &str = "game controller";
pub const SEEN_OWN: &str = "own";

pub const PROBLEM_NO_SCREEN_SAVER: &str = "no_screen_saver";
pub const PROBLEM_WINDOWS_NEVER: &str = "windows_never";
pub const PROBLEM_NOT_LISTENING: &str = "not_listening";

pub const TICK_S: f64 = 1.0;
pub const PRESS_DRAIN_S: f64 = 0.25;
pub const PRESS_GAP_S: f64 = 1.0;
pub const ACTIVITY_GAP_S: f64 = 0.5;
/// A power-off is never sent sooner than this after the last one.
pub const POWER_OFF_GAP_S: f64 = 1.0;
/// S40: after Turn displays off now, movement and program input are ignored this long.
pub const TURN_OFF_QUIET_S: f64 = 2.0;
pub const DEVICES_WAIT_DEFAULT_S: i64 = 10;
pub const DEVICES_WAIT_MIN_S: i64 = 1;
pub const DEVICES_WAIT_MAX_S: i64 = 60;
pub const DEVICES_POLL_S: f64 = 0.1;
/// status() while off reads Windows at most this often.
const OFF_READ_S: f64 = 1.0;
const PROGRAM_SECONDS: i64 = 60;
const EVENTS_MAX: usize = 1000;

/// One time away's switching, as `before_power_off` returns it
/// ([`device_disable::SwitchRecord`]).
pub trait PowerOffWait: Send + Sync {
    /// Devices asked to be switched off.
    fn asked(&self) -> usize;
    /// Still switching (cheap, never blocks).
    fn busy(&self) -> bool;
    /// (switched off, switched on again since), as Windows confirmed.
    fn counts(&self) -> (usize, usize);
}

/// Python `_record_busy`: a record whose `busy()` panics is logged and counts as not busy.
fn record_busy(record: &dyn PowerOffWait) -> bool {
    match catch_unwind(AssertUnwindSafe(|| record.busy())) {
        Ok(busy) => busy,
        Err(payload) => {
            log::error!(
                target: "system",
                "Screen Saver Mode: device wait probe failed\n{}",
                crate::log::panic_text(payload.as_ref())
            );
            false
        }
    }
}

/// Python `_record_counts`: (0, 0) when there is no record or its `counts()` panics (logged).
fn record_counts(record: Option<&Arc<dyn PowerOffWait>>) -> (usize, usize) {
    let Some(record) = record else {
        return (0, 0);
    };
    match catch_unwind(AssertUnwindSafe(|| record.counts())) {
        Ok(counts) => counts,
        Err(payload) => {
            log::error!(
                target: "system",
                "Screen Saver Mode: device counts could not be read\n{}",
                crate::log::panic_text(payload.as_ref())
            );
            (0, 0)
        }
    }
}

/// The program's 1 s main-thread timer (Python `threads.main_timer`): one shot; when it
/// fires the program calls [`ScreenSaverMode::on_timer`].
pub trait MainTimer: Send + Sync {
    fn arm(&self, delay_s: f64);
    fn cancel(&self);
}

/// The saved settings (section "global", group "screen-saver-mode").
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub enabled: bool,
    pub screen_saver_on: bool,
    /// 0 = Windows' screen saver wait.
    pub screen_saver_wait_s: i64,
    pub power_off_on: bool,
    /// 0 = the power plan's display-off time.
    pub power_off_wait_s: i64,
    pub hold_fullscreen: bool,
    pub hold_controller: bool,
    pub controller_movement_pct: i64,
    pub controller_hold_s: i64,
    pub devices_wait_s: i64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: false,
            screen_saver_on: true,
            screen_saver_wait_s: 0,
            power_off_on: true,
            power_off_wait_s: 0,
            hold_fullscreen: true,
            hold_controller: true,
            controller_movement_pct: 5,
            controller_hold_s: 300,
            devices_wait_s: DEVICES_WAIT_DEFAULT_S,
        }
    }
}

/// The last keep-off ended by input (S38); wall times in seconds since the epoch.
#[derive(Clone, Debug, PartialEq)]
pub struct LastAway {
    pub off_s: f64,
    pub wakes: u64,
    pub start: f64,
    pub end: f64,
    pub devices_off: usize,
    pub devices_back: usize,
}

/// Python `Status`; [`Status::to_json`] is `dataclasses.asdict(status)`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Status {
    pub enabled: bool,
    pub listening: bool,
    pub idle_s: f64,
    pub windows_idle_s: f64,
    pub saver_wait_s: i64,
    pub saver_windows_wait_s: i64,
    pub saver_from_windows: bool,
    pub saver_fired: bool,
    pub saver_remaining_s: f64,
    pub saver_problem: String,
    pub off_wait_s: i64,
    pub off_windows_wait_s: i64,
    pub off_from_windows: bool,
    pub off_fired: bool,
    pub off_remaining_s: f64,
    pub off_problem: String,
    pub keeping_off: bool,
    pub wakes: u64,
    pub wake_count: u64,
    pub waiting_for_devices: bool,
    pub last_away: Option<LastAway>,
    pub hold: String,
    pub hold_program: String,
    pub hold_device: String,
    pub problem: String,
    pub last_reset_by: String,
    pub last_reset_kind: String,
    pub last_reset_age_s: f64,
    pub program_input_per_min: u64,
}

impl Status {
    /// The control API's `state.screen_saver_mode` (`dataclasses.asdict`).
    pub fn to_json(&self) -> Value {
        let away = self.last_away.as_ref().map_or(Value::Null, |a| {
            json!({
                "off_s": a.off_s,
                "wakes": a.wakes,
                "start": a.start,
                "end": a.end,
                "devices_off": a.devices_off,
                "devices_back": a.devices_back,
            })
        });
        json!({
            "enabled": self.enabled,
            "listening": self.listening,
            "idle_s": self.idle_s,
            "windows_idle_s": self.windows_idle_s,
            "saver_wait_s": self.saver_wait_s,
            "saver_windows_wait_s": self.saver_windows_wait_s,
            "saver_from_windows": self.saver_from_windows,
            "saver_fired": self.saver_fired,
            "saver_remaining_s": self.saver_remaining_s,
            "saver_problem": self.saver_problem,
            "off_wait_s": self.off_wait_s,
            "off_windows_wait_s": self.off_windows_wait_s,
            "off_from_windows": self.off_from_windows,
            "off_fired": self.off_fired,
            "off_remaining_s": self.off_remaining_s,
            "off_problem": self.off_problem,
            "keeping_off": self.keeping_off,
            "wakes": self.wakes,
            "wake_count": self.wake_count,
            "waiting_for_devices": self.waiting_for_devices,
            "last_away": away,
            "hold": self.hold,
            "hold_program": self.hold_program,
            "hold_device": self.hold_device,
            "problem": self.problem,
            "last_reset_by": self.last_reset_by,
            "last_reset_kind": self.last_reset_kind,
            "last_reset_age_s": self.last_reset_age_s,
            "program_input_per_min": self.program_input_per_min,
        })
    }
}

/// Every Windows read and action Screen Saver Mode makes (`os_win` fills it; tests fake it).
pub trait WindowsApi: Send + Sync {
    /// The chosen screen saver file, "" when none.
    fn screen_saver_path(&self) -> Result<String, String>;
    /// Windows' screen saver wait, 0 = none.
    fn screen_saver_wait_s(&self) -> Result<i64, String>;
    /// The active power plan's display-off time, 0 = never.
    fn display_off_wait_s(&self) -> Result<i64, String>;
    /// `GetLastInputInfo` idle time.
    fn windows_idle_s(&self) -> f64;
    /// Windows' combined display-required flag (S15).
    fn display_required(&self) -> bool;
    fn screen_saver_running(&self) -> bool;
    /// The window in front is one of Gremlin's own.
    fn foreground_is_own(&self) -> bool;
    /// Full screen, exclusive Direct3D or presentation mode (S7).
    fn fullscreen_busy(&self) -> bool;
    fn locked(&self) -> bool;
    /// Ok(false) = it could not start.
    fn start_screen_saver(&self, path: &str) -> Result<bool, String>;
    fn power_off_displays(&self) -> Result<(), String>;
    /// The program in front's file name, "" when unknown.
    fn foreground_program(&self) -> String;
    fn device_name(&self, handle: u64) -> String;
    /// The HID part ("Col01") of a raw input device.
    fn device_part(&self, _handle: u64) -> String {
        String::new()
    }
    /// (maker, vJoy number) of a raw input device (S42).
    fn device_output(&self, _handle: u64) -> (String, u32) {
        (String::new(), 0)
    }
    /// The first ancestor that is neither a HID part nor a USB interface (S3, S28).
    fn device_physical_id(&self, handle: u64) -> String;
    /// `GetRawInputDeviceList`: (handle, "keyboard" | "mouse") of each keyboard and mouse
    /// part (S28). Err when Windows can't list them.
    fn raw_input_parts(&self) -> Result<Vec<(u64, String)>, String> {
        Ok(Vec::new())
    }
    /// A raw input device's path, "" when none (S28).
    fn device_path(&self, _handle: u64) -> String {
        String::new()
    }
    /// Every keyboard and mouse Windows reports, one per physical device (S28); empty on any
    /// failure. Slow: never on the main thread.
    fn input_devices(&self) -> Vec<InputDevice> {
        let Ok(list) = self.raw_input_parts() else {
            return Vec::new();
        };
        let mut parts = Vec::new();
        for (handle, kind) in list {
            if self.device_path(handle).is_empty() {
                continue;
            }
            let physical = self.device_physical_id(handle);
            if physical.is_empty() {
                continue;
            }
            parts.push((physical, self.device_name(handle), kind));
        }
        group_input_devices(parts)
    }
}

/// One physical keyboard or mouse for Wake PC (S28).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InputDevice {
    /// The physical id of its raw input parts.
    pub physical_id: String,
    /// The name of one of its parts ("" when none).
    pub name: String,
    /// Sorted subset of "keyboard", "mouse".
    pub kinds: Vec<String>,
}

/// (physical id, name, kind) per raw input part -> one `InputDevice` per physical id, in the
/// order first seen; the first non-empty name wins.
pub fn group_input_devices(parts: Vec<(String, String, String)>) -> Vec<InputDevice> {
    let mut order: Vec<String> = Vec::new();
    let mut names: HashMap<String, String> = HashMap::new();
    let mut kinds: HashMap<String, std::collections::BTreeSet<String>> = HashMap::new();
    for (physical, name, kind) in parts {
        if physical.is_empty() {
            continue;
        }
        let known = names.entry(physical.clone()).or_insert_with(|| {
            order.push(physical.clone());
            String::new()
        });
        if known.is_empty() {
            *known = name;
        }
        kinds.entry(physical).or_default().insert(kind);
    }
    order
        .into_iter()
        .map(|physical| InputDevice {
            name: names.remove(&physical).unwrap_or_default(),
            kinds: kinds
                .remove(&physical)
                .map(|k| k.into_iter().collect())
                .unwrap_or_default(),
            physical_id: physical,
        })
        .collect()
}

/// The raw input listener's thread, its window timers and its controller usages.
pub trait Listener: Send + Sync {
    /// Registers raw input on its thread; Err(reason) when it could not.
    fn start(&self) -> Result<(), String>;
    /// Bounded.
    fn stop(&self);
    fn listening(&self) -> bool;
    /// False when the hooks are switched off (tests): a failed start is not an error then.
    fn hooks_enabled(&self) -> bool {
        true
    }
    /// Why the display-state notification could not be registered ("" = fine).
    fn notify_error(&self) -> String {
        String::new()
    }
    /// The keep-off re-send timer on the listener thread (S6).
    fn arm_timer(&self, delay_s: f64) -> bool;
    /// The device-wait poll timer on the listener thread (S21).
    fn arm_poll_timer(&self, delay_s: f64) -> bool;
    /// Hears game controller reports (S42), only to name a wake's cause.
    fn watch_controllers(&self, on: bool) -> bool;
}

/// Read-only output-module facts for the wake line (S42); defaults: the module isn't loaded.
pub trait OutputInfo: Send + Sync {
    fn held_vjoy_ids(&self) -> Vec<u32> {
        Vec::new()
    }
    fn plugged_xbox_pads(&self) -> Vec<u32> {
        Vec::new()
    }
    fn last_write_age_s(&self) -> Option<f64> {
        None
    }
}

/// No output module.
pub struct NoOutput;
impl OutputInfo for NoOutput {}

pub const MAKER_VJOY: &str = "vjoy";
pub const MAKER_VIGEM: &str = "vigem";

type LineFn = Box<dyn Fn(&str, bool, Option<SystemTime>) + Send + Sync>;
type SnapshotFn = Box<dyn Fn() + Send + Sync>;

/// Where trace lines go (S16): `line(text, ring, t)` and the snapshot's change call.
pub struct SsmTrace {
    pub line: LineFn,
    pub snapshot_changed: SnapshotFn,
}

impl SsmTrace {
    pub fn none() -> Self {
        Self {
            line: Box::new(|_, _, _| {}),
            snapshot_changed: Box::new(|| {}),
        }
    }

    pub fn tracer(tracer: &'static Tracer) -> Self {
        Self {
            line: Box::new(move |text, ring, t| tracer.screen_saver(text, ring, t)),
            snapshot_changed: Box::new(move || tracer.snapshot_changed(SNAPSHOT_SECTION)),
        }
    }
}

/// The last input of any kind (for a wake's cause): handle, kind, counted, monotonic time.
#[derive(Clone, Debug, PartialEq)]
pub struct Seen {
    pub handle: Option<u64>,
    pub kind: String,
    pub counted: bool,
    pub at: f64,
}

/// A device event for the main thread (S30, S33, S28): "press", "activity", "not_counted".
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceEvent {
    pub event: &'static str,
    pub handle: u64,
    pub physical: String,
    pub kind: String,
}

type PhysicalFn = Arc<dyn Fn(u64) -> String + Send + Sync>;

struct InputState {
    last: f64,
    last_press: f64,
    source: (Option<u64>, String),
    seen: Option<Seen>,
    program: VecDeque<(i64, u64)>,
    wake: Option<HashSet<String>>,
    not_counted: HashSet<String>,
    physical: HashMap<u64, String>,
    report_presses: bool,
    pressed_at: HashMap<(String, String), f64>,
    report_activity: bool,
    active_at: HashMap<String, f64>,
    events: VecDeque<DeviceEvent>,
}

/// The time of the last keyboard or mouse input Gremlin counts (the logic of Python's
/// `InputClock`; the raw input thread calls [`InputClock::note_input`]).
pub struct InputClock {
    clock: Arc<dyn Clock>,
    physical_of: Mutex<Option<PhysicalFn>>,
    state: Mutex<InputState>,
}

impl InputClock {
    pub fn new(clock: Arc<dyn Clock>) -> Self {
        let now = clock.monotonic().as_secs_f64();
        Self {
            clock,
            physical_of: Mutex::new(None),
            state: Mutex::new(InputState {
                last: now,
                last_press: 0.0,
                source: (None, String::new()),
                seen: None,
                program: VecDeque::new(),
                wake: None,
                not_counted: HashSet::new(),
                physical: HashMap::new(),
                report_presses: false,
                pressed_at: HashMap::new(),
                report_activity: false,
                active_at: HashMap::new(),
                events: VecDeque::new(),
            }),
        }
    }

    fn now(&self) -> f64 {
        self.clock.monotonic().as_secs_f64()
    }

    /// The listener (re)starts: the idle clock counts from now (Python `start`).
    pub fn restart(&self) {
        lock(&self.state).last = self.now();
    }

    pub fn set_physical_lookup(&self, lookup: PhysicalFn) {
        *lock(&self.physical_of) = Some(lookup);
    }

    /// The ticked physical ids (None: every device counts).
    pub fn set_wake_ids(&self, ids: Option<HashSet<String>>) {
        let mut st = lock(&self.state);
        st.wake = ids;
        st.not_counted.clear();
    }

    pub fn set_report_presses(&self, on: bool) {
        lock(&self.state).report_presses = on;
    }

    pub fn set_report_activity(&self, on: bool) {
        lock(&self.state).report_activity = on;
    }

    /// The handle's physical id, looked up once per handle (outside the lock).
    pub fn physical_id(&self, handle: u64) -> String {
        if let Some(known) = lock(&self.state).physical.get(&handle) {
            return known.clone();
        }
        let lookup = lock(&self.physical_of).clone();
        let physical = lookup.map(|f| f(handle).to_uppercase()).unwrap_or_default();
        lock(&self.state).physical.insert(handle, physical.clone());
        physical
    }

    pub fn last_input(&self) -> f64 {
        lock(&self.state).last
    }

    /// The last counted key press, mouse button press or wheel from a device; 0 = none.
    pub fn last_press(&self) -> f64 {
        lock(&self.state).last_press
    }

    /// One input. `source` is the raw input handle, None (or 0) for input sent by a program;
    /// `kind` "keyboard" or "mouse". Gremlin's own input doesn't count; with a Wake PC
    /// list, neither does a device not on it.
    pub fn note_input(&self, own: bool, source: Option<u64>, kind: &str, press: bool, wheel: bool) {
        let now = self.now();
        let source = source.filter(|h| *h != 0);
        if own {
            lock(&self.state).seen = Some(Seen {
                handle: None,
                kind: SEEN_OWN.into(),
                counted: false,
                at: now,
            });
            return;
        }
        let needs_physical = {
            let st = lock(&self.state);
            source.is_some() && (st.wake.is_some() || st.report_presses || st.report_activity)
        };
        let physical = match (needs_physical, source) {
            (true, Some(h)) => Some(self.physical_id(h)),
            _ => None,
        };
        let mut st = lock(&self.state);
        if let (Some(physical), Some(handle)) = (physical, source) {
            let event = |name: &'static str| DeviceEvent {
                event: name,
                handle,
                physical: physical.clone(),
                kind: kind.to_owned(),
            };
            if st.report_activity {
                let due = st
                    .active_at
                    .get(&physical)
                    .is_none_or(|t| now - t >= ACTIVITY_GAP_S);
                if due {
                    st.active_at.insert(physical.clone(), now);
                    let e = event("activity");
                    push_bounded(&mut st.events, e);
                }
            }
            if press && st.report_presses {
                let key = (physical.clone(), kind.to_owned());
                let due = st
                    .pressed_at
                    .get(&key)
                    .is_none_or(|t| now - t >= PRESS_GAP_S);
                if due {
                    st.pressed_at.insert(key, now);
                    let e = event("press");
                    push_bounded(&mut st.events, e);
                }
            }
            let off_list = st.wake.as_ref().is_some_and(|w| !w.contains(&physical));
            if off_list {
                st.seen = Some(Seen {
                    handle: Some(handle),
                    kind: kind.into(),
                    counted: false,
                    at: now,
                });
                if st.not_counted.insert(physical.clone()) {
                    let e = event("not_counted");
                    push_bounded(&mut st.events, e);
                }
                return;
            }
        }
        st.seen = Some(Seen {
            handle: source,
            kind: if source.is_some() {
                kind.into()
            } else {
                RESET_PROGRAM.into()
            },
            counted: true,
            at: now,
        });
        match source {
            None => {
                st.source = (None, RESET_PROGRAM.into());
                let second = now.floor() as i64;
                match st.program.back_mut() {
                    Some((s, n)) if *s == second => *n += 1,
                    _ => {
                        st.program.push_back((second, 1));
                        while st.program.len() > (PROGRAM_SECONDS + 1) as usize {
                            st.program.pop_front();
                        }
                    }
                }
            }
            Some(handle) => {
                st.source = (Some(handle), kind.into());
                if press || wheel {
                    st.last_press = now;
                }
            }
        }
        st.last = now;
    }

    /// A game controller report while they are watched (S42): only the last-seen input.
    pub fn note_controller(&self, handle: u64) {
        let now = self.now();
        lock(&self.state).seen = Some(Seen {
            handle: Some(handle),
            kind: SEEN_CONTROLLER.into(),
            counted: false,
            at: now,
        });
    }

    /// Game controllers no longer heard: one is no longer the last input.
    pub fn controllers_off(&self) {
        let mut st = lock(&self.state);
        if st.seen.as_ref().is_some_and(|s| s.kind == SEEN_CONTROLLER) {
            st.seen = None;
        }
    }

    /// (device handle or None, "keyboard" | "mouse" | "program" | "") of the last counted input.
    pub fn last_source(&self) -> (Option<u64>, String) {
        lock(&self.state).source.clone()
    }

    pub fn last_seen(&self) -> Option<Seen> {
        lock(&self.state).seen.clone()
    }

    /// Inputs sent by programs (not Gremlin) in the last 60 s.
    pub fn program_input_per_min(&self, now: f64) -> u64 {
        let since = now.floor() as i64 - PROGRAM_SECONDS;
        lock(&self.state)
            .program
            .iter()
            .filter(|(s, _)| *s > since)
            .map(|(_, n)| n)
            .sum()
    }

    fn take_events(&self) -> Vec<DeviceEvent> {
        lock(&self.state).events.drain(..).collect()
    }
}

fn push_bounded<T>(queue: &mut VecDeque<T>, item: T) {
    if queue.len() >= EVENTS_MAX {
        queue.pop_front();
    }
    queue.push_back(item);
}

#[derive(Clone, Debug, Default)]
struct Timer {
    wait_s: i64,
    windows_wait_s: i64,
    fired: bool,
}

#[derive(Clone, Debug, Default)]
struct Period {
    input_at: f64,
    start: f64,
    held: bool,
    screen_saver: String,
    saver: Timer,
    off: Timer,
}

fn typed(seconds: i64) -> i64 {
    seconds.max(0)
}

/// (screen saver row, power off row) problems for the waits in use.
fn row_problems(path: &str, saver_wait_s: i64, off_wait_s: i64) -> (String, String) {
    let saver = if path.is_empty() {
        PROBLEM_NO_SCREEN_SAVER
    } else if saver_wait_s <= 0 {
        PROBLEM_WINDOWS_NEVER
    } else {
        ""
    };
    let off = if off_wait_s <= 0 {
        PROBLEM_WINDOWS_NEVER
    } else {
        ""
    };
    (saver.into(), off.into())
}

enum Ev {
    Trace(String),
    Resend(u64, Option<(Option<u64>, String, bool, f64)>),
    Wait,
    Failed(u64, String),
}

/// The device hook run just before the first power-off of an idle period (S21).
pub type BeforePowerOff = Box<dyn Fn() -> Option<Arc<dyn PowerOffWait>> + Send>;
/// The device hook run at the first counted input after it (S23).
pub type AfterInput = Box<dyn Fn() + Send>;
type PressListener = Arc<dyn Fn(&str, &str) + Send + Sync>;
type ActivityListener = Arc<dyn Fn(&str) + Send + Sync>;
type AwayBase = (f64, u64, f64, f64);

struct Inner {
    settings: Settings,
    running: bool,
    listening: bool,
    period: Period,
    status: Status,
    status_live: bool,
    off_read: Option<(f64, String, i64, i64)>,
    last_hold: String,
    last_problems: (String, String, String),
    hold_program: String,
    hold_device: String,
    controller_device: String,
    controller_ignored: Vec<String>,
    names: HashMap<u64, String>,
    parts: HashMap<u64, String>,
    outputs: HashMap<u64, (String, u32)>,
    wake_cause: Option<(Option<u64>, String, bool, f64)>,
    last_reset_traced: Option<(String, String)>,
    keeping_off: bool,
    keep_input_at: f64,
    last_power_off: f64,
    retry_at: f64,
    display_on: bool,
    wakes: u64,
    wakes_total: u64,
    events: VecDeque<(Ev, SystemTime)>,
    before_power_off: Option<BeforePowerOff>,
    after_input: Option<AfterInput>,
    power_wait: Option<(Arc<dyn PowerOffWait>, f64, f64)>,
    device_record: Option<Arc<dyn PowerOffWait>>,
    off_sent: (f64, f64),
    last_away: Option<(AwayBase, Option<Arc<dyn PowerOffWait>>)>,
    test_at: f64,
    test_input_at: f64,
    quiet: Option<(f64, f64)>,
    hooked: bool,
    wake: Option<HashSet<String>>,
    press_listener: Option<PressListener>,
    activity_listener: Option<ActivityListener>,
    detecting: bool,
    main_timer: Option<Arc<dyn MainTimer>>,
    /// A main timer is armed (Python `_timer is not None`).
    timer_armed: bool,
    /// Listener calls run after the lock is let go (they may call back into the mode).
    deferred: Vec<Box<dyn FnOnce() + Send>>,
}

/// The two timers and keeping the displays off (S2-S11, S15, S20, S21, S37, S38, S40).
pub struct ScreenSaverMode {
    clock: Arc<dyn Clock>,
    api: Arc<dyn WindowsApi>,
    input: Arc<InputClock>,
    listener: Arc<dyn Listener>,
    tracker: Option<Arc<dyn ControllerTracker>>,
    output: Arc<dyn OutputInfo>,
    trace: SsmTrace,
    inner: Mutex<Inner>,
    /// Trace calls made under the lock, sent once it is let go (see [`Self::flush_trace`]).
    outbox: Mutex<Vec<TraceOut>>,
}

/// A trace call held until the mode's lock is let go: the tracer may call the mode back (its
/// snapshot section reads the hold), so the owner never calls it while locked (2026-12-13).
enum TraceOut {
    Line(String, bool, Option<SystemTime>),
    Snapshot,
}

fn wall_s(t: SystemTime) -> f64 {
    t.duration_since(UNIX_EPOCH)
        .map_or(0.0, |d| d.as_secs_f64())
}

/// Python's `{x:g}` for the small values the trace uses.
fn fmt_g(x: f64) -> String {
    if x.fract() == 0.0 && x.abs() < 1e15 {
        format!("{}", x as i64)
    } else {
        format!("{x}")
    }
}

fn wait_text(seconds: i64) -> String {
    if seconds > 0 {
        format!("{seconds} s")
    } else {
        "none".into()
    }
}

fn minutes_text(seconds: i64) -> String {
    if seconds % 60 == 0 {
        format!("{} min", seconds / 60)
    } else {
        format!("{seconds} s")
    }
}

fn timer_text(on: bool, typed_s: i64) -> String {
    if !on {
        return "off".into();
    }
    let wait = if typed(typed_s) > 0 {
        wait_text(typed_s)
    } else {
        "from Windows".into()
    };
    format!("on (wait {wait})")
}

/// 0.8 s, 14 s, 14 min, 2 h 5 min.
fn age_text(seconds: f64) -> String {
    if seconds < 10.0 {
        return format!("{seconds:.1} s");
    }
    if seconds < 60.0 {
        return format!("{} s", seconds as i64);
    }
    let minutes = (seconds / 60.0).round_ties_even() as i64;
    if minutes < 60 {
        return format!("{minutes} min");
    }
    format!("{} h {} min", minutes / 60, minutes % 60)
}

impl ScreenSaverMode {
    pub fn new(
        clock: Arc<dyn Clock>,
        api: Arc<dyn WindowsApi>,
        input: Arc<InputClock>,
        listener: Arc<dyn Listener>,
        tracker: Option<Arc<dyn ControllerTracker>>,
        output: Arc<dyn OutputInfo>,
        trace: SsmTrace,
    ) -> Self {
        let lookup = api.clone();
        input.set_physical_lookup(Arc::new(move |h| lookup.device_physical_id(h)));
        Self {
            clock,
            api,
            input,
            listener,
            tracker,
            output,
            trace,
            inner: Mutex::new(Inner {
                settings: Settings::default(),
                running: false,
                listening: false,
                period: Period::default(),
                status: Status::default(),
                status_live: false,
                off_read: None,
                last_hold: String::new(),
                last_problems: Default::default(),
                hold_program: String::new(),
                hold_device: String::new(),
                controller_device: String::new(),
                controller_ignored: Vec::new(),
                names: HashMap::new(),
                parts: HashMap::new(),
                outputs: HashMap::new(),
                wake_cause: None,
                last_reset_traced: None,
                keeping_off: false,
                keep_input_at: 0.0,
                last_power_off: -1e9,
                retry_at: 0.0,
                display_on: true,
                wakes: 0,
                wakes_total: 0,
                events: VecDeque::new(),
                before_power_off: None,
                after_input: None,
                power_wait: None,
                device_record: None,
                off_sent: (0.0, 0.0),
                last_away: None,
                test_at: 0.0,
                test_input_at: 0.0,
                quiet: None,
                hooked: false,
                wake: None,
                press_listener: None,
                activity_listener: None,
                detecting: false,
                main_timer: None,
                timer_armed: false,
                deferred: Vec::new(),
            }),
            outbox: Mutex::new(Vec::new()),
        }
    }

    fn mono(&self) -> f64 {
        self.clock.monotonic().as_secs_f64()
    }

    fn trace(&self, text: &str) {
        self.line(text, true, None);
    }

    fn line(&self, text: &str, ring: bool, t: Option<SystemTime>) {
        self.send(TraceOut::Line(text.to_owned(), ring, t));
    }

    fn snapshot_changed(&self) {
        self.send(TraceOut::Snapshot);
    }

    fn send(&self, out: TraceOut) {
        lock(&self.outbox).push(out);
        self.flush_trace();
    }

    /// Sends the held trace calls, in order, unless the mode's lock is held: its holder
    /// (this thread inside [`Self::with`], or another) sends them when it lets go.
    fn flush_trace(&self) {
        let held = matches!(self.inner.try_lock(), Err(TryLockError::WouldBlock));
        if held {
            return;
        }
        let outs = std::mem::take(&mut *lock(&self.outbox));
        for out in outs {
            match out {
                TraceOut::Line(text, ring, t) => (self.trace.line)(&text, ring, t),
                TraceOut::Snapshot => (self.trace.snapshot_changed)(),
            }
        }
    }

    fn error(&self, text: &str) {
        log::warn!(target: "system", "Screen Saver Mode: {text}");
        self.trace(text);
    }

    /// Runs `f` under the lock, then (lock let go) the trace calls it made and the listener
    /// calls it deferred.
    fn with<R>(&self, f: impl FnOnce(&mut Inner) -> R) -> R {
        let (out, deferred) = {
            let mut inner = lock(&self.inner);
            let out = f(&mut inner);
            (out, std::mem::take(&mut inner.deferred))
        };
        self.flush_trace();
        for call in deferred {
            call();
        }
        out
    }

    /// `before_power_off`: just before the Power off displays timer's first power-off of an
    /// idle period (S21); returns None (nothing to wait for) or the time away's record.
    /// `after_input`: once at the first counted input after it (S23). Both run on the main
    /// thread under the mode's lock: they must return fast and never call the mode.
    pub fn set_device_hooks(
        &self,
        before_power_off: Option<BeforePowerOff>,
        after_input: Option<AfterInput>,
    ) {
        self.with(|i| {
            i.before_power_off = before_power_off;
            i.after_input = after_input;
        });
    }

    /// The 1 s main-thread timer the mode arms while it is on (Python `_arm`).
    pub fn set_main_timer(&self, timer: Option<Arc<dyn MainTimer>>) {
        self.with(|i| i.main_timer = timer);
    }

    /// Python `_arm`: one shot of [`TICK_S`]; the call runs after the lock is let go.
    fn arm(i: &mut Inner) {
        if let Some(timer) = i.main_timer.clone() {
            i.timer_armed = true;
            i.deferred.push(Box::new(move || timer.arm(TICK_S)));
        }
    }

    /// The main timer fired (Python `_on_timer`): ticks, then arms again while the mode is
    /// on. A panic in the tick is logged and the timer goes on.
    pub fn on_timer(&self) {
        let running = self.with(|i| {
            i.timer_armed = false;
            i.running
        });
        if !running {
            return;
        }
        if let Err(payload) = catch_unwind(AssertUnwindSafe(|| self.tick())) {
            log::error!(
                target: "system",
                "Screen Saver Mode tick failed\n{}",
                crate::log::panic_text(payload.as_ref())
            );
            self.trace("tick failed (see the log)");
        }
        self.with(|i| {
            if i.running && !i.timer_armed {
                Self::arm(i);
            }
        });
    }

    /// Python `_call_hook`: runs a device hook; a panic is logged and traced, never passed on.
    fn call_hook<R>(&self, name: &str, hook: impl FnOnce() -> R) -> Option<R> {
        self.trace(&format!("device hook: {name}"));
        match catch_unwind(AssertUnwindSafe(hook)) {
            Ok(out) => Some(out),
            Err(payload) => {
                log::error!(
                    target: "system",
                    "Screen Saver Mode: device hook {name} failed\n{}",
                    crate::log::panic_text(payload.as_ref())
                );
                self.trace(&format!("device hook {name} failed (see the log)"));
                None
            }
        }
    }

    /// The saved Devices list's instance ids (S27): those controllers never hold (S7b).
    pub fn set_controller_ignored(&self, instance_ids: &[String]) {
        let ids: Vec<String> = instance_ids
            .iter()
            .filter(|i| !i.is_empty())
            .cloned()
            .collect();
        if let Some(t) = &self.tracker {
            t.set_ignored(&ids);
        }
        self.with(|i| i.controller_ignored = ids);
    }

    fn apply_controller(&self, i: &Inner, settings: &Settings) {
        let Some(t) = &self.tracker else { return };
        t.configure(settings.controller_movement_pct, settings.controller_hold_s);
        t.set_ignored(&i.controller_ignored);
        if settings.enabled && settings.hold_controller {
            t.attach();
        } else {
            t.detach();
            t.clear();
        }
    }

    fn detach_controller(&self) {
        if let Some(t) = &self.tracker {
            t.detach();
            t.clear();
        }
    }

    /// The ticked devices (S28): keyboard and mouse input from any other device doesn't
    /// count; program input always does. None ticked holds both timers (S31).
    pub fn set_wake_devices(&self, physical_ids: &[String]) {
        let ids: HashSet<String> = physical_ids
            .iter()
            .filter(|i| !i.is_empty())
            .map(|i| i.to_uppercase())
            .collect();
        let n = ids.len();
        self.input.set_wake_ids(Some(ids.clone()));
        self.with(|i| i.wake = Some(ids));
        self.trace(&format!("wake devices: {n} ticked"));
    }

    /// Each key or button press from any device reaches `listener(physical_id, kind)` on
    /// the main thread, at most once a second per device and kind (S30).
    pub fn set_press_listener(&self, listener: Option<PressListener>) {
        self.input.set_report_presses(listener.is_some());
        self.with(|i| i.press_listener = listener);
    }

    /// Any keyboard or mouse input from a device reaches `listener(physical_id)` at most
    /// once per device every [`ACTIVITY_GAP_S`] (S33). Not traced.
    pub fn set_activity_listener(&self, listener: Option<ActivityListener>) {
        self.input.set_report_activity(listener.is_some());
        self.with(|i| i.activity_listener = listener);
    }

    /// While the mode is off and a listener is set, the program drains device events every
    /// [`PRESS_DRAIN_S`] with [`ScreenSaverMode::drain`] (the tick drains while on).
    pub fn wants_drain(&self) -> bool {
        self.with(|i| !i.running && (i.press_listener.is_some() || i.activity_listener.is_some()))
    }

    pub fn drain(&self) {
        self.with(|i| self.drain_events(i));
    }

    /// Listens for presses while the mode is off too (no timers run).
    pub fn start_detection(&self) -> bool {
        let already = self.with(|i| {
            let already = i.detecting || i.running;
            i.detecting = true;
            already
        });
        if already {
            return self.listener.listening();
        }
        // The listener starts with the mode's lock let go: its thread may call the mode
        // (LOCK-AUDIT item 3). Python's order of effects is kept.
        self.input.restart();
        match self.listener.start() {
            Ok(()) => {
                self.trace("listener started for Wake PC");
                true
            }
            Err(reason) => {
                let reason = if reason.is_empty() {
                    "unknown reason".into()
                } else {
                    reason
                };
                self.trace(&format!("listener for Wake PC not started: {reason}"));
                false
            }
        }
    }

    pub fn stop_detection(&self) {
        let stop = self.with(|i| {
            if !i.detecting {
                return false;
            }
            i.detecting = false;
            !i.running
        });
        // With the mode's lock let go (LOCK-AUDIT item 3).
        if stop {
            self.listener.stop();
            self.trace("listener for Wake PC stopped");
        }
    }

    pub fn settings(&self) -> Settings {
        self.with(|i| i.settings.clone())
    }

    /// The program's 1 s timer calls [`ScreenSaverMode::tick`] while this is true.
    pub fn running(&self) -> bool {
        self.with(|i| i.running)
    }

    /// Takes the settings; on/off starts or stops the listener.
    pub fn apply(&self, settings: &Settings) {
        let mut settings = settings.clone();
        settings.devices_wait_s = settings
            .devices_wait_s
            .clamp(DEVICES_WAIT_MIN_S, DEVICES_WAIT_MAX_S);
        // Under the lock up to the listener's start; the start runs with the lock let go (its
        // thread may call the mode, LOCK-AUDIT item 3), then the rest under the lock again.
        // Python's order of effects is kept.
        let start = self.with(|i| {
            i.settings = settings.clone();
            i.off_read = None;
            let s = &settings;
            self.trace(&format!(
                "settings applied: {}, screen saver {}, power off displays {}, hold full screen {}, \
                 hold game controller {}, movement {}%, hold {}",
                if s.enabled { "on" } else { "off" },
                timer_text(s.screen_saver_on, s.screen_saver_wait_s),
                timer_text(s.power_off_on, s.power_off_wait_s),
                if s.hold_fullscreen { "on" } else { "off" },
                if s.hold_controller { "on" } else { "off" },
                s.controller_movement_pct,
                minutes_text(s.controller_hold_s),
            ));
            self.apply_controller(i, s);
            if s.enabled && !i.running {
                i.running = true;
                i.last_hold.clear();
                i.last_problems = Default::default();
                i.wakes = 0;
                i.wakes_total = 0;
                i.events.clear();
                return true;
            }
            if !s.enabled && i.running {
                self.stop(i);
            } else if i.running {
                if !s.power_off_on {
                    i.power_wait = None;
                    self.end_keep_off(i, "power off displays switched off", None);
                }
                self.read_waits(i);
                self.trace_countdown(i);
            }
            self.apply_end(i);
            false
        });
        if !start {
            return;
        }
        self.input.restart();
        let started = self.listener.start();
        self.with(|i| {
            match started {
                Ok(()) => {
                    i.listening = true;
                    self.trace("listener started");
                    let notify = self.listener.notify_error();
                    if !notify.is_empty() {
                        self.error(&format!("{notify}: the displays can't be kept off"));
                    }
                }
                Err(reason) => {
                    i.listening = false;
                    let reason = if reason.is_empty() {
                        "unknown reason".into()
                    } else {
                        reason
                    };
                    if self.listener.hooks_enabled() {
                        self.error(&format!("listener failed: {reason}"));
                    } else {
                        self.trace(&format!("listener not started: {reason}"));
                    }
                }
            }
            let now = self.mono();
            self.new_period(i, self.input.last_input(), now, false);
            Self::arm(i);
            self.apply_end(i);
        });
    }

    /// The end of [`Self::apply`]: the status, and the problems while on.
    fn apply_end(&self, i: &mut Inner) {
        self.update_status(i, None, "", None);
        if i.running {
            let problems = self.problems(i);
            self.note_problems(i, problems);
        }
    }

    pub fn shutdown(&self) {
        self.with(|i| {
            if i.running {
                self.stop(i);
            }
            self.update_status(i, None, "", None);
        });
    }

    fn stop(&self, i: &mut Inner) {
        self.end_keep_off(i, "Screen Saver Mode switched off", None);
        i.hooked = false;
        i.power_wait = None;
        if i.test_at != 0.0 {
            i.test_at = 0.0;
            self.trace("Test now: cancelled");
        }
        i.quiet = None;
        i.running = false;
        if i.timer_armed {
            i.timer_armed = false;
            if let Some(timer) = i.main_timer.clone() {
                i.deferred.push(Box::new(move || timer.cancel()));
            }
        }
        if i.detecting {
            self.trace("listener kept for Wake PC");
        } else {
            // Runs once the mode's lock is let go: the stop waits for the listener thread,
            // which may be waiting on that lock (LOCK-AUDIT item 3).
            let listener = self.listener.clone();
            i.deferred.push(Box::new(move || listener.stop()));
        }
        i.listening = false;
        let held = !i.last_hold.is_empty();
        i.last_hold.clear();
        i.last_problems = Default::default();
        i.hold_program.clear();
        i.hold_device.clear();
        i.controller_device.clear();
        self.detach_controller();
        i.last_reset_traced = None;
        self.trace("listener stopped");
        if held {
            self.snapshot_changed();
        }
    }

    // ----- countdown

    fn windows_waits(&self) -> (String, i64, i64) {
        let (mut path, mut saver) = (String::new(), 0);
        match self.api.screen_saver_path() {
            Ok(p) => {
                path = p;
                if !path.is_empty() {
                    match self.api.screen_saver_wait_s() {
                        Ok(w) => saver = w.max(0),
                        Err(e) => self.wait_failed("screen saver wait", &e),
                    }
                }
            }
            Err(e) => self.wait_failed("screen saver wait", &e),
        }
        let off = match self.api.display_off_wait_s() {
            Ok(w) => w.max(0),
            Err(e) => {
                self.wait_failed("display-off time", &e);
                0
            }
        };
        (path, saver, off)
    }

    fn wait_failed(&self, what: &str, error: &str) {
        log::error!(target: "system", "Screen Saver Mode: reading the {what} failed: {error}");
        self.trace(&format!("reading Windows' {what} failed (see the log)"));
    }

    /// Each timer's wait, Windows' read each time the countdown starts (S5).
    fn read_waits(&self, i: &mut Inner) {
        let (path, saver, off) = self.windows_waits();
        let s = &i.settings;
        let p = &mut i.period;
        p.screen_saver = path;
        p.saver.windows_wait_s = saver;
        p.off.windows_wait_s = off;
        p.saver.wait_s = if typed(s.screen_saver_wait_s) > 0 {
            s.screen_saver_wait_s
        } else {
            saver
        };
        p.off.wait_s = if typed(s.power_off_wait_s) > 0 {
            s.power_off_wait_s
        } else {
            off
        };
    }

    fn trace_countdown(&self, i: &Inner) {
        let row = |on: bool, typed_s: i64, t: &Timer| {
            if !on {
                return "off".to_owned();
            }
            let source = if typed(typed_s) > 0 {
                "typed"
            } else {
                "from Windows"
            };
            format!(
                "{} ({source}; Windows {})",
                wait_text(t.wait_s),
                wait_text(t.windows_wait_s)
            )
        };
        let s = &i.settings;
        self.trace(&format!(
            "countdown started: screen saver {}, power off displays {}",
            row(s.screen_saver_on, s.screen_saver_wait_s, &i.period.saver),
            row(s.power_off_on, s.power_off_wait_s, &i.period.off),
        ));
    }

    fn new_period(&self, i: &mut Inner, input_at: f64, start: f64, quiet: bool) {
        i.period = Period {
            input_at,
            start,
            ..Period::default()
        };
        self.read_waits(i);
        if !quiet {
            self.trace_countdown(i);
        }
    }

    /// (both timers, screen saver row, power off row).
    fn problems(&self, i: &Inner) -> (String, String, String) {
        let both = if !i.listening || !self.listener.listening() {
            PROBLEM_NOT_LISTENING
        } else {
            ""
        };
        let p = &i.period;
        let (saver, off) = row_problems(&p.screen_saver, p.saver.wait_s, p.off.wait_s);
        (both.into(), saver, off)
    }

    fn note_problems(&self, i: &mut Inner, now: (String, String, String)) {
        let old = std::mem::replace(&mut i.last_problems, now.clone());
        let pairs = [
            ("", old.0, now.0),
            ("screen saver ", old.1, now.1),
            ("power off displays ", old.2, now.2),
        ];
        for (name, before, after) in pairs {
            if before != after {
                if after.is_empty() {
                    self.trace(&format!("{name}problem cleared"));
                } else {
                    self.trace(&format!("{name}problem: {after}"));
                }
            }
        }
    }

    /// Order of the holds: locked, no wake device, full screen, game controller, display flag.
    fn hold(&self, i: &mut Inner) -> &'static str {
        if self.api.locked() {
            return HOLD_LOCKED;
        }
        if i.wake.as_ref().is_some_and(HashSet::is_empty) {
            return HOLD_NO_WAKE_DEVICE;
        }
        if i.settings.hold_fullscreen
            && self.api.fullscreen_busy()
            && !self.screen_saver_running()
            && !self.api.foreground_is_own()
        {
            // A screen saver in front is not a full-screen program.
            return HOLD_FULLSCREEN;
        }
        i.controller_device.clear();
        if i.settings.hold_controller {
            if let Some(t) = &self.tracker {
                let (used, name) = t.in_use();
                if used {
                    i.controller_device = name;
                    return HOLD_CONTROLLER;
                }
            }
        }
        if self.api.display_required() {
            return HOLD_DISPLAY_REQUEST;
        }
        ""
    }

    /// Once a second on the main thread: fires each timer once per idle period when idle >=
    /// its wait, with no hold and no problem; ends keeping the displays off on counted
    /// input; retries a held-back re-send; traces what the listener thread noted.
    pub fn tick(&self) {
        self.with(|i| self.tick_inner(i));
    }

    fn tick_inner(&self, i: &mut Inner) {
        if !i.running {
            return;
        }
        let now = self.mono();
        let last = self.input.last_input();
        if i.test_at != 0.0 && self.input.last_press() != i.test_input_at {
            i.test_at = 0.0;
            self.trace("Test now: cancelled");
        }
        if self.counted_since(i, i.period.input_at) {
            i.quiet = None;
            let after_action = i.period.saver.fired || i.period.off.fired;
            if after_action {
                let (name, kind) = self.reset_source(i);
                let by = if kind == RESET_PROGRAM {
                    "input sent by a program".to_owned()
                } else {
                    format!(
                        "{} ({kind})",
                        if name.is_empty() { "a device" } else { &name }
                    )
                };
                self.trace(&format!("input after action: countdown restarts (by {by})"));
            }
            self.end_keep_off(i, "keyboard or mouse input", Some(last));
            if i.power_wait.take().is_some() {
                self.trace("input while switching devices off: power off cancelled");
            }
            if i.hooked {
                i.hooked = false;
                if let Some(hook) = &i.after_input {
                    // LOCK-OK: Python runs it here, before the new period and the hold, and its
                    // trace line sits between theirs; contract: fast, never calls the mode.
                    self.call_hook("after input", hook);
                }
            }
            self.new_period(i, last, last, !after_action);
        }
        self.poll_power_wait(i, now, false);
        let hold = self.hold(i);
        let program = if hold == HOLD_FULLSCREEN {
            self.api.foreground_program()
        } else {
            String::new()
        };
        let device = if hold == HOLD_CONTROLLER {
            i.controller_device.clone()
        } else {
            String::new()
        };
        let hold_changed =
            hold != i.last_hold || program != i.hold_program || device != i.hold_device;
        if hold != i.last_hold {
            if !i.last_hold.is_empty() {
                let was = if i.last_hold == HOLD_CONTROLLER {
                    i.hold_device.clone()
                } else {
                    String::new()
                };
                let suffix = if was.is_empty() {
                    String::new()
                } else {
                    format!(" ({was})")
                };
                self.trace(&format!("hold ended: {}{suffix}", i.last_hold));
            }
            if !hold.is_empty() {
                let who = if program.is_empty() {
                    &device
                } else {
                    &program
                };
                let suffix = if who.is_empty() {
                    String::new()
                } else {
                    format!(" ({who})")
                };
                self.trace(&format!("hold began: {hold}{suffix}"));
            }
            i.last_hold = hold.into();
        } else if hold == HOLD_FULLSCREEN && !program.is_empty() && program != i.hold_program {
            self.trace(&format!("hold program: {program}"));
        } else if hold == HOLD_CONTROLLER && !device.is_empty() && device != i.hold_device {
            self.trace(&format!("hold device: {device}"));
        }
        i.hold_program = program;
        i.hold_device = device;
        if hold_changed {
            self.snapshot_changed();
        }
        self.trace_reset(i);
        if !hold.is_empty() {
            i.period.held = true;
            i.period.start = now;
        } else if i.period.held {
            i.period.held = false;
            self.read_waits(i);
            self.trace_countdown(i);
        }
        let problems = self.problems(i);
        self.note_problems(i, problems.clone());
        let (both, saver_problem, off_problem) = &problems;
        if hold.is_empty() && both.is_empty() {
            let elapsed = now - i.period.start;
            let s = &i.settings;
            if s.screen_saver_on
                && saver_problem.is_empty()
                && !i.period.saver.fired
                && elapsed >= i.period.saver.wait_s as f64
            {
                self.fire_screen_saver(i);
                i.period.saver.fired = true;
            }
            let s = &i.settings;
            if s.power_off_on
                && off_problem.is_empty()
                && !i.period.off.fired
                && elapsed >= i.period.off.wait_s as f64
            {
                i.period.off.fired = self.fire_power_off(i);
            }
        }
        if i.test_at != 0.0 && now >= i.test_at {
            i.test_at = 0.0;
            self.trace("Test now: sequence started");
            if !self.run_sequence(i) {
                i.test_at = now;
            }
        }
        self.retry_keep_off(i, now);
        self.drain_events(i);
        self.update_status(i, Some(now), hold, Some(problems));
    }

    fn screen_saver_running(&self) -> bool {
        self.api.screen_saver_running()
            || self
                .api
                .foreground_program()
                .to_lowercase()
                .ends_with(".scr")
    }

    fn device_name(&self, i: &mut Inner, handle: u64) -> String {
        if let Some(n) = i.names.get(&handle) {
            return n.clone();
        }
        let name = self.api.device_name(handle);
        i.names.insert(handle, name.clone());
        name
    }

    fn device_part(&self, i: &mut Inner, handle: u64) -> String {
        if let Some(p) = i.parts.get(&handle) {
            return p.clone();
        }
        let part = self.api.device_part(handle);
        i.parts.insert(handle, part.clone());
        part
    }

    fn device_output(&self, i: &mut Inner, handle: u64) -> (String, u32) {
        if let Some(o) = i.outputs.get(&handle) {
            return o.clone();
        }
        let found = self.api.device_output(handle);
        i.outputs.insert(handle, found.clone());
        found
    }

    /// (device name, kind) of the last counted input.
    fn reset_source(&self, i: &mut Inner) -> (String, String) {
        let (handle, kind) = self.input.last_source();
        match handle {
            Some(h) if kind != RESET_PROGRAM => (self.device_name(i, h), kind),
            _ => (String::new(), kind),
        }
    }

    /// Traces the input source when it changes (never per input).
    fn trace_reset(&self, i: &mut Inner) {
        let (name, kind) = self.reset_source(i);
        if kind.is_empty() || i.last_reset_traced.as_ref() == Some(&(name.clone(), kind.clone())) {
            return;
        }
        if kind == RESET_PROGRAM {
            self.trace("last reset by: input sent by a program");
        } else {
            let shown = if name.is_empty() { "a device" } else { &name };
            self.trace(&format!("last reset by: {shown} ({kind})"));
        }
        i.last_reset_traced = Some((name, kind));
    }

    fn fire_screen_saver(&self, i: &Inner) {
        let path = &i.period.screen_saver;
        if self.screen_saver_running() {
            // One screen saver at a time (S4a).
            self.trace("screen saver already running: not started again");
            return;
        }
        match self.api.start_screen_saver(path) {
            Ok(true) => {
                log::info!(target: "system", "Screen Saver Mode: screen saver started ({path})");
                self.trace(&format!("action fired: screen saver {path}: started"));
            }
            Ok(false) => self.error(&format!(
                "action fired: screen saver {path}: could not start"
            )),
            Err(e) => {
                log::error!(target: "system", "Screen Saver Mode action failed: {e}");
                self.trace(&format!("action fired: screen saver: failed ({e})"));
            }
        }
    }

    /// S21: starts switching the devices off, then powers the displays off once they are
    /// done (at once when there is nothing to wait for). False only when held back by
    /// [`POWER_OFF_GAP_S`] (tried again next tick).
    fn fire_power_off(&self, i: &mut Inner) -> bool {
        let now = self.mono();
        if now - i.last_power_off < POWER_OFF_GAP_S {
            self.trace(&format!(
                "action waits: power off displays was sent less than {} s ago",
                fmt_g(POWER_OFF_GAP_S)
            ));
            return false;
        }
        i.hooked = true;
        let record = match &i.before_power_off {
            // LOCK-OK: its record decides the rest of this power-off in the same tick
            // (Python); contract: fast, never calls the mode.
            Some(hook) => self.call_hook("before power off", hook).flatten(),
            None => None,
        };
        if record.is_some() || !i.keeping_off {
            i.device_record = record.clone();
        }
        if let Some(record) = record {
            if record_busy(record.as_ref()) {
                i.power_wait = Some((record.clone(), now, i.period.input_at));
                self.trace(&format!("switching devices off first ({})", record.asked()));
                self.listener.arm_poll_timer(DEVICES_POLL_S);
                return true;
            }
        }
        let input_at = i.period.input_at;
        self.send_power_off(i, input_at, false);
        true
    }

    /// Test now / Turn displays off now: the power-off sequence at once; this idle period's
    /// timers count as fired. False when held back by the gap.
    fn run_sequence(&self, i: &mut Inner) -> bool {
        if !self.fire_power_off(i) {
            return false;
        }
        i.period.off.fired = true;
        i.period.saver.fired = true;
        true
    }

    /// Counted input since `input_at`. After Turn displays off now (S40), until the
    /// displays are off and [`TURN_OFF_QUIET_S`] after, only a press counts.
    fn counted_since(&self, i: &Inner, input_at: f64) -> bool {
        let last = self.input.last_input();
        if last == input_at {
            return false;
        }
        let Some((press_at, until)) = i.quiet else {
            return true;
        };
        if self.input.last_press() != press_at {
            return true;
        }
        until != 0.0 && last > until
    }

    /// The device-wait poll timer fired (listener thread). Seconds to the next poll, None
    /// when done.
    pub fn on_power_wait_timer(&self) -> Option<f64> {
        let now = self.mono();
        self.with(|i| self.poll_power_wait(i, now, true))
    }

    fn poll_power_wait(&self, i: &mut Inner, now: f64, listener: bool) -> Option<f64> {
        let (record, started, input_at) = i.power_wait.clone()?;
        if self.counted_since(i, input_at) {
            return None; // counted input: the tick cancels it
        }
        let busy = record_busy(record.as_ref());
        let took = now - started;
        let limit = i.settings.devices_wait_s;
        if busy && took < limit as f64 {
            return Some(DEVICES_POLL_S);
        }
        i.power_wait = None;
        let text = if busy {
            format!("devices still being switched off after {limit} s: power off sent")
        } else {
            format!("devices switched off in {took:.1} s: power off sent")
        };
        self.note(i, text, listener);
        self.send_power_off(i, input_at, listener);
        None
    }

    /// A trace line: at once on the main thread, queued on the listener thread.
    fn note(&self, i: &mut Inner, text: String, listener: bool) {
        if listener {
            push_bounded(&mut i.events, (Ev::Trace(text), self.clock.now()));
        } else {
            self.trace(&text);
        }
    }

    /// Sends the one power-off and starts keeping the displays off.
    fn send_power_off(&self, i: &mut Inner, input_at: f64, listener: bool) {
        let now = self.mono();
        i.last_power_off = now;
        i.keeping_off = true;
        i.keep_input_at = input_at;
        i.retry_at = 0.0;
        i.wakes = 0;
        i.off_sent = (now, wall_s(self.clock.now()));
        if let Some((press, 0.0)) = i.quiet {
            i.quiet = Some((press, now + TURN_OFF_QUIET_S));
        }
        match self.api.power_off_displays() {
            Ok(()) => {
                log::info!(target: "system", "Screen Saver Mode: displays powered off");
                self.note(i, "action fired: power off displays: sent".into(), listener);
                self.note(i, "keep off started".into(), listener);
                self.listener.watch_controllers(true);
            }
            Err(e) => {
                i.keeping_off = false;
                log::error!(target: "system", "Screen Saver Mode action failed: {e}");
                self.note(
                    i,
                    format!("action fired: power off displays: failed ({e})"),
                    listener,
                );
            }
        }
    }

    /// After `delay_s` runs the real sequence whatever the timers; a press during the
    /// countdown cancels it, not movement or program input (S37). Needs the mode on.
    pub fn start_test(&self, delay_s: f64) {
        self.with(|i| {
            if !i.running {
                self.trace("Test now: Screen Saver Mode is off");
                return;
            }
            i.test_input_at = self.input.last_press();
            i.test_at = self.mono() + delay_s.max(0.0);
            self.trace(&format!("Test now: starting in {} s", fmt_g(delay_s)));
        });
    }

    pub fn cancel_test(&self) {
        self.with(|i| {
            if i.test_at != 0.0 {
                i.test_at = 0.0;
                self.trace("Test now: cancelled");
            }
        });
    }

    /// Whole seconds until the test sequence starts, 0 = none pending.
    pub fn test_remaining(&self) -> u64 {
        let now = self.mono();
        self.with(|i| {
            if i.test_at == 0.0 {
                return 0;
            }
            (i.test_at - now - 1e-9).ceil().max(0.0) as u64
        })
    }

    /// The sequence at once (tray: Turn displays off now). Needs the mode on.
    pub fn turn_off_now(&self) {
        self.with(|i| {
            if !i.running {
                self.trace("Turn displays off now: Screen Saver Mode is off");
                return;
            }
            i.test_at = 0.0;
            self.trace("Turn displays off now: sequence started");
            // S40: the movement after the menu click must not cancel it.
            i.quiet = Some((self.input.last_press(), 0.0));
            if !self.run_sequence(i) {
                i.quiet = None;
            }
            self.drain_events(i);
            self.update_status(i, None, "", None);
        });
    }

    // ----- keeping the displays off (S6, S20)

    /// Windows reported the display state (listener thread). While keeping the displays
    /// off it answers an ON report with one power-off, at most once per [`POWER_OFF_GAP_S`]
    /// (inside the gap one re-send waits for the gap's end on the listener's timer).
    pub fn on_display_state(&self, on: bool) {
        let now = self.mono();
        let arm = self.with(|i| {
            i.display_on = on;
            if !on {
                i.retry_at = 0.0;
                return None;
            }
            if !i.keeping_off || self.counted_since(i, i.keep_input_at) {
                return None;
            }
            i.wake_cause = self
                .input
                .last_seen()
                .map(|s| (s.handle, s.kind, s.counted, (now - s.at).max(0.0)));
            if now - i.last_power_off < POWER_OFF_GAP_S {
                if i.retry_at != 0.0 {
                    return None;
                }
                i.retry_at = i.last_power_off + POWER_OFF_GAP_S;
                push_bounded(&mut i.events, (Ev::Wait, self.clock.now()));
                return Some(i.retry_at - now);
            }
            self.note_resend(i, now);
            self.post_resend(i);
            None
        });
        if let Some(delay) = arm {
            self.listener.arm_timer(delay);
        }
    }

    /// The re-send timer fired (listener thread): sends the held-back re-send if still due.
    /// Seconds still to wait, None when nothing is pending.
    pub fn on_retry_timer(&self) -> Option<f64> {
        let now = self.mono();
        self.with(|i| self.retry_keep_off(i, now))
    }

    fn note_resend(&self, i: &mut Inner, now: f64) {
        i.retry_at = 0.0;
        i.last_power_off = now;
        i.wakes += 1;
        i.wakes_total += 1;
        let cause = i.wake_cause.take();
        let wakes = i.wakes;
        push_bounded(&mut i.events, (Ev::Resend(wakes, cause), self.clock.now()));
    }

    fn post_resend(&self, i: &mut Inner) {
        if let Err(e) = self.api.power_off_displays() {
            let wakes = i.wakes;
            push_bounded(&mut i.events, (Ev::Failed(wakes, e), self.clock.now()));
        }
    }

    fn retry_keep_off(&self, i: &mut Inner, now: f64) -> Option<f64> {
        if i.retry_at == 0.0 {
            return None;
        }
        if !i.keeping_off || !i.display_on || self.counted_since(i, i.keep_input_at) {
            i.retry_at = 0.0;
            return None;
        }
        if now < i.retry_at {
            return Some(i.retry_at - now);
        }
        self.note_resend(i, now);
        self.post_resend(i);
        None
    }

    /// `input_at`: the counted input that ended it (fills the last time away).
    fn end_keep_off(&self, i: &mut Inner, reason: &str, input_at: Option<f64>) {
        if !i.keeping_off {
            return;
        }
        i.keeping_off = false;
        i.retry_at = 0.0;
        i.wake_cause = None;
        let (wakes, total) = (i.wakes, i.wakes_total);
        let (sent_mono, sent_wall) = i.off_sent;
        if let Some(input_at) = input_at {
            let off_s = (input_at - sent_mono).max(0.0);
            i.last_away = Some((
                (off_s, wakes, sent_wall, sent_wall + off_s),
                i.device_record.clone(),
            ));
        }
        self.drain_events(i);
        log::info!(
            target: "system",
            "Screen Saver Mode: stopped keeping the displays off ({reason}): Windows turned them \
             back on {wakes} times in this idle period ({total} since switched on)"
        );
        self.trace(&format!("keep off ended: {reason}; {wakes} wakes"));
        self.listener.watch_controllers(false);
    }

    /// The time away's base and record as they are under the lock; the counts are read after
    /// it is released (`away_counts`; Python `_away_now`, "not under _keep_lock",
    /// `gremlin/screen_saver_mode.py` line 2834).
    fn away_held(i: &Inner) -> Option<(AwayBase, Option<Arc<dyn PowerOffWait>>)> {
        i.last_away.clone()
    }

    fn away_counts(held: Option<(AwayBase, Option<Arc<dyn PowerOffWait>>)>) -> Option<LastAway> {
        let ((off_s, wakes, start, end), record) = held?;
        let (devices_off, devices_back) = record_counts(record.as_ref());
        Some(LastAway {
            off_s,
            wakes,
            start,
            end,
            devices_off,
            devices_back,
        })
    }

    fn output_source(&self, maker: &str, number: u32) -> String {
        if maker == MAKER_VJOY && number > 0 {
            if self.output.held_vjoy_ids().contains(&number) {
                return format!("vJoy {number} (Gremlin's own output)");
            }
            return format!("vJoy {number} (game controller, not held by Gremlin)");
        }
        if maker == MAKER_VIGEM {
            if !self.output.plugged_xbox_pads().is_empty() {
                return "Xbox pad (Gremlin's own output)".into();
            }
            return "Xbox pad (game controller, not made by Gremlin)".into();
        }
        String::new()
    }

    /// ": last input <name> (<kind>) N s before, counted|not counted; last vJoy/Xbox write
    /// <age>" for a wake noted at wall time `at` (S42).
    fn wake_text(
        &self,
        i: &mut Inner,
        cause: Option<(Option<u64>, String, bool, f64)>,
        at: SystemTime,
    ) -> String {
        let mut parts: Vec<String> = Vec::new();
        match cause {
            Some((handle, kind, counted, before)) => {
                let handle = handle.unwrap_or(0);
                let mut source = if kind == SEEN_OWN {
                    "Gremlin's own input".to_owned()
                } else if kind == RESET_PROGRAM {
                    "input sent by a program".to_owned()
                } else if handle != 0 {
                    let (maker, number) = self.device_output(i, handle);
                    self.output_source(&maker, number)
                } else {
                    String::new()
                };
                if source.is_empty() {
                    let part = if handle != 0 {
                        self.device_part(i, handle)
                    } else {
                        String::new()
                    };
                    let mut name = if handle != 0 {
                        self.device_name(i, handle)
                    } else {
                        String::new()
                    };
                    if name.is_empty() {
                        name = "a device".into();
                    }
                    source = if part.is_empty() {
                        format!("{name} ({kind})")
                    } else {
                        format!("{name} ({kind}, {part})")
                    };
                }
                parts.push(format!(
                    "last input {source} {before:.1} s before, {}",
                    if counted { "counted" } else { "not counted" }
                ));
            }
            None => parts.push("no input seen before it".into()),
        }
        match self.output.last_write_age_s() {
            None => parts.push("no vJoy/Xbox write yet".into()),
            Some(age) => {
                let since = self
                    .clock
                    .now()
                    .duration_since(at)
                    .map_or(0.0, |d| d.as_secs_f64());
                let age = (age - since.max(0.0)).max(0.0);
                parts.push(format!("last vJoy/Xbox write {} ago", age_text(age)));
            }
        }
        format!(": {}", parts.join("; "))
    }

    /// Traces what the listener thread noted and hands device events to the listeners
    /// (main thread; the listener calls run after the lock is let go).
    fn drain_events(&self, i: &mut Inner) {
        while let Some((ev, at)) = i.events.pop_front() {
            match ev {
                Ev::Trace(text) => self.line(&text, true, Some(at)),
                Ev::Resend(n, cause) => {
                    let wake = self.wake_text(i, cause, at);
                    self.line(
                        &format!("keep off: Windows turned the displays back on, power off sent again (#{n}){wake}"),
                        true,
                        Some(at),
                    );
                }
                Ev::Wait => self.line(
                    &format!(
                        "keep off: Windows turned the displays back on within {} s of the last \
                         power off: sent again when the gap ends",
                        fmt_g(POWER_OFF_GAP_S)
                    ),
                    true,
                    Some(at),
                ),
                Ev::Failed(n, text) => {
                    log::warn!(target: "system", "Screen Saver Mode: keep off power off #{n} failed ({text})");
                    self.line(
                        &format!("keep off: power off #{n} failed ({text})"),
                        true,
                        Some(at),
                    );
                }
            }
        }
        for e in self.input.take_events() {
            match e.event {
                "activity" => {
                    if let Some(l) = i.activity_listener.clone() {
                        let physical = e.physical.clone();
                        i.deferred.push(Box::new(move || l(&physical)));
                    }
                }
                "not_counted" => {
                    let name = self.device_name(i, e.handle);
                    let name = if name.is_empty() {
                        "a device".into()
                    } else {
                        name
                    };
                    self.line(
                        &format!("not counted: {name} ({}) is not ticked", e.kind),
                        false,
                        None,
                    );
                }
                _ => {
                    let name = self.device_name(i, e.handle);
                    let name = if name.is_empty() {
                        "a device".into()
                    } else {
                        name
                    };
                    self.line(&format!("press: {name} ({})", e.kind), false, None);
                    if let Some(l) = i.press_listener.clone() {
                        let (physical, kind) = (e.physical.clone(), e.kind.clone());
                        i.deferred.push(Box::new(move || l(&physical, &kind)));
                    }
                }
            }
        }
    }

    // ----- status

    fn off_windows_waits(&self, i: &mut Inner) -> (String, i64, i64) {
        let now = self.mono();
        if let Some((at, path, saver, off)) = &i.off_read {
            if now - at < OFF_READ_S {
                return (path.clone(), *saver, *off);
            }
        }
        let (path, saver, off) = self.windows_waits();
        i.off_read = Some((now, path.clone(), saver, off));
        (path, saver, off)
    }

    fn off_status(&self, i: &mut Inner) -> Status {
        let (path, saver_windows, off_windows) = self.off_windows_waits(i);
        let s = i.settings.clone();
        let saver_wait = if typed(s.screen_saver_wait_s) > 0 {
            s.screen_saver_wait_s
        } else {
            saver_windows
        };
        let off_wait = if typed(s.power_off_wait_s) > 0 {
            s.power_off_wait_s
        } else {
            off_windows
        };
        let (saver_problem, off_problem) = row_problems(&path, saver_wait, off_wait);
        Status {
            wake_count: i.wakes,
            last_away: None,
            enabled: s.enabled,
            saver_wait_s: saver_wait,
            saver_windows_wait_s: saver_windows,
            saver_from_windows: typed(s.screen_saver_wait_s) == 0,
            saver_problem,
            off_wait_s: off_wait,
            off_windows_wait_s: off_windows,
            off_from_windows: typed(s.power_off_wait_s) == 0,
            off_problem,
            wakes: i.wakes,
            ..Status::default()
        }
    }

    fn update_status(
        &self,
        i: &mut Inner,
        now: Option<f64>,
        hold: &str,
        problems: Option<(String, String, String)>,
    ) {
        if !i.running {
            i.status_live = false;
            return;
        }
        let now = now.unwrap_or_else(|| self.mono());
        let (both, saver_problem, off_problem) = problems.unwrap_or_else(|| self.problems(i));
        let windows_idle = self.api.windows_idle_s();
        let start = i.period.start;
        let remaining = |t: &Timer, on: bool, row: &str| -> f64 {
            if !hold.is_empty() || !both.is_empty() || !row.is_empty() || !on || t.fired {
                return 0.0;
            }
            (t.wait_s as f64 - (now - start)).max(0.0)
        };
        let (reset_by, reset_kind) = self.reset_source(i);
        let per_min = self.input.program_input_per_min(now);
        let s = &i.settings;
        let p = &i.period;
        i.status = Status {
            enabled: true,
            listening: self.listener.listening(),
            idle_s: (now - p.input_at).max(0.0),
            windows_idle_s: windows_idle,
            saver_wait_s: p.saver.wait_s,
            saver_windows_wait_s: p.saver.windows_wait_s,
            saver_from_windows: typed(s.screen_saver_wait_s) == 0,
            saver_fired: p.saver.fired,
            saver_remaining_s: remaining(&p.saver, s.screen_saver_on, &saver_problem),
            saver_problem: saver_problem.clone(),
            off_wait_s: p.off.wait_s,
            off_windows_wait_s: p.off.windows_wait_s,
            off_from_windows: typed(s.power_off_wait_s) == 0,
            off_fired: p.off.fired,
            off_remaining_s: remaining(&p.off, s.power_off_on, &off_problem),
            off_problem: off_problem.clone(),
            keeping_off: i.keeping_off,
            wakes: i.wakes,
            wake_count: i.wakes,
            waiting_for_devices: false,
            last_away: None,
            hold: hold.into(),
            hold_program: if hold == HOLD_FULLSCREEN {
                i.hold_program.clone()
            } else {
                String::new()
            },
            hold_device: if hold == HOLD_CONTROLLER {
                i.hold_device.clone()
            } else {
                String::new()
            },
            problem: both.clone(),
            last_reset_age_s: if reset_kind.is_empty() {
                0.0
            } else {
                (now - self.input.last_input()).max(0.0)
            },
            last_reset_by: reset_by,
            last_reset_kind: reset_kind,
            program_input_per_min: per_min,
        };
        i.status_live = true;
    }

    /// The hold as of the last tick and who it is for (the full-screen program or the game
    /// controller's name); ("", "") while off.
    pub fn hold_now(&self) -> (String, String) {
        self.with(|i| {
            if !i.running {
                return (String::new(), String::new());
            }
            if i.last_hold == HOLD_CONTROLLER {
                return (i.last_hold.clone(), i.hold_device.clone());
            }
            (i.last_hold.clone(), i.hold_program.clone())
        })
    }

    /// The status as of the last tick (cheap; the UI polls it). While off it carries
    /// Windows' waits for both timers.
    pub fn status(&self) -> Status {
        let (mut st, held) = self.with(|i| {
            let held = Self::away_held(i);
            if !i.running || !i.status_live {
                return (self.off_status(i), held);
            }
            let mut st = i.status.clone();
            st.keeping_off = i.keeping_off;
            st.wakes = i.wakes;
            st.waiting_for_devices = i.power_wait.is_some();
            st.wake_count = st.wakes;
            (st, held)
        });
        st.last_away = Self::away_counts(held);
        st
    }
}

#[cfg(test)]
mod tests;
