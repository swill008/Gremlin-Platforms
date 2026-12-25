// SPDX-License-Identifier: GPL-3.0-only

//! A central box only when the person makes one (16 S70; the user, 2026-12-24: "Gates stay one
//! per path, as in Stage 1, and can be moved. Right-clicking a Mode or Claim gate offers Make a
//! Central Box, which joins every path in that lane that passes the same gate. Right-clicking
//! the central box offers Split into Gates, which puts them back. Your choice is saved with the
//! profile's layout, and nothing combines on its own."; and on the Pause gate: "yes, add the
//! Pause central box after the Claim box"), through the window's real chart path.
//!
//! The first three use only `chart_json` and fail on the code that drew a central box for every
//! gate two paths pass (16 S70 before): it drew them with nothing joined, a Claim gate drawn
//! once beside a joined Mode gate, and a Pause gate drawn once for every device's paths. The
//! others use `join_central`, `split_central` and `move_central`, which it doesn't have.

use gremlin_core::flow::Place;
use gremlin_core::flow_layout::joined::joined_of;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

use crate::backends::flow_editor::{LiveNews, Stamp};

use super::tests_central::{
    binding, bindings, chart_of, editor, env_with, gates, lane, only, place, row_starts, Path, SIX,
    STICK, THROTTLE,
};

fn mode_only() -> String {
    r#"
    <flow-layout>
        <central-box id="jm" mode="Default" gate="mode"/>
    </flow-layout>"#
        .to_owned()
}

fn stick_claim() -> String {
    format!(
        r#"
    <flow-layout>
        <central-box id="jc" mode="Default" gate="claim" device="{STICK}"/>
    </flow-layout>"#
    )
}

/// Six of the stick's paths and two of the throttle's in Default.
fn eight() -> Vec<Path> {
    let mut paths = SIX.to_vec();
    paths.push(Path("t1", THROTTLE, "Default", 1));
    paths.push(Path("t2", THROTTLE, "Default", 2));
    paths
}

fn kinds(b: &Value, key: &str) -> Vec<String> {
    b[key]
        .as_object()
        .map(|o| o.keys().cloned().collect())
        .unwrap_or_default()
}

/// Nothing joined: every path keeps its own Mode and Claim gate, and while paused its own Pause
/// gate; no gate is drawn once. Fails on the old code: it drew a Mode and a Claim gate once.
#[test]
fn with_nothing_joined_every_binding_keeps_its_own_gates() {
    let env = env_with(&eight(), "Default", "");
    let ed = editor(&env);
    let default = &lane(&chart_of(&ed), "Default");
    assert!(
        default["central"].as_array().is_some_and(Vec::is_empty),
        "{default}"
    );
    for b in bindings(default) {
        assert!(b.get("through").is_none(), "{b}");
        let own = kinds(b, "gate_places");
        assert!(
            own.contains(&"mode".to_owned()) && own.contains(&"claim".to_owned()),
            "{b}"
        );
    }
    env.paused.store(true, Ordering::SeqCst);
    let default = &lane(&chart_of(&ed), "Default");
    assert!(
        default["central"].as_array().is_some_and(Vec::is_empty),
        "{default}"
    );
    for b in bindings(default) {
        assert!(kinds(b, "gate_places").contains(&"pause".to_owned()), "{b}");
    }
}

/// A joined Mode gate is drawn once for the lane's paths; the Claim gates stay on their paths.
/// Fails on the old code: it also drew a Claim gate once for each device.
#[test]
fn a_joined_mode_gate_keeps_the_claim_gates_on_their_paths() {
    let env = env_with(&eight(), "Default", &mode_only());
    let ed = editor(&env);
    let default = &lane(&chart_of(&ed), "Default");
    let mode = only(default, "mode");
    assert_eq!(mode["id"], "jm");
    assert_eq!(row_starts(mode).len(), 8);
    assert!(gates(default, "claim").is_empty(), "{default}");
    for b in bindings(default) {
        assert_eq!(kinds(b, "gate_places"), ["claim"], "{b}");
        assert_eq!(b["joinable"], json!(["claim"]), "{b}");
    }
}

