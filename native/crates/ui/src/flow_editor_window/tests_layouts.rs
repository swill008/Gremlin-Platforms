// SPDX-License-Identifier: GPL-3.0-only

//! Reset Layout, the four layouts and Default Layout (62 a, 63 a, 65 a): each runs the editor's
//! real rules over the profile's real model. The profile is `tests_values::profile()`: buttons
//! 1-5 (s1-s5) each run one box, the X Axis (s6) two (vj2 and vj3, two ways out), button 6 (s7)
//! none; one device, "Test Stick". Old code: there is no `apply_layout`, `reset_layout`,
//! `default_layout` or `say_refusal`, so none of these builds on the base.

use gremlin_core::flow::Place;
use gremlin_core::flow_layout::{self, BandKind, Preset};
use serde_json::{json, Map, Value};

use super::layouts::{DEFAULT_LAYOUT, NOTHING_TO_LAY_OUT};
use super::tests::{parsed, STICK};
use super::tests_values::{editor, env, Env};
use super::FlowEditor;

fn at(ed: &FlowEditor, id: &str) -> Place {
    ed.with_chart(|c| c.laid.drawn_place(id))
        .flatten()
        .unwrap_or_else(|| panic!("{id} is not drawn"))
}

fn frames(env: &Env) -> Vec<(String, Option<BandKind>)> {
    env.with(|m| {
        m.frames()
            .iter()
            .map(|f| (f.label.clone(), f.band))
            .collect()
    })
}

fn saved(env: &Env) -> std::collections::HashMap<String, Place> {
    env.with(|m| flow_layout::places_of(m.document()))
}

/// Every item the first layout drew is kept where it was drawn (laid out once, 16 S99).
fn settled(ed: &FlowEditor) -> Vec<(String, Place)> {
    ["s1", "osc1", "s6", "vj2", "vj3", "s2"]
        .iter()
        .map(|id| ((*id).to_owned(), at(ed, id)))
        .collect()
}

/// 65 a: the option is the program's, read by key, never the profile's: no Undo step.
#[test]
fn default_layout_is_a_program_option_read_by_key() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.default_layout(), Preset::LeftToRight);
    assert_eq!(ed.set_default_layout(&json!("top-to-bottom")), "");
    assert_eq!(env.options.lock().unwrap()[DEFAULT_LAYOUT], "top-to-bottom");
    assert_eq!(ed.default_layout(), Preset::TopToBottom);
    let mut out = Map::new();
    ed.layout_options(&mut out);
    assert_eq!(out[DEFAULT_LAYOUT], "top-to-bottom");
    assert_eq!(env.undo_label(), None, "options make no Undo step");
}

#[test]
fn a_default_layout_that_is_none_of_the_four_is_refused_and_kept_as_it_was() {
    let env = env();
    let mut ed = editor(&env);
    let said = ed.set_default_layout(&json!("sideways"));
    assert_eq!(
        said,
        "flow-editor-default-layout is one of left-to-right, top-to-bottom, bands-by-mode, bands-by-device."
    );
    assert_eq!(ed.refusal(), said);
    assert_eq!(ed.default_layout(), Preset::LeftToRight);
    assert!(env.options.lock().unwrap().get(DEFAULT_LAYOUT).is_none());
}

#[test]
fn a_layout_nobody_knows_is_refused_with_its_name() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(
        ed.apply_layout("sideways", ""),
        "There's no layout called sideways."
    );
    assert_eq!(env.undo_label(), None);
}

/// 63 a: one Undo step named for the layout; Undo puts every place back.
#[test]
fn a_layout_is_one_undo_step_named_for_it() {
    let env = env();
    let mut ed = editor(&env);
    let before = settled(&ed);
    assert_eq!(ed.apply_layout("top-to-bottom", ""), "");
    assert_eq!(env.undo_label().as_deref(), Some("Layout: Top to Bottom"));
    assert_ne!(settled(&ed), before);
    assert_eq!(ed.undo(), "");
    assert_eq!(settled(&ed), before);
}

/// 63 a: Top to Bottom: the control on top, depth going down, each way out a new column.
#[test]
fn top_to_bottom_stands_each_control_over_its_boxes() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.apply_layout("top-to-bottom", ""), "");
    let (s1, osc1) = (at(&ed, "s1"), at(&ed, "osc1"));
    assert_eq!(osc1.x, s1.x, "the box is straight under its control");
    assert!(osc1.y > s1.y);
    let (s6, vj2, vj3) = (at(&ed, "s6"), at(&ed, "vj2"), at(&ed, "vj3"));
    assert_eq!(vj2.y, vj3.y, "both ways out are one depth down");
    assert!(vj2.y > s6.y && vj3.x > vj2.x, "each way out is a column");
    // Left to Right puts them back in rows.
    assert_eq!(ed.apply_layout("left-to-right", ""), "");
    assert_eq!(at(&ed, "s1").y, at(&ed, "osc1").y);
}

