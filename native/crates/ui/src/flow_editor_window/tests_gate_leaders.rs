// SPDX-License-Identifier: GPL-3.0-only

//! Gate leaders (gates design pass: LG1 34-44 a, 35 a, 36 a, 37 a, 39 a; 16 S68, S70, S77, S82,
//! S367, S368): the chart lists the leader into each gate, its ends detach and rejoin, it is
//! deleted and drawn again, its look and spines change, and a draw never skips a gate. Each runs
//! the editor's real rules over the profile's real model. Every test fails on the code before the
//! pass: a gate had a leg, no leader, and no id `<start>/into-mode`.

use gremlin_core::flow::{FlowGraph, Gate};
use serde_json::{json, Value};

use super::gate_leaders::{HAS_LEADER, INTO_CLAIM, INTO_MODE, NO_CLAIM, PAST_GATES};
use super::tests::{editor, fake, fake_on, parsed, set_running, Fake, PROFILE};
use super::tests_leaders::{draw, last_gate};
use super::FlowEditor;

fn chart(ed: &FlowEditor) -> Value {
    parsed(&ed.chart_json())
}

fn leader<'c>(chart: &'c Value, id: &str) -> Option<&'c Value> {
    chart["leaders"]
        .as_array()
        .and_then(|all| all.iter().find(|l| l["id"] == id))
}

fn undo_label(env: &Fake) -> Option<String> {
    env.with_model(|m| m.binding_undo_label())
}

fn binding<'c>(chart: &'c Value, start: &str) -> &'c Value {
    chart["bindings"]
        .as_array()
        .and_then(|all| all.iter().find(|b| b["start"] == start))
        .unwrap_or_else(|| panic!("no binding {start}: {chart}"))
}

fn cut_of(env: &Fake, start: &str) -> Option<Gate> {
    env.with_model(|m| FlowGraph::of(m.document()).gate_cut(start))
}

/// 35 a: the chart lists the leader into the Mode gate (from the control) and into the Claim gate
/// (from the Mode gate), whole, with no cut and no free end, and every leader has its `elbow_x`.
#[test]
fn the_chart_lists_the_leader_into_each_gate() {
    let env = fake();
    let ed = editor(&env);
    let chart = chart(&ed);
    let into_mode = leader(&chart, "s1/into-mode").expect("into-mode");
    assert_eq!(into_mode["gate"], "mode");
    assert_eq!(into_mode["start"], "s1");
    assert_eq!(into_mode["from"], json!({"box": "s1", "point": "out"}));
    assert_eq!(into_mode["to"], json!({"box": "s1/mode"}));
    assert_eq!(into_mode["loose"], false);
    assert_eq!(into_mode["cut"], Value::Null);
    let into_claim = leader(&chart, "s1/into-claim").expect("into-claim");
    assert_eq!(
        into_claim["from"],
        json!({"box": "s1/mode", "point": "out"})
    );
    assert_eq!(into_claim["to"], json!({"box": "s1/claim"}));
    for l in chart["leaders"].as_array().unwrap() {
        assert!(l.get("elbow_x").is_some(), "every leader has elbow_x: {l}");
    }
}

/// 39 a: the gates fold into one chip only while both are at home, unsized, not joined, and both
/// gate leaders are whole with the default look; a look or a cut unfolds them.
#[test]
fn the_gates_fold_only_while_their_leaders_are_plain() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(binding(&chart(&ed), "s1")["gates_fold"], true);
    assert_eq!(
        ed.set_leader_style("s1/into-mode", r#"{"outline": "dashed"}"#),
        ""
    );
    assert_eq!(undo_label(&env).as_deref(), Some("Leader outline"));
    assert_eq!(binding(&chart(&ed), "s1")["gates_fold"], false);
    assert_eq!(binding(&chart(&ed), "s2")["gates_fold"], true);
}

/// 35 a, 38 a: detaching the output end of the Claim leader is one Wiring step "Detach output
/// end"; the leader is loose and cut, its free end 40 units off its point, and the path is cut at
/// its Claim gate; rejoining it is "Reconnect leader to Claim gate" and makes it whole.
#[test]
fn a_gate_leader_detaches_and_rejoins() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.detach_leader_end("s1/into-claim", "output"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Detach output end"));
    let chart_after = chart(&ed);
    let cut = leader(&chart_after, "s1/into-claim").unwrap();
    assert_eq!(cut["loose"], true);
    assert_eq!(cut["cut"], "output");
    assert!(
        cut["from"]["x"].is_i64() && cut["from"].get("box").is_none(),
        "{cut}"
    );
    assert_eq!(cut["to"], json!({"box": "s1/claim"}));
    assert_eq!(cut_of(&env, "s1"), Some(Gate::Claim));
    assert_eq!(
        ed.detach_leader_end("s1/into-claim", "output"),
        "That end is already free."
    );
    assert_eq!(
        ed.reconnect_leader_end("s1/into-claim", "output", "s1/mode", "", None),
        ""
    );
    assert_eq!(
        undo_label(&env).as_deref(),
        Some("Reconnect leader to Claim gate")
    );
    assert_eq!(cut_of(&env, "s1"), None);
    assert_eq!(
        leader(&chart(&ed), "s1/into-claim").unwrap()["cut"],
        Value::Null
    );
    assert_eq!(ed.undo(), "");
    assert_eq!(cut_of(&env, "s1"), Some(Gate::Claim), "Undo of the rejoin");
}

