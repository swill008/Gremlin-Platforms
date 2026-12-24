// SPDX-License-Identifier: GPL-3.0-only

//! The Wait box on the fake clock (16 S29-S39; 06 S20, S30, S36, S38, S94a; 05 S90-S92): each
//! test drives a real wiring on a started input thread, with the box's rounds on its Run timers.
//! Small stand-in boxes: `wait-test-out` writes vJoy 1's button `button` as the value says,
//! `wait-test-gate` lets its first `passes` presses through, `wait-test-send` sends Logical
//! Device button 1, and the shared `test-holder` passes everything on (the way back of a loop).

use std::time::Duration;

use gremlin_core::error::Result;
use gremlin_core::event::{Event, InputId, InputType, Value, UUID_LOGICAL_DEVICE};
use gremlin_core::flow::{FlowGraph, OUT};
use gremlin_core::output::{VJoyWrite, Write};
use gremlin_core::profile_model::{CreateCtx, CreateEnv};
use gremlin_core::profile_xml::{parse_element, Element, Profile};
use gremlin_core::sync::lock;
use gremlin_core::wiring::{
    property_text, Action, ActionContext, ActionFactory, BuildContext, Request,
};

use super::loop_waits;
use super::rule::{self, Repeat, Settings};
use crate::props::hat_pressed;
use crate::props::testkit::{holder, register_holder, Live};
use crate::testkit::{action, button, connects, profile, prop, root, STICK};

// ---- Stand-in boxes and profiles --------------------------------------------------------------

const OUT_KIND: &str = "wait-test-out";
const GATE_KIND: &str = "wait-test-gate";
const SEND_KIND: &str = "wait-test-send";

/// Writes vJoy 1's button as the value says.
struct Output(u32);

impl Action for Output {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.outputs
            .write_vjoy(1, VJoyWrite::Button(self.0, hat_pressed(value.current)))
    }
}

/// Lets its first presses through, and every release.
struct Gate(u32);

impl Action for Gate {
    fn process(&mut self, event: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        if hat_pressed(value.current) {
            if self.0 == 0 {
                return false;
            }
            self.0 -= 1;
        }
        ctx.emit(OUT, event, value)
    }
}

/// Sends Logical Device button 1 as the value says.
struct SendLogical;

impl Action for SendLogical {
    fn process(&mut self, _: &Event, value: &mut Value, ctx: &mut ActionContext<'_>) -> bool {
        ctx.send_logical(Event::new(
            InputType::JoystickButton,
            InputId::Index(1),
            UUID_LOGICAL_DEVICE,
            value.current,
        ))
    }
}

fn number(element: &Element, name: &str) -> u32 {
    property_text(element, name)
        .and_then(|t| t.parse().ok())
        .unwrap_or(0)
}

fn build_output(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Output(number(e, "button")))))
}

fn build_gate(e: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(Gate(number(e, "passes")))))
}

fn build_send(_: &Element, _: &BuildContext<'_>) -> Result<Option<Box<dyn Action>>> {
    Ok(Some(Box::new(SendLogical)))
}

fn register(factory: &mut ActionFactory) {
    super::register(factory);
    register_holder(factory);
    factory.register(OUT_KIND, build_output);
    factory.register(GATE_KIND, build_gate);
    factory.register(SEND_KIND, build_send);
}

/// A Wait box's settings and its connections from `out`.
fn wait_body(ms: &str, repeat: &str, count: &str) -> String {
    [
        prop("int", "wait-ms", ms),
        prop("string", "repeat-mode", repeat),
        prop("int", "repeat-count", count),
        prop("activation-mode", "activation-mode", "disallowed"),
    ]
    .concat()
}

fn wait(id: &str, ms: u32, repeat: &str, count: u32, to: &[&str]) -> String {
    let body = wait_body(&ms.to_string(), repeat, &count.to_string());
    action(id, "wait", &format!("{body}{}", connects(id, OUT, to)))
}

fn out(id: &str, button: u32) -> String {
    action(id, OUT_KIND, &prop("int", "button", &button.to_string()))
}

