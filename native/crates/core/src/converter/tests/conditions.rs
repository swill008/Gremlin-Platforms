// SPDX-License-Identifier: GPL-3.0-only

//! ONE-TIME (OT-8): a value changer inside a Condition, with actions after the Condition (16
//! S314, S296). The Axis Sensitivity window's Normal / Precision layout converts: the actions
//! after the Condition follow the end of each branch, and the check agrees. A case that can't be
//! shown the same is refused with the reason. Made-up ids and names only.

use super::*;
use crate::converter::{convert_profile_text, same_meaning, ConvertError};
use crate::flow::OUT;

/// A Condition testing the stick's button `button` held, with its true and false lists.
pub(super) fn held(
    id: &str,
    button: u32,
    on_true: &[&str],
    on_false: &[&str],
    activation: &str,
) -> String {
    let test = format!(
        "<condition>{}<comparator>{}{}</comparator><input>{}{}{}</input></condition>",
        prop("string", "condition-type", "joystick"),
        prop("string", "comparator-type", "pressed"),
        prop("bool", "is-pressed", "True"),
        prop("uuid", "device-guid", STICK),
        prop("input_type", "input-type", "button"),
        prop("int", "input-id", &button.to_string()),
    );
    action(
        id,
        "condition",
        &format!(
            "{}{test}{}{}{}",
            prop("string", "logical-operator", "all"),
            prop("activation-mode", "activation-mode", activation),
            list("true-actions", on_true),
            list("false-actions", on_false)
        ),
    )
}

/// An Axis Sensitivity around the centre with this curvature and output range.
pub(super) fn sensitivity(id: &str, curvature: i32, output: i32) -> String {
    action(
        id,
        "axis-sensitivity",
        &format!(
            "{}{}{}{}{}",
            prop("string", "shape", "center"),
            prop("string", "gentle-end", "start"),
            prop("int", "curvature", &curvature.to_string()),
            prop("int", "output-range", &output.to_string()),
            prop("activation-mode", "activation-mode", "both")
        ),
    )
}

/// A Map to vJoy for axis `axis` of vJoy 1.
pub(super) fn vjoy_axis(id: &str, axis: u32) -> String {
    action(
        id,
        "map-to-vjoy",
        &format!(
            "{}{}{}{}{}{}",
            prop("int", "vjoy-device-id", "1"),
            prop("int", "vjoy-input-id", &axis.to_string()),
            prop("input_type", "vjoy-input-type", "axis"),
            prop("axis_mode", "axis-mode", "absolute"),
            prop("float", "axis-scaling", "1.0"),
            prop("activation-mode", "activation-mode", "both")
        ),
    )
}

/// The ids of the boxes connected from `from`'s point `point`, in order.
pub(super) fn to(profile: &Profile, from: &str, point: &str) -> Vec<String> {
    outs(profile, from, point)
        .into_iter()
        .map(|c| c.to)
        .collect()
}

/// (a) 16 S314: one axis, a Condition (button 2 held) with Precision on true and Normal on
/// false, a Map to vJoy after the Condition: true -> Precision -> Map, false -> Normal -> Map,
/// one Map box with two connections in (05 S80a), and the check agrees.
#[test]
fn normal_and_precision_in_a_condition_convert_with_the_map_after_each() {
    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "Pitch", &["k1", "m1"]),
            held("k1", 2, &["precision"], &["normal"], "both"),
            sensitivity("precision", 40, 50),
            sensitivity("normal", 10, 100),
            vjoy_axis("m1", 1),
        ],
    );
    let (done, new) = converted(&old);
    assert_eq!(to(&new, "r1", OUT), ["k1"]);
    assert_eq!(to(&new, "k1", "true"), ["precision"]);
    assert_eq!(to(&new, "precision", OUT), ["m1"]);
    assert_eq!(to(&new, "k1", "false"), ["normal"]);
    assert_eq!(to(&new, "normal", OUT), ["m1"]);
    assert_eq!(boxes_of_kind(&new, "map-to-vjoy").len(), 1, "one Map");
    assert_eq!(FlowGraph::of(&new).ins("m1").len(), 2, "two connections in");
    assert!(done.kept.is_empty(), "nothing kept by hand (16 S297)");
    same_meaning(&old, &done.text).expect("same meaning");
}

/// (b) 16 S314: the same layout on two axes, each with its own Condition, Precision, Normal and
/// Map: each axis converts to its own branches.
#[test]
fn normal_and_precision_on_two_axes_convert_each_on_its_own() {
    let old = profile(
        16,
        &[
            input("axis", "1", "Default", &["r1"]),
            input("axis", "2", "Default", &["r2"]),
        ],
        &[
            root("r1", "", &["k1", "m1"]),
            root("r2", "", &["k2", "m2"]),
            held("k1", 2, &["p1"], &["n1"], "both"),
            held("k2", 2, &["p2"], &["n2"], "both"),
            sensitivity("p1", 40, 50),
            sensitivity("n1", 10, 100),
            sensitivity("p2", 30, 60),
            sensitivity("n2", 0, 100),
            vjoy_axis("m1", 1),
            vjoy_axis("m2", 2),
        ],
    );
    let (done, new) = converted(&old);
    for (k, p, n, m) in [("k1", "p1", "n1", "m1"), ("k2", "p2", "n2", "m2")] {
        assert_eq!(to(&new, k, "true"), [p]);
        assert_eq!(to(&new, p, OUT), [m]);
        assert_eq!(to(&new, k, "false"), [n]);
        assert_eq!(to(&new, n, OUT), [m]);
    }
    same_meaning(&old, &done.text).expect("same meaning");
}