/// While paused, the joined Claim gate of the stick gets a Pause gate drawn once right after it
/// for its six paths; the throttle's paths, in no Claim gate drawn once, keep their own Pause
/// gates. Fails on the old code: it drew a Pause gate once for the throttle's two paths too.
#[test]
fn paused_a_joined_claim_box_gets_its_pause_box_and_the_rest_their_own() {
    let env = env_with(&eight(), "Default", &stick_claim());
    env.paused.store(true, Ordering::SeqCst);
    let ed = editor(&env);
    let default = &lane(&chart_of(&ed), "Default");
    let claim = only(default, "claim");
    let pause = only(default, "pause");
    assert_eq!(row_starts(pause), row_starts(claim));
    assert_eq!(pause["device"], STICK);
    assert_eq!(pause["id"], "jc");
    assert_eq!(
        place(&pause["place"]),
        Place {
            x: place(&claim["place"]).x + gremlin_core::flow_layout::COLUMN,
            y: place(&claim["place"]).y
        }
    );
    assert!(gates(default, "mode").is_empty());
    for start in ["t1", "t2"] {
        let b = binding(default, start);
        assert!(kinds(b, "gate_places").contains(&"pause".to_owned()), "{b}");
        assert!(b.get("through").is_none(), "{b}");
    }
}

/// Make a Central Box on a path's Mode gate joins every path of the lane, as one step named
/// "Make a Central Box", saved in the profile's `<flow-layout>` where the gates' rules draw it
/// (a world point: its drawn place, D-16-WORLD-CANVAS); Split into Gates puts the paths'
/// own gates back, as one step; Undo brings the box back.
#[test]
fn make_a_central_box_and_split_it_into_gates() {
    let env = env_with(&SIX, "Default", "");
    let mut ed = editor(&env);
    let before = &lane(&chart_of(&ed), "Default");
    assert_eq!(binding(before, "s3")["joinable"], json!(["mode", "claim"]));
    let answer: Value = serde_json::from_str(&ed.join_central("s3", "mode")).expect("JSON");
    let id = answer["central"].as_str().expect("an id").to_owned();
    assert_eq!(ed.undo_text(), "Undo Make a Central Box");
    let default = &lane(&chart_of(&ed), "Default");
    let mode = only(default, "mode");
    assert_eq!(mode["id"], id.as_str());
    assert_eq!(row_starts(mode), ["s1", "s2", "s3", "s4", "s5", "s6"]);
    assert!(gates(default, "claim").is_empty());
    assert_eq!(binding(default, "s3")["joinable"], json!(["claim"]));

    // The same place as a joined gate with none saved: the rules' place, as a world point.
    let ruled = env_with(&SIX, "Default", &mode_only());
    let ruled_mode = only(&lane(&chart_of(&editor(&ruled)), "Default"), "mode").clone();
    assert_eq!(mode["place"], ruled_mode["place"]);
    let drawn = place(&mode["place"]);
    assert!(
        mode.get("origin").is_none(),
        "a world point needs no origin: {mode}"
    );
    let saved = joined_of(env.model.lock().unwrap().document());
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].place, Some(drawn));

    assert_eq!(ed.split_central(&id), "");
    assert_eq!(ed.undo_text(), "Undo Split into Gates");
    let default = &lane(&chart_of(&ed), "Default");
    assert!(
        default["central"].as_array().is_some_and(Vec::is_empty),
        "{default}"
    );
    assert!(joined_of(env.model.lock().unwrap().document()).is_empty());
    assert_eq!(env.model.lock().unwrap().document().flow_layout, None);
    ed.undo();
    assert_eq!(
        only(&lane(&chart_of(&ed), "Default"), "mode")["id"],
        id.as_str()
    );
}

/// Make a Central Box on a Claim gate joins that device's paths of the lane only.
#[test]
fn a_claim_box_joins_its_devices_paths() {
    let env = env_with(&eight(), "Default", "");
    let mut ed = editor(&env);
    let answer: Value = serde_json::from_str(&ed.join_central("t1", "claim")).expect("JSON");
    assert!(answer["central"].is_string(), "{answer}");
    let default = &lane(&chart_of(&ed), "Default");
    let claim = only(default, "claim");
    assert_eq!(claim["device"], THROTTLE);
    assert_eq!(row_starts(claim), ["t1", "t2"]);
    assert!(gates(default, "mode").is_empty());
    assert!(kinds(binding(default, "s1"), "gate_places").contains(&"claim".to_owned()));
}

