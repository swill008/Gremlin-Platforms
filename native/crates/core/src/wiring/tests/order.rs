// SPDX-License-Identifier: GPL-3.0-only

//! The order of a point's connections (16 S19), a failing box (16 S22) and what travels with an
//! emit through a timer (contract 3.6).

use std::time::Duration;

use super::context::{number, vjoy_buttons};
use super::run_timers::{on_input_thread_with, LONG};
use super::{
    action, button, connects, echo, factory, linked, profile, recorder, root, seen, MODES,
};
use crate::error::Result;
use crate::event::{Event, InputValue, ModeType, Value};
use crate::output::VJoyWrite;
use crate::profile_xml::Element;
use crate::run_scope::AtStop;
use crate::sync::lock;
use crate::wiring::{Action, ActionContext, ActionProperty, BoxIndex, BuildContext, Wiring};

/// 16 S19: the connections leaving one point run lowest number first, each to its end (the
/// boxes after it included) before the next. Fails on the old code: no connections.
#[test]
fn a_points_connections_run_in_order_each_to_its_end() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["x", "z"]),
            echo("x", "x", &["y1", "y2"]),
            echo("y1", "y1", &["deep"]),
            recorder("deep", "deep", "press"),
            recorder("y2", "y2", "press"),
            recorder("z", "z", "press"),
        ],
        MODES,
    );
    let mut w = super::wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(
        seen(),
        [
            "x true",
            "y1 true",
            "deep true Native",
            "y2 true Native",
            "z true Native"
        ]
    );
}

struct Boom;

impl Action for Boom {
    fn process(&mut self, _: &Event, _: &mut Value, _: &mut ActionContext<'_>) -> bool {
        panic!("boom");
    }
}

fn build_boom(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Boom)))
}

/// 16 S22, 06 S35, 05 S81: a box that fails stops only its own connection; the next connection
/// of the same point runs, and so does a box after a box beside it. Fails on the old code: one
/// catch for the whole binding, so the actions after the failing one never ran.
#[test]
fn a_failing_box_does_not_stop_the_next_connection() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["x"]),
            echo("x", "x", &["b", "after"]),
            linked(action("b", "boom", &[]), &connects("b", "out", &["never"])),
            recorder("after", "after", "both"),
            recorder("never", "never", "both"),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("boom", build_boom);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["x true", "after true Native"]);
}

/// Emits along `out` with OneEnd added (as a press-only Condition does).
struct OneEnd;

impl Action for OneEnd {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.with_property(ActionProperty::OneEnd, |ctx| ctx.emit("out", event, value))
    }
}

/// On a press, emits a press along `out` 10 ms later from a Run timer (as Tempo's long press).
struct Later;

impl Action for Later {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current != InputValue::Button(true) {
            return false;
        }
        let from = ctx.current_box();
        ctx.timer(
            "later",
            Duration::from_millis(10),
            AtStop::Cancel,
            move |ctx| {
                let pressed = Value::new(InputValue::Button(true), ModeType::Native);
                ctx.emit_from(from, "out", &super::button(1, true), &pressed);
            },
        );
        true
    }
}

/// Writes vJoy 1 button `n`: on when OneEnd reached it (a timer runs on the input thread, so
/// the probe writes an output the test reads, not the thread's own record).
struct OneEndProbe(u32);

impl Action for OneEndProbe {
    fn process(&mut self, _: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let one_end = ctx.has_property(ActionProperty::OneEnd);
        ctx.outputs
            .write_vjoy(1, VJoyWrite::Button(self.0, one_end))
    }
}

