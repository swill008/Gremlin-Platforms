// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): containers that handed the value they were given on to their lists (16 S314,
//! S296). A Chain handed its step the same value, as a Condition did its branch, so a value
//! changer there changed what the actions after the Chain got: they follow the end of each step.
//! A Smart Toggle, a Tempo and a Double Tap acting on both taps did it only now and then: refused
//! with the reason. A Hat Buttons, and a Double Tap acting on one or the other, handed on a value
//! of their own: nothing to carry. Made-up ids and names only.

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

/// 16 S314 pins: where the old container handed on a value of its own, or a change it couldn't
/// make, the Map after it stays on the start with the value unchanged, and the check agrees.
/// - Hat Buttons: each direction got a new button value (`Value(is_pressed, ...)`).
/// - A Double Tap acting on one tap or the other handed on copies alone.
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
                double_tap("d1", &["rc"], &["b2"], "exclusive"),
                curve("rc"),
                vjoy("b2", 2),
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
