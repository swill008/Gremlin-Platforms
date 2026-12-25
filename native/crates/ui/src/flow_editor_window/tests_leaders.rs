// SPDX-License-Identifier: GPL-3.0-only

//! Leaders (to-do 272, L1-L15): the chart's `leaders`, the leader calls and their steps, the
//! selection, Copy Format / Paste Format, Reconnect to This Box, the Options defaults. Each runs
//! the editor's real rules over the profile's real model. Every test fails on the code before
//! to-do 272: there was no `leaders` key, no leader call and no leader default (the window drew
//! `connections` and had only `connect`, `delete_connection` and `select_connection`).

use gremlin_core::flow::{self, FlowGraph, Gate, InEnd, OutEnd, Place};
use gremlin_core::flow_layout;
use gremlin_core::profile_model::ProfileModel;
use serde_json::{json, Value};

use super::tests::{editor, fake, fake_on, parsed, set_running, Fake, PROFILE};
use super::FlowEditor;

/// Where a path's connection starts since the gates became boxes (37 a): the last gate of the
/// control `from` (its Claim gate, or its Mode gate while the path has no Claim gate); any other
/// box is itself.
pub(super) fn last_gate(ed: &FlowEditor, from: &str) -> String {
    ed.read(|m| {
        let graph = FlowGraph::of(m.document());
        if !graph.starts().iter().any(|s| s.start == from) {
            return from.to_owned();
        }
        let gate = if graph.has_claim_gate(from) {
            Gate::Claim
        } else {
            Gate::Mode
        };
        flow::gate_id(from, gate)
    })
    .unwrap_or_else(|| from.to_owned())
}

/// `flowEditor.leader.draw` from `from`'s `point` ("" for none named) to the box `to`; a control
/// draws from its last gate.
pub(super) fn draw(ed: &mut FlowEditor, from: &str, point: &str, to: &str) -> String {
    let from = last_gate(ed, from);
    let mut args = json!({"from_box": from, "to_box": to});
    if !point.is_empty() {
        args["from_point"] = json!(point);
    }
    ed.draw_leader(&args.to_string())
}

/// PROFILE with these loose leaders.
fn with_leaders(leaders: &str) -> String {
    PROFILE.replace(
        "    <modes>",
        &format!("    <leaders>{leaders}</leaders>\n    <modes>"),
    )
}

fn undo_label(env: &Fake) -> Option<String> {
    env.with_model(|m| m.binding_undo_label())
}

fn leader<'c>(chart: &'c Value, id: &str) -> &'c Value {
    chart["leaders"]
        .as_array()
        .and_then(|all| all.iter().find(|l| l["id"] == id))
        .unwrap_or_else(|| panic!("no leader {id}: {chart}"))
}

fn has_connection(m: &ProfileModel, id: &str) -> bool {
    let graph = FlowGraph::of(m.document());
    graph
        .starts()
        .iter()
        .map(|s| s.start.clone())
        .chain(graph.boxes().iter().cloned())
        .any(|from| graph.outs(&from).iter().any(|c| c.id == id))
}

fn is_loose(m: &ProfileModel, id: &str) -> bool {
    m.document().leaders.iter().any(|l| l.id == id)
}

/// The id of the one connection from `from`'s `point` to `to`.
fn connection_to(env: &Fake, from: &str, point: &str, to: &str) -> String {
    env.with_model(|m| {
        let graph = FlowGraph::of(m.document());
        graph
            .outs(from)
            .iter()
            .find(|c| c.point == point && c.to == to)
            .map(|c| c.id.clone())
            .unwrap_or_else(|| panic!("no connection {from} {point} -> {to}"))
    })
}

/// Contract 2.4: `leaders` replaces `connections`; an attached leader names its ends as boxes,
/// carries its number and the default look. Fails on the old code: the chart had
/// `connections`, `from` was the box id and there was no look.
#[test]
fn the_chart_draws_leaders_with_their_ends_and_look() {
    let env = fake();
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    assert!(chart.get("connections").is_none(), "{chart}");
    let c3 = leader(&chart, "c3");
    assert_eq!(c3["from"], json!({"box": "t1", "point": "short"}));
    assert_eq!(c3["to"], json!({"box": "k1"}));
    assert_eq!(c3["loose"], false);
    assert_eq!(c3["order"], 1);
    assert_eq!(c3["first"], "right-angle");
    assert_eq!(c3["spines"], json!([]));
    assert_eq!(
        c3["style"],
        json!({"weight": 15, "color": "", "outline": "solid", "head_start": "none", "head_end": "none"})
    );
}

