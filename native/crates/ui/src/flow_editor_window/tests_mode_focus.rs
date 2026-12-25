// SPDX-License-Identifier: GPL-3.0-only

//! View > Show Only a Mode (the Show Only a Mode statement, D-16-MODE-DIM; MODEFILTER-CONTRACT
//! 1, 3, 5 and 7 tests 1-3) through the window's real chart path: `set_mode_focus`,
//! `chart_json`, `select_area`, `select_all`, `refresh`, `status_json`, Tidy and the box calls.
//! Every test fails on the old code: `set_mode_focus`, `mode_focus` and the chart's `modeFocus`
//! and `dim` do not exist.

use std::collections::BTreeSet;

use serde_json::{json, Value};

use super::tests::{editor, fake_on, parsed, PROFILE, STICK};
use super::tests_central::{self as central, Path, JOIN_ALL};
use super::FlowEditor;

/// The shared profile: the fake's, plus Combat's Button 2 (s3) also connecting to Key A (k1),
/// which Default's Button 1 reaches through Tempo, so k1 is reached by both modes.
fn shared_profile() -> String {
    let text = PROFILE.replace(
        r#"<connect id="c5" to="st1"/>"#,
        r#"<connect id="c5" to="st1"/><connect id="c9" to="k1"/>"#,
    );
    assert_ne!(text, PROFILE);
    text
}

fn shared() -> (std::sync::Arc<super::tests::Fake>, FlowEditor) {
    let env = fake_on(&shared_profile(), Vec::new(), None);
    let ed = editor(&env);
    (env, ed)
}

fn chart(ed: &FlowEditor) -> Value {
    parsed(&ed.chart_json())
}

/// The ids of the entries of `list` in `chart` that are `dim`, by `key` (`start`, `id`).
fn dim_of(chart: &Value, list: &str, key: &str) -> BTreeSet<String> {
    chart[list]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|e| e["dim"] == true)
        .map(|e| e[key].as_str().unwrap_or_default().to_owned())
        .collect()
}

fn set(ids: &[&str]) -> BTreeSet<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// The chart without the mode filter's own fields.
fn plain(chart: &Value) -> Value {
    let mut copy = chart.clone();
    strip(&mut copy);
    copy
}

fn strip(value: &mut Value) {
    match value {
        Value::Object(map) => {
            map.remove("dim");
            map.remove("modeFocus");
            map.values_mut().for_each(strip);
        }
        Value::Array(list) => list.iter_mut().for_each(strip),
        _ => {}
    }
}

/// Contract 7 test 1: Combat chosen, Default's control boxes, boxes and lines are faint; Combat's
/// are not; the box both modes reach (Key A) stays normal; the chip of the chosen mode stays
/// normal; nothing else about the chart changes (places and `bounds` equal All Modes').
#[test]
fn choosing_a_mode_dims_every_other_modes_items_and_nothing_else() {
    let (_env, mut ed) = shared();
    let all = chart(&ed);
    assert_eq!(all["modeFocus"], "");
    assert!(dim_of(&all, "bindings", "start").is_empty(), "{all}");
    assert_eq!(ed.set_mode_focus("Combat"), "");
    assert_eq!(ed.mode_focus(), "Combat");
    let chart = chart(&ed);
    assert_eq!(chart["modeFocus"], "Combat");
    assert_eq!(dim_of(&chart, "bindings", "start"), set(&["s1", "s2"]));
    assert_eq!(dim_of(&chart, "boxes", "id"), set(&["t1", "k2", "rc1"]));
    assert_eq!(
        dim_of(&chart, "leaders", "id"),
        set(&[
            "c1",
            "c2",
            "c3",
            "c4",
            "s1/into-mode",
            "s1/into-claim",
            "s2/into-mode",
            "s2/into-claim"
        ]),
        "a line into a dim item is faint (the gate leaders of Default's paths too); Combat's lines and the line into the shared box are not"
    );
    assert!(
        chart["modes"][1]["inherited"].get("dim").is_none(),
        "{chart}"
    );
    assert_eq!(plain(&chart), plain(&all), "dim is not layout");
    assert_eq!(chart["bounds"], all["bounds"]);
}

