// SPDX-License-Identifier: GPL-3.0-only

//! The rows' small paths and the gates (16 S70-S75, S116-S122; 05 S16, S17, S45, S142) and the
//! leaves and Sensitivity pieces read through connections, over one version 17 profile written
//! here. Each test fails on the code before the Binding Flow Editor: rows read lists inside
//! actions, and there were no small paths, gates or connections.

use serde_json::Value;

use super::*;
use crate::flow::StartRef;
use crate::health::Facts as _;
use crate::profile_xml::read;
use crate::usages::tests::{fake_from, Fake};

const DEV: &str = "11111111-1111-4111-8111-111111111111";

fn facts() -> Fake {
    let expected: Value = serde_json::from_str(include_str!("testdata/expected.json")).unwrap();
    fake_from(
        &expected["scenarios"]["everything_there"],
        &expected["key_names"],
    )
}

fn connect(id: &str, point: &str, to: &str) -> String {
    format!("<connect id=\"{id}\" point=\"{point}\" to=\"{to}\"/>")
}

fn vjoy(id: &str, kind: &str, number: u32) -> String {
    format!(
        "<action id=\"{id}\" type=\"map-to-vjoy\">\
         <property type=\"int\"><name>vjoy-device-id</name><value>1</value></property>\
         <property type=\"int\"><name>vjoy-input-id</name><value>{number}</value></property>\
         <property type=\"input_type\"><name>vjoy-input-type</name><value>{kind}</value></property>\
         </action>"
    )
}

fn key(id: &str) -> String {
    format!(
        "<action id=\"{id}\" type=\"map-to-keyboard\"><input>\
         <property type=\"int\"><name>scan-code</name><value>30</value></property>\
         <property type=\"bool\"><name>is-extended</name><value>False</value></property>\
         </input></action>"
    )
}

/// A box of `kind` with these `<connect>`s.
fn boxed(id: &str, kind: &str, connects: &[String]) -> String {
    format!(
        "<action id=\"{id}\" type=\"{kind}\">{}</action>",
        connects.concat()
    )
}

/// An input of `kind` `number` in `mode` with these starts, each with the boxes it connects to.
fn input(kind: &str, number: u32, mode: &str, starts: &[(&str, &[&str])]) -> String {
    let starts: String = starts
        .iter()
        .map(|(id, to)| {
            let connects: String = to
                .iter()
                .map(|to| format!("<connect id=\"{id}-{to}\" to=\"{to}\"/>"))
                .collect();
            format!("<binding id=\"{id}\"><behavior>{kind}</behavior>{connects}</binding>")
        })
        .collect();
    format!(
        "<input><device-id>{DEV}</device-id><input-type>{kind}</input-type><mode>{mode}</mode>\
         <input-id>{number}</input-id>{starts}</input>"
    )
}