fn gate(id: &str, passes: u32, to: &[&str]) -> String {
    let body = prop("int", "passes", &passes.to_string());
    action(id, GATE_KIND, &format!("{body}{}", connects(id, OUT, to)))
}

/// Button 1 starts the Wait box `w`; `w` goes to vJoy button 5 and round a holder back to itself.
fn looped(ms: u32, repeat: &str, count: u32) -> Profile {
    profile(
        &[(STICK, "button", "1", "r")],
        &[
            root("r", &["w"]),
            wait("w", ms, repeat, count, &["o", "h"]),
            out("o", 5),
            holder("h", &["w"]),
        ],
    )
}

/// [`looped`], with buttons 1 and 2 both starting the one box (16 S10: one box, one memory).
fn fed_by_two(ms: u32, repeat: &str, count: u32) -> Profile {
    profile(
        &[(STICK, "button", "1", "r1"), (STICK, "button", "2", "r2")],
        &[
            root("r1", &["w"]),
            root("r2", &["w"]),
            wait("w", ms, repeat, count, &["o", "h"]),
            out("o", 5),
            holder("h", &["w"]),
        ],
    )
}

/// Button 1 starts `w`, which goes only to vJoy button 5: no loop passes through it.
fn plain(ms: u32) -> Profile {
    profile(
        &[(STICK, "button", "1", "r")],
        &[
            root("r", &["w"]),
            wait("w", ms, "hold", 2, &["o"]),
            out("o", 5),
        ],
    )
}

fn press(live: &Live, id: u32) {
    live.send(button(STICK, id, true));
}

fn release(live: &Live, id: u32) {
    live.send(button(STICK, id, false));
}

/// vJoy 1's button writes since the last call: (button, pressed).
fn sent(live: &Live) -> Vec<(u32, bool)> {
    live.rec
        .take()
        .into_iter()
        .filter_map(|w| match w {
            Write::VJoy(1, VJoyWrite::Button(b, p)) => Some((b, p)),
            _ => None,
        })
        .collect()
}

fn presses(writes: &[(u32, bool)], of: u32) -> usize {
    writes.iter().filter(|w| **w == (of, true)).count()
}

// ---- A plain delay ------------------------------------------------------------------------------

/// 16 S31: with no loop through it, the press and the release each go on after the wait time,
/// and Repeat does nothing. Fails today: there is no Wait run object.
#[test]
fn a_wait_box_with_no_loop_delays_the_press_and_the_release() {
    let live = Live::new(&plain(50), register);
    press(&live, 1);
    live.advance(40);
    assert_eq!(sent(&live), vec![], "nothing before the wait time");
    live.advance(20);
    assert_eq!(sent(&live), vec![(5, true)]);
    release(&live, 1);
    live.advance(40);
    assert_eq!(sent(&live), vec![]);
    live.advance(20);
    assert_eq!(sent(&live), vec![(5, false)]);
    live.advance(300);
    assert_eq!(sent(&live), vec![], "no loop, no rounds: Hold is greyed");
}

/// 06 S38: a press still in its delay at a mode change is let go by the release that follows.
/// Fails today: no Wait run object.
#[test]
fn a_plain_delay_still_lets_go_after_a_mode_change() {
    let live = Live::new(&plain(50), register);
    press(&live, 1);
    live.advance(20);
    lock(&live.wiring).apply(Request::SwitchMode("Other".to_owned()));
    release(&live, 1);
    live.advance(100);
    assert_eq!(sent(&live), vec![(5, true), (5, false)]);
}

// ---- Hold ---------------------------------------------------------------------------------------

/// 16 S32, S33: Hold goes round after round until the starting control is released; that
/// release ends the loop and lets go of what the rounds pressed. Fails today: no Wait.
#[test]
fn hold_goes_round_until_the_starting_control_is_released() {
    let live = Live::new(&looped(50, "hold", 2), register);
    press(&live, 1);
    live.advance(170);
    assert_eq!(
        sent(&live),
        vec![(5, true); 3],
        "rounds at 50, 100 and 150 ms"
    );
    release(&live, 1);
    live.advance(10);
    assert_eq!(sent(&live), vec![(5, false)]);
    live.advance(300);
    assert_eq!(sent(&live), vec![], "no round after the release");
}