/// L2, L6: a loose leader is drawn with its free end, never numbered, and the canvas grows to
/// hold it. Fails on the old code: loose leaders weren't drawn at all.
#[test]
fn a_loose_leader_is_drawn_with_its_free_end_and_grows_the_bounds() {
    let env = fake_on(
        &with_leaders(r#"<leader id="c9" from="t1" point="short" in-x="6000" in-y="4500"/>"#),
        Vec::new(),
        None,
    );
    let ed = editor(&env);
    let chart = parsed(&ed.chart_json());
    let c9 = leader(&chart, "c9");
    assert_eq!(c9["loose"], true);
    assert_eq!(c9["order"], Value::Null);
    assert_eq!(c9["from"], json!({"box": "t1", "point": "short"}));
    assert_eq!(c9["to"], json!({"x": 6000, "y": 4500}));
    let bounds = &chart["bounds"];
    let right = bounds["x"].as_i64().unwrap() + bounds["w"].as_i64().unwrap();
    let bottom = bounds["y"].as_i64().unwrap() + bounds["h"].as_i64().unwrap();
    assert!(right >= 6000 && bottom >= 4500, "{bounds}");
}

/// L5, 16 S78: a draw onto a point that fits is one Wiring step named for its ends, with the
/// Options defaults stamped into its look; Undo takes it away. Fails on the old code: there was
/// no `draw_leader`.
#[test]
fn a_draw_that_fits_is_one_named_connection_step() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(draw(&mut ed, "t1", "short", "k2"), "");
    assert_eq!(
        undo_label(&env).as_deref(),
        Some("Draw leader Tempo › short → Key A")
    );
    let id = connection_to(&env, "t1", "short", "k2");
    let chart = parsed(&ed.chart_json());
    assert_eq!(leader(&chart, &id)["style"]["weight"], 15);
    assert_eq!(leader(&chart, &id)["first"], "right-angle");
    assert_eq!(ed.undo(), "");
    assert!(!env.with_model(|m| has_connection(m, &id)));
}

/// L5, 16 S80, answer 88 a: a draw let go on a point that doesn't fit still makes the leader,
/// its input end free where it was let go, and the status bar says why; with no place to let go
/// nothing is made. Fails on the old code: a refused drop made nothing.
#[test]
fn a_refused_draw_leaves_the_end_free_where_it_was_let_go() {
    let env = fake();
    let mut ed = editor(&env);
    let checked = ed.check_connection("s1", "", "rc1");
    assert!(checked.starts_with("Not connected:"), "{checked}");
    let before = undo_label(&env);
    assert_eq!(
        draw(&mut ed, "s1", "out", "rc1"),
        checked,
        "no place: refused"
    );
    assert_eq!(undo_label(&env), before, "no step");
    let args = json!({"from_box": last_gate(&ed, "s1"), "from_point": "out", "to_box": "rc1", "to_x": 700, "to_y": 90});
    assert_eq!(ed.draw_leader(&args.to_string()), checked);
    assert_eq!(ed.refusal(), checked);
    let label = undo_label(&env).unwrap_or_default();
    assert!(label.starts_with("Draw leader from "), "{label}");
    let free = env.with_model(|m| {
        m.document()
            .leaders
            .iter()
            .any(|l| matches!(l.into, InEnd::Free(at) if at == Place { x: 700, y: 90 }))
    });
    assert!(free, "the input end is free at the drop");
}

/// Contract 2.5's sentences: an end box has no output point; no point fits; a leader needs a box
/// at one end. Fails on the old code: there was no `draw_leader`.
#[test]
fn a_draw_says_why_it_cannot_start() {
    let env = fake();
    let mut ed = editor(&env);
    let before = undo_label(&env);
    assert_eq!(
        draw(&mut ed, "k1", "", "st1"),
        "End boxes have no output point."
    );
    let none_fits = draw(&mut ed, "s1", "", "rc1");
    assert!(
        none_fits.starts_with("Not connected: no point of ") && none_fits.contains(" fits "),
        "{none_fits}"
    );
    let free = json!({"from_x": 0, "from_y": 0, "to_x": 50, "to_y": 50}).to_string();
    assert_eq!(
        ed.draw_leader(&free),
        "A leader needs a box at one end at least."
    );
    assert_eq!(undo_label(&env), before, "no step");
}

