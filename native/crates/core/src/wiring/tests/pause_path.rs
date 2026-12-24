// SPDX-License-Identifier: GPL-3.0-only

//! While the profile is paused (16 S39, S40; 06 S36): only the way to a box that keeps running
//! runs, and the release that ends a Hold loop still arrives.

use super::{action, button, echo, factory, profile, recorder, root, seen, MODES, SEEN};
use crate::error::Result;
use crate::event::{Event, InputValue, Value};
use crate::profile_xml::Element;
use crate::wiring::{Action, ActionContext, BuildContext, Request, Wiring};

/// 16 S40, 06 S36: while paused a press runs only the boxes on the way to a Pause and Resume
/// box (here a kind the registry marks as running while paused) and that box; a box on another
/// path of the same binding doesn't run. Fails on the old code: the binding's whole sequence ran.
#[test]
fn while_paused_only_the_path_to_a_box_that_keeps_running_runs() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["v", "c"]),
            recorder("v", "vjoy", "both"),
            echo("c", "cond", &["p"]),
            action(
                "p",
                "pause-resume",
                &[("label", "resume"), ("activation-mode", "both")],
            ),
        ],
        MODES,
    );
    let mut w = super::wiring(&p, "Default");
    w.apply(Request::Pause);
    w.process_event(button(1, true));
    assert_eq!(seen(), ["cond true", "resume true Native"]);
    w.apply(Request::Resume);
    w.process_event(button(1, true));
    assert_eq!(
        seen(),
        ["vjoy true Native", "cond true", "resume true Native"]
    );
}

/// Records each arrival; a press asks for its control's release to arrive while paused (as a
/// Wait box's Hold loop does).
struct HoldLoop;

impl Action for HoldLoop {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        let InputValue::Button(pressed) = value.current else {
            return false;
        };
        SEEN.with(|s| s.borrow_mut().push(format!("hold {pressed}")));
        if pressed {
            ctx.keep_release_while_paused();
        }
        true
    }
}

fn build_hold(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(HoldLoop)))
}

/// 16 S39, 06 S36: while paused the release of the control that started a Hold loop still
/// reaches the box that asked, once; a new press, and the other boxes of the binding, don't run.
/// Fails on the old code: a release while paused reached nothing.
#[test]
fn the_release_that_ends_a_hold_loop_arrives_while_paused() {
    let p = profile(
        &[("button", "Default", "1", "r1", "")],
        &[
            root("r1", &["h", "v"]),
            action("h", "hold", &[]),
            recorder("v", "vjoy", "both"),
        ],
        MODES,
    );
    let mut f = factory();
    f.register("hold", build_hold);
    let mut w = Wiring::build(&p, &f).unwrap();
    w.start("Default");
    w.process_event(button(1, true));
    assert_eq!(seen(), ["hold true", "vjoy true Native"]);
    w.apply(Request::Pause);
    w.process_event(button(1, false));
    assert_eq!(seen(), ["hold false"]);
    // Spent: a new press is dropped, and so is the next release.
    w.process_event(button(1, true));
    w.process_event(button(1, false));
    assert!(seen().is_empty());
}
