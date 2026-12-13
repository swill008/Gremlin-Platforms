// SPDX-License-Identifier: GPL-3.0-only

//! Out-of-step check for control tracing (Python `gremlin/trace_watch.py`, D-01-TRACE; 06
//! S87, 01 S150).
//!
//! While tracing is on, once a second, for every device ticked for the check: (a) each
//! ticked axis is read from the driver and compared with the last RAW value the program
//! received; (b) each vJoy axis the trace saw written is read back and compared with what
//! was written. Apart for over a second gives one OUT OF STEP warning per episode. A ticked
//! stick with no input for 4 s gets one EVENT (info) per quiet spell. Reading only; never
//! panics. The timer runs on the tracer's clock; the driver reads come from the program
//! through [`WatchEnv`].

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, Weak};
use std::time::{Duration, SystemTime};

use crate::sync::lock;
use crate::threads::TimerHandle;
use crate::trace::{DeviceKey, Kind, Tracer, OUT_OF_STEP};

pub const INTERVAL: Duration = Duration::from_secs(1);
/// Apart for longer than this before it is called out of step (seconds).
pub const GRACE: f64 = 1.0;
pub const STICK_TOLERANCE: f64 = 0.05;
pub const VJOY_TOLERANCE: f64 = 0.02;
pub const QUIET_S: f64 = 4.0;

/// The vJoy axes by number, with their short names (`gremlin.axis_names.AXES`).
const AXES: [(u32, &str); 8] = [
    (1, "X"),
    (2, "Y"),
    (3, "Z"),
    (4, "Rx"),
    (5, "Ry"),
    (6, "Rz"),
    (7, "S1"),
    (8, "S2"),
];

/// A stick the watch can poll.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WatchDevice {
    pub name: String,
    /// Its axes (the axis map's indices above 0).
    pub axes: Vec<u32>,
}

/// What the watch reads from the program: the connected devices, the driver, the vJoy
/// output (06 layer rule: the watch reaches nothing else).
pub trait WatchEnv: Send + Sync {
    /// The physical or vJoy device with this id, if it is connected.
    fn device(&self, device: DeviceKey) -> Option<WatchDevice>;
    /// The stick's axis now, calibrated the way RAW values are; none when it can't be read.
    fn polled_axis(&self, device: DeviceKey, axis: u32) -> Option<f64>;
    /// The vJoy axis as Windows sees it (its joystick in the driver's list), else what the
    /// output module holds; none when it can't be read.
    fn vjoy_read_back(&self, vjoy_id: u32, axis_id: u32) -> Option<f64>;
    /// The control column of a ticked control (`trace.control_label`).
    fn control_label(&self, device: DeviceKey, kind: Kind, index: u32) -> String;
}

#[derive(Default)]
struct State {
    running: bool,
    timer: Option<TimerHandle>,
    /// Key to when it was first seen apart (monotonic seconds); in `warned` once warned.
    apart_since: HashMap<Key, f64>,
    warned: HashSet<Key>,
    /// Device to the last RAW time it was told quiet at (once per quiet spell).
    told_quiet: HashMap<DeviceKey, SystemTime>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Key {
    Stick(DeviceKey, u32),
    VJoy(u32, u32),
}

/// The out-of-step watch of one tracer.
pub struct Watch {
    tracer: Tracer,
    env: Arc<dyn WatchEnv>,
    state: Mutex<State>,
    me: Weak<Watch>,
}

impl Watch {
    pub fn new(tracer: Tracer, env: Arc<dyn WatchEnv>) -> Arc<Self> {
        Arc::new_cyclic(|me| Self {
            tracer,
            env,
            state: Mutex::new(State::default()),
            me: me.clone(),
        })
    }

    /// Follows tracing on/off from now on (the watch runs while it is on).
    pub fn install(tracer: &Tracer, env: Arc<dyn WatchEnv>) -> Arc<Self> {
        let watch = Self::new(tracer.clone(), env);
        let weak = Arc::downgrade(&watch);
        tracer.on_change(move || {
            if let Some(watch) = weak.upgrade() {
                watch.on_change();
            }
        });
        watch.on_change();
        watch
    }

    fn on_change(&self) {
        if self.tracer.enabled() {
            self.start();
        } else {
            self.stop();
        }
    }

    pub fn running(&self) -> bool {
        lock(&self.state).running
    }

    pub fn start(&self) {
        let mut s = lock(&self.state);
        if s.running {
            return;
        }
        s.running = true;
        s.apart_since.clear();
        s.warned.clear();
        s.told_quiet.clear();
        let weak = self.me.clone();
        s.timer = Some(self.tracer.clock().call_every(
            "Trace out-of-step check",
            INTERVAL,
            Arc::new(move || {
                if let Some(watch) = weak.upgrade() {
                    watch.check(None);
                }
            }),
        ));
    }