/// 36 a: a free end moves as a Move step; an attached end dragged to empty map is detached
/// there; a drop on a box that is not the end's own spot leaves the end free and says whose it is.
#[test]
fn a_gate_leaders_end_moves_and_only_rejoins_its_own_spot() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.move_leader_end("s1/into-mode", "input", 900, 700), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Detach input end"));
    assert_eq!(ed.move_leader_end("s1/into-mode", "input", 950, 710), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Move leader end"));
    let chart_after = chart(&ed);
    let loose = leader(&chart_after, "s1/into-mode").unwrap();
    assert_eq!(loose["cut"], "input");
    assert_eq!(loose["to"], json!({"x": 950, "y": 710}));
    assert_eq!(cut_of(&env, "s1"), Some(Gate::Mode));
    // A box that is not the gate's own: refused, and the free end moves to the drop.
    let at = Some(gremlin_core::flow::Place { x: 400, y: 500 });
    assert_eq!(
        ed.reconnect_leader_end("s1/into-mode", "input", "s1/claim", "", at),
        INTO_MODE
    );
    assert_eq!(
        ed.reconnect_leader_end("s1/into-mode", "input", "t1", "", None),
        INTO_MODE
    );
    assert_eq!(
        ed.reconnect_leader_end("s1/into-mode", "input", "s1/mode", "", None),
        ""
    );
    assert_eq!(cut_of(&env, "s1"), None);
}

/// 35 a, 37 a: Delete Leader takes the gate leader to Gone (not listed, the path cut); drawing it
/// again from the right ends brings it back; a second draw says it has one; a Delete is one
/// Wiring step "Delete leader".
#[test]
fn a_gate_leader_is_deleted_and_drawn_again() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.delete_leaders("s1/into-claim"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Delete leader"));
    assert!(leader(&chart(&ed), "s1/into-claim").is_none());
    assert_eq!(cut_of(&env, "s1"), Some(Gate::Claim));
    assert_eq!(draw(&mut ed, "s1/mode", "", "s1/claim"), "");
    assert_eq!(
        undo_label(&env).as_deref(),
        Some("Draw leader Mode gate → Claim gate")
    );
    assert!(leader(&chart(&ed), "s1/into-claim").is_some());
    assert_eq!(cut_of(&env, "s1"), None);
    assert_eq!(draw(&mut ed, "s1/mode", "", "s1/claim"), HAS_LEADER);
}

/// 40 a, 16 S71: a path whose every output is an Xbox output has no Claim gate, so the chart
/// lists no leader into one and a draw of it is refused with the sentence, making no step.
/// Fails on the old code: a Claim gate leader was drawn on any path.
#[test]
fn a_path_with_no_claim_gate_draws_no_leader_into_one() {
    let xbox = PROFILE
        .replace(
            r#"<connect id="c1" to="t1"/>"#,
            r#"<connect id="c1" to="xb1"/>"#,
        )
        .replace(
            "<library>",
            r#"<library>
        <action id="xb1" type="map-to-xbox">
            <property type="int"><name>xbox-pad</name><value>1</value></property>
        </action>"#,
        );
    let env = fake_on(&xbox, Vec::new(), None);
    let mut ed = editor(&env);
    assert!(leader(&chart(&ed), "s1/into-mode").is_some());
    assert!(leader(&chart(&ed), "s1/into-claim").is_none());
    let before = undo_label(&env);
    assert_eq!(draw(&mut ed, "s1/mode", "", "s1/claim"), NO_CLAIM);
    assert_eq!(undo_label(&env), before, "a refused draw makes no step");
}

