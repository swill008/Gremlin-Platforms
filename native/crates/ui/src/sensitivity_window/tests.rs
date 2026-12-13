// SPDX-License-Identifier: GPL-3.0-only

//! The rules against the real Python `SensitivityWindowModel` (golden.json, written by
//! `testdata/gen_golden.py` over a fake page): every property after every scripted call,
//! the signals counted, the trace lines, and the Basic-to-Bezier curve maths bit for bit.

use super::*;
use serde_json::Value;
use std::cell::Cell;
use std::rc::Rc;

fn golden() -> Value {
    serde_json::from_str(include_str!("testdata/golden.json")).expect("golden.json")
}

/// A float written as Python repr text.
fn num(v: &Value) -> f64 {
    v.as_str()
        .expect("float text")
        .parse::<f64>()
        .expect("float")
}

/// The property raised in Python: the same exception class and text.
fn assert_error(got: PyError, want: &Value, at: &str) {
    assert_eq!(
        want["error"].as_str(),
        Some(got.class()),
        "{at}: Python's exception"
    );
    assert_eq!(
        want["message"].as_str(),
        Some(got.message()),
        "{at}: its text"
    );
}

/// A number in an op: a JSON number, or the text "nan".
fn numv(v: &Value) -> f64 {
    v.as_f64()
        .unwrap_or_else(|| v.as_str().unwrap().parse().unwrap())
}

fn same_float(a: f64, b: f64) -> bool {
    (a.is_nan() && b.is_nan()) || a.to_bits() == b.to_bits()
}

fn floats(v: &Value) -> Vec<f64> {
    v.as_array().expect("list").iter().map(num).collect()
}

struct Harness {
    rules: Rules,
    pressed: Rc<Cell<bool>>,
}

impl Harness {
    fn new() -> Harness {
        let mut rules = Rules::new();
        rules.set_item_present(true);
        let pressed = Rc::new(Cell::new(false));
        let seen = Rc::clone(&pressed);
        rules.set_button_test(Box::new(move |_ident, _works| seen.get()));
        Harness { rules, pressed }
    }