/// The other way: Default chosen, Combat's items, its chip and its gates are faint, and the
/// shared box is still normal (Default reaches it too).
#[test]
fn the_other_mode_dims_its_chip_and_gates_and_the_shared_box_stays_normal() {
    let (_env, mut ed) = shared();
    assert_eq!(ed.set_mode_focus("Default"), "");
    let chart = chart(&ed);
    assert_eq!(dim_of(&chart, "bindings", "start"), set(&["s3"]));
    assert_eq!(dim_of(&chart, "boxes", "id"), set(&["st1"]));
    assert_eq!(
        dim_of(&chart, "leaders", "id"),
        set(&["c5", "c9", "s3/into-mode", "s3/into-claim"])
    );
    assert_eq!(chart["modes"][1]["inherited"]["dim"], true, "{chart}");
    assert!(chart["modes"][0].get("dim").is_none());
    let dim = ed.with_chart(|c| c.dim.clone()).unwrap();
    for id in ["s3", "s3/mode", "inherited/Combat", "st1", "c5"] {
        assert!(dim.contains(id), "{id} is dim: {dim:?}");
    }
    for id in ["s1", "s1/mode", "k1"] {
        assert!(!dim.contains(id), "{id} is normal: {dim:?}");
    }
}

/// All Modes ("") ends it: nothing is dim and `modeFocus` is "".
#[test]
fn all_modes_clears_the_choice() {
    let (_env, mut ed) = shared();
    assert_eq!(ed.set_mode_focus("Combat"), "");
    assert_eq!(ed.set_mode_focus(""), "");
    let chart = chart(&ed);
    assert_eq!(chart["modeFocus"], "");
    assert_eq!(ed.mode_focus(), "");
    assert!(dim_of(&chart, "boxes", "id").is_empty());
    assert!(ed.with_chart(|c| c.dim.is_empty()).unwrap());
    assert_eq!(ed.undo_text(), "Undo", "a view state: no Undo step");
}