/// 16 S33, S36; 06 S38: a mode change leaves the loop running, and the release (made in the new
/// mode) still reaches the box and ends it. Fails today: no Wait.
#[test]
fn a_hold_loop_goes_on_across_a_mode_change_and_its_release_still_ends_it() {
    let live = Live::new(&looped(50, "hold", 2), register);
    press(&live, 1);
    live.advance(60);
    lock(&live.wiring).apply(Request::SwitchMode("Other".to_owned()));
    live.advance(50);
    assert_eq!(sent(&live), vec![(5, true); 2]);
    release(&live, 1);
    live.advance(10);
    assert_eq!(sent(&live), vec![(5, false)]);
    live.advance(300);
    assert_eq!(sent(&live), vec![]);
}

/// 16 S33, S38 (question 13 a): the control whose press started the loop owns it; another
/// control's press and release reaching the box change nothing. Fails today: no Wait.
#[test]
fn a_press_while_hold_runs_is_ignored_and_only_the_starting_control_ends_it() {
    let live = Live::new(&fed_by_two(50, "hold", 2), register);
    press(&live, 1);
    live.advance(60);
    press(&live, 2);
    live.advance(10);
    release(&live, 2);
    live.advance(100);
    assert_eq!(sent(&live), vec![(5, true); 3]);
    release(&live, 1);
    live.advance(10);
    assert_eq!(sent(&live), vec![(5, false)]);
    live.advance(300);
    assert_eq!(sent(&live), vec![]);
}

// ---- Count and Toggle ---------------------------------------------------------------------------

/// 16 S34: Count runs the loop that many times in all, then stops and lets go. Fails today: no
/// Wait.
#[test]
fn count_plays_its_rounds_in_all_and_then_lets_go() {
    let live = Live::new(&looped(50, "count", 3), register);
    press(&live, 1);
    release(&live, 1);
    live.advance(400);
    assert_eq!(
        sent(&live),
        vec![(5, true), (5, true), (5, true), (5, false)]
    );
}

/// 16 S38: a press that reaches a running Count loop is queued: its rounds play once more after
/// the current ones (2 + 2 here). Fails today: no Wait.
#[test]
fn a_press_while_count_runs_is_queued() {
    let live = Live::new(&fed_by_two(50, "count", 2), register);
    press(&live, 1);
    release(&live, 1);
    live.advance(60);
    assert_eq!(sent(&live), vec![(5, true)]);
    press(&live, 2);
    release(&live, 2);
    live.advance(400);
    assert_eq!(
        sent(&live),
        vec![(5, true), (5, true), (5, true), (5, false)]
    );
}

/// 16 S35, S38: Toggle goes on until the control is pressed again; that press stops it and the
/// loop lets go. Fails today: no Wait.
#[test]
fn toggle_goes_on_until_the_control_is_pressed_again() {
    let live = Live::new(&looped(50, "toggle", 2), register);
    press(&live, 1);
    release(&live, 1);
    live.advance(120);
    press(&live, 1);
    live.advance(10);
    assert_eq!(sent(&live), vec![(5, true), (5, true), (5, false)]);
    release(&live, 1);
    live.advance(300);
    assert_eq!(
        sent(&live),
        vec![],
        "the second release has nothing left to let go"
    );
}

/// 16 S33, S38 (question 13 a): any press that reaches the box stops a Toggle loop, also one of
/// another control. Fails today: no Wait.
#[test]
fn any_press_that_reaches_the_box_stops_a_toggle_loop() {
    let live = Live::new(&fed_by_two(50, "toggle", 2), register);
    press(&live, 1);
    release(&live, 1);
    live.advance(120);
    press(&live, 2);
    live.advance(10);
    release(&live, 2);
    live.advance(300);
    assert_eq!(sent(&live), vec![(5, true), (5, true), (5, false)]);
}