    fn advanced_with(
        &self,
        slot: &str,
        points: Option<&Value>,
        deadzone: Option<&Value>,
    ) -> Advanced {
        let current = self
            .rules
            .advanced(Slot::parse(slot).unwrap())
            .expect("advanced curve")
            .clone();
        let flat: Vec<(f64, f64)> = match points {
            Some(p) => p
                .as_array()
                .unwrap()
                .iter()
                .map(|pt| (numv(&pt[0]), numv(&pt[1])))
                .collect(),
            None => current.points.clone(),
        };
        let dz: [f64; 4] = match deadzone {
            Some(d) => {
                let v: Vec<f64> = d
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|x| x.as_f64().unwrap())
                    .collect();
                [v[0], v[1], v[2], v[3]]
            }
            None => current.deadzone,
        };
        Advanced::new(current.id, dz, &current.curve_kind, flat).expect("curve")
    }

    fn apply(&mut self, op: &Value) {
        let name = op[0].as_str().unwrap();
        let s = |i: usize| op[i].as_str().unwrap_or("");
        match name {
            "take_button" => {
                let id = op[1].as_i64().unwrap();
                let button = self
                    .rules
                    .make_button(&format!("button:{id}"), op[2].as_str().unwrap());
                self.rules.take_button(button);
            }
            "pressed" => {
                self.pressed.set(op[1].as_bool().unwrap());
                self.rules.poll_precision();
            }
            "run" => {
                self.rules.refresh(op[1].as_bool().unwrap(), None);
            }
            "live" => {
                self.rules.set_live(op[1].as_f64().unwrap_or(f64::NAN));
                self.rules.signals.live += 1;
            }
            "flush_live" => self.rules.flush_live(op[1].as_f64().unwrap()),
            "pane" => {
                let on = op[1].as_bool().unwrap();
                self.rules.set_pane_holds(on);
                self.rules.set_pane_held(if on {
                    vec!["parent:axis:1".into()]
                } else {
                    vec![]
                });
            }
            "button_event" => {
                let id = op[1].as_i64().unwrap();
                let is_button = self
                    .rules
                    .button()
                    .is_some_and(|b| b.ident == format!("button:{id}"));
                self.rules.on_button(is_button, op[2].as_bool().unwrap());
            }
            "edit_curve" => {
                let data = self.advanced_with(s(1), Some(&op[2]).filter(|v| !v.is_null()), None);
                self.rules.curve_edited(s(1), data);
            }
            "edit_deadzone" => {
                let data = self.advanced_with(s(1), None, Some(&op[2]));
                self.rules.curve_edited(s(1), data);
            }
            "set_kind" => {
                self.rules.set_kind(s(1), s(2));
            }
            "set_shape" => self.rules.set_shape(s(1)),
            "set_gentle" => self.rules.set_gentle(s(1)),
            "set_gentle_end" => self.rules.set_gentle_end(s(1)),
            "set_normal_curvature" => self.rules.set_normal_curvature(op[1].as_i64().unwrap()),
            "set_normal_output" => self.rules.set_normal_output(op[1].as_i64().unwrap()),
            "set_precision_curvature" => {
                self.rules.set_precision_curvature(op[1].as_i64().unwrap());
            }
            "set_precision_output" => self.rules.set_precision_output(op[1].as_i64().unwrap()),
            "set_precision_on" => self.rules.set_precision_on(op[1].as_bool().unwrap()),
            "set_works" => self.rules.set_works(s(1)),
            "quick_pick" => self.rules.quick_pick(s(1), s(2)),
            "copy_curve" => self.rules.copy_curve(s(1), s(2)),
            "reset_to_linear" => self.rules.reset_to_linear(s(1)),
            "reset_basic_to_default" => self.rules.reset_basic_to_default(s(1)),
            "commit_step" => self.rules.commit_step(),
            "undo" => self.rules.undo(),
            "redo" => self.rules.redo(),
            "clear_history" => self.rules.clear_history(),
            other => panic!("unknown op {other}"),
        }
    }
}