/// Make a Central Box is refused where no other drawn path of the lane passes the gate, on a
/// gate already drawn once, and on any gate but Mode or Claim; nothing changes.
#[test]
fn make_a_central_box_needs_another_path_at_the_same_gate() {
    let env = env_with(
        &[
            Path("s1", STICK, "Default", 1),
            Path("t1", THROTTLE, "Default", 1),
        ],
        "Default",
        "",
    );
    let mut ed = editor(&env);
    let none = "No other path in this mode passes this gate.";
    assert_eq!(ed.join_central("s1", "claim"), none);
    assert_eq!(
        binding(&lane(&chart_of(&ed), "Default"), "s1")["joinable"],
        json!(["mode"])
    );
    assert!(ed.join_central("s1", "mode").contains("central"));
    assert_eq!(ed.join_central("t1", "mode"), none);
    assert_ne!(ed.join_central("s1", "pause"), "");
    assert_eq!(joined_of(env.model.lock().unwrap().document()).len(), 1);
}

/// A central box moves like any item: `central.move` takes its world point (its drawn place, as
/// the canvas sends it, D-16-WORLD-CANVAS), saves it as one step "Move Central Box", and the
/// chart draws it there; a move while the profile runs is allowed, as a box's is.
#[test]
fn a_moved_central_box_is_saved_as_a_world_point_and_drawn_there() {
    let env = env_with(&SIX, "Default", "");
    let mut ed = editor(&env);
    let answer: Value = serde_json::from_str(&ed.join_central("s1", "mode")).expect("JSON");
    let id = answer["central"].as_str().unwrap().to_owned();
    let mode = only(&lane(&chart_of(&ed), "Default"), "mode").clone();
    let drawn = place(&mode["place"]);
    env.running.store(true, Ordering::SeqCst);
    let world = Place {
        x: drawn.x + 40,
        y: drawn.y + 20,
    };
    assert_eq!(ed.move_central(&id, world.x, world.y), "");
    assert_eq!(ed.undo_text(), "Undo Move Central Box");
    let moved = only(&lane(&chart_of(&ed), "Default"), "mode").clone();
    assert_eq!(
        place(&moved["place"]),
        Place {
            x: drawn.x + 40,
            y: drawn.y + 20
        }
    );
    assert_eq!(
        joined_of(env.model.lock().unwrap().document())[0].place,
        Some(world)
    );
    assert_ne!(ed.move_central("nope", 0, 0), "");
}

/// Why the first end-to-end run drew no central box (a guard of today's rule, passes as it
/// is): the editor opened on one control (Show Only the Picked Control, as `window.open` with a
/// control does) draws that control's one path, and a joined gate is drawn once only while two
/// or more of its paths are drawn, so the path keeps its own gates; Show Everything draws the
/// joined boxes. The view is set as Show Only the Picked Control leaves it (`View::Control`),
/// not through `show_control`: that looks the control up in the Setup tree, which lists only
/// the controls an input module claims (03 S13), and this is a test of the chart, not of the
/// tree (this fixture's program side has no input modules).
#[test]
fn one_controls_view_draws_its_own_gates_and_everything_the_central_box() {
    let env = env_with(&eight(), "Default", &mode_only());
    let mut ed = editor(&env);
    ed.view = super::View::Control {
        device: STICK.to_owned(),
        control: "button 1".to_owned(),
    };
    ed.refresh();
    let one = lane(&chart_of(&ed), "Default");
    assert!(
        one["central"].as_array().is_some_and(Vec::is_empty),
        "{one}"
    );
    assert_eq!(bindings(&one).len(), 1, "{one}");
    assert!(kinds(binding(&one, "s1"), "gate_places").contains(&"mode".to_owned()));
    assert_eq!(ed.show_everything(), "");
    let all = lane(&chart_of(&ed), "Default");
    assert_eq!(row_starts(only(&all, "mode")).len(), 8, "{all}");
}

