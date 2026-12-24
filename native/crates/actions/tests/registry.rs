// SPDX-License-Identifier: GPL-3.0-only

//! Keeps the action registry (each kind's own `declaration()`), the builders in the factory and the frozen golden
//! table `test/golden_files/action_registry.json` in step (16 S47-S50; 05 S1-S3). Core's unit tests read the same
//! golden file, so core's stand-in and the real table cannot drift.

use std::collections::BTreeSet;

use gremlin_actions::registry;
use gremlin_core::action_registry::{self, Heading, OFFERED_FIRST, WAIT};
use gremlin_core::event::InputType;
use gremlin_core::profile_xml::{Element, Node};
use gremlin_core::wiring::ActionFactory;

mod common;

const GOLDEN: &str = include_str!("../../../../test/golden_files/action_registry.json");

fn registered() -> ActionFactory {
    let mut factory = ActionFactory::new();
    gremlin_actions::register_all(&mut factory);
    factory
}

fn install() {
    registry::install();
}

/// A box element with `<property type="int">` settings.
fn settings(properties: &[(&str, &str)]) -> Element {
    let mut element = Element::new("action");
    for (name, value) in properties {
        let mut property = Element::new("property");
        property.set_attribute("type", "int");
        property
            .children
            .push(Node::Element(Element::with_text("name", name)));
        property
            .children
            .push(Node::Element(Element::with_text("value", value)));
        element.children.push(Node::Element(property));
    }
    element
}

/// 16 S47: every kind has a declaration and every declaration a builder, and no other kind is built. It fails on
/// today's code (no registry), and at checkpoint A until WAIT (Wait's builder) and LEAVES (Reference and Root out of
/// the factory) are merged.
#[test]
fn every_builder_tag_has_a_declaration_and_the_reverse() {
    let declared: Vec<String> = registry::declarations()
        .iter()
        .map(|d| d.tag.to_owned())
        .collect();
    let mut built = registered().tags();
    built.sort();
    assert_eq!(built, declared);
}

#[test]
fn the_declarations_equal_the_golden_table() {
    let want: Vec<serde_json::Value> = serde_json::from_str(GOLDEN).unwrap_or_default();
    let got: Vec<serde_json::Value> = registry::declarations()
        .iter()
        .map(|d| d.to_json())
        .collect();
    assert_eq!(got.len(), 27);
    // In tag order, like the golden table.
    let mut sorted = got;
    sorted.sort_by(|a, b| a["tag"].as_str().cmp(&b["tag"].as_str()));
    assert_eq!(sorted, want);
}

#[test]
fn each_kinds_points_are_those_of_the_contract() {
    install();
    let none = Element::new("action");
    let names = |tag: &str| action_registry::point_names(tag, &none);
    assert_eq!(names("axis-delta"), ["positive", "negative"]);
    assert_eq!(names("condition"), ["true", "false"]);
    assert_eq!(names("double-tap"), ["single", "double"]);
    assert_eq!(names("dual-axis-deadzone"), ["first", "second"]);
    assert_eq!(names("split-axis"), ["lower", "upper"]);
    assert_eq!(names("tempo"), ["short", "long"]);
    for tag in [
        "axis-sensitivity",
        "response-curve",
        "merge-axis",
        "smart-toggle",
        "wait",
    ] {
        assert_eq!(names(tag), ["out"], "{tag}");
    }
    for tag in [
        "change-mode",
        "description",
        "load-profile",
        "macro",
        "map-to-keyboard",
        "map-to-logical-device",
        "map-to-mouse",
        "map-to-vjoy",
        "map-to-xbox",
        "pause-resume",
        "play-sound",
        "run-command",
        "send-osc",
        "text-to-speech",
    ] {
        assert!(names(tag).is_empty(), "{tag}");
    }
}