    pub fn stop(&self) {
        let timer = {
            let mut s = lock(&self.state);
            s.running = false;
            s.timer.take()
        };
        if let Some(timer) = timer {
            timer.cancel();
        }
    }

    /// True once when `key` has been apart for over [`GRACE`] (one per episode).
    fn apart(s: &mut State, key: Key, is_apart: bool, now: f64) -> bool {
        if !is_apart {
            s.apart_since.remove(&key);
            s.warned.remove(&key);
            return false;
        }
        let first = *s.apart_since.entry(key).or_insert(now);
        if now - first > GRACE && !s.warned.contains(&key) {
            s.warned.insert(key);
            return true;
        }
        false
    }

    /// `HH:MM:SS` of `t`.
    fn clock_text(&self, t: SystemTime) -> String {
        self.tracer.stamp_text(t).chars().take(8).collect()
    }

    fn check_stick(&self, device: DeviceKey, now: f64) {
        let Some(dev) = self.env.device(device) else {
            return;
        };
        let ticks = self.tracer.device_ticks(device);
        let axes: Vec<u32> = if ticks.all {
            dev.axes.clone()
        } else {
            ticks.axis.iter().copied().collect()
        };
        let mut latest: Option<SystemTime> = None;
        for axis in axes {
            let Some((value, when)) = self.tracer.last_raw(device, Kind::Axis, axis) else {
                continue;
            };
            latest = Some(latest.map_or(when, |l| l.max(when)));
            let Some(polled) = self.env.polled_axis(device, axis) else {
                continue;
            };
            let warn = Self::apart(
                &mut lock(&self.state),
                Key::Stick(device, axis),
                (polled - value).abs() > STICK_TOLERANCE,
                now,
            );
            if warn {
                let label = self.env.control_label(device, Kind::Axis, axis);
                self.tracer.warn(
                    OUT_OF_STEP,
                    &label,
                    &format!(
                        "stick reads {polled:.3} (polled), last input event {value:.3} \
                         at {} · the program isn't getting this stick's moves",
                        self.clock_text(when)
                    ),
                );
            }
        }
        self.check_quiet(device, &dev, latest);
    }

    /// One EVENT per quiet spell of a ticked stick (info only).
    fn check_quiet(&self, device: DeviceKey, dev: &WatchDevice, latest: Option<SystemTime>) {
        let Some(start_at) = latest.or_else(|| self.tracer.since()) else {
            return;
        };
        let quiet = self
            .tracer
            .clock()
            .now()
            .duration_since(start_at)
            .map_or(0.0, |d| d.as_secs_f64());
        if quiet <= QUIET_S {
            return;
        }
        {
            let mut s = lock(&self.state);
            if s.told_quiet.get(&device) == Some(&start_at) {
                return;
            }
            s.told_quiet.insert(device, start_at);
        }
        let name = if dev.name.is_empty() {
            "stick"
        } else {
            &dev.name
        };
        self.tracer.event(&format!(
            "{name}: no input from this stick for {QUIET_S:.1} s while plugged in \
             (info only: a still stick is normal)"
        ));
    }

    fn check_vjoy(&self, now: f64) {
        // Every vJoy axis the trace saw written (16 devices x 8 axes: cheap).
        for vjoy_id in 1..=16u32 {
            for (axis_id, short) in AXES {
                let Some((written, _)) = self.tracer.last_written(vjoy_id, Kind::Axis, axis_id)
                else {
                    continue;
                };
                let Some(shows) = self.env.vjoy_read_back(vjoy_id, axis_id) else {
                    continue;
                };
                let name = format!("vJoy {vjoy_id} {short}");
                let warn = Self::apart(
                    &mut lock(&self.state),
                    Key::VJoy(vjoy_id, axis_id),
                    (shows - written).abs() > VJOY_TOLERANCE,
                    now,
                );
                if warn {
                    self.tracer.warn(
                        OUT_OF_STEP,
                        &name,
                        &format!("{name} shows {shows:.3}, last written {written:.3}"),
                    );
                }
            }
        }
    }

    /// One pass of the check (the timer runs it every second); `now` is monotonic seconds.
    pub fn check(&self, now: Option<f64>) {
        if !self.tracer.enabled() {
            return;
        }
        let now = now.unwrap_or_else(|| self.tracer.clock().monotonic().as_secs_f64());
        let mut checked = false;
        for device in self.tracer.ticked_devices() {
            if !self.tracer.oos_ticked(device) {
                continue;
            }
            checked = true;
            self.check_stick(device, now);
        }
        if checked {
            self.check_vjoy(now);
        }
    }
}

#[cfg(test)]
mod tests;
