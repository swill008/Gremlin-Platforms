// SPDX-License-Identifier: GPL-3.0-only

//! The Input Monitor capture: the golden from `gremlin/input_monitor.py`
//! (`test/golden_files/make_input_monitor_expected.py`) replayed, and the races (input events
//! from the input thread while the monitor starts and stops, the reader asking and clearing).

use std::sync::atomic::{AtomicBool, AtomicU64};
use std::time::{Duration, SystemTime};

use serde_json::Value as Json;

use super::*;
use crate::clock::{Clock, TimerFn};
use crate::event::{HatDirection, UUID_KEYBOARD, UUID_VIRTUAL};
use crate::modules::UUID_OSC;
use crate::sync::Event as SyncEvent;
use crate::threads::{self, TimerHandle};

const GOLDEN: &str = include_str!("../../../../../test/golden_files/input_monitor_expected.json");
const WAIT: Duration = Duration::from_secs(120);

/// A named thread job.
type Job = (&'static str, Box<dyn FnOnce() + Send>);

/// A clock whose wall time and monotonic time the test sets (in microseconds).
struct SetClock {
    now_micros: AtomicU64,
    mono_micros: AtomicU64,
}

impl SetClock {
    fn new() -> Arc<Self> {
        Arc::new(Self {
            now_micros: AtomicU64::new(0),
            mono_micros: AtomicU64::new(0),
        })
    }
    fn set(&self, now: f64, mono: f64) {
        self.now_micros
            .store((now * 1e6).round() as u64, Ordering::SeqCst);
        self.mono_micros
            .store((mono * 1e6).round() as u64, Ordering::SeqCst);
    }
}

impl Clock for SetClock {
    fn now(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_micros(self.now_micros.load(Ordering::SeqCst))
    }
    fn monotonic(&self) -> Duration {
        Duration::from_micros(self.mono_micros.load(Ordering::SeqCst))
    }
    fn sleep(&self, _: Duration) {}
    fn wait_timeout(&self, _: &SyncEvent, _: Duration) -> bool {
        false
    }
    fn call_after(&self, name: &str, _: Duration, _: TimerFn) -> TimerHandle {
        let handle = TimerHandle::new(name);
        handle.cancel();
        handle
    }
}

/// The alias owner and key names the generator used.
struct Names;

impl MonitorNames for Names {
    fn shown_name(&self, guid: &str) -> Option<String> {
        match guid {
            "11111111-2222-3333-4444-555555555555" => Some("Throttle (Left)".to_owned()),
            "22222222-2222-3333-4444-555555555555" => Some(String::new()),
            _ => None,
        }
    }
    fn key_name(&self, scan_code: u32, extended: bool) -> Option<String> {
        Some(match (scan_code, extended) {
            (30, false) => "A".to_owned(),
            (28, true) => "Enter (numpad)".to_owned(),
            _ => String::new(),
        })
    }
}

fn guid_of(name: &str) -> &'static str {
    match name {
        "keyboard" => UUID_KEYBOARD,
        "virtual" => UUID_VIRTUAL,
        "osc" => UUID_OSC,
        "alias" => "11111111-2222-3333-4444-555555555555",
        "empty_alias" => "22222222-2222-3333-4444-555555555555",
        "unknown" => "99999999-2222-3333-4444-555555555555",
        other => panic!("device {other}"),
    }
}

fn hat_of(name: &str) -> HatDirection {
    [
        HatDirection::Center,
        HatDirection::North,
        HatDirection::NorthEast,
        HatDirection::East,
        HatDirection::SouthEast,
        HatDirection::South,
        HatDirection::SouthWest,
        HatDirection::West,
        HatDirection::NorthWest,
    ]
    .into_iter()
    .find(|hat| format!("{hat:?}") == name)
    .unwrap_or_else(|| panic!("hat {name}"))
}