fn profile() -> Profile {
    let toggles: Vec<String> = (1..=7)
        .map(|n| {
            let next = if n == 7 {
                "k6".to_owned()
            } else {
                format!("st6-{}", n + 1)
            };
            boxed(
                &format!("st6-{n}"),
                "smart-toggle",
                &[connect(&format!("c6-{n}"), "out", &next)],
            )
        })
        .collect();
    let inputs = [
        input("button", 1, "Default", &[("s1", &["v5"])]),
        input("button", 2, "Default", &[("s2", &["t2"])]),
        input("button", 3, "Default", &[("s3", &["c3"])]),
        input("button", 4, "Default", &[("s4", &["w4"])]),
        input(
            "button",
            5,
            "Default",
            &[
                ("s5a", &["k5a"]),
                ("s5b", &["k5b"]),
                ("s5c", &["k5c"]),
                ("s5d", &["k5d"]),
            ],
        ),
        input("button", 6, "Default", &[("s6", &["st6-1"])]),
        input("button", 7, "Default", &[("s7", &["x7"])]),
        input("button", 8, "Default", &[("s8", &["v20"])]),
        input("button", 2, "Combat", &[("s9", &["k9"])]),
        input("axis", 1, "Default", &[("s10", &["rc10"])]),
        input("button", 11, "Default", &[("s11", &["la"])]),
        input("button", 12, "Default", &[("s12", &["sm4"])]),
        input("button", 13, "Default", &[("s13", &["a13"])]),
    ]
    .concat();
    let library = [
        vjoy("v5", "button", 5),
        boxed(
            "t2",
            "tempo",
            &[connect("c2s", "short", "k2"), connect("c2l", "long", "v6")],
        ),
        key("k2"),
        vjoy("v6", "button", 21),
        boxed(
            "c3",
            "condition",
            &[connect("c3t", "true", "st3"), connect("c3f", "false", "o3")],
        ),
        boxed("st3", "smart-toggle", &[connect("c3o", "out", "o3")]),
        vjoy("o3", "button", 8),
        boxed("w4", "wait", &[connect("c4w", "out", "sm4")]),
        boxed(
            "sm4",
            "smart-toggle",
            &[connect("c4back", "out", "w4"), connect("c4k", "out", "k4")],
        ),
        key("k4"),
        key("k5a"),
        key("k5b"),
        key("k5c"),
        key("k5d"),
        toggles.concat(),
        key("k6"),
        boxed("x7", "map-to-xbox", &[]),
        vjoy("v20", "button", 20),
        key("k9"),
        boxed("rc10", "response-curve", &[connect("c10", "out", "v10")]),
        vjoy("v10", "axis", 1),
        boxed("la", "smart-toggle", &[connect("cla", "out", "lb")]),
        boxed("lb", "smart-toggle", &[connect("clb", "out", "la")]),
        boxed(
            "a13",
            "smart-toggle",
            &[
                connect("ca13b", "out", "b13"),
                connect("ca13w", "out", "w13"),
            ],
        ),
        boxed("b13", "smart-toggle", &[connect("cb13", "out", "w13")]),
        boxed("w13", "wait", &[connect("cw13", "out", "a13")]),
    ]
    .concat();
    let text = format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><settings>\
         <startup-mode>Last Active</startup-mode></settings><library>{library}</library>\
         <modes><mode>Default</mode><mode parent=\"Default\">Combat</mode>\
         <mode parent=\"Combat\">Landing</mode></modes><scripts/><devices/></profile>"
    );
    read(&text).unwrap()
}

fn paths_of(profile: &Profile, number: u32) -> RowPaths {
    row_paths(
        &facts(),
        None,
        profile,
        DEV,
        "button",
        &number.to_string(),
        "Default",
    )
}

fn ids(tags: &[PathTag]) -> Vec<&str> {
    tags.iter().map(|t| t.box_id.as_str()).collect()
}

fn start_of(profile: &Profile, id: &str) -> StartRef {
    let graph = FlowGraph::of(profile);
    let found = graph.starts().iter().find(|s| s.start == id);
    found.cloned().unwrap()
}

/// 16 S116: one plain output is the chip, with no tags.
#[test]
fn one_plain_output_is_its_chip_with_no_tags() {
    let profile = profile();
    let row = paths_of(&profile, 1);
    let [path] = row.paths.as_slice() else {
        panic!("{row:?}");
    };
    let output = profile.action("v5").unwrap();
    assert_eq!(path.plain, Some(summarize_action(&facts(), output).1));
    assert!(path.tags.is_empty());
    assert_eq!((row.more, row.all.len()), (0, 1));
}

/// 16 S117: a Tempo forks, each branch named by its point, in the kind's point order.
#[test]
fn a_tempo_fork_names_short_and_long() {
    let row = paths_of(&profile(), 2);
    let tags = &row.paths[0].tags;
    assert_eq!(ids(tags), ["t2"]);
    let branches: Vec<(&str, Vec<&str>)> = tags[0]
        .fork
        .iter()
        .map(|b| (b.point.as_str(), ids(&b.tags)))
        .collect();
    assert_eq!(branches, [("short", vec!["k2"]), ("long", vec!["v6"])]);
    assert_eq!(row.paths[0].plain, None);
}