/// L1: a leader gesture saves the drawn place of its end boxes that had none, in the same step,
/// so they never reflow under it. Fails on the old code: connect saved no place.
#[test]
fn a_leader_gesture_keeps_its_end_boxes_where_they_are_drawn() {
    let env = fake();
    let mut ed = editor(&env);
    let saved = |env: &Fake| env.with_model(|m| flow_layout::places_of(m.document()));
    assert!(!saved(&env).contains_key("k2"));
    let drawn = ed.with_chart(|c| c.laid.drawn_place("k2")).flatten();
    assert_eq!(draw(&mut ed, "t1", "short", "k2"), "");
    let after = saved(&env);
    assert!(
        after.contains_key("t1") && after.contains_key("k2"),
        "{after:?}"
    );
    assert_eq!(ed.with_chart(|c| c.laid.drawn_place("k2")).flatten(), drawn);
}

/// L2, L14, contract 2.5: Detach makes the connection loose (one Wiring step, the end 40 units
/// off its point); a second Detach says the end is free; Reconnect to This Box takes the free
/// end back. Fails on the old code: there was no detach or reconnect.
#[test]
fn detach_then_reconnect_to_this_box() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.detach_leader_end("c3", "input"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Detach input end"));
    assert!(env.with_model(|m| is_loose(m, "c3") && !has_connection(m, "c3")));
    assert_eq!(
        ed.detach_leader_end("c3", "input"),
        "That end is already free."
    );
    assert_eq!(ed.reconnect_leader_end("c3", "", "k1", "", None), "");
    assert_eq!(
        undo_label(&env).as_deref(),
        Some("Reconnect leader to Key A")
    );
    assert!(env.with_model(|m| has_connection(m, "c3") && !is_loose(m, "c3")));
    assert_eq!(
        ed.reconnect_leader_end("c3", "", "k1", "", None),
        "That leader has no free end."
    );
    assert_eq!(
        ed.detach_leader_end("c99", "output"),
        "No leader is named c99."
    );
}

/// L14 (small detail): with both ends free, Reconnect to This Box takes the end nearer the box.
/// Fails on the old code: there was no reconnect.
#[test]
fn reconnect_to_this_box_takes_the_nearer_free_end() {
    let env = fake();
    let mut ed = editor(&env);
    let k1 = ed
        .with_chart(|c| c.laid.drawn_place("k1"))
        .flatten()
        .expect("k1 drawn");
    let args =
        json!({"from_box": "t1", "from_point": "long", "to_x": k1.x - 30, "to_y": k1.y + 20});
    assert_eq!(ed.draw_leader(&args.to_string()), "");
    let id = env.with_model(|m| m.document().leaders[0].id.clone());
    assert_eq!(
        ed.move_leader_end(&id, "output", k1.x + 9000, k1.y + 9000),
        ""
    );
    assert_eq!(ed.reconnect_leader_end(&id, "", "k1", "", None), "");
    let into_k1 = env.with_model(|m| {
        m.document()
            .leaders
            .iter()
            .any(|l| l.id == id && matches!(&l.into, InEnd::Box(b) if b == "k1"))
    });
    assert!(into_k1, "the input end, nearer Key A, took the box");
}