fn event_of(spec: &Json) -> Event {
    let guid = guid_of(spec["device"].as_str().unwrap());
    let id = || InputId::Index(spec["id"].as_u64().unwrap() as u32);
    let pressed = || InputValue::Button(spec["pressed"].as_bool().unwrap());
    let mut event = match spec["type"].as_str().unwrap() {
        "axis" => {
            // NaN and infinity are written as the words nan, inf and -inf.
            let value = spec["value"]
                .as_f64()
                .unwrap_or_else(|| spec["value"].as_str().unwrap().parse().unwrap());
            Event::new(InputType::JoystickAxis, id(), guid, InputValue::Axis(value))
        }
        "button" => Event::new(InputType::JoystickButton, id(), guid, pressed()),
        "key" => Event::new(
            InputType::Keyboard,
            InputId::Key {
                scan_code: spec["scan"].as_u64().unwrap() as u32,
                extended: spec["ext"].as_bool().unwrap(),
            },
            guid,
            pressed(),
        ),
        "hat" => Event::new(
            InputType::JoystickHat,
            id(),
            guid,
            InputValue::Hat(hat_of(spec["hat"].as_str().unwrap())),
        ),
        "virtual" => Event::new(InputType::VirtualButton, id(), guid, pressed()),
        "mouse" => Event::new(InputType::Mouse, id(), guid, pressed()),
        other => panic!("type {other}"),
    };
    event.mode = spec["mode"].as_str().unwrap_or("Default").to_owned();
    event
}

fn callback_of(spec: &Json) -> Callback {
    if spec["kind"] == "script" {
        return Callback::Script;
    }
    Callback::Binding(
        spec["actions"]
            .as_array()
            .unwrap()
            .iter()
            .map(|a| ActionLabel {
                name: a["name"].as_str().unwrap().to_owned(),
                dest: a["dest"].as_str().unwrap().to_owned(),
            })
            .collect(),
    )
}

fn monitor() -> (Arc<InputMonitor>, Arc<SetClock>) {
    let clock = SetClock::new();
    (InputMonitor::new(clock.clone(), Arc::new(Names)), clock)
}

fn shown(entries: Vec<Entry>) -> Vec<Json> {
    // the stamp's time of day is the machine's; the rest of the line is compared
    entries
        .into_iter()
        .map(|(kind, text)| {
            let kind = if kind == Kind::Ran { "ran" } else { "none" };
            let bytes = text.as_bytes();
            assert!(
                bytes[2] == b':' && bytes[5] == b':' && bytes[8] == b'.',
                "{text}"
            );
            Json::Array(vec![kind.into(), format!("<T>{}", &text[8..]).into()])
        })
        .collect()
}

#[test]
fn the_python_script_gives_the_same_versions_and_entries_after_every_step() {
    let golden: Json = serde_json::from_str(GOLDEN).unwrap();
    let (monitor, clock) = monitor();
    for result in golden["results"].as_array().unwrap() {
        let step = &result["step"];
        // the clock keeps its last values unless the step sets them
        let current_now = clock.now_micros.load(Ordering::SeqCst) as f64 / 1e6;
        let current_mono = clock.mono_micros.load(Ordering::SeqCst) as f64 / 1e6;
        clock.set(
            step.get("now")
                .and_then(Json::as_f64)
                .unwrap_or(current_now),
            step.get("mono")
                .and_then(Json::as_f64)
                .unwrap_or(current_mono),
        );
        match step["op"].as_str().unwrap() {
            "enable" => monitor.set_enabled(step["on"].as_bool().unwrap()),
            "record" => {
                let callbacks: Vec<Callback> = step["callbacks"]
                    .as_array()
                    .map(|list| list.iter().map(callback_of).collect())
                    .unwrap_or_default();
                monitor.record(
                    &event_of(&step["event"]),
                    &callbacks,
                    step["paused"].as_bool().unwrap_or(false),
                );
            }
            "clear" => monitor.clear(),
            "version" => {}
            "entries" => {
                let got = shown(monitor.entries());
                assert_eq!(Json::Array(got), result["entries"], "entries after {step}");
            }
            other => panic!("op {other}"),
        }
        let state = &result["state"];
        assert_eq!(
            monitor.enabled(),
            state["enabled"].as_bool().unwrap(),
            "{step}"
        );
        assert_eq!(
            monitor.version(),
            state["version"].as_u64().unwrap(),
            "version after {step}"
        );
    }
}

