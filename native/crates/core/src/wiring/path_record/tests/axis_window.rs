// SPDX-License-Identifier: GPL-3.0-only

//! A path observer's axis rate window and the one Run timer for its end (06 S203).

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use super::{action, axis, factory, profile, Watch, OWN};
use crate::clock::{Clock, VirtualClock};
use crate::event::normalize_guid;
use crate::modules::TraceTap;
use crate::profile_xml::Profile;
use crate::run_scope::{AtStop, HostTimer, TimerHost};
use crate::sync::lock;
use crate::trace::{self, Row, Tracer};
use crate::wiring::observe::{ObserverId, Observers};
use crate::wiring::path_record::records_built;
use crate::wiring::{LogicalDevice, ObserverSet, RunObserver, Wiring};

/// What a host timer calls when it is due.
type Due = Box<dyn FnOnce() + Send>;

/// Run timers the test fires by hand, on a virtual clock: as with a host timer that runs late,
/// an input event can be handled before a timer that is due already.
struct HandTimers {
    clock: VirtualClock,
    /// (due at, what it calls), in the order they were set.
    set: Mutex<Vec<(Duration, Due)>>,
}

struct HandTimer;

impl HostTimer for HandTimer {
    // A cancelled Run timer is gone from its scope: when it is fired it does nothing.
    fn cancel(&self) {}
}

impl TimerHost for HandTimers {
    fn schedule(&self, _: &str, delay: Duration, due: Due) -> Box<dyn HostTimer> {
        lock(&self.set).push((self.clock.monotonic() + delay, due));
        Box::new(HandTimer)
    }

    fn clock(&self) -> Arc<dyn Clock> {
        Arc::new(self.clock.clone())
    }
}

impl HandTimers {
    /// Fires each timer due by now, in the order they were set.
    fn fire_due(&self) {
        let now = self.clock.monotonic();
        let due: Vec<(Duration, Due)> = {
            let mut set = lock(&self.set);
            let (due, later) = std::mem::take(&mut *set)
                .into_iter()
                .partition(|(at, _)| *at <= now);
            *set = later;
            due
        };
        for (_, f) in due {
            f();
        }
    }
}

/// A wiring of `p` that reports only to `own`, started in Default, with its Run timers fired
/// by hand.
fn on_hand_timers(p: &Profile, own: &Arc<Observers>) -> (Arc<Mutex<Wiring>>, Arc<HandTimers>) {
    let host = Arc::new(HandTimers {
        clock: VirtualClock::new(SystemTime::UNIX_EPOCH, Duration::from_secs(100)),
        set: Mutex::default(),
    });
    let mut w = Wiring::build_with_observers(
        p,
        &factory(),
        LogicalDevice::default(),
        ObserverSet::Own(Arc::clone(own)),
    )
    .unwrap();
    w.start("Default");
    let scope = w.run_scope().clone();
    let w = Arc::new(Mutex::new(w));
    scope.set_host(Arc::clone(&host) as Arc<dyn TimerHost>);
    let weak = Arc::downgrade(&w);
    scope.set_runner(Arc::new(move || {
        if let Some(w) = weak.upgrade() {
            lock(&w).run_due_timers();
        }
    }));
    (w, host)
}

/// The axis window timers the Run has set that have neither run nor been cancelled.
fn window_timers(w: &Mutex<Wiring>) -> usize {
    lock(w)
        .run_scope()
        .rules_pending()
        .iter()
        .filter(|(name, _)| name == "axis window")
        .count()
}

/// `n` moves of axis 1, 5 ms apart, on from `value`, with at most one window timer set after
/// each; the last value.
fn move_axis(w: &Mutex<Wiring>, host: &HandTimers, mut value: f64, n: u32) -> f64 {
    for _ in 0..n {
        host.clock.step(Duration::from_millis(5));
        value += 0.001;
        lock(w).process_event(axis(OWN, 1, value));
        let set = window_timers(w);
        assert!(set <= 1, "{set} axis window timers at {value}");
    }
    value
}