fn check_state(r: &Rules, want: &Value, at: &str) {
    let text = |k: &str| want[k].as_str().unwrap().to_owned();
    let boolean = |k: &str| want[k].as_bool().unwrap();
    assert_eq!(r.shape(), text("shape"), "{at} shape");
    assert_eq!(r.gentle(), text("gentle"), "{at} gentle");
    assert_eq!(r.gentle_end(), text("gentleEnd"), "{at} gentleEnd");
    assert_eq!(
        r.normal_curvature(),
        want["normalCurvature"].as_i64().unwrap(),
        "{at}"
    );
    assert_eq!(
        r.normal_output(),
        want["normalOutput"].as_i64().unwrap(),
        "{at}"
    );
    assert_eq!(
        r.precision_curvature(),
        want["precisionCurvature"].as_i64().unwrap(),
        "{at}"
    );
    assert_eq!(
        r.precision_output(),
        want["precisionOutput"].as_i64().unwrap(),
        "{at}"
    );
    assert_eq!(r.precision_on(), boolean("precisionOn"), "{at} precisionOn");
    assert_eq!(r.works(), text("works"), "{at} works");
    assert_eq!(r.button_text(), text("buttonText"), "{at} buttonText");
    assert_eq!(r.dirty(), boolean("dirty"), "{at} dirty");
    assert_eq!(r.precision_tip(), text("precisionTip"), "{at} precisionTip");
    for (slot, key) in [
        (Slot::Normal, "graphNormal"),
        (Slot::Precision, "graphPrecision"),
    ] {
        match r.graph(slot) {
            Err(e) => assert_error(e, &want[key], &format!("{at} {key}")),
            Ok(got) => {
                let want_graph = floats(&want[key]);
                assert_eq!(got.len(), want_graph.len(), "{at} {key} length");
                for (i, (g, w)) in got.iter().zip(&want_graph).enumerate() {
                    assert!(same_float(*g, *w), "{at} {key}[{i}]: {g:?} != {w:?}");
                }
            }
        }
    }
    let table = &want["stickTable"];
    // The property builds Normal's row first, then Precision's: the first error wins.
    let rows: Result<Vec<Vec<i64>>, PyError> =
        Slot::ALL.iter().map(|s| r.stick_table_values(*s)).collect();
    match rows {
        Err(e) => assert_error(e, table, &format!("{at} stickTable")),
        Ok(rows) => {
            for ((row, slot), got) in table.as_array().unwrap().iter().zip(Slot::ALL).zip(rows) {
                assert_eq!(
                    row["curve"].as_str().unwrap(),
                    slot.name(),
                    "{at} table curve"
                );
                let name = if slot == Slot::Normal {
                    NORMAL_LABEL
                } else {
                    PRECISION_LABEL
                };
                assert_eq!(row["name"].as_str().unwrap(), name, "{at} table name");
                let values: Vec<i64> = row["values"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|v| v.as_i64().unwrap())
                    .collect();
                assert_eq!(got, values, "{at} table {}", slot.name());
            }
        }
    }
    assert_eq!(r.normal_pick(), text("normalPick"), "{at} normalPick");
    assert_eq!(
        r.precision_pick(),
        text("precisionPick"),
        "{at} precisionPick"
    );
    assert_eq!(r.kind(Slot::Normal).name(), text("normalKind"), "{at}");
    assert_eq!(
        r.kind(Slot::Precision).name(),
        text("precisionKind"),
        "{at}"
    );
    assert_eq!(r.can_undo(), boolean("canUndo"), "{at} canUndo");
    assert_eq!(r.can_redo(), boolean("canRedo"), "{at} canRedo");
    assert_eq!(r.can_save(), boolean("canSave"), "{at} canSave");
    assert_eq!(r.save_problem(), text("saveProblem"), "{at} saveProblem");
    assert_eq!(r.running(), boolean("running"), "{at} running");
    assert!(
        same_float(r.live_value(), num(&want["liveValue"])),
        "{at} liveValue"
    );
    assert_eq!(
        r.precision_live(),
        text("precisionLive"),
        "{at} precisionLive"
    );
    assert_eq!(r.previewing(), boolean("previewing"), "{at} previewing");
    match r.output_now() {
        Err(e) => assert_error(e, &want["outputNow"], &format!("{at} outputNow")),
        Ok(got) => assert!(same_float(got, num(&want["outputNow"])), "{at} outputNow"),
    }
    match r.output_tip() {
        Err(e) => assert_error(e, &want["outputTip"], &format!("{at} outputTip")),
        Ok(got) => assert_eq!(got, text("outputTip"), "{at} outputTip"),
    }
    let signals = &want["signals"];
    assert_eq!(
        (r.signals.changed, r.signals.live, r.signals.history),
        (
            signals["changed"].as_u64().unwrap() as u32,
            signals["live"].as_u64().unwrap() as u32,
            signals["history"].as_u64().unwrap() as u32
        ),
        "{at} signals (changed, live, history)"
    );
    let trace: Vec<String> = want["trace"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t.as_str().unwrap().to_owned())
        .collect();
    assert_eq!(r.trace, trace, "{at} trace");
}

#[test]
fn scenarios_match_the_python_model_step_by_step() {
    let g = golden();
    let mut steps_total = 0;
    for scenario in g["scenarios"].as_array().unwrap() {
        let mut h = Harness::new();
        // Python's constructor has made one signal-free base snapshot; the counts the
        // golden records start after construction.
        let name = scenario["name"].as_str().unwrap();
        for (i, step) in scenario["steps"].as_array().unwrap().iter().enumerate() {
            h.apply(&step["op"]);
            check_state(
                &h.rules,
                &step["state"],
                &format!("{name} step {i} {}", step["op"]),
            );
            steps_total += 1;
        }
    }
    assert!(steps_total > 150, "{steps_total} steps");
}

