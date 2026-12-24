// SPDX-License-Identifier: GPL-3.0-only

//! One box, one memory (16 S10, S11, S12; 06 S198), each wiring's own observers (06 S201) and
//! the reset of what hangs from a point (05 S145).

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use super::{
    action, axis, button, connects, echo, factory, linked, profile, recorder, root, seen, wiring,
    MODES, SEEN,
};
use crate::error::Result;
use crate::event::{Event, Value};
use crate::profile_xml::{read, Element};
use crate::sync::lock;
use crate::wiring::{
    observers, Action, ActionContext, BindingId, BuildContext, EventSeen, LogicalDevice,
    ObserverSet, Observers, RunObserver, Wiring,
};

/// 16 S12: a press that reaches one box by two connections (a fork that joins again) runs it
/// twice, in the order of 16 S19. Fails on the old code: each place had its own copy, and no
/// box passed anything on.
#[test]
fn a_box_reached_by_two_connections_runs_twice_in_connection_order() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["x", "y"]),
            echo("x", "x", &["j"]),
            echo("y", "y", &["j"]),
            recorder("j", "j", "both"),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    assert_eq!(
        seen(),
        ["x true", "j true Native", "y true", "j true Native"]
    );
}

/// 16 S10, S11, 06 S198: two controls feeding one box share its one memory. Fails on the old
/// code: a run object for every place the box was used.
#[test]
fn two_controls_feeding_one_box_share_its_memory() {
    let p = profile(
        &[
            ("button", "Default", "1", "r1", ""),
            ("button", "Default", "2", "r2", ""),
        ],
        &[
            root("r1", &["c"]),
            root("r2", &["c"]),
            action("c", "counter", &[]),
        ],
        MODES,
    );
    let mut w = wiring(&p, "Default");
    w.process_event(button(1, true));
    w.process_event(button(2, true));
    w.process_event(button(1, true));
    assert_eq!(seen(), ["count 1", "count 2", "count 3"]);
}

/// Counts what it hears of the device `device`.
struct Heard {
    device: String,
    events: AtomicUsize,
    ran: Mutex<Vec<BindingId>>,
}

impl RunObserver for Heard {
    fn event(&self, seen: &EventSeen) {
        if seen.device == self.device {
            self.events.fetch_add(1, Ordering::Relaxed);
        }
    }

    fn binding_ran(&self, binding: &BindingId) {
        if binding.device == self.device {
            lock(&self.ran).push(binding.clone());
        }
    }
}

/// 06 S201: a wiring built with its own observers reports to them and never to the Run's
/// registry. Fails on the old code: one program-wide registry.
#[test]
fn a_wiring_with_its_own_observers_reports_nothing_to_the_runs() {
    // A stick no other test uses: the Run's observer below is on the program-wide list, which
    // every other test's Run reports to.
    const OWN: &str = "9d9d9d9d-9d9d-4d9d-8d9d-9d9d9d9d9d9d";
    let p = read(&format!(
        "<profile version=\"17\"><inputs><input><device-id>{OWN}</device-id>\
         <input-type>button</input-type><mode>Default</mode><input-id>1</input-id>\
         <binding id=\"s\"><behavior>button</behavior><connect id=\"c\" to=\"a\"/></binding>\
         </input></inputs><library>{}</library><modes><mode>Default</mode></modes></profile>",
        recorder("a", "own", "both")
    ))
    .unwrap();
    let heard = |device: &str| {
        Arc::new(Heard {
            device: device.to_owned(),
            events: AtomicUsize::new(0),
            ran: Mutex::default(),
        })
    };
    let run = heard(OWN);
    let run_id = observers().add(Arc::clone(&run) as Arc<dyn RunObserver>);
    let own = Arc::new(Observers::new());
    let mine = heard(OWN);
    own.add(Arc::clone(&mine) as Arc<dyn RunObserver>);
    let mut w = Wiring::build_with_observers(
        &p,
        &factory(),
        LogicalDevice::default(),
        ObserverSet::Own(Arc::clone(&own)),
    )
    .unwrap();
    w.start("Default");
    let mut press = button(1, true);
    press.device_guid = OWN.to_owned();
    w.process_event(press);
    w.stop();
    observers().remove(run_id);
    assert_eq!(seen(), ["own true Native"]);
    assert_eq!(mine.events.load(Ordering::Relaxed), 1);
    assert_eq!(lock(&mine.ran).len(), 1);
    assert!(std::ptr::eq(w.observers(), &*own));
    assert_eq!(run.events.load(Ordering::Relaxed), 0);
    assert!(lock(&run.ran).is_empty());
}

