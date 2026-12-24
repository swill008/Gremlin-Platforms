// SPDX-License-Identifier: GPL-3.0-only

//! The details of the selected row (16 S162, S164-S166; B-Q9 a).

use gremlin_core::action_library::FlowLevel;
use serde_json::{json, Value};

use super::{fake, flow, parsed, press, tempo, vjoy, window};

fn titles(details: &Value) -> Vec<&str> {
    details["sections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s["title"].as_str().unwrap())
        .collect()
}

/// 16 S162 (picture 11, glossary 290): a built-in's facts line, and its sections with the empty
/// one left out.
#[test]
fn a_builtins_facts_line_and_sections() {
    let env = fake();
    let mut win = window(&env);
    assert_eq!(win.details_json(), "{}", "nothing selected");
    assert_eq!(win.select("builtIn:0"), "");
    let d = parsed(&win.details_json());
    assert_eq!(d["name"], "Short / long press");
    assert_eq!(d["kind"], "flow");
    assert_eq!(d["key"], "builtIn:0");
    assert_eq!(
        d["facts"],
        "Built-in · Simple · fits a button · a flow of 3 boxes with 1 open end · read-only"
    );
    // No texts: only What it does and How it flows.
    assert_eq!(titles(&d), ["What it does", "How it flows"]);

    assert_eq!(win.select("Hold to repeat a key"), "");
    let d = parsed(&win.details_json());
    assert_eq!(
        d["facts"],
        "Built-in · Simple · fits a button · a flow of 2 boxes with 1 open end · read-only"
    );
    // Settings you'll want to change is empty, so it is left out.
    assert_eq!(
        titles(&d),
        ["What it does", "Where to use it", "How it flows"]
    );
    assert_eq!(
        d["sections"][0],
        json!({"title": "What it does", "text": "Holding the button presses the key again and again."})
    );
    assert_eq!(
        d["sections"][1],
        json!({"title": "Where to use it", "text": "On a button you hold to scroll."})
    );
    assert_eq!(
        d["sections"][2],
        json!({"title": "How it flows", "chart": true})
    );
    assert!(d["chart"].is_object());
    assert_eq!(d["plainBox"], Value::Null);
}

/// 16 S162, S165: a flow of Mine shows its description under What it does, no other text
/// section, and always How it flows; the facts pieces of B-Q9 a.
#[test]
fn a_flow_of_mine_shows_its_description_and_always_how_it_flows() {
    let env = fake();
    let mut both = flow(
        "Either",
        FlowLevel::Advanced,
        vec![
            tempo("b1", None, &[("short", "b3")]),
            super::boxed("b2", "response-curve", None, &[]),
            vjoy("b3", 1, None),
        ],
        &[(1, "b1")],
    );
    both.description = "Mine, written when saved.".to_owned();
    let key = env.mine(both);
    let mut win = window(&env);
    assert_eq!(win.select(&key.text()), "");
    let d = parsed(&win.details_json());
    assert_eq!(
        d["facts"],
        "Mine · Advanced · fits a button · a flow of 3 boxes with 1 open end"
    );
    assert_eq!(titles(&d), ["What it does", "How it flows"]);
    assert_eq!(d["sections"][0]["text"], "Mine, written when saved.");

    let mut bare = flow("Bare", FlowLevel::Simple, vec![vjoy("b1", 1, None)], &[]);
    bare.description = String::new();
    let key = env.mine(bare);
    win.select(&key.text());
    let d = parsed(&win.details_json());
    assert_eq!(
        d["facts"],
        "Mine · Simple · fits any control · a flow of 1 box with no open end"
    );
    assert_eq!(titles(&d), ["How it flows"], "How it flows is always there");

    let mut two = press("Two ends", FlowLevel::Simple);
    two.boxes[0] = tempo("b1", None, &[("short", "b2"), ("long", "b3")]);
    two.boxes[1] = super::boxed("b2", "response-curve", None, &[]);
    two.open_ends.push(gremlin_core::action_library::OpenEnd {
        n: 2,
        to: "b2".to_owned(),
    });
    let item = gremlin_core::action_library::LibraryItem {
        key: gremlin_core::action_library::ItemKey::File("x.gflow".to_owned()),
        origin: gremlin_core::action_library::ItemOrigin::Imported,
        flow: two,
        saved: None,
    };
    // An open end into Tempo (button, key) and one into Response Curve (axis): it fits neither
    // of the three on its own words' list, so the piece is left out.
    assert_eq!(
        crate::action_library_window::details::facts_line(&item),
        "Imported · Simple · a flow of 3 boxes with 2 open ends"
    );
    assert_eq!(
        crate::action_library_window::details::fits_piece(&[
            gremlin_core::event::InputType::JoystickButton,
            gremlin_core::event::InputType::JoystickAxis,
        ])
        .as_deref(),
        Some("fits a button or an axis")
    );
}

/// 16 S166: a Plain action's details: its name, then its heading, what it does, what it fits
/// and its connection points, each a line; the box with its points; no facts line, no
/// sections, no chart.
#[test]
fn a_plain_action_shows_heading_fits_and_points_and_no_chart() {
    let env = fake();
    let mut win = window(&env);
    assert_eq!(win.select("Tempo"), "");
    let d = parsed(&win.details_json());
    assert_eq!(d["key"], "plain:tempo");
    assert_eq!(d["kind"], "plain");
    assert_eq!(d["name"], "Tempo");
    assert_eq!(d["facts"], "");
    assert_eq!(
        d["lines"],
        json!([
            "Logic and Timing",
            "Tells a short press from a long press.",
            "Fits a button",
            "Connection points: short, long"
        ])
    );
    assert_eq!(d["sections"], json!([]));
    assert_eq!(d["chart"], Value::Null);
    assert_eq!(
        d["plainBox"],
        json!({"name": "Tempo", "points": [
            {"name": "short", "label": "short"},
            {"name": "long", "label": "long"},
        ]})
    );
    // Opening a Plain row opens the Plain actions group (detail 3.8 c).
    let list = parsed(&win.list_json());
    assert_eq!(super::group(&list, "plain")["open"], true);
    assert_eq!(
        crate::action_library_window::details::plain_fits_line(&[
            gremlin_core::event::InputType::JoystickButton,
            gremlin_core::event::InputType::JoystickAxis,
            gremlin_core::event::InputType::JoystickHat,
        ])
        .as_deref(),
        Some("Fits a button, an axis or a hat")
    );
}

/// 16 S164 at S2-2: Duplicate to Mine and Export Flow... for a flow, nothing for a Plain action,
/// and no Use in Flow Editor anywhere (its D2 part lands with the action, contract B 2.3).
#[test]
fn the_buttons_of_a_flow_and_of_a_plain_action() {
    let env = fake();
    env.running.store(true, std::sync::atomic::Ordering::SeqCst);
    let mut win = window(&env);
    win.select("builtIn:0");
    let flow_details = win.details_json();
    let d = parsed(&flow_details);
    assert_eq!(
        d["buttons"],
        json!([
            {"actionId": "actionLibrary.duplicateToMine", "text": "Duplicate to Mine", "enabled": true, "reason": ""},
            {"actionId": "actionLibrary.export", "text": "Export Flow...", "enabled": true, "reason": ""},
        ])
    );
    win.select("Tempo");
    let plain_details = win.details_json();
    assert_eq!(parsed(&plain_details)["buttons"], json!([]));
    for text in [flow_details, plain_details, win.list_json()] {
        assert!(!text.contains("useInFlowEditor"), "{text}");
        assert!(!text.contains("Use in Flow Editor"), "{text}");
    }
}
