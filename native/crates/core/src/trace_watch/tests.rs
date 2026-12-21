// SPDX-License-Identifier: GPL-3.0-only

//! The out-of-step watch on a virtual clock, with a fake driver and vJoy. The texts are
//! those of the old program's `gremlin/trace_watch.py`.

use super::*;
use crate::clock::VirtualClock;
use crate::trace::{Value, EVENT};
use std::time::UNIX_EPOCH;
use time::UtcOffset;

const STICK: DeviceKey = 0x1111_1111_1111_1111_1111_1111_1111_1111;

#[derive(Default)]
struct Env {
    polled: Mutex<HashMap<u32, f64>>,
    vjoy: Mutex<HashMap<(u32, u32), f64>>,
}

impl WatchEnv for Env {
    fn device(&self, device: DeviceKey) -> Option<WatchDevice> {
        (device == STICK).then(|| WatchDevice {
            name: "Test Stick".into(),
            axes: vec![1, 2],
        })
    }

    fn polled_axis(&self, _device: DeviceKey, axis: u32) -> Option<f64> {
        lock(&self.polled).get(&axis).copied()
    }

    fn vjoy_read_back(&self, vjoy_id: u32, axis_id: u32) -> Option<f64> {
        lock(&self.vjoy).get(&(vjoy_id, axis_id)).copied()
    }

    fn control_label(&self, _device: DeviceKey, _kind: Kind, index: u32) -> String {
        format!("Test Stick Axis {index}")
    }
}

struct Rig {
    tracer: Tracer,
    clock: VirtualClock,
    env: Arc<Env>,
    _watch: Arc<Watch>,
}

fn rig() -> Rig {
    let clock = VirtualClock::new(
        UNIX_EPOCH + Duration::from_millis(1_700_000_000_123),
        Duration::from_secs(1000),
    );
    let tracer = Tracer::new(Arc::new(clock.clone()), None).with_offset(UtcOffset::UTC);
    let env = Arc::new(Env::default());
    let watch = Watch::install(&tracer, env.clone());
    tracer.set_device(STICK, true);
    tracer.set_oos(STICK, true);
    tracer.set_enabled(true);
    Rig {
        tracer,
        clock,
        env,
        _watch: watch,
    }
}

fn warnings(t: &Tracer) -> Vec<(String, String)> {
    t.lines()
        .into_iter()
        .filter(|l| l.point == OUT_OF_STEP)
        .map(|l| (l.control, l.detail))
        .collect()
}

fn raw_axis(t: &Tracer, axis: u32, v: f64) {
    t.raw(STICK, Kind::Axis, axis, &Value::Axis(v), None, || {
        format!("Test Stick Axis {axis}")
    });
}

// 01 S150 (a): the stick moved but the program got nothing: one warning per episode, after
// more than a second apart, and again only after it was back in step.
#[test]
fn a_stick_the_program_does_not_follow_is_one_warning_per_episode() {
    let r = rig();
    assert!(r._watch.running());
    raw_axis(&r.tracer, 1, 0.1);
    lock(&r.env.polled).insert(1, 0.6);
    r.clock.step(Duration::from_secs(1)); // first seen apart
    assert!(warnings(&r.tracer).is_empty());
    r.clock.step(Duration::from_secs(1)); // 1 s later: not over the grace yet
    assert!(warnings(&r.tracer).is_empty());
    r.clock.step(Duration::from_secs(1));
    let got = warnings(&r.tracer);
    assert_eq!(got.len(), 1, "{got:?}");
    assert_eq!(got[0].0, "Test Stick Axis 1");
    assert!(
        got[0]
            .1
            .starts_with("stick reads 0.600 (polled), last input event 0.100 at ")
            && got[0]
                .1
                .ends_with(" · the program isn't getting this stick's moves"),
        "{}",
        got[0].1
    );
    assert!(r
        .tracer
        .notice()
        .starts_with("Test Stick Axis 1: stick reads"));
    // Still apart: no second warning.
    r.clock.step(Duration::from_secs(3));
    assert_eq!(warnings(&r.tracer).len(), 1);
    // Back in step, then apart again: a new episode.
    lock(&r.env.polled).insert(1, 0.1);
    r.clock.step(Duration::from_secs(1));
    lock(&r.env.polled).insert(1, 0.9);
    r.clock.step(Duration::from_secs(3));
    assert_eq!(warnings(&r.tracer).len(), 2);
}

// 01 S150 (b): a vJoy axis that reads back other than what was written.
#[test]
fn a_stuck_vjoy_output_raises_out_of_step() {
    let r = rig();
    let w = crate::trace::OutputWrite {
        vjoy_id: 1,
        kind: Kind::Axis,
        index: 2,
        value: &Value::Axis(0.5),
        name: "axis Y",
        result: "written",
    };
    r.tracer.output(&w, String::new);
    lock(&r.env.vjoy).insert((1, 2), 0.0);
    r.clock.step(Duration::from_secs(1));
    r.clock.step(Duration::from_secs(2));
    let got = warnings(&r.tracer);
    assert_eq!(
        got,
        vec![(
            "vJoy 1 Y".to_owned(),
            "vJoy 1 Y shows 0.000, last written 0.500".to_owned()
        )]
    );
    // Within tolerance: nothing.
    let r = rig();
    r.tracer.output(&w, String::new);
    lock(&r.env.vjoy).insert((1, 2), 0.51);
    r.clock.step(Duration::from_secs(5));
    assert!(warnings(&r.tracer).is_empty());
}

// 01 S150: a ticked stick with no input for 4 s: one EVENT per quiet spell.
#[test]
fn a_quiet_stick_is_told_once_per_quiet_spell() {
    let r = rig();
    let quiet = |t: &Tracer| -> Vec<String> {
        t.lines()
            .into_iter()
            .filter(|l| l.point == EVENT && l.detail.contains("no input from this stick"))
            .map(|l| l.detail)
            .collect()
    };
    r.clock.step(Duration::from_secs(4));
    assert!(quiet(&r.tracer).is_empty());
    r.clock.step(Duration::from_secs(2));
    assert_eq!(
        quiet(&r.tracer),
        [
            "Test Stick: no input from this stick for 4.0 s while plugged in \
          (info only: a still stick is normal)"
        ]
    );
    r.clock.step(Duration::from_secs(10));
    assert_eq!(quiet(&r.tracer).len(), 1, "told once per spell");
    // New input starts a new spell.
    raw_axis(&r.tracer, 1, 0.0);
    lock(&r.env.polled).insert(1, 0.0);
    r.clock.step(Duration::from_secs(6));
    assert_eq!(quiet(&r.tracer).len(), 2);
}

#[test]
fn only_devices_ticked_for_the_check_are_read_and_tracing_off_stops_the_timer() {
    let r = rig();
    r.tracer.set_oos(STICK, false);
    raw_axis(&r.tracer, 1, 0.1);
    lock(&r.env.polled).insert(1, 0.9);
    r.clock.step(Duration::from_secs(5));
    assert!(warnings(&r.tracer).is_empty());
    r.tracer.set_enabled(false);
    assert!(!r._watch.running());
    assert_eq!(r.clock.timers(), 0);
}