/// 16 S117: the branches of a fork meet again at one output, drawn once after the fork.
#[test]
fn a_join_meets_at_one_output() {
    let row = paths_of(&profile(), 3);
    let tags = &row.paths[0].tags;
    assert_eq!(ids(tags), ["c3", "o3"]);
    let branches: Vec<(&str, Vec<&str>)> = tags[0]
        .fork
        .iter()
        .map(|b| (b.point.as_str(), ids(&b.tags)))
        .collect();
    assert_eq!(branches, [("true", vec!["st3"]), ("false", vec![])]);
    assert!(tags[1].joins);
    assert!(!tags[0].joins);
}

/// 16 S117, S19 (D-2): a loop through a Wait box is drawn as "repeats" on the box the walk
/// comes back to, and every box after the Wait box is drawn, wherever the loop is entered:
/// Button 4 enters w4 -> sm4 -> w4 at the Wait box, Button 12 before it, at sm4. Fails on the
/// old code for Button 4: the walk skipped `loop_returns` (here w4 -> sm4, the connection that
/// leaves the Wait box), so the path was only w4, with sm4 and k4 folded into "+2".
#[test]
fn a_wait_loop_repeats_wherever_it_is_entered() {
    let profile = profile();
    for (number, order) in [(4, ["w4", "sm4", "k4"]), (12, ["sm4", "w4", "k4"])] {
        let row = paths_of(&profile, number);
        let path = &row.all[0];
        assert_eq!(ids(&path.tags), order, "Button {number}");
        let repeats: Vec<bool> = path.tags.iter().map(|t| t.repeats).collect();
        assert_eq!(repeats, [true, false, false], "Button {number}");
        assert!(path.tags.iter().all(|t| !t.joins), "Button {number}");
        assert_eq!(path.folded, 0, "Button {number}");
    }
}

/// 16 S117 (D-2): only the connection that comes back into the way the walk came closes a
/// loop; one into a box of a Wait loop drawn on another way is a join. Button 13 runs
/// a13 -> b13 -> w13 -> a13 and also a13 -> w13: the loop comes back into a13 ("repeats"),
/// and a13's two ways meet at w13. Fails on the code before: a connection to a drawn box that
/// leads round to where it leaves closed a loop, so a13 -> w13 marked w13 "repeats" and was
/// not counted, and w13 lost its join.
#[test]
fn a_second_way_into_a_wait_loop_is_a_join_not_a_repeat() {
    let row = paths_of(&profile(), 13);
    let path = &row.all[0];
    assert_eq!(ids(&path.tags), ["a13", "b13", "w13"]);
    let marks: Vec<(bool, bool)> = path.tags.iter().map(|t| (t.repeats, t.joins)).collect();
    assert_eq!(marks, [(true, false), (false, false), (false, true)]);
    assert_eq!(path.folded, 0);
}

/// 16 S118: a control with four bindings shows three, then "+1 more bindings"; the hover has
/// all four, in the order of the control's bindings.
#[test]
fn four_bindings_show_three_paths_and_one_more() {
    let row = paths_of(&profile(), 5);
    let starts: Vec<&str> = row.paths.iter().map(|p| p.start.as_str()).collect();
    assert_eq!(starts, ["s5a", "s5b", "s5c"]);
    assert_eq!(row.more, 1);
    let all: Vec<&str> = row.all.iter().map(|p| p.start.as_str()).collect();
    assert_eq!(all, ["s5a", "s5b", "s5c", "s5d"]);
}

/// 16 S119: a path of eight tags folds after the sixth into "… +2"; the hover has it whole.
#[test]
fn eight_tags_fold_after_six() {
    let row = paths_of(&profile(), 6);
    assert_eq!(row.paths[0].tags.len(), 6);
    assert_eq!(row.paths[0].folded, 2);
    assert_eq!(row.all[0].tags.len(), 8);
    assert_eq!(row.all[0].folded, 0);
}

/// 16 S25, S26; 05 S45: a box on a loop without a Wait box carries the warning, and the walk
/// draws each box once. 16 S117: the loop's way back (lb -> la) is no join and no "repeats".
#[test]
fn a_loop_without_wait_is_marked_and_drawn_once() {
    let row = paths_of(&profile(), 11);
    let tags = &row.paths[0].tags;
    assert_eq!(ids(tags), ["la", "lb"]);
    let warned = tags.iter().all(|t| {
        t.warning.as_deref()
            == Some("These boxes loop without a Wait box, so the profile leaves them out.")
    });
    assert!(warned, "{tags:?}");
    assert!(tags.iter().all(|t| !t.joins && !t.repeats), "{tags:?}");
}