/// The chart the window reads after a Pause with no press shows the Pause box: the rules make
/// the chart again for the new run state (`with_chart`). A guard: it passes on ad38974aa too,
/// where the fault was that nothing told the window to read again (next test).
#[test]
fn the_chart_read_after_a_pause_with_no_press_shows_the_pause_box() {
    let env = env_with(&SIX, "Default", &stick_claim());
    let ed = editor(&env);
    env.running.store(true, Ordering::SeqCst);
    assert!(gates(&lane(&chart_of(&ed), "Default"), "pause").is_empty());
    env.paused.store(true, Ordering::SeqCst);
    let paused = lane(&chart_of(&ed), "Default");
    assert_eq!(row_starts(only(&paused, "pause")).len(), 6, "{paused}");
}

/// 16 S75 (the lead: the chart must show Pause and Resume during a Run at once, not at the next
/// press): a Pause or a Resume the chart wasn't made for tells the window to read it again
/// (`live` answers true, the model's `changed`), and the chart then has the Pause box, or no
/// longer has it; news that changes nothing asks for no read. Fails on ad38974aa: there was no
/// `LiveNews::RunState`, and nothing told an open window of a Pause until a press came.
#[test]
fn a_pause_and_a_resume_during_a_run_redraw_the_chart_with_no_press() {
    let env = env_with(&SIX, "Default", &stick_claim());
    let mut ed = editor(&env);
    env.running.store(true, Ordering::SeqCst);
    assert!(gates(&lane(&chart_of(&ed), "Default"), "pause").is_empty());
    assert!(
        !ed.live(LiveNews::RunState, stamp()),
        "nothing changed: no read"
    );
    env.paused.store(true, Ordering::SeqCst);
    assert!(
        ed.live(LiveNews::RunState, stamp()),
        "the Pause asks for a read"
    );
    let paused = lane(&chart_of(&ed), "Default");
    assert_eq!(row_starts(only(&paused, "pause")).len(), 6, "{paused}");
    env.paused.store(false, Ordering::SeqCst);
    assert!(
        ed.live(LiveNews::RunState, stamp()),
        "the Resume asks for a read"
    );
    assert!(gates(&lane(&chart_of(&ed), "Default"), "pause").is_empty());
}

/// A record's time for the news this file sends (the chart's gates ignore it).
fn stamp() -> Stamp {
    Stamp {
        monotonic: std::time::Duration::ZERO,
        wall: std::time::SystemTime::UNIX_EPOCH,
    }
}

/// The lead (2026-12-24): "box.move still accepts a hidden joined path gate's id. Refuse it
/// ("That gate is part of a central box.")": a path's Mode gate joined into a drawn central box
/// has no item of its own, so moving it by its id is refused with that sentence and changes
/// nothing (no step); the same path's Claim gate, not joined, still moves. Fails on 22d5692b0,
/// where the move was taken.
#[test]
fn a_joined_path_gate_is_not_moved_by_its_id() {
    let env = env_with(&eight(), "Default", &mode_only());
    let mut ed = editor(&env);
    let before = env.model.lock().unwrap().document().clone();
    let undo = ed.undo_text();
    assert_eq!(
        ed.move_box("s1/mode", 230, 20),
        "That gate is part of a central box."
    );
    assert_eq!(
        *env.model.lock().unwrap().document(),
        before,
        "nothing changed"
    );
    assert_eq!(ed.undo_text(), undo, "no step");
    assert_eq!(
        ed.move_box("s1/claim", 430, 20),
        "",
        "a gate not joined still moves"
    );
}