#[test]
fn basic_to_bezier_and_bezier_through_match_python_bit_for_bit() {
    let g = golden();
    let cases = g["beziers"].as_array().unwrap();
    assert!(cases.len() > 100);
    for case in cases {
        let shape = parse_shape(case["shape"].as_str().unwrap()).unwrap();
        let end = parse_gentle_end(case["gentle_end"].as_str().unwrap()).unwrap();
        let curvature = case["curvature"].as_i64().unwrap();
        let output = case["output"].as_i64().unwrap();
        let at = format!("{shape:?} {end:?} {curvature} {output}");
        let (points, slopes) = basic_to_bezier(shape, end, curvature, output);
        let want_points = case["points"].as_array().unwrap();
        assert_eq!(points.len(), want_points.len(), "{at} point count");
        for (p, w) in points.iter().zip(want_points) {
            assert!(
                same_float(p.0, num(&w[0])) && same_float(p.1, num(&w[1])),
                "{at} {p:?} {w}"
            );
        }
        let want_slopes = floats(&case["slopes"]);
        for (s, w) in slopes.iter().zip(&want_slopes) {
            assert!(same_float(*s, *w), "{at} slope {s:?} != {w:?}");
        }
        let flat = bezier_through(&points, &slopes).expect("flat");
        let want_flat = case["flat"].as_array().unwrap();
        assert_eq!(flat.len(), want_flat.len(), "{at} flat count");
        for (p, w) in flat.iter().zip(want_flat) {
            assert!(
                same_float(p.0, num(&w[0])) && same_float(p.1, num(&w[1])),
                "{at} flat {p:?} {w}"
            );
        }
        let data = Advanced::new(1, DEFAULT_DEADZONE, "CubicBezierSpline", flat).expect("curve");
        let want_values = floats(&case["values"]);
        for (i, w) in want_values.iter().enumerate() {
            let x = -1.0 + 2.0 * (i as f64) / 20.0;
            assert!(
                same_float(data.value(x), *w),
                "{at} value at {x}: {:?} != {w:?}",
                data.value(x)
            );
        }
    }
}

#[test]
fn bezier_through_refuses_what_python_raises_on() {
    assert!(bezier_through(&[(0.0, 0.0)], &[1.0]).is_none());
    assert!(bezier_through(&[(0.0, 0.0), (1.0, 1.0)], &[1.0]).is_none());
}

#[test]
fn percent_rounds_half_away_from_zero() {
    assert_eq!(percent(0.125), Ok(13));
    assert_eq!(percent(-0.125), Ok(-13));
    assert_eq!(percent(0.0), Ok(0));
    assert_eq!(percent(-0.004), Ok(0));
    assert_eq!(percent(1.0), Ok(100));
    // int(nan) and int(inf) raise in Python.
    assert_eq!(percent(f64::NAN), Err(PyError::Value));
    assert_eq!(percent(f64::INFINITY), Err(PyError::Overflow));
    assert_eq!(percent(f64::NEG_INFINITY), Err(PyError::Overflow));
}

#[test]
fn pick_names_are_capitalised_like_python() {
    assert_eq!(pick_name((0, 100)), "Linear");
    assert_eq!(pick_name((80, 100)), "Very gentle");
    assert_eq!(pick_name((0, 50)), "Half speed");
    assert_eq!(pick_name((1, 100)), "");
}

#[test]
fn the_undo_stack_keeps_fifty_steps() {
    let mut h = Harness::new();
    for i in 0..60 {
        h.rules.set_normal_curvature(i % 99 + 1);
        h.rules.commit_step();
    }
    let mut steps = 0;
    while h.rules.can_undo() {
        h.rules.undo();
        steps += 1;
    }
    assert_eq!(steps, UNDO_LIMIT);
}