/// 16 S122; 05 S138: an output that can't be sent shows the chip's tooltip on its tag; on a
/// plain binding the chip says it.
#[test]
fn an_output_that_cant_be_sent_says_why_on_its_tag() {
    let (facts, profile) = (facts(), profile());
    let view = SummaryView::of(&profile);
    let row = view.row_paths(&facts, None, DEV, "button", "2", "Default");
    let fork = &row.paths[0].tags[0].fork;
    let (sent, unsent) = (&fork[0].tags[0], &fork[1].tags[0]);
    assert_eq!((sent.box_id.as_str(), unsent.box_id.as_str()), ("k2", "v6"));
    assert_eq!(sent.cant_send, None);
    let why = crate::health::vjoy_cant_send(&facts, 1, crate::modules::Kind::Button, 21);
    assert!(why.is_some());
    assert_eq!(unsent.cant_send, why);
    let plain = view.row_paths(&facts, None, DEV, "button", "8", "Default");
    let chip = plain.paths[0].plain.clone().unwrap_or_default();
    assert!(chip.contains('\u{26a0}'), "{chip}");
}

/// 16 S122: a plain chip whose output can't be sent keeps the tooltip's words beside its text,
/// as a tag does, in the row's paths and the hover's; one that can be sent has none. Fails on
/// the old code: a plain path had no `plain_cant_send`, so the words were lost with the row's
/// `cantSend` role.
#[test]
fn a_plain_chip_that_cant_be_sent_keeps_its_tooltip() {
    let (facts, profile) = (facts(), profile());
    let view = SummaryView::of(&profile);
    let unsent = view.row_paths(&facts, None, DEV, "button", "8", "Default");
    let why = crate::health::vjoy_cant_send(&facts, 1, crate::modules::Kind::Button, 20);
    assert!(why.is_some());
    assert_eq!(unsent.paths[0].plain_cant_send, why);
    assert_eq!(unsent.all[0].plain_cant_send, why);
    let sent = view.row_paths(&facts, None, DEV, "button", "1", "Default");
    assert!(sent.paths[0].plain.is_some());
    assert_eq!(sent.paths[0].plain_cant_send, None);
}

/// 16 S122, 05 S142: a plain chip whose output can't be sent has the same label a chip that
/// can be sent has, "vJoy 1 · Button 20", marked with "⚠ ". Fails on a5b4c3207: the can't-send
/// chip had its own format, "⚠ vJoy 1 Button 20" (no " · ").
#[test]
fn a_chip_that_cant_be_sent_has_the_same_label_marked() {
    let (facts, profile) = (facts(), profile());
    let view = SummaryView::of(&profile);
    let chip = |number: &str| {
        view.row_paths(&facts, None, DEV, "button", number, "Default")
            .paths[0]
            .plain
            .clone()
            .unwrap_or_default()
    };
    // Button 1 sends to vJoy 1 Button 5, Button 8 to vJoy 1 Button 20, which can't be sent.
    let sent = chip("1");
    assert!(!sent.contains('\u{26a0}'), "{sent}");
    assert_eq!(
        chip("8"),
        format!("\u{26a0} {}", sent.replace("Button 5", "Button 20"))
    );
    // The test facts name vJoy 1 "Gremlin vJoy 1" (its module name).
    assert_eq!(chip("8"), "\u{26a0} Gremlin vJoy 1 \u{b7} Button 20");
}