#[test]
fn the_buffer_keeps_the_newest_five_thousand() {
    let golden: Json = serde_json::from_str(GOLDEN).unwrap();
    let wrap = &golden["wrap"];
    let (monitor, clock) = monitor();
    for i in 0..5005_u32 {
        clock.set(1_700_000_400.0, 4000.0 + f64::from(i));
        let event = Event::new(
            InputType::JoystickButton,
            InputId::Index(1 + i),
            guid_of("alias"),
            InputValue::Button(i % 2 == 1),
        );
        let mut event = event;
        event.mode = "Default".to_owned();
        monitor.record(&event, &[], false);
    }
    let kept = shown(monitor.entries());
    assert_eq!(kept.len() as u64, wrap["count"].as_u64().unwrap());
    assert_eq!(kept[0], wrap["first"]);
    assert_eq!(kept[kept.len() - 1], wrap["last"]);
    let made = wrap["version"].as_u64().unwrap() - wrap["version_after_clear"].as_u64().unwrap();
    assert_eq!(monitor.version(), made);
}

#[test]
fn a_time_of_day_is_the_clocks_local_time() {
    let (monitor, clock) = monitor();
    clock.set(1_700_000_000.0, 100.0);
    let event = Event::new(
        InputType::JoystickButton,
        InputId::Index(1),
        guid_of("unknown"),
        InputValue::Button(true),
    );
    monitor.record(&event, &[], false);
    let (_, text) = &monitor.entries()[0];
    assert!(text.starts_with(&format!("{}.000  ", time_of_day(clock.now()))));
    assert_eq!(text.as_bytes()[2], b':');
}

#[test]
fn input_events_during_start_stop_and_reads_keep_the_capture_sound() {
    let (monitor, clock) = monitor();
    clock.set(1_700_000_000.0, 5000.0);
    let done = Arc::new(SyncEvent::new());
    let stop_reading = Arc::new(AtomicBool::new(false));
    let mut jobs: Vec<Job> = Vec::new();
    for n in 0..4_u32 {
        let (monitor, clock) = (Arc::clone(&monitor), Arc::clone(&clock));
        jobs.push((
            "input thread",
            Box::new(move || {
                for i in 0..4000_u32 {
                    // time moves a little on every event, so axes cross their interval
                    clock.set(1_700_000_000.0, 5000.0 + f64::from(i) * 0.03);
                    let axis = n % 2 == 0;
                    let event = if axis {
                        Event::new(
                            InputType::JoystickAxis,
                            InputId::Index(1 + n),
                            guid_of("alias"),
                            InputValue::Axis(f64::from(i) / 4000.0),
                        )
                    } else {
                        Event::new(
                            InputType::JoystickButton,
                            InputId::Index(1 + n),
                            guid_of("alias"),
                            InputValue::Button(i % 2 == 0),
                        )
                    };
                    if monitor.enabled() {
                        monitor.record(&event, &[Callback::Script], false);
                    }
                }
            }),
        ));
    }
    {
        let (monitor, done) = (Arc::clone(&monitor), Arc::clone(&done));
        jobs.push((
            "switcher",
            Box::new(move || {
                for i in 0..2000 {
                    monitor.set_enabled(i % 2 == 0);
                    if i % 97 == 0 {
                        monitor.clear();
                    }
                }
                monitor.set_enabled(true);
                done.set();
            }),
        ));
    }
    {
        let (monitor, done, stop_reading) = (
            Arc::clone(&monitor),
            Arc::clone(&done),
            Arc::clone(&stop_reading),
        );
        jobs.push((
            "reader",
            Box::new(move || {
                while !done.is_set() && !stop_reading.load(Ordering::SeqCst) {
                    let entries = monitor.entries();
                    assert!(entries.len() <= MAX_ENTRIES);
                    assert!(entries.iter().all(|(_, text)| text.contains("[")));
                    let _ = monitor.version();
                }
            }),
        ));
    }
    let handles: Vec<_> = jobs
        .into_iter()
        .map(|(name, job)| threads::start(name, job, None).unwrap())
        .collect();
    for handle in handles {
        assert!(handle.wait(WAIT), "{} did not finish", handle.name());
    }
    // what is left reads without pending values and in the order recorded
    let entries = monitor.entries();
    assert!(entries.len() <= MAX_ENTRIES);
    assert_eq!(
        monitor.entries(),
        entries,
        "a second read finds nothing pending"
    );
}
