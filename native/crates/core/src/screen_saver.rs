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
}

mod countdown;
mod events;
mod keep_off;
mod setup;
mod status;
mod test_now;
mod tick;

#[cfg(test)]
mod tests;