/// Contract 3.6 (16 S10): what a box sets around its emit reaches a box two boxes on, and
/// survives a timer a box after it set (`emit_from`). Fails on the old code: the properties
/// lived inside one list, and nothing was emitted.
#[test]
fn a_property_reaches_two_boxes_on_and_survives_a_timer() {
    fn one_end(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(OneEnd)))
    }
    fn later(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Later)))
    }
    fn probe(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(OneEndProbe(number(e, "button")))))
    }
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["o"]),
            linked(action("o", "one-end", &[]), &connects("o", "out", &["e"])),
            echo("e", "e", &["now", "l"]),
            action("now", "probe", &[("button", "1")]),
            linked(action("l", "later", &[]), &connects("l", "out", &["then"])),
            action("then", "probe", &[("button", "2")]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("one-end", one_end);
    f.register("later", later);
    f.register("probe", probe);
    let (w, clock, t, r) = on_input_thread_with(&p, &f);
    lock(&w).process_event(button(1, true));
    assert_eq!(seen(), ["e true"]);
    assert_eq!(vjoy_buttons(&r), [(1, true)]);
    clock.step(Duration::from_millis(20));
    assert!(t.wait_idle(LONG));
    assert_eq!(vjoy_buttons(&r), [(2, true)]);
    lock(&w).stop();
    assert!(t.stop(LONG).unwrap());
}

/// Axis Delta's pulse (`actions/axis_delta.rs`): a press along `out` now, the release 10 ms
/// later from a Run timer that keeps the properties, with `emit_from`, which Stop fires at once.
struct Pulse;

pub(super) fn build_pulse(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Pulse)))
}

impl Action for Pulse {
    fn process(&mut self, event: &Event, _: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let press = Value::new(InputValue::Button(true), ModeType::Native);
        ctx.emit("out", event, &press);
        let from = ctx.current_box();
        let event = event.clone();
        let _ = ctx.timer_keeping_properties(
            "pulse release",
            Duration::from_millis(10),
            AtStop::Fire,
            move |ctx| {
                let release = Value::new(InputValue::Button(false), ModeType::Native);
                ctx.emit_from(from, "out", &event, &release);
            },
        );
        true
    }
}

/// Writes vJoy 1 button 1 on a press and button 2 on a release: on when DisableAutoRelease
/// reached it.
struct NoAutoReleaseProbe;

impl Action for NoAutoReleaseProbe {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let button = if value.current == InputValue::Button(true) {
            1
        } else {
            2
        };
        let kept = ctx.has_property(ActionProperty::DisableAutoRelease);
        ctx.outputs.write_vjoy(1, VJoyWrite::Button(button, kept))
    }
}

/// Contract 3.6 (C-14): `emit_from` restores the properties passed down when a keeping timer
/// was set: the release an Axis Delta sends from its timer keeps the DisableAutoRelease a Smart
/// Toggle before it set, as its press does. The stand-in `Pulse` uses the keeping timer, so
/// this tests `emit_from` only; the real Axis Delta's timer is covered in
/// `actions/axis_delta.rs` (`the_release_keeps_the_disable_auto_release_its_press_had`).
#[test]
fn an_axis_deltas_release_keeps_the_properties_its_press_had() {
    fn probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(NoAutoReleaseProbe)))
    }
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["t"]),
            // Smart Toggle's stand-in: it emits with DisableAutoRelease added.
            linked(action("t", "holder", &[]), &connects("t", "out", &["d"])),
            linked(action("d", "pulse", &[]), &connects("d", "out", &["probe"])),
            action("probe", "probe", &[]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("holder", super::build::build_holder);
    f.register("pulse", build_pulse);
    f.register("probe", probe);
    let (w, clock, t, r) = on_input_thread_with(&p, &f);
    lock(&w).process_event(button(1, true));
    assert_eq!(vjoy_buttons(&r), [(1, true)]);
    clock.step(Duration::from_millis(20));
    assert!(t.wait_idle(LONG));
    assert_eq!(vjoy_buttons(&r), [(2, true)]);
    lock(&w).stop();
    assert!(t.stop(LONG).unwrap());
}