/// 62 a: a layout keeps the sizes the person gave and the spines; Reset Layout takes both away
/// (the picture's caption: sizes automatic, spines cleared), in one step.
#[test]
fn reset_layout_clears_sizes_and_spines_that_a_layout_keeps() {
    let env = env();
    let mut ed = editor(&env);
    let p = at(&ed, "osc1");
    assert_eq!(ed.resize_item("osc1", p.x, p.y, 240, -1, false), "");
    assert_eq!(ed.add_spine("s1-c0", 0, "straight", p.x - 60, p.y + 10), "");
    let sized = |env: &Env| {
        env.with(|m| {
            flow_layout::sizes_of(m.document())
                .values()
                .filter(|s| !s.is_auto())
                .count()
        })
    };
    let spines = |env: &Env| env.with(|m| m.look_of("s1-c0").map_or(0, |l| l.spines.len()));
    assert_eq!((sized(&env), spines(&env)), (1, 1));
    assert_eq!(ed.apply_layout("top-to-bottom", ""), "");
    assert_eq!((sized(&env), spines(&env)), (1, 1), "a layout keeps both");
    assert_eq!(ed.reset_layout(""), "");
    assert_eq!(env.undo_label().as_deref(), Some("Reset Layout"));
    assert_eq!(
        (sized(&env), spines(&env)),
        (0, 0),
        "Reset Layout clears both"
    );
    assert_eq!(ed.undo(), "");
    assert_eq!(
        (sized(&env), spines(&env)),
        (1, 1),
        "one step brings both back"
    );
}

/// 62 a, 63 a: Reset Layout returns to the Default Layout's shape; a leader's style stays.
#[test]
fn reset_layout_goes_back_to_the_default_layout() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.set_default_layout(&json!("top-to-bottom")), "");
    assert_eq!(ed.apply_layout("left-to-right", ""), "");
    assert_eq!(at(&ed, "s1").y, at(&ed, "osc1").y);
    assert_eq!(ed.reset_layout(""), "");
    assert!(at(&ed, "osc1").y > at(&ed, "s1").y, "top to bottom again");
}

/// 62 a: Reset Layout is layout: it works while the profile runs (16 S93).
#[test]
fn reset_layout_works_while_the_profile_runs() {
    let env = env();
    let mut ed = editor(&env);
    env.set_running(true);
    assert_eq!(ed.reset_layout(""), "");
    assert_eq!(env.undo_label().as_deref(), Some("Reset Layout"));
}

/// 65 a: Tidy follows the Default Layout (answer 2 a).
#[test]
fn tidy_follows_the_default_layout() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.set_default_layout(&json!("top-to-bottom")), "");
    assert_eq!(ed.tidy_everything(), "");
    assert!(at(&ed, "osc1").y > at(&ed, "s1").y);
}