#[test]
fn the_faint_other_curve_raises_where_python_does() {
    let mut h = Harness::new();
    h.rules.set_precision_on(true);
    h.rules.set_kind("precision", "advanced");
    let bad = Advanced::new(
        h.rules.advanced(Slot::Precision).unwrap().id,
        DEFAULT_DEADZONE,
        "CubicBezierSpline",
        vec![(0.0, -1.0), (0.0, -0.3), (0.0, 0.3), (0.0, 1.0)],
    )
    .unwrap();
    h.rules.curve_edited("precision", bad);
    // Normal's editor shows the Precision curve: its evaluation raises in the slot.
    assert_eq!(
        h.rules.extra_curve(Slot::Normal),
        Err(PyError::ZeroDivision)
    );
    assert!(h.rules.extra_curve(Slot::Precision).unwrap().is_some());
    // The actions crate's own evaluation still gives NaN (Run's path).
    assert!(h
        .rules
        .advanced(Slot::Precision)
        .unwrap()
        .value(0.0)
        .is_nan());
}

/// The window opened for a whole device (to-do 159 answer 3a, D-05-KEPT-EDITS): an axis
/// left for another keeps its edits, its Advanced curve and its Undo until Save or Cancel;
/// an axis with no edits is not kept (it is read again). Fails on the old code: `Rules` had
/// no `park` / `unpark` (switching axes read the profile again and lost the edits).
#[test]
fn an_axis_left_for_another_keeps_its_edits_and_undo() {
    let mut h = Harness::new();
    // Nothing edited: nothing to keep.
    h.rules.finish_read();
    h.rules.clear_history();
    assert!(h.rules.park().is_none());

    // X: a curvature, Precision mode on, then an Advanced Precision curve: three steps
    // (each choice commits its own step, as the window's Undo does today).
    h.rules.set_normal_curvature(40);
    h.rules.commit_step();
    h.rules.set_precision_on(true);
    h.rules.set_kind("precision", "advanced");
    h.rules.commit_step();
    let adv = h
        .rules
        .advanced(Slot::Precision)
        .expect("advanced")
        .fingerprint();
    let kept = h.rules.park().expect("X has edits");

    // Y is read from the profile (nothing saved there) and shown.
    h.rules.reset_values();
    h.rules.finish_read();
    h.rules.clear_history();
    h.rules.events.clear();
    assert_eq!(h.rules.normal_curvature(), 0);
    assert!(!h.rules.dirty());
    assert!(!h.rules.can_undo());

    // Back to X: read again, then its kept edits on top.
    h.rules.reset_values();
    h.rules.finish_read();
    h.rules.clear_history();
    h.rules.events.clear();
    h.rules.unpark(kept);
    assert_eq!(h.rules.normal_curvature(), 40);
    assert!(h.rules.precision_on());
    assert_eq!(h.rules.kind(Slot::Precision), Kind::Advanced);
    assert_eq!(
        h.rules.advanced(Slot::Precision).map(Advanced::fingerprint),
        Some(adv)
    );
    assert!(h.rules.dirty());
    // The editor of the kept Advanced curve is made again.
    assert!(h
        .rules
        .events
        .contains(&Ev::Editor(EditorEvent::New(Slot::Precision))));
    // Its own three Undo steps came back with it, and nothing more.
    assert_eq!(h.rules.undo_depth(), 3);
    h.rules.undo();
    assert_eq!(h.rules.kind(Slot::Precision), Kind::Basic);
    assert!(h.rules.precision_on());
    assert_eq!(h.rules.normal_curvature(), 40);
    h.rules.undo();
    assert!(!h.rules.precision_on());
    assert_eq!(h.rules.normal_curvature(), 40);
    h.rules.undo();
    assert_eq!(h.rules.normal_curvature(), 0);
    assert!(!h.rules.can_undo());
}