/// (c) 16 S314: a branch with no changer has the actions after the Condition connected from the
/// Condition's own point: an empty false list straight to the Map, and a false list holding a
/// button map to it, then to the Map, in the old order.
#[test]
fn a_branch_with_no_changer_connects_the_actions_after_from_the_condition() {
    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["k1", "m1"]),
            held("k1", 2, &["precision"], &[], "both"),
            sensitivity("precision", 40, 50),
            vjoy_axis("m1", 1),
        ],
    );
    let (done, new) = converted(&old);
    assert_eq!(to(&new, "k1", "true"), ["precision"]);
    assert_eq!(to(&new, "precision", OUT), ["m1"]);
    assert_eq!(to(&new, "k1", "false"), ["m1"], "Condition false -> Map");
    same_meaning(&old, &done.text).expect("same meaning");

    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["k1", "m1"]),
            held("k1", 2, &["precision"], &["b1"], "both"),
            sensitivity("precision", 40, 50),
            vjoy("b1", 1),
            vjoy_axis("m1", 1),
        ],
    );
    let (done, new) = converted(&old);
    assert_eq!(to(&new, "k1", "false"), ["b1", "m1"]);
    let orders: Vec<u32> = outs(&new, "k1", "false").iter().map(|c| c.order).collect();
    assert_eq!(orders, [1, 2], "the old order");
    same_meaning(&old, &done.text).expect("same meaning");
}

/// 16 S314: the same rule proves a Condition inside a Condition the same: the Map follows the
/// end of every branch of both.
#[test]
fn a_condition_inside_a_condition_converts_by_the_same_rule() {
    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["k0", "m1"]),
            held("k0", 3, &["k1"], &[], "both"),
            held("k1", 2, &["precision"], &["normal"], "both"),
            sensitivity("precision", 40, 50),
            sensitivity("normal", 10, 100),
            vjoy_axis("m1", 1),
        ],
    );
    let (done, new) = converted(&old);
    assert_eq!(to(&new, "k0", "true"), ["k1"]);
    assert_eq!(to(&new, "k0", "false"), ["m1"]);
    assert_eq!(to(&new, "k1", "true"), ["precision"]);
    assert_eq!(to(&new, "k1", "false"), ["normal"]);
    assert_eq!(to(&new, "precision", OUT), ["m1"]);
    assert_eq!(to(&new, "normal", OUT), ["m1"]);
    same_meaning(&old, &done.text).expect("same meaning");
}

/// (d) 16 S314, S296: a nested case the rule can't show the same is still refused with the
/// reason: in a Chain's step, a Tempo after the Condition keeps a memory, and each branch would
/// get its own Tempo.
#[test]
fn a_nested_condition_with_a_memory_after_it_is_still_refused() {
    let chain = action(
        "c1",
        "chain",
        &format!(
            "{}{}",
            list("chain-0", &["k1", "t1"]),
            prop("float", "timeout", "0.0")
        ),
    );
    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["c1"]),
            chain,
            held("k1", 2, &["precision"], &["normal"], "both"),
            sensitivity("precision", 40, 50),
            sensitivity("normal", 10, 100),
            tempo("t1", &["m1"], &[]),
            vjoy_axis("m1", 1),
        ],
    );
    let failed = convert_profile_text(&old, &mut counter()).expect_err("can't be shown the same");
    assert!(matches!(failed, ConvertError::CheckFailed(_)));
    let why = failed.to_string();
    assert!(why.contains("inside a Condition"), "{why}");
    assert!(why.contains("keeps a memory"), "{why}");
}

/// 16 S314, S296: a Condition acting on press only passed no release to its lists, but the
/// actions after it got every value: refused with the reason.
#[test]
fn a_press_only_condition_with_a_changer_is_still_refused() {
    let old = profile(
        16,
        &[input("axis", "1", "Default", &["r1"])],
        &[
            root("r1", "", &["k1", "m1"]),
            held("k1", 2, &["precision"], &["normal"], "press"),
            sensitivity("precision", 40, 50),
            sensitivity("normal", 10, 100),
            vjoy_axis("m1", 1),
        ],
    );
    let failed = convert_profile_text(&old, &mut counter()).expect_err("can't be shown the same");
    let why = failed.to_string();
    assert!(why.contains("inside a Condition"), "{why}");
    assert!(why.contains("both press and release"), "{why}");
}