/// 16 S8, S82, contract 2.5: Delete Leader disconnects an attached leader (both boxes stay) and
/// removes a loose one; ids come as "c1,c2" or a JSON list; Delete with a selected leader is the
/// same step. Fails on the old code: there was no `delete_leaders`.
#[test]
fn delete_leaders_takes_attached_and_loose_leaders() {
    let env = fake_on(
        &with_leaders(r#"<leader id="c9" from="t1" point="short" in-x="900" in-y="40"/>"#),
        Vec::new(),
        None,
    );
    let mut ed = editor(&env);
    assert_eq!(ed.delete_leaders(""), "Select a leader first.");
    assert_eq!(ed.delete_leaders("c3,c9"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Delete 2 leaders"));
    assert!(env.with_model(|m| !has_connection(m, "c3") && !is_loose(m, "c9")));
    assert!(
        env.with_model(|m| m.document().action("k1").is_some()),
        "boxes stay"
    );
    assert_eq!(ed.delete_leaders(r#"["c4"]"#), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Delete leader"));
    assert_eq!(ed.select_leader("c1", -1), "");
    assert_eq!(ed.delete_selection(), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Delete leader"));
    assert!(!env.with_model(|m| has_connection(m, "c1")));
    assert!(parsed(&ed.selection_json())["leaders"] == json!([]));
}

/// L15, contract 2.4/2.5: spines are added, moved and deleted as Move steps; a selected spine is
/// in `selectionJson` and the Delete key deletes it alone. Fails on the old code: there were no
/// spines.
#[test]
fn spines_are_layout_and_delete_takes_the_selected_spine() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.add_spine("c3", 0, "curved", 300, 200), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Add spine"));
    let chart = parsed(&ed.chart_json());
    assert_eq!(
        leader(&chart, "c3")["spines"],
        json!([{"x": 300, "y": 200, "shape": "curved"}])
    );
    assert_eq!(ed.move_spine("c3", 3, 0, 0), "That leader has no spine 3.");
    assert_eq!(ed.move_spine("c3", 0, 320, 210), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Move spine"));
    assert_eq!(ed.select_leader("c3", 0), "");
    let selection = parsed(&ed.selection_json());
    assert_eq!(selection["leaders"], json!(["c3"]));
    assert_eq!(selection["spine"], json!({"leader": "c3", "index": 0}));
    assert!(selection.get("connections").is_none());
    assert_eq!(ed.delete_selection(), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Delete spine"));
    assert!(
        env.with_model(|m| has_connection(m, "c3")),
        "the leader stays"
    );
    assert_eq!(parsed(&ed.selection_json())["spine"], Value::Null);
}

/// 16 S93: looks, spines and loose leaders change while the profile runs; drawing a connection
/// doesn't. Fails on the old code: there were no look calls.
#[test]
fn looks_change_while_running_and_connections_do_not() {
    let env = fake();
    let mut ed = editor(&env);
    set_running(&env, true);
    assert_eq!(ed.set_leader_style("c3", r##"{"color": "#ffa500"}"##), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Leader color"));
    assert_eq!(
        ed.set_leader_style("c3", r#"{"weight": 17}"#),
        "Weight is one of 8, 11, 15, 20, 25, 30, 40."
    );
    // A swap of two equal heads changes nothing (no step): give the end a head first.
    assert_eq!(ed.set_leader_style("c3", r#"{"head_end": "solid"}"#), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Arrowheads"));
    assert_eq!(ed.swap_leader_heads("c3"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Swap heads"));
    assert_eq!(ed.set_leader_shape("c3", -1, "straight"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Leader shape"));
    assert_eq!(
        draw(&mut ed, "t1", "short", "k2"),
        "The profile is running."
    );
    set_running(&env, false);
    let chart = parsed(&ed.chart_json());
    assert_eq!(leader(&chart, "c3")["style"]["color"], "#ffa500");
    assert_eq!(leader(&chart, "c3")["first"], "straight");
}

/// L13: Copy Format holds weight, colour, outline, arrowheads and the first segment's shape (no
/// spines); Paste Format puts them on other leaders as one step and leaves their spines and the
/// spines' shapes as they were; with nothing held it says so. Fails on the old code: there was no
/// Copy or Paste Format, and then Paste Format set every segment's shape.
#[test]
fn copy_format_and_paste_format() {
    let env = fake();
    let mut ed = editor(&env);
    assert!(!ed.leader_format_held());
    assert_eq!(
        ed.paste_leader_format("c4"),
        "Copy a leader's format first."
    );
    let style = r#"{"weight": 25, "outline": "dashed", "head_end": "solid"}"#;
    assert_eq!(ed.set_leader_style("c3", style), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Leader style"));
    // Add Spine gives both halves of the split segment its shape (contract 2.3), so the
    // spine comes first and the first segment is made curved after it.
    assert_eq!(ed.add_spine("c3", 0, "straight", 280, 150), "");
    assert_eq!(ed.set_leader_shape("c3", 0, "curved"), "");
    assert_eq!(ed.copy_leader_format("c3"), "");
    assert!(ed.leader_format_held());
    assert_eq!(ed.add_spine("c4", 0, "straight", 300, 260), "");
    assert_eq!(ed.paste_leader_format("c4"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Paste format"));
    let chart = parsed(&ed.chart_json());
    let c4 = leader(&chart, "c4");
    assert_eq!(c4["style"]["weight"], 25);
    assert_eq!(c4["style"]["outline"], "dashed");
    assert_eq!(c4["style"]["head_end"], "solid");
    assert_eq!(c4["first"], "curved");
    assert_eq!(
        c4["spines"],
        json!([{"x": 300, "y": 260, "shape": "straight"}]),
        "spines are not part of a format"
    );
}

/// L4, contract 2.6: the six Options defaults are program settings in `optionsJson`, stamped
/// into the next leader drawn, kept for the next window, refused when not offered, and Reset
/// Leader Defaults puts them back. Fails on the old code: there were no leader defaults.
#[test]
fn leader_defaults_are_options_stamped_into_new_leaders() {
    let env = super::tests_values::env();
    let mut ed = super::tests_values::editor(&env);
    let options = parsed(&ed.options_json());
    assert_eq!(options["flow-editor-leader-shape"], "right-angle");
    assert_eq!(options["flow-editor-leader-weight"], 15);
    assert_eq!(options["flow-editor-leader-color"], "");
    assert_eq!(options["flow-editor-leader-outline"], "solid");
    assert_eq!(options["flow-editor-leader-head-start"], "none");
    assert_eq!(options["flow-editor-leader-head-end"], "none");
    assert_eq!(ed.set_option("flow-editor-leader-shape", r#""curved""#), "");
    assert_eq!(ed.set_option("flow-editor-leader-weight", "20"), "");
    assert_eq!(
        ed.set_option("flow-editor-leader-color", r##""#00ff00""##),
        ""
    );
    assert_eq!(
        ed.set_option("flow-editor-leader-weight", "17"),
        "flow-editor-leader-weight is one of 8, 11, 15, 20, 25, 30, 40."
    );
    assert_eq!(ed.leader_defaults().weight, 20);
    let again = super::tests_values::editor(&env);
    assert_eq!(
        again.leader_defaults(),
        ed.leader_defaults(),
        "kept for the program"
    );
    assert_eq!(ed.reset_leader_defaults(), "");
    assert_eq!(parsed(&ed.options_json())["flow-editor-leader-weight"], 15);
    assert_eq!(
        parsed(&ed.options_json())["flow-editor-leader-shape"],
        "right-angle"
    );
}

/// The defaults in force are the look of a new leader. Fails on the old code: no defaults.
#[test]
fn a_new_leader_gets_the_defaults_in_force() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(
        ed.set_option("flow-editor-leader-outline", r#""dotted""#),
        ""
    );
    assert_eq!(
        ed.set_option("flow-editor-leader-head-end", r#""hollow""#),
        ""
    );
    assert_eq!(draw(&mut ed, "t1", "short", "k2"), "");
    let id = connection_to(&env, "t1", "short", "k2");
    let chart = parsed(&ed.chart_json());
    assert_eq!(leader(&chart, &id)["style"]["outline"], "dotted");
    assert_eq!(leader(&chart, &id)["style"]["head_end"], "hollow");
    assert_eq!(
        leader(&chart, "c3")["style"]["outline"],
        "solid",
        "drawn ones stay"
    );
}

/// 16 S100, contract 2.5: Tidy moves boxes only; spines and free ends stay where the person put
/// them. Fails on the old code: there were no spines.
#[test]
fn tidy_keeps_spines_and_free_ends() {
    let env = fake_on(
        &with_leaders(r#"<leader id="c9" from="t1" point="short" in-x="900" in-y="40"/>"#),
        Vec::new(),
        None,
    );
    let mut ed = editor(&env);
    assert_eq!(ed.add_spine("c3", 0, "straight", 333, 222), "");
    assert_eq!(ed.tidy_everything(), "");
    let chart = parsed(&ed.chart_json());
    assert_eq!(
        leader(&chart, "c3")["spines"][0],
        json!({"x": 333, "y": 222, "shape": "straight"})
    );
    assert_eq!(leader(&chart, "c9")["to"], json!({"x": 900, "y": 40}));
}

/// L15, 16 S82: Select All picks every drawn leader, loose ones too; a click picks one; an
/// unknown id is named. Fails on the old code: the selection had `connections` only.
#[test]
fn select_all_and_select_leader() {
    let env = fake_on(
        &with_leaders(r#"<leader id="c9" from="t1" point="short" in-x="900" in-y="40"/>"#),
        Vec::new(),
        None,
    );
    let mut ed = editor(&env);
    assert_eq!(ed.select_all(), "");
    for id in ["c1", "c3", "c4", "c9"] {
        assert!(ed.selection().leaders.contains(&id.to_owned()), "{id}");
    }
    assert_eq!(ed.select_leader("c9", -1), "");
    assert_eq!(ed.selection().leaders, ["c9"]);
    assert!(ed.selection().boxes.is_empty());
    assert_eq!(ed.select_leader("c9", 0), "That leader has no spine 0.");
    assert_eq!(ed.select_leader("nope", -1), "No leader is named nope.");
    let loose = env.with_model(|m| {
        m.document()
            .leaders
            .iter()
            .any(|l| l.id == "c9" && matches!(&l.out, OutEnd::Point { from, .. } if from == "t1"))
    });
    assert!(loose);
}