/// D-NF2-UNSAVED-MARK: the axis list marks the shown axis while it has unsaved edits and
/// every axis whose edits are kept; an axis undone back to its saved state is not kept and
/// not marked. Fails on the old code: there was no `axis_rows` (rows had no `edited`).
#[test]
fn the_axis_list_marks_axes_with_unsaved_edits() {
    let axes = vec![
        serde_json::json!({"key": "parent:axis:1", "name": "X Axis", "has": true}),
        serde_json::json!({"key": "parent:axis:2", "name": "Y Axis", "has": false}),
        serde_json::json!({"key": "parent:axis:3", "name": "Z Axis", "has": false}),
    ];
    let edited = |rows: Vec<Value>| -> Vec<bool> {
        rows.iter()
            .map(|r| r["edited"].as_bool().unwrap())
            .collect()
    };
    // X shown with edits, Z's edits kept.
    let kept = |key: &str| key == "parent:axis:3";
    let rows = axis_rows(&axes, "parent:axis:1", true, &kept);
    assert_eq!(edited(rows.clone()), vec![true, false, true]);
    assert_eq!(rows[0]["has"], serde_json::json!(true));
    // Saved (nothing kept, X clean): no marks.
    let none = |_: &str| false;
    assert_eq!(
        edited(axis_rows(&axes, "parent:axis:1", false, &none)),
        vec![false; 3]
    );

    // Undone back to the saved state: not kept, so not marked when left.
    let mut h = Harness::new();
    h.rules.finish_read();
    h.rules.clear_history();
    h.rules.set_normal_curvature(30);
    h.rules.commit_step();
    assert!(h.rules.dirty());
    h.rules.undo();
    assert!(!h.rules.dirty());
    assert!(h.rules.park().is_none());
}

/// Reads an axis afresh from the profile (nothing saved on it), as the model does before it
/// puts an axis's kept edits on top.
fn read_fresh(h: &mut Harness) {
    h.rules.reset_values();
    h.rules.finish_read();
    h.rules.clear_history();
    h.rules.events.clear();
}

/// D-SENS-FLOW, Copy to other axes…: an axis with no kept edits gets the shown axis's
/// settings (Advanced curve, Precision button and Hold / Toggle included) as its kept edits,
/// marked edited, nothing written; the shown axis keeps its own edits and Undo. Fails on the
/// old code: `Rules` had no `copy_to` (the window only had the Apply to other axes ticks).
#[test]
fn copy_to_gives_another_axis_this_axis_settings_as_kept_edits() {
    let mut h = Harness::new();
    h.rules.finish_read();
    h.rules.clear_history();
    h.rules.set_shape("one-end");
    h.rules.commit_step();
    h.rules.set_normal_curvature(40);
    h.rules.commit_step();
    h.rules.set_precision_on(true);
    let button = h.rules.make_button("button:stick:3", "Button 3");
    h.rules.take_button(button);
    h.rules.set_works("switched");
    h.rules.set_kind("precision", "advanced");
    h.rules.commit_step();
    let adv = h
        .rules
        .advanced(Slot::Precision)
        .expect("advanced")
        .fingerprint();
    let depth = h.rules.undo_depth();

    let copied = h.rules.copy_to(None);
    // The shown axis is as it was.
    assert_eq!(h.rules.undo_depth(), depth);
    assert!(h.rules.dirty());
    assert_eq!(h.rules.normal_curvature(), 40);

    // The other axis, shown later: read afresh, then the copy on top.
    read_fresh(&mut h);
    assert_eq!(h.rules.normal_curvature(), 0);
    h.rules.unpark(copied);
    assert!(h.rules.dirty(), "a copied axis is edited until Save");
    assert_eq!(h.rules.shape(), "one-end");
    assert_eq!(h.rules.normal_curvature(), 40);
    assert!(h.rules.precision_on());
    assert_eq!(h.rules.button_text(), "Button 3");
    assert_eq!(h.rules.works(), "switched");
    assert_eq!(h.rules.kind(Slot::Precision), Kind::Advanced);
    assert_eq!(
        h.rules.advanced(Slot::Precision).map(Advanced::fingerprint),
        Some(adv)
    );
    // No Undo of its own: Revert to Saved or Cancel gives its saved settings back.
    assert!(!h.rules.can_undo());
}