/// A watched axis: its wiring, its Run timers fired by hand, the path observer, and the list
/// the observer is in with its id, to take it away (the editor closed).
struct Watched {
    w: Arc<Mutex<Wiring>>,
    host: Arc<HandTimers>,
    watch: Arc<Watch>,
    own: Arc<Observers>,
    id: ObserverId,
}

/// Axis 1 of `OWN` into a Map to Xbox, watched by a path observer at 10 a second (a window of
/// 0.1 s, as the Binding Flow Editor's live layer is), with the Run timers fired by hand.
fn watched_axis() -> Watched {
    let p = profile(
        OWN,
        &[("axis", "Default", 1, &[("s1", &[("c1", "x1")])])],
        &[action(
            "x1",
            "map-to-xbox",
            &[("xbox-device-id", "1"), ("xbox-target", "left-x")],
            &[],
        )],
    );
    let own = Arc::new(Observers::new());
    let watch = Arc::new(Watch {
        device: normalize_guid(OWN),
        wants: true,
        rate: Some(10.0),
        ..Watch::default()
    });
    let id = own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (w, host) = on_hand_timers(&p, &own);
    Watched {
        w,
        host,
        watch,
        own,
        id,
    }
}

/// 06 S203 (E3-3): a path observer's axis rate window keeps one Run timer for its end however
/// many moves come inside it, also when a move after the window's end is handled before that
/// window's due timer; the last value is sent once, when the window ends. Fails on 6fe5cab42:
/// the old window's timer stayed set when that move started a new window, the new window's
/// first pending move set a second one, and the old one, firing early for the new window, set
/// itself again, so a moving axis kept one more timer for each such race.
#[test]
fn an_axis_rate_window_keeps_one_timer_for_its_end() {
    let Watched { w, host, watch, .. } = watched_axis();
    // Its first move gets a record, the 19 after it in the window are pending.
    lock(&w).process_event(axis(OWN, 1, 0.0));
    let value = move_axis(&w, &host, 0.0, 19);
    assert_eq!(window_timers(&w), 1);
    assert_eq!(watch.records().len(), 1);
    // The window's end: a move is handled before its due timer, then the new window's moves.
    let value = move_axis(&w, &host, value, 1);
    assert_eq!(watch.records().len(), 2);
    let value = move_axis(&w, &host, value, 1);
    host.fire_due();
    let last = move_axis(&w, &host, value, 18);
    assert_eq!(window_timers(&w), 1);
    assert_eq!(watch.records().len(), 2);
    // The new window ends with no newer move: its last value, once.
    host.clock.step(Duration::from_millis(5));
    host.fire_due();
    let records = watch.records();
    assert_eq!(records.len(), 3, "{records:?}");
    let newest = &records[2];
    assert_eq!(newest.control, "axis 1");
    assert!((newest.raw - last).abs() < 1e-9, "{} != {last}", newest.raw);
    assert_eq!(window_timers(&w), 0);
    host.clock.step(Duration::from_millis(500));
    host.fire_due();
    assert_eq!(watch.records().len(), 3);
}

/// 06 S203 (E3-3): a window's end timer taken due in one round with an earlier timer that
/// moves the axis twice (as a Logical Device send does: a move that starts a new window, then
/// one pending in it) leaves that new window to its own timer: no record comes before its end,
/// and one timer stays set. Fails on 6fe5cab42: the old window's timer set itself again beside
/// the new window's (two timers); a flush that took any timer as the window's own sent the
/// pending move at once.
#[test]
fn an_old_windows_timer_in_the_same_round_leaves_the_new_window_to_its_own() {
    let Watched { w, host, watch, .. } = watched_axis();
    let scope = lock(&w).run_scope().clone();
    // The due timers run when the test says, all in one round.
    scope.set_runner(Arc::new(|| {}));
    // Set first, so it runs first in the round: two moves at the first window's end.
    let _ = scope.timer(
        "test-moves",
        Duration::from_millis(100),
        AtStop::Cancel,
        |ctx| {
            ctx.dispatch.process_event(ctx.outputs, axis(OWN, 1, 0.5));
            ctx.dispatch.process_event(ctx.outputs, axis(OWN, 1, 0.6));
        },
    );
    lock(&w).process_event(axis(OWN, 1, 0.0));
    let _ = move_axis(&w, &host, 0.0, 1);
    host.clock.step(Duration::from_millis(95));
    host.fire_due();
    lock(&w).run_due_timers();
    assert_eq!(window_timers(&w), 1);
    let records = watch.records();
    assert_eq!(records.len(), 2, "{records:?}");
    // The new window's end: the pending move, once.
    host.clock.step(Duration::from_millis(100));
    host.fire_due();
    lock(&w).run_due_timers();
    let records = watch.records();
    assert_eq!(records.len(), 3, "{records:?}");
    assert!((records[2].raw - 0.6).abs() < 1e-9, "{}", records[2].raw);
    assert_eq!(window_timers(&w), 0);
}

