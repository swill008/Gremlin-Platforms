// SPDX-License-Identifier: GPL-3.0-only

//! Run timers: firing in time order, cancelling and the fire-at-stop ones.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::context::{context_factory, recorded_with, vjoy_buttons};
use super::order::build_pulse;
use super::{action, button, connects, linked, profile, root, MODES};
use crate::clock::VirtualClock;
use crate::error::Result;
use crate::event::{Event, Value};
use crate::input_thread::InputThread;
use crate::output::{Recorder as OutputLog, VJoyWrite};
use crate::profile_xml::{Element, Profile};
use crate::run_scope::{AtStop, RunScope};
use crate::sync::lock;
use crate::wiring::runtime::STOP_FIRE_ROUNDS;
use crate::wiring::{Action, ActionContext, ActionFactory, BuildContext, Wiring};

pub(super) const LONG: Duration = Duration::from_secs(5);

/// The wiring on a started input thread under a virtual clock, its Run timers there.
pub(super) fn on_input_thread(
    p: &Profile,
) -> (
    Arc<Mutex<Wiring>>,
    VirtualClock,
    InputThread<u32>,
    OutputLog,
) {
    on_input_thread_with(p, &context_factory())
}

/// [`on_input_thread`] with these builders.
pub(super) fn on_input_thread_with(
    p: &Profile,
    f: &ActionFactory,
) -> (
    Arc<Mutex<Wiring>>,
    VirtualClock,
    InputThread<u32>,
    OutputLog,
) {
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
    let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
    t.start().unwrap();
    let (w, r) = recorded_with(p, f);
    let scope = w.run_scope().clone();
    let w = Arc::new(Mutex::new(w));
    scope.set_host(Arc::new(t.clone()));
    let weak = Arc::downgrade(&w);
    scope.set_runner(Arc::new(move || {
        if let Some(w) = weak.upgrade() {
            lock(&w).run_due_timers();
        }
    }));
    (w, clock, t, r)
}

pub(super) fn delayed(id: &str, button: &str, ms: &str, at_stop: &str) -> String {
    action(
        id,
        "delayed",
        &[("button", button), ("ms", ms), ("at-stop", at_stop)],
    )
}

#[test]
fn run_timers_fire_on_the_input_thread_in_time_order() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
            ("button", "Default", "3", "r3", ""),
        ],
        &[
            root("r1", &["d1"]),
            root("r2", &["d2"]),
            root("r3", &["d3"]),
            delayed("d1", "1", "30", "cancel"),
            delayed("d2", "2", "10", "cancel"),
            delayed("d3", "3", "20", "cancel"),
        ],
        MODES,
    );
    let (w, clock, t, r) = on_input_thread(&p);
    for id in 1..=3 {
        lock(&w).process_event(button(id, true));
    }
    assert_eq!(lock(&w).run_scope().pending(), 3);
    assert_eq!(clock.step(Duration::from_millis(25)).fired, 2);
    // The flag is "ran on the input thread".
    assert_eq!(vjoy_buttons(&r), [(2, true), (3, true)]);
    clock.step(Duration::from_millis(10));
    assert_eq!(vjoy_buttons(&r), [(1, true)]);
    assert_eq!(lock(&w).run_scope().pending(), 0);
    assert!(t.stop(LONG).unwrap());
}

#[test]
fn stop_cancels_every_run_timer_and_fires_the_fire_at_stop_ones() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
        ],
        &[
            root("r1", &["d1"]),
            root("r2", &["d2"]),
            delayed("d1", "1", "10", "cancel"),
            delayed("d2", "2", "10", "fire"),
        ],
        MODES,
    );
    let (w, clock, t, r) = on_input_thread(&p);
    lock(&w).process_event(button(1, true));
    lock(&w).process_event(button(2, true));
    lock(&w).stop();
    // The pulse release ran at Stop (here, on the test thread), the other never.
    assert_eq!(vjoy_buttons(&r), [(2, false)]);
    assert_eq!(lock(&w).run_scope().pending(), 0);
    clock.step(Duration::from_millis(50));
    assert!(vjoy_buttons(&r).is_empty());
    assert!(t.stop(LONG).unwrap());
}