#[test]
fn the_chain_points_come_from_its_steps_setting() {
    install();
    let points = |element: &Element| action_registry::point_names("chain", element);
    assert_eq!(points(&settings(&[("steps", "1")])), ["1"]);
    assert_eq!(points(&settings(&[("steps", "3")])), ["1", "2", "3"]);
}

#[test]
fn hat_as_buttons_points_come_from_its_button_count() {
    install();
    let points = |count: &str| {
        action_registry::point_names("hat-buttons", &settings(&[("button-count", count)]))
    };
    assert_eq!(points("4"), ["North", "East", "South", "West", "Center"]);
    assert_eq!(
        points("8"),
        [
            "North",
            "North-East",
            "East",
            "South-East",
            "South",
            "South-West",
            "West",
            "North-West",
            "Center"
        ]
    );
}

#[test]
fn wait_is_declared_under_logic_and_timing() {
    install();
    let wait = action_registry::get(WAIT).expect("wait is declared");
    assert_eq!(wait.heading, Heading::LogicAndTiming);
    assert_eq!(wait.name, "Wait");
    assert_eq!(
        wait.inputs,
        [InputType::JoystickButton, InputType::Keyboard]
    );
    assert!(wait.is_timing_box);
}

#[test]
fn only_pause_and_load_profile_run_while_paused() {
    let tags: Vec<&str> = registry::declarations()
        .iter()
        .filter(|d| d.runs_while_paused)
        .map(|d| d.tag)
        .collect();
    let mut tags = tags;
    tags.sort_unstable();
    assert_eq!(tags, ["load-profile", "pause-resume"]);
}

#[test]
fn only_smart_toggle_and_tempo_send_a_feedback_state() {
    let mut tags: Vec<&str> = registry::declarations()
        .iter()
        .filter(|d| d.has_feedback_state)
        .map(|d| d.tag)
        .collect();
    tags.sort_unstable();
    assert_eq!(tags, ["smart-toggle", "tempo"]);
}

/// 05 S2, S3: user action plugins are not supported. The kinds and the names Add Action offers are exactly the
/// program's own (the frozen list, less the two kinds the Binding Flow removes, plus Wait): nothing is added from
/// anywhere else.
#[test]
fn the_action_types_are_the_built_in_ones_only() {
    install();
    let built_in: BTreeSet<&str> = common::ACTION_TAGS
        .iter()
        .map(|(tag, _)| *tag)
        .filter(|tag| !matches!(*tag, "root" | "reference"))
        .chain([WAIT])
        .collect();
    let declared: BTreeSet<&str> = action_registry::all().iter().map(|d| d.tag).collect();
    assert_eq!(declared, built_in);
    let names: BTreeSet<String> = action_registry::offered_order()
        .into_iter()
        .map(action_registry::shown_name)
        .collect();
    let built_in_names: BTreeSet<String> = common::ACTION_TAGS
        .iter()
        .filter(|(tag, _)| !matches!(*tag, "root" | "reference"))
        .map(|(_, name)| (*name).to_owned())
        .chain(["Wait".to_owned()])
        .collect();
    assert_eq!(names, built_in_names);
}

#[test]
fn the_add_action_order_starts_with_the_three_then_goes_by_name() {
    install();
    let order = action_registry::offered_order();
    assert_eq!(order[..3], OFFERED_FIRST);
    let rest: Vec<String> = order[3..]
        .iter()
        .map(|t| action_registry::shown_name(t))
        .collect();
    assert!(rest.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(rest[0], "Axis Delta");
}

#[test]
fn map_to_vjoy_is_offered_only_with_a_vjoy_output() {
    install();
    let tags = |vjoy| -> Vec<&'static str> {
        action_registry::offered_for(InputType::JoystickAxis, vjoy)
            .iter()
            .map(|d| d.tag)
            .collect()
    };
    assert!(tags(true).contains(&"map-to-vjoy"));
    assert!(!tags(false).contains(&"map-to-vjoy"));
}