/// D-SENS-FLOW: copying onto an axis that already has kept edits replaces them, as one step
/// of that axis's own Undo (Undo there brings its edits back), and drops its Redo. Fails on
/// the old code: `Rules` had no `copy_to`.
#[test]
fn copy_to_an_axis_with_kept_edits_is_one_undo_step_there() {
    let mut h = Harness::new();
    // Y: curvature -20, kept.
    h.rules.finish_read();
    h.rules.clear_history();
    h.rules.set_normal_curvature(-20);
    h.rules.commit_step();
    let y_kept = h.rules.park().expect("Y has edits");
    assert_eq!(y_kept.undo.len(), 1);

    // X shown: output range 60, copied onto Y.
    read_fresh(&mut h);
    h.rules.set_normal_output(60);
    h.rules.commit_step();
    let y_copied = h.rules.copy_to(Some(y_kept));
    assert_eq!(y_copied.undo.len(), 2);
    assert!(y_copied.redo.is_empty());

    // Y shown again: X's settings; one Undo gives Y's own edits back.
    read_fresh(&mut h);
    h.rules.unpark(y_copied);
    assert_eq!(h.rules.normal_curvature(), 0);
    assert_eq!(h.rules.normal_output(), 60);
    assert!(h.rules.dirty());
    h.rules.undo();
    assert_eq!(h.rules.normal_curvature(), -20);
    assert_eq!(h.rules.normal_output(), 100);
    h.rules.undo();
    assert_eq!(h.rules.normal_curvature(), 0);
    assert!(!h.rules.can_undo());
}

fn three_axes() -> Vec<Value> {
    vec![
        serde_json::json!({"key": "parent:axis:1", "name": "X Axis", "has": true}),
        serde_json::json!({"key": "parent:axis:2", "name": "Y Axis", "has": false}),
        serde_json::json!({"key": "parent:axis:3", "name": "Z Axis", "has": false}),
    ]
}

/// An axis left with Precision on and no button, as its kept edits.
fn kept_without_button(h: &mut Harness) -> Parked {
    read_fresh(h);
    h.rules.set_normal_curvature(20);
    h.rules.commit_step();
    h.rules.set_precision_on(true);
    h.rules.commit_step();
    let kept = h.rules.park().expect("edited");
    read_fresh(h);
    kept
}

/// D-SENS-CLEANUP 2a (05 S155, S156): Save is off while ANY edited axis is unfinished, and
/// the reason names that axis. Two axes edited: Y kept with Precision on and no button, X
/// shown and fine. Fails on the old code: `save_problem_text` / `Parked::lacks_button` did
/// not exist; the window only looked at the shown axis, so canSave was true and a Save wrote
/// X, then stopped at Y (a partial save).
#[test]
fn save_is_off_for_a_kept_axis_with_precision_on_and_no_button() {
    let mut h = Harness::new();
    h.rules.finish_read();
    h.rules.clear_history();
    let mut kept = std::collections::BTreeMap::new();
    kept.insert("parent:axis:2".to_owned(), kept_without_button(&mut h));
    // X is shown, edited and finished.
    h.rules.set_normal_curvature(40);
    h.rules.commit_step();
    assert_eq!(h.rules.problem(), "");
    assert!(h.rules.can_save(), "the shown axis alone is fine");
    let axes = three_axes();
    let text = save_problem_text(&axes, "parent:axis:1", h.rules.problem(), &kept);
    assert_eq!(text, "Y Axis: bind a precision button to save.");
    // With nothing kept, nothing is wrong.
    let none = std::collections::BTreeMap::new();
    assert_eq!(
        save_problem_text(&axes, "parent:axis:1", h.rules.problem(), &none),
        ""
    );
}