/// Passes what reaches it on along `out`; says "reset <label>" each time it is reset.
struct ResetProbe(String);

impl Action for ResetProbe {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.emit("out", event, value);
        true
    }

    fn reset(&mut self) {
        SEEN.with(|s| s.borrow_mut().push(format!("reset {}", self.0)));
    }
}

/// A Condition on an axis whose point changed (05 S145): resets what hangs from its point `a`,
/// then passes the value on along `b`.
struct PointSwitch;

impl Action for PointSwitch {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.reset_point("a");
        ctx.emit("b", event, value);
        true
    }
}

/// 05 S145 (C-1): `reset_point` resets each box the point's connections reach and the boxes
/// after them, each once, in connection order; a left-out box is skipped with what lies only
/// past it, and the boxes of another point are not reset. Fails on today's code: the context had
/// no `reset_point`, so a Condition could not reset what its old point left running.
#[test]
fn reset_point_resets_each_box_after_the_point_once() {
    let p = profile(
        &[("axis", "Default", "1", "r1", "")],
        &[
            root("r1", &["sw"]),
            linked(
                action("sw", "switch", &[]),
                &(connects("sw", "a", &["p1", "p2"]) + &connects("sw", "b", &["q"])),
            ),
            linked(action("p1", "probe", &[]), &connects("p1", "out", &["p3"])),
            linked(action("p2", "probe", &[]), &connects("p2", "out", &["p3"])),
            linked(action("p3", "probe", &[]), &connects("p3", "out", &["n"])),
            linked(
                action("n", "unfinished", &[]),
                &connects("n", "out", &["p4"]),
            ),
            action("p4", "probe", &[]),
            action("q", "probe", &[]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("probe", probe);
    f.register("switch", switch);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w.process_event(axis(1, 0.5));
    assert_eq!(seen(), ["reset p1", "reset p3", "reset p2"]);
}

/// A [`ResetProbe`] for every box but the switch.
fn probe(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    let id = e.attribute("id").unwrap_or_default().to_owned();
    Ok(Some(Box::new(ResetProbe(id))))
}

fn switch(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(PointSwitch)))
}

/// 05 S145 (E3-5): a Condition inside a Wait loop (`sw`, then `x` on its point `a`, the Wait
/// box `w` and back to `sw`) resets what its point left running, but not the loop it sits in:
/// `x` and `w` lead back to it and are not reset, so the Wait loop goes on; `y`, and `z`, which
/// leads back only through an unknown box, are reset once. The Condition runs while `w` is
/// not running, as in a round of its loop (its timer sends, the box itself is at rest). Fails
/// on 6fe5cab42: the walk followed `x` back to `w` and reset both, and a Wait box's reset ends
/// its loop.
#[test]
fn reset_point_leaves_the_loop_its_condition_sits_in() {
    let p = profile(
        &[("axis", "Default", "1", "r1", "")],
        &[
            root("r1", &["sw"]),
            linked(action("w", "wait", &[]), &connects("w", "out", &["sw"])),
            linked(
                action("sw", "switch", &[]),
                &(connects("sw", "a", &["x", "y", "z"]) + &connects("sw", "b", &["q"])),
            ),
            linked(action("x", "probe", &[]), &connects("x", "out", &["w"])),
            action("y", "probe", &[]),
            linked(action("z", "probe", &[]), &connects("z", "out", &["u"])),
            linked(
                action("u", "from-the-future", &[]),
                &connects("u", "out", &["w"]),
            ),
            action("q", "probe", &[]),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("wait", probe);
    f.register("probe", probe);
    f.register("switch", switch);
    let mut w = Wiring::build(&p, &f).unwrap();
    assert!(w.left_out().is_empty(), "{:?}", w.left_out());
    w.start("Default");
    w.process_event(axis(1, 0.5));
    assert_eq!(seen(), ["reset y", "reset z"]);
}