// ---- How a loop ends ------------------------------------------------------------------------------

/// 16 S37: a round that doesn't get back to the box ends the loop, though the control is still
/// held; its release then lets go. Fails today: no Wait.
#[test]
fn a_round_that_does_not_come_back_ends_the_loop() {
    let p = profile(
        &[(STICK, "button", "1", "r")],
        &[
            root("r", &["w"]),
            wait("w", 50, "hold", 2, &["o", "g"]),
            out("o", 5),
            gate("g", 2, &["w"]),
        ],
    );
    let live = Live::new(&p, register);
    press(&live, 1);
    live.advance(400);
    assert_eq!(
        sent(&live),
        vec![(5, true); 3],
        "rounds 1 and 2 come back through the gate, round 3 doesn't"
    );
    release(&live, 1);
    live.advance(10);
    assert_eq!(sent(&live), vec![(5, false)]);
}

/// 16 S36; 06 S20, S30; 05 S91, S92: Stop ends every loop at once, no Wait timer fires after it,
/// and the next Run starts with no loop running. Fails today: no Wait.
#[test]
fn stop_ends_every_loop_and_the_next_run_starts_with_none() {
    let live = Live::new(&looped(50, "hold", 2), register);
    press(&live, 1);
    live.advance(60);
    assert_eq!(presses(&sent(&live), 5), 1);
    live.stop();
    assert_eq!(
        lock(&live.wiring).run_scope().pending(),
        0,
        "no Wait timer is left to fire"
    );
    live.advance(300);
    assert_eq!(presses(&sent(&live), 5), 0, "no round after Stop");
    lock(&live.wiring).start("Default");
    press(&live, 1);
    live.advance(60);
    assert_eq!(
        presses(&sent(&live), 5),
        1,
        "the press starts a new loop: none runs from before"
    );
}

/// 16 S39; 06 S36: while paused a running loop goes on, a new press that would start one is
/// dropped, and the release of the control that started a Hold loop still ends it. Fails today:
/// no Wait.
#[test]
fn while_paused_a_loop_goes_on_a_new_press_is_dropped_and_its_release_ends_it() {
    let p = profile(
        &[(STICK, "button", "1", "r1"), (STICK, "button", "2", "r2")],
        &[
            root("r1", &["w1"]),
            wait("w1", 50, "hold", 2, &["o1", "h1"]),
            out("o1", 5),
            holder("h1", &["w1"]),
            root("r2", &["w2"]),
            wait("w2", 50, "hold", 2, &["o2", "h2"]),
            out("o2", 6),
            holder("h2", &["w2"]),
        ],
    );
    let live = Live::new(&p, register);
    press(&live, 1);
    live.advance(60);
    lock(&live.wiring).set_active(false);
    press(&live, 2);
    live.advance(110);
    assert_eq!(
        sent(&live),
        vec![(5, true); 3],
        "w1's rounds go on while paused"
    );
    release(&live, 1);
    live.advance(10);
    assert_eq!(sent(&live), vec![(5, false)]);
    live.advance(300);
    assert_eq!(sent(&live), vec![], "w2 never started");
}

/// 06 S94, S94a: each round continues the chain of the event that started the loop, so a held
/// loop that sends to the Logical Device every round is never stopped as a loop between controls
/// after 8 sends. Fails today: no Wait.
#[test]
fn a_round_continues_the_logical_device_chain_so_a_held_loop_never_reaches_eight_hops() {
    let p = profile(
        &[
            (STICK, "button", "1", "r"),
            (UUID_LOGICAL_DEVICE, "button", "1", "rl"),
        ],
        &[
            root("r", &["w"]),
            wait("w", 20, "hold", 2, &["o", "s", "h"]),
            out("o", 5),
            action("s", SEND_KIND, ""),
            holder("h", &["w"]),
            root("rl", &["ol"]),
            out("ol", 7),
        ],
    );
    let live = Live::new(&p, register);
    press(&live, 1);
    live.advance(310);
    let writes = sent(&live);
    assert_eq!(presses(&writes, 5), 15, "a round every 20 ms");
    assert_eq!(
        presses(&writes, 7),
        15,
        "every round's Logical Device send got through"
    );
}