/// A timer fired at Stop still sends on to the outputs: the pulse release of a Tempo, Double
/// Tap or Axis Delta lets its button go (06: "fire, or flush_pulses at Stop"). What the boxes
/// it reaches send to the Logical Device is dropped (input is cut). Fails on 463e249a6:
/// `emit_from` returned at once at Stop, so the release never reached vJoy button 7.
#[test]
fn a_timer_fired_at_stop_reaches_the_outputs_but_not_the_logical_device() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "5", "r5", ""),
        ],
        &[
            root("r1", &["p"]),
            linked(
                action("p", "pulse", &[]),
                &connects("p", "out", &["v", "s"]),
            ),
            action("v", "vjoy", &[("button", "7")]),
            action("s", "ld", &[("target", "5")]),
            root("r5", &["v9"]),
            action("v9", "vjoy", &[("button", "9")]),
        ],
        MODES,
    );
    let mut f = context_factory();
    f.register("pulse", build_pulse);
    let (w, _clock, t, r) = on_input_thread_with(&p, &f);
    lock(&w).process_event(button(1, true));
    assert_eq!(vjoy_buttons(&r), [(7, true), (9, true)]);
    lock(&w).stop();
    assert_eq!(
        vjoy_buttons(&r),
        [(7, false)],
        "the release reaches vJoy; its Logical Device send is dropped"
    );
    assert_eq!(lock(&w).run_scope().pending(), 0);
    assert!(t.stop(LONG).unwrap());
}

/// Sets a fire-at-Stop timer that, when it runs, writes vJoy 1 button 3 and sets the next one:
/// a chain of timers set while Stop fires them, with no end.
struct Rearm;

fn rearm(ctx: &mut ActionContext<'_>) {
    let _ = ctx.timer("rearm", Duration::from_secs(1), AtStop::Fire, |ctx| {
        ctx.outputs.write_vjoy(1, VJoyWrite::Button(3, true));
        rearm(ctx);
    });
}

impl Action for Rearm {
    fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        rearm(ctx);
        true
    }
}

fn build_rearm(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Rearm)))
}

/// A timer set while Stop fires its timers is fired (or cancelled) by Stop too, round by round,
/// and a chain with no end is cut after [`STOP_FIRE_ROUNDS`] rounds: Stop ends and no timer
/// outlives the Run. Fails on 463e249a6: Stop fired one round, so the timer the fired one set
/// was still pending after Stop.
#[test]
fn stop_fires_the_timers_set_at_stop_in_bounded_rounds() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[root("r1", &["a"]), action("a", "rearm", &[])],
        MODES,
    );
    let mut f = context_factory();
    f.register("rearm", build_rearm);
    let (w, clock, t, r) = on_input_thread_with(&p, &f);
    lock(&w).process_event(button(1, true));
    assert_eq!(lock(&w).run_scope().pending(), 1);
    lock(&w).stop();
    assert_eq!(
        vjoy_buttons(&r).len(),
        STOP_FIRE_ROUNDS,
        "one write a round"
    );
    assert_eq!(lock(&w).run_scope().pending(), 0);
    clock.step(Duration::from_secs(2));
    assert!(t.wait_idle(LONG));
    assert!(vjoy_buttons(&r).is_empty(), "no timer ran after Stop");
    assert!(t.stop(LONG).unwrap());
}

#[test]
fn a_cancelled_run_timer_never_runs() {
    let scope = RunScope::new();
    let clock = VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100));
    let t: InputThread<u32> = InputThread::new(Arc::new(clock.clone()));
    t.start().unwrap();
    scope.set_host(Arc::new(t.clone()));
    scope.begin();
    let timer = scope.timer("x", Duration::from_millis(10), AtStop::Cancel, |_| {
        panic!("cancelled timer ran")
    });
    assert!(timer.is_alive());
    timer.cancel();
    assert!(!timer.is_alive());
    assert_eq!(clock.step(Duration::from_millis(20)).fired, 0);
    assert!(scope.take_due().is_empty());
    assert!(t.stop(LONG).unwrap());
}
