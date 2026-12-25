// SPDX-License-Identifier: GPL-3.0-only

//! The core crate's integration tests have no actions crate: the action registry they need
//! (kinds' shown names, points, flags) is installed from the golden table
//! (`test/golden_files/action_registry.json`), as the program's own registry declares it.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "test code")]

use gremlin_core::action_registry::{self, ActionDeclaration, Heading, Points};
use gremlin_core::event::InputType;
use gremlin_core::profile_xml::Element;
use serde_json::Value;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/action_registry.json");

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn property_int(settings: &Element, name: &str) -> Option<i64> {
    settings
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value").and_then(Element::text))
        .and_then(|v| v.trim().parse().ok())
}

fn steps(settings: &Element) -> Vec<String> {
    let n = property_int(settings, "steps").unwrap_or(1).max(1);
    (1..=n).map(|n| n.to_string()).collect()
}

fn directions(settings: &Element) -> Vec<String> {
    let names: &[&str] = if property_int(settings, "button-count") == Some(8) {
        &[
            "North",
            "North-East",
            "East",
            "South-East",
            "South",
            "South-West",
            "West",
            "North-West",
            "Center",
        ]
    } else {
        &["North", "East", "South", "West", "Center"]
    };
    names.iter().map(|n| (*n).to_owned()).collect()
}

/// The golden table as declarations (the converter's split rule reads `keeps_memory` and its
/// writer the points' order; Health's rows read the shown names).
pub fn install_registry() {
    let rows: Vec<Value> = serde_json::from_str(GOLDEN).expect("the golden registry");
    let declarations = rows
        .iter()
        .map(|row| {
            let text = |key: &str| leak(row[key].as_str().unwrap_or(""));
            let flag = |key: &str| row[key].as_bool().unwrap_or(false);
            let inputs: Vec<InputType> = row["inputs"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| InputType::from_name(v.as_str()?).ok())
                .collect();
            let points = match &row["points"] {
                Value::Object(set) => {
                    let set = leak(set["set"].as_str().unwrap_or(""));
                    let names: fn(&Element) -> Vec<String> =
                        if set == "steps" { steps } else { directions };
                    Points::FromSettings { set, names }
                }
                Value::Array(names) if names.is_empty() => Points::None,
                Value::Array(names) if names.len() == 1 && names[0] == "out" => Points::Out,
                Value::Array(names) => {
                    let names: Vec<&'static str> = names
                        .iter()
                        .map(|n| leak(n.as_str().unwrap_or("")))
                        .collect();
                    Points::Named(Box::leak(names.into_boxed_slice()))
                }
                _ => Points::None,
            };
            ActionDeclaration {
                tag: text("tag"),
                name: text("name"),
                short_name: "",
                heading: match row["heading"].as_str().unwrap_or("") {
                    "map_to" => Heading::MapTo,
                    "axis_and_hat" => Heading::AxisAndHat,
                    "logic_and_timing" => Heading::LogicAndTiming,
                    _ => Heading::Other,
                },
                inputs: Box::leak(inputs.into_boxed_slice()),
                points,
                point_type: row["point_type"]
                    .as_str()
                    .and_then(|n| InputType::from_name(n).ok()),
                changes_value: flag("changes_value"),
                runs_while_paused: flag("runs_while_paused"),
                keeps_memory: flag("keeps_memory"),
                has_feedback_state: flag("has_feedback_state"),
                is_timing_box: flag("is_timing_box"),
                what_it_does: text("what_it_does"),
                form: text("form"),
                icon: text("icon"),
                modes: None,
                box_values: &[],
            }
        })
        .collect();
    action_registry::install(declarations);
}