/// 37 a: a path goes through its gates. A draw from the control to the Claim gate or to a box, or
/// from the Mode gate to a box while a Claim gate follows, is refused with the sentence; a draw
/// into a gate from anything but its own source says whose it is; the last gate's out point is
/// the start of an ordinary connection, which is still from the control.
#[test]
fn a_draw_never_skips_a_gate() {
    let env = fake();
    let mut ed = editor(&env);
    let before = undo_label(&env);
    let args = |from: &str, to: &str| json!({"from_box": from, "to_box": to}).to_string();
    assert_eq!(ed.draw_leader(&args("s1", "s1/claim")), PAST_GATES);
    assert_eq!(ed.draw_leader(&args("s1", "k1")), PAST_GATES);
    assert_eq!(ed.draw_leader(&args("s1/mode", "k1")), PAST_GATES);
    assert_eq!(ed.draw_leader(&args("t1", "s1/mode")), INTO_MODE);
    assert_eq!(ed.draw_leader(&args("s2", "s1/mode")), INTO_MODE);
    assert_eq!(ed.draw_leader(&args("s1/mode", "s2/claim")), INTO_CLAIM);
    assert_eq!(undo_label(&env), before, "none of them made a step");
    assert_eq!(last_gate(&ed, "s1"), "s1/claim");
    assert_eq!(draw(&mut ed, "s1", "", "k1"), "");
    let id = env.with_model(|m| {
        FlowGraph::of(m.document())
            .outs("s1")
            .iter()
            .find(|c| c.to == "k1")
            .map(|c| c.id.clone())
    });
    assert!(id.is_some(), "the connection is from the control, s1");
}

/// 16 S92, S93: detaching or deleting a gate leader is Wiring (refused while the profile runs); a
/// look, a spine and a free end's move are layout and work while it runs.
#[test]
fn gate_leader_wiring_waits_for_the_run_and_looks_do_not() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.move_leader_end("s1/into-claim", "output", 700, 80), "");
    set_running(&env, true);
    assert_eq!(
        ed.detach_leader_end("s1/into-mode", "output"),
        "The profile is running."
    );
    assert_eq!(ed.delete_leaders("s1/into-mode"), "The profile is running.");
    assert_eq!(ed.move_leader_end("s1/into-claim", "output", 720, 90), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Move leader end"));
    assert_eq!(
        ed.set_leader_style("s1/into-mode", r##"{"color": "#ffa500"}"##),
        ""
    );
    assert_eq!(undo_label(&env).as_deref(), Some("Leader color"));
    set_running(&env, false);
    let chart_after = chart(&ed);
    assert_eq!(
        leader(&chart_after, "s1/into-mode").unwrap()["style"]["color"],
        "#ffa500"
    );
}

/// 35 a: a gate leader takes spines, shapes, Copy and Paste Format like any leader, on its own
/// look (`set_gate_look`), one Move step each.
#[test]
fn a_gate_leader_takes_spines_and_formats() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.add_spine("s1/into-mode", 0, "straight", 300, 40), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Add spine"));
    let after = chart(&ed);
    assert_eq!(
        leader(&after, "s1/into-mode").unwrap()["spines"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(ed.move_spine("s1/into-mode", 0, 310, 50), "");
    assert_eq!(ed.set_leader_shape("s1/into-mode", -1, "curved"), "");
    assert_eq!(ed.copy_leader_format("s1/into-mode"), "");
    assert_eq!(ed.paste_leader_format("s1/into-claim"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Paste format"));
    let after = chart(&ed);
    assert_eq!(leader(&after, "s1/into-claim").unwrap()["first"], "curved");
    assert_eq!(ed.delete_spine("s1/into-mode", 0), "");
    assert_eq!(ed.clear_spines("s1/into-mode"), "");
    assert_eq!(
        leader(&chart(&ed), "s1/into-mode").unwrap()["spines"],
        json!([])
    );
}

/// A mixed list: Delete Leader on a gate leader and an ordinary one is one step.
#[test]
fn a_delete_of_a_gate_leader_and_a_connection_is_one_step() {
    let env = fake();
    let mut ed = editor(&env);
    assert_eq!(ed.delete_leaders("s1/into-mode,c1"), "");
    assert_eq!(undo_label(&env).as_deref(), Some("Delete 2 leaders"));
    let after = chart(&ed);
    assert!(leader(&after, "s1/into-mode").is_none());
    assert!(leader(&after, "c1").is_none());
    assert_eq!(ed.undo(), "");
    let back = chart(&ed);
    assert!(leader(&back, "s1/into-mode").is_some() && leader(&back, "c1").is_some());
}

/// LG5 (47 a): a control's chip is its full name as its row shows it, a box's its short kind and
/// key detail; a gate keeps its title (it has none here).
#[test]
fn a_start_and_a_box_carry_their_chip_text() {
    let env = fake();
    let ed = editor(&env);
    let chart = chart(&ed);
    let start = binding(&chart, "s1");
    assert_eq!(start["chip"], start["control"]["label"]);
    let boxes = chart["boxes"].as_array().unwrap();
    let k1 = boxes.iter().find(|b| b["id"] == "k1").unwrap();
    assert!(k1["chip"].as_str().is_some_and(|c| !c.is_empty()), "{k1}");
}
