// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): containers that handed the value they were given on to their lists (16 S314,
//! S296). A Chain handed its step the same value, as a Condition did its branch, so a value
//! changer there changed what the actions after the Chain got: they follow the end of each step.
//! A Smart Toggle, a Tempo and a Double Tap acting on both taps did it only now and then: refused
//! with the reason. A Tempo and every Double Tap handed one value to both their lists at times
//! (`17603e9ab^:action_plugins/tempo/__init__.py`, `double_tap/__init__.py`): refused too. A Hat
//! Buttons, and a Double Tap acting on one or the other, handed the actions after them a value of
//! their own: nothing to carry there. The check reads the old side through `carry` as the
//! converter does, so these cases come from the old Python code. Made-up ids and names only.

use std::time::Duration;

use super::conditions::{held, sensitivity, to, vjoy_axis};
use super::*;
use crate::converter::{convert_profile_text, same_meaning, ConvertError};
use crate::flow::{self, OUT};

/// A Chain with these steps (`chain-0` is step 1), no timeout.
fn chain(id: &str, steps: &[&[&str]]) -> String {
    let lists: String = steps
        .iter()
        .enumerate()
        .map(|(k, ids)| list(&format!("chain-{k}"), ids))
        .collect();
    action(
        id,
        "chain",
        &format!(
            "{lists}{}{}",
            prop("float", "timeout", "0.0"),
            prop("activation-mode", "activation-mode", "disallowed")
        ),
    )
}

fn smart_toggle(id: &str, ids: &[&str]) -> String {
    action(
        id,
        "smart-toggle",
        &format!("{}{}", list("actions", ids), prop("float", "delay", "0.5")),
    )
}

/// A Double Tap acting `on` "exclusive" or "combined".
fn double_tap(id: &str, single: &[&str], double: &[&str], on: &str) -> String {
    action(
        id,
        "double-tap",
        &format!(
            "{}{}{}{}",
            list("single-actions", single),
            list("double-actions", double),
            prop("float", "threshold", "0.3"),
            prop("string", "activate-on", on)
        ),
    )
}

/// A Tempo acting `on` "press" or "release".
fn tempo_on(id: &str, short: &[&str], long: &[&str], on: &str) -> String {
    action(
        id,
        "tempo",
        &format!(
            "{}{}{}{}",
            list("short-actions", short),
            list("long-actions", long),
            prop("float", "threshold", "0.5"),
            prop("string", "activate-on", on)
        ),
    )
}

/// A Hat Buttons of four directions with these North actions.
fn hat_buttons(id: &str, north: &[&str]) -> String {
    action(
        id,
        "hat-buttons",
        &format!(
            "{}{}",
            prop("int", "button-count", "4"),
            list("North", north)
        ),
    )
}

/// One binding of `kind` 1 whose Root runs `list`, with these actions.
fn one_binding(kind: &str, list: &[&str], actions: &[String]) -> String {
    let mut all = vec![root("r1", "", list)];
    all.extend_from_slice(actions);
    profile(16, &[input(kind, "1", "Default", &["r1"])], &all)
}

fn refusal(old: &str) -> String {
    let failed = convert_profile_text(old, &mut counter()).expect_err("can't be shown the same");
    assert!(matches!(failed, ConvertError::CheckFailed(_)), "{failed}");
    failed.to_string()
}