/// 16 S70, S73: the Mode gate is active in its own mode, "active (inherited by <child>)"
/// while a child that has no bindings of its own for the control is current, and not active
/// otherwise.
#[test]
fn the_mode_gate_has_its_three_states() {
    let (profile, facts) = (profile(), facts());
    let gate = |start: &str, mode: &str| {
        let found = gates(&profile, &start_of(&profile, start), &facts, mode, false);
        (found.mode.text, found.mode.state)
    };
    let own = |text: &str, state: &str| (text.to_owned(), state.to_owned());
    assert_eq!(gate("s1", "Default"), own("active", "active"));
    assert_eq!(
        gate("s1", "Combat"),
        own("active (inherited by Combat)", "inherited")
    );
    assert_eq!(
        gate("s1", "Landing"),
        own("active (inherited by Landing)", "inherited")
    );
    // Combat has its own binding for Button 2: Default's is replaced.
    assert_eq!(gate("s2", "Combat"), own("not active", "not active"));
    assert_eq!(gate("s2", "Landing"), own("not active", "not active"));
    assert_eq!(gate("s9", "Default"), own("not active", "not active"));
    assert_eq!(gate("s9", "Combat"), own("active", "active"));
}

/// 16 S71 (question 14 a): "claimed: <device>", "not claimed" when a vJoy output isn't
/// claimed by its output module, and no Claim gate on a path whose outputs are all Xbox
/// outputs; 16 S75: the Pause gate only while paused.
#[test]
fn the_claim_gate_says_claimed_or_not_claimed_and_is_left_out_for_xbox() {
    let (profile, facts) = (profile(), facts());
    let gate = |start: &str, paused: bool| {
        gates(
            &profile,
            &start_of(&profile, start),
            &facts,
            "Default",
            paused,
        )
    };
    let claimed = gate("s1", false);
    assert_eq!(
        claimed.claim.map(|c| c.text),
        Some(format!("claimed: {}", facts.device_name(DEV, "")))
    );
    assert!(claimed.pause.is_none());
    let unclaimed = gate("s8", false).claim.unwrap();
    assert_eq!(
        (unclaimed.text.as_str(), unclaimed.state.as_str()),
        ("not claimed", "not active")
    );
    assert_eq!(gate("s7", false).claim, None);
    assert_eq!(
        gate("s7", true).pause.map(|p| p.text),
        Some("paused".to_owned())
    );
    let json = serde_json::to_value(gate("s7", false)).unwrap();
    assert!(json.get("claim").is_none(), "{json}");
}

/// 16 S71, 40 a: the Claim gate walks the path as the file holds it, so a path cut at its Mode gate
/// still says "claimed" or "not claimed" and an Xbox-only one still has none. Fails if the walk
/// is the press's (`reach`): a cut path reaches nothing and every one would say "claimed".
#[test]
fn a_cut_path_still_shows_its_claim() {
    let (mut profile, facts) = (profile(), facts());
    for binding in profile.inputs.iter_mut().flat_map(|i| &mut i.bindings) {
        if ["s1", "s7", "s8"].contains(&binding.id.as_str()) {
            binding.gate_leaders.get_mut(crate::flow::Gate::Mode).cut =
                Some(crate::flow::GateCut::Gone);
        }
    }
    let claim = |start: &str| {
        gates(
            &profile,
            &start_of(&profile, start),
            &facts,
            "Default",
            false,
        )
        .claim
    };
    assert_eq!(
        claim("s1").map(|c| c.text),
        Some(format!("claimed: {}", facts.device_name(DEV, "")))
    );
    assert_eq!(claim("s8").map(|c| c.text), Some("not claimed".to_owned()));
    assert_eq!(claim("s7"), None);
}

/// 05 S142: the leaves walk through the boxes that route (a Tempo's points) and a value
/// changer's out point, each box once.
#[test]
fn the_leaves_follow_connections() {
    let (profile, facts) = (profile(), facts());
    let tags = |input_type: &str, number: &str| {
        let input = profile
            .inputs
            .iter()
            .find(|i| i.input_type == input_type && i.input_id == number && i.mode == "Default")
            .unwrap();
        let leaves = item_leaves(&facts, &profile, input);
        leaves
            .into_iter()
            .map(|(tag, _, _)| tag)
            .collect::<Vec<_>>()
    };
    assert_eq!(tags("button", "2"), ["map-to-keyboard", "map-to-vjoy"]);
    assert_eq!(tags("axis", "1"), ["response-curve", "map-to-vjoy"]);
    assert_eq!(tags("button", "4"), ["map-to-keyboard"]);
    assert_eq!(tags("button", "11"), Vec::<String>::new());
}