// ---- Settings, a new box, loops -------------------------------------------------------------------

/// 16 S29: a wait time under 10 ms is refused in the settings (the box is unfinished), and the
/// Run leaves such a box out. Fails today: no rule and no Wait.
#[test]
fn a_wait_time_under_10_ms_is_refused_and_the_box_is_left_out() {
    let element = |ms: &str, repeat: &str, count: &str| {
        parse_element(&action("w", "wait", &wait_body(ms, repeat, count))).unwrap()
    };
    assert_eq!(
        rule::finished(&element("9", "hold", "2")),
        vec!["Set a wait time of at least 10 ms."]
    );
    assert!(rule::finished(&element("10", "hold", "2")).is_empty());
    assert_eq!(
        rule::finished(&element("200", "single", "0")),
        vec![
            "Choose Hold, Count or Toggle for Repeat.",
            "Set at least 1 round."
        ]
    );
    let live = Live::new(&plain(9), register);
    press(&live, 1);
    live.advance(100);
    assert_eq!(sent(&live), vec![], "the Run leaves an unfinished box out");
}

/// The contract's details 3 (3.4a): a new Wait box waits 200 ms, repeats with Hold and has 2
/// rounds for Count, with the kind's name as its label. Fails today: no template.
#[test]
fn a_new_wait_box_waits_200_ms_and_holds() {
    let env = CreateEnv::default();
    let mut ids = || "n1".to_owned();
    let mut ctx = CreateCtx::new("Wait", InputType::JoystickButton, "Default", &env, &mut ids);
    let made = rule::template(&mut ctx).unwrap();
    assert_eq!(made.attribute("id"), Some("n1"));
    assert_eq!(made.attribute("type"), Some("wait"));
    assert_eq!(
        rule::read(&made),
        Ok(Settings {
            wait: Duration::from_millis(200),
            repeat: Repeat::Hold,
            count: 2,
        })
    );
    assert_eq!(
        property_text(&made, "action-label").as_deref(),
        Some("Wait")
    );
    assert_eq!(
        property_text(&made, "activation-mode").as_deref(),
        Some("disallowed")
    );
}

/// 16 S31, S79: a Wait box is on a loop only when what it sends comes back to it, also through
/// a loop entered before it, and two Wait boxes on one loop both are; otherwise it is a plain
/// delay. The one rule is `FlowGraph::loop_returns` (WAIT had a walk of its own, which agreed
/// with it). Fails on 463e249a6 only to build: there was no `loop_waits`.
#[test]
fn a_wait_box_is_on_a_loop_only_when_a_connection_leaving_it_is_a_loop_return() {
    let graph =
        |library: &[String]| FlowGraph::of(&profile(&[(STICK, "button", "1", "r")], library));
    let waits = |graph: &FlowGraph| {
        let mut found: Vec<String> = loop_waits(graph).into_iter().collect();
        found.sort();
        found
    };
    let back = graph(&[
        root("r", &["w"]),
        wait("w", 50, "hold", 2, &["o", "h"]),
        out("o", 5),
        holder("h", &["w"]),
    ]);
    assert_eq!(waits(&back), ["w"]);
    let entered_before = graph(&[
        root("r", &["a"]),
        holder("a", &["w"]),
        wait("w", 50, "hold", 2, &["b"]),
        holder("b", &["a"]),
    ]);
    assert_eq!(waits(&entered_before), ["w"]);
    let two_waits = graph(&[
        root("r", &["a"]),
        holder("a", &["w1"]),
        wait("w1", 50, "hold", 2, &["w2"]),
        wait("w2", 50, "hold", 2, &["a"]),
    ]);
    assert_eq!(waits(&two_waits), ["w1", "w2"]);
    let no_way_back = graph(&[
        root("r", &["w"]),
        wait("w", 50, "hold", 2, &["o"]),
        out("o", 5),
    ]);
    assert!(waits(&no_way_back).is_empty());
}