/// The check's case: in one control's view (Show Only the Picked Control) the central box isn't
/// drawn, so the path's Mode gate is its own there and moves by its id; the refusal reads the
/// chart's drawn central boxes, not the profile's joined gates. The view is set as Show Only the
/// Picked Control leaves it (the Setup tree lists only claimed controls, 03 S13).
#[test]
fn in_one_controls_view_a_joined_gate_is_the_paths_own_and_moves() {
    let env = env_with(&eight(), "Default", &mode_only());
    let mut ed = editor(&env);
    ed.view = super::View::Control {
        device: STICK.to_owned(),
        control: "button 1".to_owned(),
    };
    ed.refresh();
    let one = lane(&chart_of(&ed), "Default");
    assert!(
        one["central"].as_array().is_some_and(Vec::is_empty),
        "{one}"
    );
    assert_eq!(ed.move_box("s1/mode", 230, 20), "");
    assert_eq!(ed.undo_text(), "Undo Move Mode gate");
}

/// Guard (the lead: "a joined gate gets no per-path item"): with the Mode gate joined, no path
/// of the lane has a Mode gate item of its own in the chart JSON (no `gate_places.mode`) or
/// among the chart's drawn items, while each keeps its own Claim gate item.
#[test]
fn a_joined_gate_has_no_per_path_item() {
    let env = env_with(&eight(), "Default", &mode_only());
    let ed = editor(&env);
    let default = lane(&chart_of(&ed), "Default");
    for b in bindings(&default) {
        assert_eq!(kinds(b, "gate_places"), ["claim"], "{b}");
    }
    let items = ed
        .with_chart(|c| {
            let mode = ["s1", "s2", "t1"].map(|s| c.drawn.contains(&format!("{s}/mode")));
            (mode, c.drawn.contains("s1/claim"))
        })
        .unwrap();
    assert_eq!(items, ([false; 3], true), "the drawn items");
}

/// 16 S70: a gate joined into a central box has no item of its own but is still a box by its id,
/// so `box_named` finds it (it answered `not_found`, the move died before its own refusal) and
/// the move that follows gives the refusal's words. Fails on ff881a065: `box_named("s1/mode")`
/// answered `not_found` because the id is not among the chart's drawn items.
#[test]
fn box_named_finds_a_joined_gate_and_the_move_is_refused_in_its_words() {
    let env = env_with(&eight(), "Default", &mode_only());
    let mut ed = editor(&env);
    let named: serde_json::Value = serde_json::from_str(&ed.box_named("s1/mode")).expect("JSON");
    assert_eq!(named, serde_json::json!({"box": "s1/mode"}));
    assert_eq!(
        ed.move_box("s1/mode", 230, 20),
        "That gate is part of a central box."
    );
}

/// 16 S63 (the one-control view's shown boxes; the user, 2026-12-24: "im looking for a drag/drop
/// and the item to just sit on the map"): a box put at a point while one control is shown is
/// drawn there, in no binding, until it is connected or deleted; deleted, it is gone. Fails on
/// ff881a065: the view of one control walked only the shown starts' paths, so the made box
/// (a lane box with no binding) was left out of the chart.
#[test]
fn a_box_placed_in_one_controls_view_is_drawn_where_it_was_put() {
    let env = env_with(&eight(), "Default", &mode_only());
    let mut ed = editor(&env);
    ed.view = super::View::Control {
        device: STICK.to_owned(),
        control: "button 1".to_owned(),
    };
    ed.refresh();
    let made: serde_json::Value = serde_json::from_str::<Value>(&ed.add_box(
        "map-to-keyboard",
        Some(Place { x: 200, y: 100 }),
        "",
    ))
    .expect("JSON");
    let id = made["box"]
        .as_str()
        .unwrap_or_else(|| panic!("{made}"))
        .to_owned();
    ed.refresh();
    let shown = chart_of(&ed);
    let drawn = shown["boxes"]
        .as_array()
        .and_then(|boxes| boxes.iter().find(|b| b["id"] == id.as_str()))
        .unwrap_or_else(|| panic!("the placed box is not drawn: {shown}"));
    assert_eq!(drawn["place"], serde_json::json!({"x": 200, "y": 100}));
    assert!(ed.with_chart(|c| c.drawn.contains(&id)).unwrap());
    assert_eq!(ed.delete_box(&id), "");
    ed.refresh();
    assert!(
        chart_of(&ed)["boxes"]
            .as_array()
            .is_some_and(|boxes| boxes.iter().all(|b| b["id"] != id.as_str())),
        "deleted, it is gone"
    );
}