/// The Save gate (`save()` writes nothing when the text is not empty, before any axis is shown
/// or written): the shown axis's own problem is named, comes first, and the kept axes follow
/// in the axis list's order. Fails on the old code: the reason had no axis name ("Press\u{2026}
/// to set the precision button.") and the kept axes were not looked at.
#[test]
fn the_reason_names_the_first_unfinished_axis_shown_one_first() {
    let mut h = Harness::new();
    h.rules.finish_read();
    h.rules.clear_history();
    let mut kept = std::collections::BTreeMap::new();
    // Z is kept first, Y second: the list's order (Y before Z) decides, not the keeping order.
    kept.insert("parent:axis:3".to_owned(), kept_without_button(&mut h));
    kept.insert("parent:axis:2".to_owned(), kept_without_button(&mut h));
    let axes = three_axes();
    assert_eq!(
        save_problem_text(&axes, "parent:axis:1", h.rules.problem(), &kept),
        "Y Axis: bind a precision button to save."
    );
    // X shown with Precision on and no button too: the shown axis is named first.
    h.rules.set_precision_on(true);
    h.rules.commit_step();
    assert_eq!(h.rules.problem(), NO_BUTTON);
    assert_eq!(
        save_problem_text(&axes, "parent:axis:1", h.rules.problem(), &kept),
        "X Axis: bind a precision button to save."
    );
    // An axis the list does not hold is named by its key.
    assert_eq!(
        save_problem_text(&[], "parent:axis:1", h.rules.problem(), &kept),
        "parent:axis:1: bind a precision button to save."
    );
    // The other reasons carry the name the same way.
    assert_eq!(
        axis_problem("X Axis", PANE_OPEN),
        "X Axis: close its action editor first."
    );
    assert_eq!(axis_problem("X Axis", NO_AXIS), "X Axis: not found.");
}

/// A Run going is about the profile, not an axis: its text has no axis name, kept axes or not.
/// Fails on the old code: `save_problem_text` did not exist (and the old reason for a kept
/// axis was never reached).
#[test]
fn running_has_no_axis_name() {
    let mut h = Harness::new();
    h.rules.finish_read();
    h.rules.clear_history();
    let mut kept = std::collections::BTreeMap::new();
    kept.insert("parent:axis:2".to_owned(), kept_without_button(&mut h));
    let _ = h.rules.refresh(true, None);
    assert_eq!(h.rules.problem(), RUNNING);
    let axes = three_axes();
    assert_eq!(
        save_problem_text(&axes, "parent:axis:1", h.rules.problem(), &kept),
        "Profile running: stop it to edit"
    );
    assert_eq!(axis_problem("X Axis", RUNNING), RUNNING);
}

/// D-SENS-CLEANUP 2a: before Save writes anything, every axis it would write is asked for its
/// axis row and an open action editor with changes; the first with a problem is named. Fails
/// on the old code: `kept_write_problem` did not exist, and `save()` found a kept axis's open
/// editor only after it had written the axes before it (a partial save).
#[test]
fn a_kept_axis_with_its_editor_open_or_its_row_gone_stops_save_by_name() {
    let axes = three_axes();
    let keys: Vec<String> = ["parent:axis:1", "parent:axis:2", "parent:axis:3"]
        .iter()
        .map(|k| (*k).to_owned())
        .collect();
    let mut asked = Vec::new();
    // Y's action editor is open with changes.
    let got = kept_write_problem(
        &axes,
        &keys,
        &mut |_| true,
        &mut |k| {
            asked.push(k.to_owned());
            k == "parent:axis:2"
        },
    );
    assert_eq!(got, "Y Axis: close its action editor first.");
    assert_eq!(asked, vec!["parent:axis:1", "parent:axis:2"], "stops at the first");
    // Z's row is gone.
    let got = kept_write_problem(&axes, &keys, &mut |k| k != "parent:axis:3", &mut |_| false);
    assert_eq!(got, "Z Axis: not found.");
    // Nothing wrong.
    assert_eq!(
        kept_write_problem(&axes, &keys, &mut |_| true, &mut |_| false),
        ""
    );
}

/// The bottom bar keeps why Save wrote nothing: the live reason wins, else the refused one.
/// Fails on the old code: `shown_save_problem` did not exist (the bar went blank when Save
/// stopped on a kept axis's open editor).
#[test]
fn the_bar_keeps_the_reason_save_stopped_on() {
    let refused = "Y Axis: close its action editor first.";
    assert_eq!(shown_save_problem(String::new(), refused), refused);
    assert_eq!(shown_save_problem(String::new(), ""), "");
    assert_eq!(
        shown_save_problem("Profile running: stop it to edit".to_owned(), refused),
        "Profile running: stop it to edit"
    );
}