/// The picture's caption: on a box = its control; the other controls stay where they are.
#[test]
fn a_box_scope_lays_out_its_control_and_nothing_else() {
    let env = env();
    let mut ed = editor(&env);
    let others: Vec<(String, Place)> = ["s2", "osc2", "s6", "vj2", "vj3"]
        .iter()
        .map(|id| ((*id).to_owned(), at(&ed, id)))
        .collect();
    assert_eq!(ed.apply_layout("top-to-bottom", r#"{"box":"osc1"}"#), "");
    assert!(at(&ed, "osc1").y > at(&ed, "s1").y);
    for (id, was) in others {
        assert_eq!(at(&ed, &id), was, "{id} stays");
    }
}

/// Setup tree rows: a control (`controls`) and a device row (`device`).
#[test]
fn setup_scopes_name_controls_and_devices() {
    let env = env();
    let mut ed = editor(&env);
    let (s2, osc2) = (at(&ed, "s2"), at(&ed, "osc2"));
    let control = json!({"controls": [format!("{STICK}/axis 1")]}).to_string();
    assert_eq!(ed.apply_layout("top-to-bottom", &control), "");
    assert!(at(&ed, "vj2").y > at(&ed, "s6").y, "the X Axis is laid out");
    assert_eq!(
        (at(&ed, "s2"), at(&ed, "osc2")),
        (s2, osc2),
        "button 2 is not"
    );
    let device = json!({"device": STICK}).to_string();
    assert_eq!(ed.apply_layout("top-to-bottom", &device), "");
    assert!(at(&ed, "osc2").y > at(&ed, "s2").y, "the whole device is");
}

/// Setup Unbound rows name items directly (`ids`).
#[test]
fn an_ids_scope_lays_out_exactly_those() {
    let env = env();
    let mut ed = editor(&env);
    let before = at(&ed, "s2");
    assert_eq!(ed.reset_layout(r#"{"ids":["s1","osc1"]}"#), "");
    assert_eq!(at(&ed, "s2"), before);
}

#[test]
fn a_scope_with_nothing_in_it_says_so_and_makes_no_step() {
    let env = env();
    let mut ed = editor(&env);
    for scope in [
        r#"{"ids":[]}"#,
        r#"{"box":"nope"}"#,
        r#"{"device":"99999999-9999-4999-8999-999999999999"}"#,
        "{broken",
    ] {
        assert_eq!(ed.reset_layout(scope), NOTHING_TO_LAY_OUT, "{scope}");
    }
    assert_eq!(NOTHING_TO_LAY_OUT, "There's nothing to lay out here.");
    assert_eq!(env.undo_label(), None);
}

/// With a selection, "" is the selection (the Arrange menu); with none it is everything.
#[test]
fn the_empty_scope_is_the_selection_when_there_is_one() {
    let env = env();
    let mut ed = editor(&env);
    ed.select_box("osc2", false);
    let (s1, osc1) = (at(&ed, "s1"), at(&ed, "osc1"));
    assert_eq!(ed.apply_layout("top-to-bottom", ""), "");
    assert_eq!(
        (at(&ed, "s1"), at(&ed, "osc1")),
        (s1, osc1),
        "only the selection moves"
    );
}

/// 63 a, answer 1 a: a Bands layout makes a labelled frame per band, marked `band`; the next
/// layout or Reset Layout replaces the marked ones and never one the person drew.
#[test]
fn bands_make_frames_that_the_next_layout_replaces() {
    let env = env();
    let mut ed = editor(&env);
    let drawn = parsed(&ed.add_frame(5000, 5000, 300, 200, "Mine"));
    assert!(drawn["frame"].is_string());
    assert_eq!(ed.apply_layout("bands-by-mode", ""), "");
    assert_eq!(env.undo_label().as_deref(), Some("Layout: Bands by Mode"));
    let once = frames(&env);
    assert!(
        once.contains(&("Default".to_owned(), Some(BandKind::Mode))),
        "{once:?}"
    );
    assert!(once.contains(&("Mine".to_owned(), None)));
    let chart = parsed(&ed.chart_json());
    let bands: Vec<&Value> = chart["frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["band"] == "mode")
        .collect();
    // Default holds the blocks; Combat (which inherits it) holds its inherited chip.
    assert_eq!(
        bands.len(),
        2,
        "the chart says which frames are bands: {chart}"
    );
    assert_eq!(ed.apply_layout("bands-by-mode", ""), "");
    assert_eq!(
        frames(&env).len(),
        once.len(),
        "the layout replaced its frames"
    );
    assert_eq!(ed.apply_layout("bands-by-device", ""), "");
    let devices = frames(&env);
    assert!(
        devices.contains(&("Test Stick".to_owned(), Some(BandKind::Device))),
        "{devices:?}"
    );
    assert!(!devices.iter().any(|(_, b)| *b == Some(BandKind::Mode)));
    assert_eq!(ed.reset_layout(""), "");
    assert_eq!(
        frames(&env),
        vec![("Mine".to_owned(), None)],
        "Reset Layout removes only band frames"
    );
    assert_eq!(ed.undo(), "");
    assert!(frames(&env)
        .iter()
        .any(|(_, b)| *b == Some(BandKind::Device)));
}

/// A band holds what it frames, and a layout leaves no item over another.
#[test]
fn a_bands_frame_holds_its_blocks() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.apply_layout("bands-by-mode", ""), "");
    let band = env
        .with(|m| m.frames().iter().find(|f| f.band.is_some()).cloned())
        .unwrap();
    for id in ["s1", "osc1", "s6", "vj2", "vj3", "s7"] {
        let size = ed.with_chart(|c| c.laid.size_of(id)).unwrap();
        assert!(band.holds(at(&ed, id), size), "{id} is inside {band:?}");
    }
    assert!(saved(&env).contains_key("s1"));
}

/// 71 a: the canvas says why a call failed in the status bar's words.
#[test]
fn say_refusal_puts_the_sentence_in_the_status_bar() {
    let env = env();
    let mut ed = editor(&env);
    assert_eq!(ed.say_refusal("Select a box first."), "");
    assert_eq!(ed.refusal(), "Select a box first.");
}
