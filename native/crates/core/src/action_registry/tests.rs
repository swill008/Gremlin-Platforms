// SPDX-License-Identifier: GPL-3.0-only

//! The registry's own tests, and the frozen golden table core's unit tests read in place of the real one (the real one
//! is built in the actions crate; `N/actions/tests/registry.rs` checks it against the same file).

use std::sync::OnceLock;

use super::*;
use crate::profile_xml::Node;

const GOLDEN: &str = include_str!("../../../../../test/golden_files/action_registry.json");

fn leak(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

fn heading_of(word: &str) -> Heading {
    match word {
        "map_to" => Heading::MapTo,
        "axis_and_hat" => Heading::AxisAndHat,
        "logic_and_timing" => Heading::LogicAndTiming,
        _ => Heading::Other,
    }
}

/// The value of a box's `<property>` of this name, as a whole number: like the real rule
/// (`actions::props::read_int`) only a property whose `type` is `int` counts.
fn property_int(settings: &Element, name: &str) -> Option<i64> {
    settings
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .filter(|p| {
            p.attribute("type")
                .is_some_and(|kind| kind.eq_ignore_ascii_case("int"))
        })
        .and_then(|p| p.child("value").and_then(Element::text))
        .and_then(|v| v.trim().parse().ok())
}

fn steps_names(settings: &Element) -> Vec<String> {
    let steps = property_int(settings, "steps").unwrap_or(1).max(1);
    (1..=steps).map(|n| n.to_string()).collect()
}

fn direction_names(settings: &Element) -> Vec<String> {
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

/// The golden table as declarations (core's `get` reads it when nothing is installed).
pub(super) fn golden() -> &'static [ActionDeclaration] {
    static TABLE: OnceLock<Vec<ActionDeclaration>> = OnceLock::new();
    TABLE.get_or_init(|| {
        let rows: Vec<serde_json::Value> = serde_json::from_str(GOLDEN).unwrap_or_default();
        rows.iter().map(declaration_of).collect()
    })
}

fn declaration_of(row: &serde_json::Value) -> ActionDeclaration {
    let text = |key: &str| leak(row[key].as_str().unwrap_or(""));
    let flag = |key: &str| row[key].as_bool().unwrap_or(false);
    let inputs: Vec<InputType> = row["inputs"]
        .as_array()
        .map(|l| {
            l.iter()
                .filter_map(|v| v.as_str())
                .filter_map(|n| InputType::from_name(n).ok())
                .collect()
        })
        .unwrap_or_default();
    let points = match &row["points"] {
        serde_json::Value::Array(l) if l.is_empty() => Points::None,
        serde_json::Value::Array(l) if l.len() == 1 && l[0] == "out" => Points::Out,
        serde_json::Value::Array(l) => {
            let names: Vec<&'static str> = l.iter().filter_map(|v| v.as_str()).map(leak).collect();
            Points::Named(Box::leak(names.into_boxed_slice()))
        }
        other => match other["set"].as_str() {
            Some("steps") => Points::FromSettings {
                set: "steps",
                names: steps_names,
            },
            _ => Points::FromSettings {
                set: "directions",
                names: direction_names,
            },
        },
    };
    ActionDeclaration {
        tag: text("tag"),
        name: text("name"),
        short_name: "",
        heading: heading_of(row["heading"].as_str().unwrap_or("")),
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
}

fn settings(properties: &[(&str, &str)]) -> Element {
    let typed: Vec<(&str, &str, &str)> = properties
        .iter()
        .map(|(name, value)| ("int", *name, *value))
        .collect();
    typed_settings(&typed)
}

/// A box element with `<property type name value>` settings, given as (type, name, value).
fn typed_settings(properties: &[(&str, &str, &str)]) -> Element {
    let mut element = Element::new("action");
    for (kind, name, value) in properties {
        let mut property = Element::new("property");
        property.set_attribute("type", kind);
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

fn names_of(tag: &str, element: &Element) -> Vec<String> {
    point_names(tag, element)
}

#[test]
fn the_golden_table_has_the_27_kinds_sorted_by_tag() {
    let tags: Vec<&str> = all().iter().map(|d| d.tag).collect();
    assert_eq!(tags.len(), 27);
    assert!(tags.windows(2).all(|w| w[0] < w[1]));
    assert!(tags.contains(&WAIT));
    assert!(!tags.contains(&"reference"));
    assert!(!tags.contains(&"root"));
}

#[test]
fn an_undeclared_tag_has_no_declaration_and_shows_as_itself() {
    for tag in [
        "test-holder",
        "test-probe",
        "rec",
        "vjoy",
        "condition-axis",
        "echo",
        "from-the-future",
    ] {
        assert!(get(tag).is_none(), "{tag}");
        assert_eq!(shown_name(tag), tag);
        assert!(accepts(tag, InputType::JoystickAxis));
        assert!(accepts(tag, InputType::Keyboard));
    }
    assert_eq!(shown_name("tempo"), "Tempo");
    assert_eq!(shown_name("hat-buttons"), "Hat as Buttons");
}

#[test]
fn accepts_follows_the_declared_inputs() {
    assert!(accepts("response-curve", InputType::JoystickAxis));
    assert!(!accepts("response-curve", InputType::JoystickButton));
    assert!(accepts("wait", InputType::JoystickButton));
    assert!(accepts("wait", InputType::Keyboard));
    assert!(!accepts("wait", InputType::JoystickAxis));
    assert!(!accepts("hat-buttons", InputType::JoystickButton));
}

#[test]
fn wait_is_declared_under_logic_and_timing() {
    let wait = get(WAIT).expect("wait is declared");
    assert_eq!(wait.heading, Heading::LogicAndTiming);
    assert_eq!(wait.heading.title(), "Logic and Timing");
    assert!(wait.is_timing_box);
    assert_eq!(Heading::MapTo.title(), "Map to");
    assert_eq!(Heading::AxisAndHat.title(), "Axis and Hat");
    assert_eq!(Heading::Other.title(), "Other");
}

#[test]
fn only_pause_resume_and_load_profile_run_while_paused() {
    let tags: Vec<&str> = all()
        .iter()
        .filter(|d| d.runs_while_paused)
        .map(|d| d.tag)
        .collect();
    assert_eq!(tags, ["load-profile", "pause-resume"]);
}

#[test]
fn only_smart_toggle_and_tempo_send_a_feedback_state() {
    let tags: Vec<&str> = all()
        .iter()
        .filter(|d| d.has_feedback_state)
        .map(|d| d.tag)
        .collect();
    assert_eq!(tags, ["smart-toggle", "tempo"]);
}

#[test]
fn declared_points_come_in_drawing_order() {
    let none = Element::new("action");
    assert_eq!(names_of("condition", &none), ["true", "false"]);
    assert_eq!(names_of("tempo", &none), ["short", "long"]);
    assert_eq!(names_of("double-tap", &none), ["single", "double"]);
    assert_eq!(names_of("axis-delta", &none), ["positive", "negative"]);
    assert_eq!(names_of("split-axis", &none), ["lower", "upper"]);
    assert_eq!(names_of("dual-axis-deadzone", &none), ["first", "second"]);
    assert_eq!(names_of("response-curve", &none), ["out"]);
    assert_eq!(names_of("wait", &none), ["out"]);
    assert!(names_of("map-to-vjoy", &none).is_empty());
}

// The two tests below check the stand-in table's functions. The real rule lives in the actions crate
// (`chain.rs`, `hat_buttons.rs`); `N/actions/tests/registry.rs` runs the same cases against it, so the
// two cannot drift (RF-7).

#[test]
fn the_chain_has_one_point_for_each_step() {
    let steps = |n: &str| names_of("chain", &settings(&[("steps", n)]));
    assert_eq!(steps("1"), ["1"]);
    assert_eq!(steps("3"), ["1", "2", "3"]);
    // A box with no steps setting, or a smaller one, has the one step a new box has.
    assert_eq!(names_of("chain", &Element::new("action")), ["1"]);
    assert_eq!(steps("0"), ["1"]);
    // Only a whole-number property counts: a string-typed `steps` is no setting.
    let text = typed_settings(&[("string", "steps", "3")]);
    assert_eq!(names_of("chain", &text), ["1"]);
}

#[test]
fn hat_as_buttons_has_a_point_for_each_direction_and_center() {
    let four = names_of("hat-buttons", &settings(&[("button-count", "4")]));
    assert_eq!(four, ["North", "East", "South", "West", "Center"]);
    let eight = names_of("hat-buttons", &settings(&[("button-count", "8")]));
    assert_eq!(eight.len(), 9);
    assert_eq!(eight[1], "North-East");
    assert_eq!(eight[8], "Center");
    // Anything but 8 (or no setting, or a string-typed one) is the four-way hat.
    assert_eq!(names_of("hat-buttons", &Element::new("action")), four);
    assert_eq!(
        names_of("hat-buttons", &settings(&[("button-count", "5")])),
        four
    );
    let text = typed_settings(&[("string", "button-count", "8")]);
    assert_eq!(names_of("hat-buttons", &text), four);
}

#[test]
fn an_undeclared_box_has_the_points_its_connections_leave_from() {
    let mut element = Element::new("action");
    for (point, to) in [("b", "1"), ("a", "2"), ("b", "3")] {
        let mut connect = Element::new("connect");
        connect.set_attribute("point", point);
        connect.set_attribute("to", to);
        element.children.push(Node::Element(connect));
    }
    let mut plain = Element::new("connect");
    plain.set_attribute("to", "4");
    element.children.push(Node::Element(plain));
    assert_eq!(names_of("from-the-future", &element), ["b", "a", "out"]);
}

#[test]
fn the_add_action_order_starts_with_the_three_and_goes_on_by_name() {
    let order = offered_order();
    assert_eq!(order.len(), 27);
    assert_eq!(order[..3], OFFERED_FIRST);
    let rest: Vec<String> = order[3..].iter().map(|t| shown_name(t)).collect();
    assert!(rest.windows(2).all(|w| w[0] <= w[1]));
    assert_eq!(rest[0], "Axis Delta");
}

#[test]
fn map_to_vjoy_is_offered_only_with_a_vjoy_output() {
    let tags = |vjoy| -> Vec<&'static str> {
        offered_for(InputType::JoystickAxis, vjoy)
            .iter()
            .map(|d| d.tag)
            .collect()
    };
    assert!(tags(true).contains(&"map-to-vjoy"));
    assert!(!tags(false).contains(&"map-to-vjoy"));
    // Only kinds that accept the input.
    assert!(!tags(true).contains(&"wait"));
    assert!(offered_for(InputType::JoystickButton, true)
        .iter()
        .any(|d| d.tag == "wait"));
}

#[test]
fn the_kinds_offered_for_an_input_keep_todays_actions_for_order() {
    // Today's `plugin_table::actions_for` lists the kinds in tag order, and the Add Action Menu sorts that list
    // by the person's own order; a kind the person's order doesn't hold (Wait, on every existing install) keeps
    // its place in tag order. The three that a new install offers first (`offered_order`) are not moved here.
    for input in [
        InputType::JoystickAxis,
        InputType::JoystickButton,
        InputType::JoystickHat,
        InputType::Keyboard,
    ] {
        let tags: Vec<&str> = offered_for(input, true).iter().map(|d| d.tag).collect();
        assert!(tags.windows(2).all(|w| w[0] < w[1]), "{input:?}: {tags:?}");
    }
    let tags: Vec<&str> = offered_for(InputType::JoystickButton, true)
        .iter()
        .map(|d| d.tag)
        .collect();
    assert_ne!(tags[0], "map-to-vjoy");
    let at = |tag: &str| tags.iter().position(|t| *t == tag);
    assert!(at("tempo") < at("wait"));
    assert!(at("text-to-speech") < at("wait"));
    assert!(at("macro") < at("map-to-vjoy"));
}

#[test]
fn a_stand_in_table_replaces_the_golden_one_for_the_closure_only() {
    let one = ActionDeclaration {
        tag: "only-one",
        name: "Only One",
        short_name: "",
        heading: Heading::Other,
        inputs: &[InputType::JoystickButton],
        points: Points::Out,
        point_type: None,
        changes_value: false,
        runs_while_paused: false,
        keeps_memory: false,
        has_feedback_state: false,
        is_timing_box: false,
        what_it_does: "",
        form: "",
        icon: "",
        modes: None,
        box_values: &[],
    };
    with_declarations(vec![one], || {
        assert_eq!(all().len(), 1);
        assert_eq!(shown_name("only-one"), "Only One");
        assert!(get("tempo").is_none());
    });
    assert_eq!(all().len(), 27);
    assert!(get("only-one").is_none());
}

#[test]
fn a_panic_in_a_stand_in_closure_puts_the_table_back() {
    let caught = std::panic::catch_unwind(|| {
        with_declarations(Vec::new(), || panic!("on purpose"));
    });
    assert!(caught.is_err());
    assert_eq!(all().len(), 27);
}

/// 16 S324: a kind's `box_values` are not part of the types answer: `actions.types` and its golden table keep their
/// keys, whatever a kind declares.
#[test]
fn box_values_are_not_part_of_to_json() {
    const VALUES: &[BoxValue] = &[BoxValue {
        key: "max",
        label: "Max",
        line: 1,
        editor: ValueEditor::Number {
            step: 0.1,
            min: -1.0,
            max: 1.0,
            decimals: 2,
            scale: 1.0,
            unit: "",
        },
        shared: Some(SharedItem::OscTarget),
    }];
    let bare = golden().first().expect("a golden row").clone();
    let mut with = bare.clone();
    with.box_values = VALUES;
    assert_eq!(with.box_values.len(), 1);
    assert_eq!(with.to_json(), bare.to_json());
    assert!(!with.to_json().to_string().contains("box_values"));
}
