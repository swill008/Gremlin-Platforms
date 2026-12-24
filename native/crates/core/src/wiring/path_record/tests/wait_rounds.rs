// SPDX-License-Identifier: GPL-3.0-only

//! The rounds of two Wait loops, one reached inside the other's rounds (16 S108, 06 S196).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use super::{
    action, button, factory, own_on_input_thread_with, profile, vjoy_button, Watch, LONG, OWN,
    ROUNDS, ROUND_MS,
};
use crate::error::Result;
use crate::event::{Event, InputValue, Value};
use crate::flow::OUT;
use crate::profile_xml::Element;
use crate::run_scope::AtStop;
use crate::sync::lock;
use crate::wiring::context::BoxIndex;
use crate::wiring::observe::Observers;
use crate::wiring::{Action, ActionContext, BuildContext, PathRecord, RunObserver};

/// A Wait box with a loop through it that tells what reaches it by its own state, as the real
/// box does: a press while its loop is not running starts one, `ROUNDS` sends on from `out`,
/// 10 ms apart, from its Run timer; what reaches it while the loop runs starts nothing.
struct OwnLoop(Arc<AtomicBool>);

fn arm_own(
    ctx: &ActionContext<'_>,
    from: BoxIndex,
    event: Event,
    value: Value,
    running: Arc<AtomicBool>,
    left: u32,
) {
    let _ = ctx.timer(
        "test-own-loop",
        Duration::from_millis(ROUND_MS),
        AtStop::Cancel,
        move |ctx| {
            ctx.emit_from(from, OUT, &event, &value);
            if left > 1 {
                arm_own(ctx, from, event, value, running, left - 1);
            } else {
                running.store(false, Ordering::SeqCst);
            }
        },
    );
}

impl Action for OwnLoop {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if value.current == InputValue::Button(true) && !self.0.swap(true, Ordering::SeqCst) {
            let (from, running) = (ctx.current_box(), Arc::clone(&self.0));
            arm_own(ctx, from, event.clone(), *value, running, ROUNDS);
        }
        true
    }

    fn waits_for_end(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

fn own_loop(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(OwnLoop(Arc::default()))))
}

/// The rounds of Wait box `id`: each record of a round that starts with that box.
fn rounds_of_box(records: &[PathRecord], id: &str) -> Vec<u32> {
    records
        .iter()
        .filter(|r| r.steps.first().is_some_and(|s| s.box_id == id))
        .filter_map(|r| r.round)
        .collect()
}

/// 16 S108, 06 S196 (E3-4): each Wait box counts its own rounds. Button 1 starts the loop of
/// `w1`, and each of its rounds also reaches `w2`, a Wait box with a loop of its own. A second
/// press numbers both loops from 1 again: `w2`'s count starts again on its own fresh arrival,
/// though that arrival is a round of `w1`'s loop. Fails on 6fe5cab42: an arrival that was any
/// Wait box's round counted as one that came round the loop, so `w2` was never fresh and its
/// rounds went on 4, 5, 6 after the second press.
#[test]
fn a_wait_loop_reached_inside_another_counts_its_own_rounds_again() {
    let p = profile(
        OWN,
        &[("button", "Default", 1, &[("s1", &[("c1", "w1")])])],
        &[
            action("w1", "wait", &[], &[("out", "c2", "back1")]),
            action(
                "back1",
                "condition",
                &[],
                &[("true", "c3", "w1"), ("true", "c4", "w2")],
            ),
            action("w2", "wait", &[], &[("out", "c5", "back2")]),
            action(
                "back2",
                "condition",
                &[],
                &[("true", "c6", "w2"), ("true", "c7", "out")],
            ),
            vjoy_button("out"),
        ],
    );
    let mut f = factory();
    f.register("wait", own_loop);
    let own = Arc::new(Observers::new());
    let watch = Watch::of(OWN, true);
    own.add(Arc::clone(&watch) as Arc<dyn RunObserver>);
    let (w, clock, t) = own_on_input_thread_with(&p, &own, &f);
    for _ in 0..2 {
        lock(&w).process_event(button(OWN, 1, true));
        // `w1`'s rounds, then `w2`'s last one round later.
        for _ in 0..=ROUNDS {
            clock.step(Duration::from_millis(ROUND_MS));
            assert!(t.wait_idle(LONG));
        }
        lock(&w).process_event(button(OWN, 1, false));
    }
    assert!(t.stop(LONG).unwrap());
    let records = watch.records();
    let counted = [1, 2, 3].repeat(2);
    assert_eq!(rounds_of_box(&records, "w1"), counted, "{records:?}");
    assert_eq!(rounds_of_box(&records, "w2"), counted, "{records:?}");
}