/// Contract 3.6 (WAVE1 Round 4/6): a plain Run timer keeps no property passed down when it was
/// set but OneEnd, so what its `emit_from` sends (Double Tap's timeout, Tempo's long press)
/// carries none: the press a box behind a Smart Toggle sends from its plain timer has no
/// DisableAutoRelease. Fails on the old code: a plain timer's `emit_from` sent every property
/// passed down when it was set.
#[test]
fn a_plain_timers_send_keeps_no_property_passed_down_when_it_was_set() {
    fn later(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(Later)))
    }
    fn probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(NoAutoReleaseProbe)))
    }
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["t"]),
            // Smart Toggle's stand-in: it emits with DisableAutoRelease added.
            linked(action("t", "holder", &[]), &connects("t", "out", &["l"])),
            linked(action("l", "later", &[]), &connects("l", "out", &["probe"])),
            action("probe", "probe", &[]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("holder", super::build::build_holder);
    f.register("later", later);
    f.register("probe", probe);
    let (w, clock, t, r) = on_input_thread_with(&p, &f);
    lock(&w).process_event(button(1, true));
    assert!(vjoy_buttons(&r).is_empty());
    clock.step(Duration::from_millis(20));
    assert!(t.wait_idle(LONG));
    assert_eq!(vjoy_buttons(&r), [(1, false)]);
    lock(&w).stop();
    assert!(t.stop(LONG).unwrap());
}

/// On a press, sets a Run timer whose own code sends on from `out` 10 ms later with
/// DisableAutoRelease added around its `emit_from`: a press from a plain timer, or (`keeping`)
/// a release from [`ActionContext::timer_keeping_properties`].
struct AddsInTimer {
    keeping: bool,
}

/// The timer's code of [`AddsInTimer`]: `value` along `out` of `from`, with DisableAutoRelease.
fn send_with_no_auto_release(
    ctx: &mut ActionContext<'_>,
    from: BoxIndex,
    event: &Event,
    value: &Value,
) {
    ctx.with_property(ActionProperty::DisableAutoRelease, |ctx| {
        ctx.emit_from(from, "out", event, value)
    });
}

impl Action for AddsInTimer {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current != InputValue::Button(true) {
            return false;
        }
        let from = ctx.current_box();
        let event = event.clone();
        let delay = Duration::from_millis(10);
        let _ = if self.keeping {
            let release = Value::new(InputValue::Button(false), ModeType::Native);
            ctx.timer_keeping_properties("adds", delay, AtStop::Cancel, move |ctx| {
                send_with_no_auto_release(ctx, from, &event, &release);
            })
        } else {
            let press = Value::new(InputValue::Button(true), ModeType::Native);
            ctx.timer("adds", delay, AtStop::Cancel, move |ctx| {
                send_with_no_auto_release(ctx, from, &event, &press);
            })
        };
        true
    }
}

/// Contract 3.6 (C-14): what a timer's own code adds around its `emit_from` travels with what
/// it sends, from a plain timer and from one that keeps the properties passed down. Fails on
/// today's code: `emit_from` sent only the properties saved when the timer was set, so the
/// DisableAutoRelease added in the timer was lost in both (89d73cbb5's code kept it).
#[test]
fn what_a_timers_own_code_adds_travels_with_its_send() {
    fn plain(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(AddsInTimer { keeping: false })))
    }
    fn keeping(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(AddsInTimer { keeping: true })))
    }
    fn probe(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
        Ok(Some(Box::new(NoAutoReleaseProbe)))
    }
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["a", "k"]),
            linked(action("a", "adds", &[]), &connects("a", "out", &["probe"])),
            linked(
                action("k", "adds-keeping", &[]),
                &connects("k", "out", &["probe"]),
            ),
            action("probe", "probe", &[]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("adds", plain);
    f.register("adds-keeping", keeping);
    f.register("probe", probe);
    let (w, clock, t, r) = on_input_thread_with(&p, &f);
    lock(&w).process_event(button(1, true));
    assert!(vjoy_buttons(&r).is_empty());
    clock.step(Duration::from_millis(20));
    assert!(t.wait_idle(LONG));
    let mut sent = vjoy_buttons(&r);
    sent.sort_unstable();
    assert_eq!(sent, [(1, true), (2, true)]);
    lock(&w).stop();
    assert!(t.stop(LONG).unwrap());
}