/// 16 S314 (PF8-CHAIN-VALUE): `[Chain(step: Response Curve), Map]`: the old Chain handed its step
/// the value it was given, so the Map got the curved value. The Map follows the curve's out
/// point, and an empty second step straight from the Chain's point "2"; one Map box.
#[test]
fn a_curve_in_a_chain_step_has_the_map_after_it_follow_the_step() {
    let old = one_binding(
        "axis",
        &["c1", "m1"],
        &[
            chain("c1", &[&["rc"], &[]]),
            curve("rc"),
            vjoy_axis("m1", 1),
        ],
    );
    let (done, new) = converted(&old);
    assert_eq!(to(&new, "r1", OUT), ["c1"], "the Map is not on the start");
    assert_eq!(to(&new, "c1", "1"), ["rc"]);
    assert_eq!(to(&new, "rc", OUT), ["m1"], "the Map gets the curved value");
    assert_eq!(
        to(&new, "c1", "2"),
        ["m1"],
        "the empty step: Chain 2 -> Map"
    );
    assert_eq!(boxes_of_kind(&new, "map-to-vjoy").len(), 1, "one Map");
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S314: `[Chain(step: [Condition(true: Sensitivity)]), Map]`: the Chain handed the value to
/// the Condition, which handed it to its branch: the Map follows the end of both branches.
#[test]
fn a_condition_in_a_chain_step_has_the_map_after_each_branch() {
    let old = one_binding(
        "axis",
        &["c1", "m1"],
        &[
            chain("c1", &[&["k1"]]),
            held("k1", 2, &["precision"], &[], "both"),
            sensitivity("precision", 40, 50),
            vjoy_axis("m1", 1),
        ],
    );
    let (done, new) = converted(&old);
    assert_eq!(to(&new, "r1", OUT), ["c1"], "the Map is not on the start");
    assert_eq!(to(&new, "c1", "1"), ["k1"]);
    assert_eq!(to(&new, "k1", "true"), ["precision"]);
    assert_eq!(to(&new, "precision", OUT), ["m1"]);
    assert_eq!(to(&new, "k1", "false"), ["m1"]);
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S292: the check reads a Chain by the old rule, so the old walk (the Map straight from the
/// start, getting the value unchanged) fails it.
#[test]
fn the_check_fails_a_chain_with_the_map_on_the_start() {
    let old = one_binding(
        "axis",
        &["c1", "m1"],
        &[chain("c1", &[&["rc"]]), curve("rc"), vjoy_axis("m1", 1)],
    );
    let (_, mut wrong) = converted(&old);
    let ids: Vec<String> = outs(&wrong, "rc", OUT).into_iter().map(|c| c.id).collect();
    assert!(!ids.is_empty(), "the curve leads to the Map");
    let rc = wrong
        .library
        .iter_mut()
        .find(|a| a.attribute("id") == Some("rc"))
        .expect("the curve box");
    for id in &ids {
        assert!(flow::remove_connection(rc, id));
    }
    wrong.inputs[0].bindings[0].connections.push(BoxConnection {
        id: "x1".to_owned(),
        from: "r1".to_owned(),
        point: OUT.to_owned(),
        to: "m1".to_owned(),
        order: 2,
    });
    let why = same_meaning(&old, &profile_xml::write(&wrong)).expect_err("the old walk differs");
    assert!(why.contains("doesn't reach the same"), "{why}");
}

/// 16 S296: a Chain carrying a change, with an action after it that keeps a memory, is refused
/// with the reason (each step would get its own Tempo).
#[test]
fn a_chain_with_a_memory_after_it_is_refused() {
    let old = one_binding(
        "axis",
        &["c1", "t1"],
        &[
            chain("c1", &[&["rc"], &[]]),
            curve("rc"),
            tempo("t1", &["m1"], &[]),
            vjoy_axis("m1", 1),
        ],
    );
    let why = refusal(&old);
    assert!(why.contains("inside a Chain"), "{why}");
    assert!(why.contains("keeps a memory"), "{why}");
}

/// 16 S296: a Smart Toggle handed the value it was given on only on the press that started it:
/// a changer there, with a Map after the Smart Toggle, is refused; so is one reached through a
/// Condition, which handed the value on to the Smart Toggle. The check refuses the old side too.
#[test]
fn a_changer_in_a_smart_toggle_with_actions_after_it_is_refused() {
    let old = one_binding(
        "button",
        &["s1", "b1"],
        &[smart_toggle("s1", &["rc"]), curve("rc"), vjoy("b1", 1)],
    );
    let why = refusal(&old);
    assert!(why.contains("inside a Smart Toggle"), "{why}");
    let other = one_binding("button", &["b1"], &[vjoy("b1", 1)]);
    let (done, _) = converted(&other);
    let checked = same_meaning(&old, &done.text).expect_err("the check can't show it either");
    assert!(checked.contains("inside a Smart Toggle"), "{checked}");

    let old = one_binding(
        "axis",
        &["k1", "m1"],
        &[
            held("k1", 2, &["s1"], &[], "both"),
            smart_toggle("s1", &["precision"]),
            sensitivity("precision", 40, 50),
            vjoy_axis("m1", 1),
        ],
    );
    let why = refusal(&old);
    assert!(why.contains("inside a Smart Toggle"), "{why}");
}

/// 16 S296: a Tempo, and a Double Tap acting on both taps, handed the value on to both lists
/// when an event out of order reset them: a Response Curve there, with a Map after the
/// container or in its second list, is refused.
#[test]
fn a_curve_in_a_tempo_or_a_combined_double_tap_is_refused() {
    let after = one_binding(
        "button",
        &["t1", "b1"],
        &[tempo("t1", &["rc"], &[]), curve("rc"), vjoy("b1", 1)],
    );
    assert!(refusal(&after).contains("inside a Tempo"));
    let second = one_binding(
        "button",
        &["t1"],
        &[tempo("t1", &["rc"], &["b1"]), curve("rc"), vjoy("b1", 1)],
    );
    assert!(refusal(&second).contains("its long list"));
    let double = one_binding(
        "button",
        &["d1", "b1"],
        &[
            double_tap("d1", &["rc"], &[], "combined"),
            curve("rc"),
            vjoy("b1", 1),
        ],
    );
    assert!(refusal(&double).contains("inside a Double Tap"));
}

/// The converter's refusal of `old`, after checking that the check refuses the old side too.
fn refused_by_both(old: &str) -> String {
    let why = refusal(old);
    let other = one_binding("button", &["b1"], &[vjoy("b1", 1)]);
    let (done, _) = converted(&other);
    let checked = same_meaning(old, &done.text).expect_err("the check can't show it either");
    assert_eq!(checked, why, "the check gives the same reason");
    why
}

/// 16 S296 (should-fix 1): a Tempo acting on press ran, on the release after a long press, its
/// long list and then its short list with one value (`("long", "release"): [long_release,
/// short_release]`), so a Response Curve in the long list changed what the short list's Map
/// got: refused. Acting on release, the long list never ran before the short one with one
/// value, so the same lists convert.
#[test]
fn a_change_in_a_tempos_long_list_reaches_its_short_list_only_acting_on_press() {
    let lists = |on: &str| {
        one_binding(
            "button",
            &["t1"],
            &[
                tempo_on("t1", &["b2"], &["rc"], on),
                curve("rc"),
                vjoy("b2", 2),
            ],
        )
    };
    let why = refused_by_both(&lists("press"));
    assert!(
        why.contains("in a Tempo's long list changed the value its short list got"),
        "{why}"
    );
    assert!(
        why.contains("on the release after every long press"),
        "{why}"
    );
    let old = lists("release");
    let (done, new) = converted(&old);
    assert_eq!(to(&new, "t1", "long"), ["rc"]);
    assert_eq!(to(&new, "t1", "short"), ["b2"]);
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S296 (nit 1): a Tempo acting on press ran its short list with the press value it kept and,
/// on a long press, its long list with that same value (`short_press`, then `long_press`): the
/// reason says it happened on every long press, not only on a reset.
#[test]
fn a_change_in_a_tempos_short_list_acting_on_press_says_every_long_press() {
    let old = one_binding(
        "button",
        &["t1"],
        &[
            tempo_on("t1", &["rc"], &["b2"], "press"),
            curve("rc"),
            vjoy("b2", 2),
        ],
    );
    let why = refused_by_both(&old);
    assert!(
        why.contains("in a Tempo's short list changed the value its long list got"),
        "{why}"
    );
    assert!(why.contains("on every long press"), "{why}");
    assert!(!why.contains("only then"), "{why}");
}

/// 16 S296 (should-fix 2): every Double Tap's reset (`_reset_fsm`) ran the single-tap list and
/// then the double-tap list with one value: acting on one tap or the other, that is the
/// sequence's copy, on a press while a tap is still held, for example. A Response Curve in the
/// single-tap list changed what the double-tap list's Map got: refused. Acting on both taps it
/// happened on every second tap and its release (`[single_press, double_press]`,
/// `[single_release, double_release]`), and the reason says so.
#[test]
fn a_change_in_a_double_taps_single_list_that_reached_its_double_list_is_refused() {
    let lists = |on: &str| {
        one_binding(
            "button",
            &["d1", "b1"],
            &[
                double_tap("d1", &["rc"], &["b2"], on),
                curve("rc"),
                vjoy("b2", 2),
                vjoy("b1", 1),
            ],
        )
    };
    let why = refused_by_both(&lists("exclusive"));
    assert!(
        why.contains("in a Double Tap's single-tap list changed the value its double-tap list got"),
        "{why}"
    );
    assert!(why.contains("an event out of order"), "{why}");
    let old = one_binding(
        "button",
        &["d1"],
        &[
            double_tap("d1", &["rc"], &["b2"], "combined"),
            curve("rc"),
            vjoy("b2", 2),
        ],
    );
    let why = refused_by_both(&old);
    assert!(why.contains("on every second tap and its release"), "{why}");
    assert!(!why.contains("only then"), "{why}");
}

/// 16 S296 (should-fix 3): an action that holds itself in two lists made the old walk of
/// `carry::changes` call itself twice per level, down to depth 32 (about 2^33 calls). Answers
/// are remembered now, so the converter gives the LOOP message and the check its own, within
/// the time limit; on the old code this hangs, and the limit's expiry is the proof.
#[test]
fn a_chain_holding_itself_in_two_steps_gives_the_loop_message_in_time() {
    const LIMIT: Duration = Duration::from_secs(10);
    let old = one_binding(
        "axis",
        &["c1", "m1"],
        &[chain("c1", &[&["c1"], &["c1"]]), vjoy_axis("m1", 1)],
    );
    let other = one_binding("axis", &["m1"], &[vjoy_axis("m1", 1)]);
    let new = converted(&other).0.text;
    let (tx, rx) = std::sync::mpsc::channel();
    crate::threads::start(
        "convert-loop-test",
        move || {
            let failed = convert_profile_text(&old, &mut counter())
                .map(|_| ())
                .map_err(|e| e.to_string());
            let checked = same_meaning(&old, &new);
            let _ = tx.send((failed, checked));
        },
        None,
    )
    .expect("the test thread starts");
    let (failed, checked) = rx
        .recv_timeout(LIMIT)
        .expect("answered within the time limit (the old walk hangs)");
    let failed = failed.expect_err("a loop can't be converted");
    assert!(failed.contains("holds itself"), "{failed}");
    let checked = checked.expect_err("a loop can't be checked");
    assert!(checked.contains("holds itself"), "{checked}");
}

/// 16 S314 pins: where the old container handed on a value of its own, or a change it couldn't
/// make, the Map after it stays on the start with the value unchanged, and the check agrees.
/// - Hat Buttons: each direction got a new button value (`Value(is_pressed, ...)`).
/// - A Double Tap acting on one tap or the other handed the actions after it copies alone; its
///   double-tap list ran after its single-tap list, never before it with one value.
/// - A Tempo and a Double Tap ran on button values alone, which an Axis Sensitivity left as
///   they were.
#[test]
fn a_change_that_never_reached_the_actions_after_leaves_them_on_the_start() {
    let cases = [
        one_binding(
            "hat",
            &["h1", "b1"],
            &[hat_buttons("h1", &["rc"]), curve("rc"), vjoy("b1", 1)],
        ),
        one_binding(
            "button",
            &["d1", "b1"],
            &[
                double_tap("d1", &["rc"], &[], "exclusive"),
                curve("rc"),
                vjoy("b1", 1),
            ],
        ),
        one_binding(
            "button",
            &["d1", "b1"],
            &[
                double_tap("d1", &["b2"], &["rc"], "exclusive"),
                vjoy("b2", 2),
                curve("rc"),
                vjoy("b1", 1),
            ],
        ),
        one_binding(
            "button",
            &["d1", "b1"],
            &[
                double_tap("d1", &["as"], &["b2"], "combined"),
                sensitivity("as", 40, 50),
                vjoy("b2", 2),
                vjoy("b1", 1),
            ],
        ),
        one_binding(
            "button",
            &["t1", "b1"],
            &[
                tempo("t1", &["as"], &["b2"]),
                sensitivity("as", 40, 50),
                vjoy("b2", 2),
                vjoy("b1", 1),
            ],
        ),
    ];
    for old in cases {
        let (done, new) = converted(&old);
        let on_start = to(&new, "r1", OUT);
        assert_eq!(on_start.len(), 2, "{on_start:?}");
        assert_eq!(on_start[1], "b1", "the Map stays on the start");
        same_meaning(&old, &done.text).expect("same meaning");
    }
}