/// The gates drawn once: a central gate is faint with its mode.
#[test]
fn a_central_gate_is_dim_with_its_mode() {
    let paths = [
        Path("s1", STICK, "Default", 1),
        Path("s2", STICK, "Default", 2),
        Path("s3", STICK, "Combat", 3),
        Path("s4", STICK, "Combat", 4),
    ];
    let env = central::env_with(&paths, "Default", JOIN_ALL);
    let mut ed = central::editor(&env);
    assert_eq!(ed.set_mode_focus("Combat"), "");
    let chart = central::chart_of(&ed);
    let modes: Vec<&str> = chart["modes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["mode"].as_str().unwrap())
        .collect();
    let gates = chart["central"].as_array().unwrap();
    assert!(!gates.is_empty(), "{chart}");
    for gate in gates {
        let mode = modes[gate["mode"].as_u64().unwrap() as usize];
        assert_eq!(gate["dim"] == true, mode != "Combat", "{gate}");
    }
    assert!(gates.iter().any(|g| g["dim"] == true));
    assert!(gates.iter().any(|g| g.get("dim").is_none()));
}

/// A central box of another mode is dim by its item id (`central/<id>`, 16 S72, question 37 a),
/// so a choice made while it is selected, Select All and an area over it all leave it out. Fails
/// when dim.rs names it by its bare id (`jm-default`), which no selection holds: the faint box
/// stays selected, and Select All and the area take it.
#[test]
fn a_dim_central_box_is_left_out_of_every_selection() {
    let default_mode = "central/jm-default".to_owned();
    let combat_mode = "central/jm-combat".to_owned();
    let paths = [
        Path("s1", STICK, "Default", 1),
        Path("s2", STICK, "Default", 2),
        Path("s3", STICK, "Combat", 3),
        Path("s4", STICK, "Combat", 4),
    ];
    let env = central::env_with(&paths, "Default", JOIN_ALL);
    let mut ed = central::editor(&env);
    assert_eq!(ed.select_all(), "");
    let all = ed.selection().boxes.clone();
    assert!(all.contains(&default_mode), "{all:?}");
    assert!(all.contains(&combat_mode), "{all:?}");

    assert_eq!(ed.set_mode_focus("Combat"), "");
    let kept = ed.selection().boxes.clone();
    assert!(
        !kept.contains(&default_mode),
        "what turns dim leaves the selection: {kept:?}"
    );
    assert!(kept.contains(&combat_mode), "{kept:?}");

    assert_eq!(ed.select_all(), "");
    let all = ed.selection().boxes.clone();
    assert!(!all.contains(&default_mode), "{all:?}");
    assert!(all.contains(&combat_mode), "{all:?}");

    let gate = central::only(&central::lane(&central::chart_of(&ed), "Default"), "mode").clone();
    assert_eq!(gate["dim"], true, "{gate}");
    let at = central::place(&gate["place"]);
    let size = |k: &str| i32::try_from(gate["size"][k].as_i64().expect("a size")).unwrap();
    assert_eq!(
        ed.select_area(at.x - 2, at.y - 2, size("w") + 4, size("h") + 4),
        ""
    );
    let area = ed.selection().boxes.clone();
    assert!(!area.contains(&default_mode), "{area:?}");
}

/// Contract 7 test 2: a mode the profile lacks is `not_found` and changes nothing; a mode
/// renamed or removed ends with All Modes (no error), nothing dim.
#[test]
fn a_mode_the_profile_lacks_is_not_found_and_a_lost_mode_clears() {
    let (env, mut ed) = shared();
    let answer = parsed(&ed.set_mode_focus("Nope"));
    assert_eq!(
        answer,
        json!({"error": "No mode Nope.", "code": "not_found"})
    );
    assert_eq!(ed.mode_focus(), "");
    assert_eq!(chart(&ed)["modeFocus"], "");
    assert_eq!(ed.set_mode_focus("Combat"), "");
    assert_eq!(parsed(&ed.set_mode_focus("Nope"))["code"], "not_found");
    assert_eq!(
        ed.mode_focus(),
        "Combat",
        "a refused choice changes nothing"
    );
    env.with_model(|m| m.rename_mode("Combat", "Strike"))
        .unwrap();
    ed.refresh();
    assert_eq!(ed.mode_focus(), "");
    let after = chart(&ed);
    assert_eq!(after["modeFocus"], "");
    assert!(dim_of(&after, "boxes", "id").is_empty());
    assert_eq!(ed.set_mode_focus("Strike"), "");
    env.with_model(|m| m.delete_mode("Strike")).unwrap();
    ed.refresh();
    assert_eq!(ed.mode_focus(), "");
}

/// Contract 7 test 3: the items that turn faint leave the selection at once; the others stay.
#[test]
fn a_selection_loses_the_items_that_turn_faint() {
    let (_env, mut ed) = shared();
    assert_eq!(ed.select_box("k2", false), "");
    assert_eq!(ed.select_box("st1", true), "");
    assert_eq!(ed.select_box("k1", true), "");
    assert_eq!(ed.selection().boxes.len(), 3);
    assert_eq!(ed.set_mode_focus("Combat"), "");
    assert_eq!(ed.selection().boxes, ["st1", "k1"]);
    assert_eq!(ed.set_mode_focus("Default"), "");
    assert_eq!(ed.selection().boxes, ["k1"]);
}

/// Select All and a dragged area take no faint item or faint line (they cannot be selected).
#[test]
fn select_all_and_area_skip_faint_items() {
    let (_env, mut ed) = shared();
    assert_eq!(ed.set_mode_focus("Combat"), "");
    assert_eq!(ed.select_all(), "");
    let normal = ["inherited/Combat", "k1", "s3", "s3/claim", "s3/mode", "st1"];
    let picked = ed.selection().clone();
    for id in &picked.boxes {
        assert!(
            !["s1", "s2", "t1", "k2", "rc1"].contains(&id.as_str()),
            "{id}"
        );
    }
    assert!(
        picked.boxes.contains(&"st1".to_owned()),
        "{:?}",
        picked.boxes
    );
    assert!(picked.boxes.contains(&"s3".to_owned()));
    assert!(picked
        .boxes
        .iter()
        .all(|id| normal.contains(&id.as_str()) || id.starts_with("s3/")));
    for id in &picked.leaders {
        assert!(!["c1", "c2", "c3", "c4"].contains(&id.as_str()), "{id}");
    }
    assert_eq!(ed.select_none(), "");
    assert_eq!(ed.select_area(-5000, -5000, 20000, 20000), "");
    assert_eq!(
        ed.selection(),
        &picked,
        "the area over everything picks what Select All does"
    );
    assert_eq!(ed.set_mode_focus(""), "");
    assert_eq!(ed.select_all(), "");
    assert!(
        ed.selection().boxes.contains(&"k2".to_owned()),
        "All Modes selects every item"
    );
}

/// Contract 3 questions 2 a and 3 a: the control API still acts on a faint box, and Tidy
/// Everything lays out the faint items too, so the picture is the same as without the choice.
#[test]
fn the_api_acts_on_a_faint_box_and_tidy_everything_includes_it() {
    let (_env, mut ed) = shared();
    assert_eq!(ed.set_mode_focus("Combat"), "");
    assert_eq!(ed.move_box("k2", 900, 700), "", "k2 is faint");
    assert_eq!(ed.undo_text(), "Undo Move Key A");
    assert_eq!(ed.undo(), "");
    assert_eq!(
        ed.delete_box("k2"),
        "",
        "a faint box can be deleted by the API"
    );
    assert_eq!(ed.undo(), "");

    assert_eq!(ed.move_box("k2", 900, 700), "");
    assert_eq!(ed.tidy_everything(), "");
    let focused = places_of(&ed);
    assert_eq!(ed.undo(), "");
    assert_eq!(ed.set_mode_focus(""), "");
    assert_eq!(ed.tidy_everything(), "");
    assert_eq!(
        places_of(&ed),
        focused,
        "Tidy Everything tidies faint items too"
    );
    assert_ne!(focused["k2"], json!({"x": 900, "y": 700}), "k2 was tidied");
}

fn places_of(ed: &FlowEditor) -> Value {
    let chart = chart(ed);
    let mut out = serde_json::Map::new();
    for b in chart["boxes"].as_array().unwrap() {
        out.insert(b["id"].as_str().unwrap().to_owned(), b["place"].clone());
    }
    Value::Object(out)
}

/// 39 a: the status bar keeps its text and adds " · <mode> only, other modes dimmed".
#[test]
fn the_status_bar_says_which_mode_is_shown_alone() {
    let (_env, mut ed) = shared();
    let before = parsed(&ed.status_json())["shown"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(!before.contains("only"), "{before}");
    assert_eq!(ed.set_mode_focus("Combat"), "");
    let shown = parsed(&ed.status_json())["shown"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(shown, format!("{before} · Combat only, other modes dimmed"));
    assert_eq!(ed.set_mode_focus(""), "");
    assert_eq!(parsed(&ed.status_json())["shown"], before.as_str());
}

/// Contract 3 question 1 a: Show Everything leaves the mode choice as it is.
#[test]
fn show_everything_leaves_the_mode_choice() {
    let (_env, mut ed) = shared();
    assert_eq!(ed.set_mode_focus("Combat"), "");
    ed.show_control(STICK, "button 2", "Combat");
    assert_eq!(ed.mode_focus(), "Combat", "picking a control keeps it");
    assert_eq!(ed.show_everything(), "");
    assert_eq!(ed.mode_focus(), "Combat");
    assert_eq!(chart(&ed)["modeFocus"], "Combat");
}

/// The control API still acts on a faint item (user 26 a): a faint line is selected by its id like
/// a faint box is, and Select All afterwards still skips it.
#[test]
fn a_faint_connection_can_be_selected_by_id_but_select_all_skips_it() {
    let (_env, mut ed) = shared();
    assert_eq!(ed.set_mode_focus("Combat"), "");
    assert_eq!(ed.select_leader("c1", -1), "", "c1 (s1 to t1) is faint");
    assert_eq!(ed.selection().leaders, ["c1"]);
    assert_eq!(ed.select_leader("nope", -1), "No leader is named nope.");
    assert_eq!(ed.select_all(), "");
    assert!(!ed.selection().leaders.contains(&"c1".to_owned()));
    assert!(ed.selection().leaders.contains(&"c5".to_owned()));
}