/// 06 S203, 16 S110, S112: while a path observer with an axis rate is added (the Binding Flow
/// Editor open), each move inside a rate window builds its record, and the one sent when the
/// window ends is the newest move's own run: the Map to Xbox box's value out and the run's
/// times. Fails on 57bf3de75: a move inside the window built no record, and the window's end
/// sent `binding.explain`'s record, which runs nothing (no value out, no times).
#[test]
fn inside_an_axis_window_each_move_builds_its_record_and_the_newest_is_sent() {
    let Watched { w, host, watch, .. } = watched_axis();
    lock(&w).process_event(axis(OWN, 1, 0.0));
    let before = records_built();
    let last = move_axis(&w, &host, 0.0, 19);
    assert_eq!(
        records_built(),
        before + 19,
        "a move inside the window built no record"
    );
    assert_eq!(watch.records().len(), 1);
    host.clock.step(Duration::from_millis(10));
    host.fire_due();
    let records = watch.records();
    assert_eq!(records.len(), 2, "{records:?}");
    let newest = &records[1];
    assert!((newest.raw - last).abs() < 1e-9, "{} != {last}", newest.raw);
    let step = &newest.steps[0];
    assert_eq!(step.box_id, "x1");
    let out = step.value_out.expect("the box's value out");
    assert!((out - last).abs() < 1e-9, "{out} != {last}");
    assert!(
        newest.steps_us.iter().any(|(name, _)| name == "total"),
        "no run time: {:?}",
        newest.steps_us
    );
    assert_eq!(window_timers(&w), 0);
}

/// 06 S202, S203: with the path observer taken away (the Binding Flow Editor closed) an axis
/// moving fast builds no record; with only the Trace tab's Path row selected for it, one per
/// Path row window (01 S148), never one for each move. A guard: it passes on 57bf3de75 too.
#[test]
fn with_the_editor_closed_no_record_is_built_beyond_the_rate() {
    let Watched {
        w,
        host,
        watch,
        own,
        id,
    } = watched_axis();
    own.remove(id);
    let before = records_built();
    let value = move_axis(&w, &host, 0.0, 20);
    assert_eq!(
        records_built(),
        before,
        "a record was built with no observer"
    );
    // The Path row, at its own rate of 10 a second, with axis 1 selected.
    let tracer = Tracer::new(Arc::new(host.clock.clone()), None);
    let device = trace::parse_uuid(OWN).unwrap();
    tracer.set_tick(device, trace::Kind::Axis, 1, true);
    tracer.set_enabled(true);
    tracer.set_row(Row::Path, true);
    let tap = TraceTap::default();
    tap.set_tracer(tracer);
    lock(&w).set_trace_tap(tap);
    let before = records_built();
    let _ = move_axis(&w, &host, value, 19);
    assert_eq!(
        records_built(),
        before + 1,
        "the Path row built beyond its rate"
    );
    host.clock.step(Duration::from_millis(500));
    host.fire_due();
    assert_eq!(records_built(), before + 1);
    assert!(watch.records().is_empty());
    assert_eq!(window_timers(&w), 0);
}