/// 16 S18 (Round 6): a Merge Axis passes its result on along its out point, so the leaves go on
/// through it and name what follows; a Split Axis's named points hold what was inside it before,
/// so the walk ends at it. Fails on the old code: the walk ended at the Merge Axis, so the row
/// named it alone.
#[test]
fn the_leaves_go_on_through_a_merge_axis_and_end_at_a_split_axis() {
    let inputs = [
        input("axis", 1, "Default", &[("s1", &["m1"])]),
        input("axis", 2, "Default", &[("s2", &["sp2"])]),
    ]
    .concat();
    let library = [
        boxed("m1", "merge-axis", &[connect("cm1", "out", "v1")]),
        vjoy("v1", "axis", 1),
        boxed("sp2", "split-axis", &[connect("cs2", "lower", "v2")]),
        vjoy("v2", "button", 2),
    ]
    .concat();
    let profile = read(&format!(
        "<profile version=\"17\"><inputs>{inputs}</inputs><library>{library}</library>\
         <modes><mode>Default</mode></modes><scripts/><devices/></profile>"
    ))
    .unwrap();
    let facts = facts();
    let tags = |number: &str| {
        let input = profile
            .inputs
            .iter()
            .find(|i| i.input_id == number)
            .unwrap();
        item_leaves(&facts, &profile, input)
            .into_iter()
            .map(|(tag, _, _)| tag)
            .collect::<Vec<_>>()
    };
    assert_eq!(tags("1"), ["merge-axis", "map-to-vjoy"]);
    assert_eq!(tags("2"), ["split-axis"]);
}

/// 05 S157: the Sensitivity window's curve is the binding's first box, and the axis's outputs
/// are what its out point connects to.
#[test]
fn the_sensitivity_curve_is_read_from_its_connections() {
    let (profile, facts) = (profile(), facts());
    let axis = profile
        .inputs
        .iter()
        .find(|i| i.input_type == "axis")
        .unwrap();
    let no_names = |_: &str, _: InputType, _: i64| None;
    let shape = recognise(&facts, &profile, &axis.bindings[0], &no_names).unwrap();
    assert_eq!(shape.normal.attribute("id"), Some("rc10"));
    let outputs: Vec<Option<&str>> = shape.others.iter().map(|o| o.attribute("id")).collect();
    assert_eq!(outputs, [Some("v10")]);
    assert_eq!(
        shape_summary(&facts, &profile, &axis.bindings[0], &no_names),
        "Sensitivity (Advanced)"
    );
}

/// 05 S45; 04 S11: an unfinished box's warning on its tag names the box the way the window's
/// list and the API do: its own label, else its kind's shown name (the rules' own name when no
/// registry is installed).
#[test]
fn an_unfinished_boxs_warning_names_it_by_its_label() {
    use crate::profile_model::ActionRules;
    let mut rules = ActionRules::new();
    rules.register(
        "test-probe",
        "Probe",
        |_| vec!["Fill the probe.".to_owned()],
    );
    let labelled = "<action id=\"p1\" type=\"test-probe\"><property type=\"string\">\
                    <name>action-label</name><value>Alarm</value></property></action>";
    let plain = "<action id=\"p2\" type=\"test-probe\"/>";
    let text = format!(
        "<profile version=\"17\"><inputs>{}{}</inputs><settings/><library>{labelled}{plain}\
         </library><modes><mode>Default</mode></modes><scripts/><devices/></profile>",
        input("button", 1, "Default", &[("b1", &["p1"])]),
        input("button", 2, "Default", &[("b2", &["p2"])]),
    );
    let profile = read(&text).unwrap();
    let warning = |number: &str| {
        let row = row_paths(
            &facts(),
            Some(&rules),
            &profile,
            DEV,
            "button",
            number,
            "Default",
        );
        row.paths[0].tags[0].warning.clone()
    };
    assert_eq!(warning("1").as_deref(), Some("Alarm: Fill the probe."));
    assert_eq!(warning("2").as_deref(), Some("Probe: Fill the probe."));
}
