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

/// RF-7: the real Chain and Hat as Buttons rules, on the cases core's stand-in table runs too
/// (`core/src/action_registry/tests.rs`): a drift between the two fails one of them.
#[test]
fn the_chain_and_hat_points_follow_the_real_rule_on_the_cases_core_checks() {
    install();
    let names = |tag: &str, element: &Element| action_registry::point_names(tag, element);
    let steps = |n: &str| names("chain", &settings(&[("steps", n)]));
    assert_eq!(names("chain", &Element::new("action")), ["1"]);
    assert_eq!(steps("0"), ["1"]);
    assert_eq!(steps("1"), ["1"]);
    assert_eq!(steps("3"), ["1", "2", "3"]);
    // A string-typed `steps` is no setting: the real reader wants `type="int"`.
    let text = typed_settings(&[("string", "steps", "3")]);
    assert_eq!(names("chain", &text), ["1"]);

    let four = ["North", "East", "South", "West", "Center"];
    let hat = |count: &str| names("hat-buttons", &settings(&[("button-count", count)]));
    assert_eq!(names("hat-buttons", &Element::new("action")), four);
    assert_eq!(hat("4"), four);
    assert_eq!(hat("5"), four);
    let eight = hat("8");
    assert_eq!(eight.len(), 9);
    assert_eq!(eight[1], "North-East");
    assert_eq!(eight[8], "Center");
    let text = typed_settings(&[("string", "button-count", "8")]);
    assert_eq!(names("hat-buttons", &text), four);
}

/// RF-N11: the kinds offered for an input keep the order `actions_for` had (its table is gone:
/// the lists are frozen here as it gave them, `vjoy` first, then without Map to vJoy).
#[test]
fn the_kinds_offered_for_an_input_keep_the_order_of_actions_for() {
    install();
    const BUTTONS: [&str; 21] = [
        "chain",
        "change-mode",
        "condition",
        "description",
        "double-tap",
        "load-profile",
        "macro",
        "map-to-keyboard",
        "map-to-logical-device",
        "map-to-mouse",
        "map-to-vjoy",
        "map-to-xbox",
        "pause-resume",
        "play-sound",
        "reference",
        "root",
        "run-command",
        "send-osc",
        "smart-toggle",
        "tempo",
        "text-to-speech",
    ];
    const AXIS: [&str; 15] = [
        "axis-delta",
        "axis-sensitivity",
        "condition",
        "description",
        "dual-axis-deadzone",
        "map-to-logical-device",
        "map-to-mouse",
        "map-to-vjoy",
        "map-to-xbox",
        "merge-axis",
        "reference",
        "response-curve",
        "root",
        "send-osc",
        "split-axis",
    ];
    const HAT: [&str; 9] = [
        "condition",
        "description",
        "hat-buttons",
        "map-to-logical-device",
        "map-to-mouse",
        "map-to-vjoy",
        "map-to-xbox",
        "reference",
        "root",
    ];
    let mut compared = 0;
    for (input, frozen) in [
        (InputType::JoystickAxis, &AXIS[..]),
        (InputType::JoystickButton, &BUTTONS[..]),
        (InputType::JoystickHat, &HAT[..]),
        (InputType::Keyboard, &BUTTONS[..]),
    ] {
        for vjoy in [true, false] {
            let today: Vec<String> = frozen
                .iter()
                .filter(|tag| vjoy || **tag != "map-to-vjoy")
                .map(|tag| (*tag).to_owned())
                .collect();
            let offered: Vec<String> = action_registry::offered_for(input, vjoy)
                .iter()
                .map(|d| d.tag.to_owned())
                .collect();
            // Wait is new, Root and Reference are gone: compare the kinds both lists hold.
            let both = |list: &[String], other: &[String]| -> Vec<String> {
                list.iter().filter(|t| other.contains(t)).cloned().collect()
            };
            let (a, b) = (both(&today, &offered), both(&offered, &today));
            assert_eq!(a, b, "{input:?} vjoy={vjoy}");
            compared += a.len();
        }
    }
    assert!(compared > 20);
}

/// The guard of the kinds whose settings name a mode (16 S91, 04 S46; the lead, job 61's
/// follow-up): the kinds that declare `modes` are exactly the kinds the rename and delete code
/// handles (`rename_target_modes`, `rename_mode_in_whole_box`, `forget_mode_in_box`), today Change
/// Mode and Condition. Every registered kind gets one sample box whose settings hold the mode
/// "Fight" in both known shapes (a Change Mode `<target-mode>`, a Condition's **current mode is
/// …** test): its declaration finds Fight exactly when that code changes the box. A kind that
/// declares `modes` while the rename or delete misses it, or the reverse, fails here; so does a
/// change of the list below.
#[test]
fn the_kinds_that_name_modes_are_the_kinds_the_rename_and_delete_change() {
    use gremlin_core::profile_model::actions::{forget_mode_in_box, rename_target_modes};
    use gremlin_core::profile_model::modes::rename_mode_in_whole_box;
    install();
    let sample = |tag: &str| {
        gremlin_core::profile_xml::parse_element(&format!(
            "<action id=\"x\" type=\"{tag}\">\
             <target-mode><property type=\"string\"><name>name</name><value>Fight</value>\
             </property></target-mode>\
             <condition><property type=\"string\"><name>condition-type</name>\
             <value>current_mode</value></property><modes><mode>Fight</mode></modes></condition>\
             </action>"
        ))
        .unwrap()
    };
    let mut declared = BTreeSet::new();
    let mut handled = BTreeSet::new();
    for declaration in action_registry::all() {
        let tag = declaration.tag;
        let names = action_registry::modes_named(&sample(tag));
        if declaration.modes.is_some() {
            assert_eq!(
                names,
                ["Fight"],
                "{tag} declares the mode its settings hold"
            );
            declared.insert(tag);
        } else {
            assert!(names.is_empty(), "{tag} names no mode");
        }
        let mut renamed = sample(tag);
        let by_target = rename_target_modes(&mut renamed, "Fight", "Air");
        let mut whole = sample(tag);
        let by_whole = rename_mode_in_whole_box(&mut whole, "Fight", "Air");
        let mut forgotten = sample(tag);
        forget_mode_in_box(&mut forgotten, "Fight");
        let by_forget = forgotten != sample(tag);
        if by_whole || by_target || by_forget {
            assert!(
                by_whole,
                "{tag}: the whole-box rename reaches what the others change"
            );
            handled.insert(tag);
        }
    }
    assert_eq!(declared, handled);
    assert_eq!(declared, BTreeSet::from(["change-mode", "condition"]));
}

// ---- The lists of kinds left outside the registry (16 S47, RB1; contract 3.4) ----
//
// The registry owns the kinds. Two lists stay constants in the ui crate, which this crate cannot link: the forms'
// field table `FIELDS` and the families' `TAGS`. They are read as text, like the QML the ui tests read, so there
// is no new dependency and no Qt. Every other list is gone, and `test/unit/test_removed_names.py` checks that.

const FIELDS_RS: &str = include_str!("../../ui/src/action_editor_backend/fields.rs");
const FAMILIES_RS: &str = include_str!("../../ui/src/action_editor_backend/registry.rs");

/// The tags of `list` that `declared` does not hold, in the list's order.
fn unlisted(list: &[&str], declared: &[&str]) -> Vec<String> {
    list.iter()
        .filter(|tag| !declared.contains(tag))
        .map(|tag| (*tag).to_owned())
        .collect()
}

/// The tags of `declared` that `list` lacks, in the declared order.
fn missing(list: &[&str], declared: &[&str]) -> Vec<String> {
    unlisted(declared, list)
}

fn declared_tags() -> Vec<String> {
    registry::declarations()
        .iter()
        .map(|d| d.tag.to_owned())
        .collect()
}

/// The text of the `const NAME` item: from its name to the first `];` at the start of a line.
fn const_region<'a>(source: &'a str, name: &str) -> &'a str {
    let start = source
        .find(&format!("const {name}"))
        .unwrap_or_else(|| panic!("no `const {name}` in the file"));
    let rest = &source[start..];
    let end = rest
        .find("\n];")
        .unwrap_or_else(|| panic!("`const {name}` has no closing `];`"));
    &rest[..end]
}

/// The kind of every `("tag", &[...])` entry of the `FIELDS` table (the entry may span lines).
fn fields_tags(source: &str) -> Vec<String> {
    let region = const_region(source, "FIELDS");
    let mut tags = Vec::new();
    for (at, _) in region.match_indices("&[") {
        // Walk back over `("tag",` ; a list that is not a tuple's second member is skipped.
        let before = region[..at].trim_end();
        let Some(before) = before.strip_suffix(',') else {
            continue;
        };
        let Some(before) = before.trim_end().strip_suffix('"') else {
            continue;
        };
        let Some(open) = before.rfind('"') else {
            continue;
        };
        let tag = &before[open + 1..];
        let opens_a_tuple = before[..open].trim_end().ends_with('(');
        let is_a_tag = !tag.is_empty() && tag.chars().all(|c| c.is_ascii_lowercase() || c == '-');
        if opens_a_tuple && is_a_tag {
            tags.push(tag.to_owned());
        }
    }
    tags
}

/// The strings of the `TAGS` array of the families.
fn family_tags(source: &str) -> Vec<String> {
    const_region(source, "TAGS")
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

fn as_strs(tags: &[String]) -> Vec<&str> {
    tags.iter().map(String::as_str).collect()
}

/// 16 S47, RB1: every tag in the lists that stay constants is a declared kind. It fails on today's tree (the
/// `FIELDS` table of `ui/action_editor_backend/fields.rs` has `root` and the families' `TAGS` of `registry.rs`
/// has `reference`, neither declared) and passes once FORMS-A has taken Reference out.
#[test]
fn no_kind_list_is_left_that_the_registry_does_not_own() {
    let declared = declared_tags();
    let declared = as_strs(&declared);
    let fields = fields_tags(FIELDS_RS);
    let families = family_tags(FAMILIES_RS);
    assert!(fields.len() > 15, "FIELDS was not read: {fields:?}");
    assert!(families.len() > 5, "TAGS was not read: {families:?}");
    assert_eq!(
        unlisted(&as_strs(&fields), &declared),
        Vec::<String>::new(),
        "FIELDS names kinds the registry does not declare"
    );
    assert_eq!(
        unlisted(&as_strs(&families), &declared),
        Vec::<String>::new(),
        "the families' TAGS name kinds the registry does not declare"
    );
}

/// The comparison itself reports a planted case: an unknown kind in a list, and a declared kind a list lacks.
/// It fails on today's code only in that `unlisted` and `missing` do not exist; the planted lists are the proof.
#[test]
fn a_planted_unknown_kind_is_reported() {
    assert_eq!(
        unlisted(&["tempo", "frobnicate"], &["tempo", "wait"]),
        vec!["frobnicate".to_owned()]
    );
    assert_eq!(
        missing(&["tempo"], &["tempo", "wait"]),
        vec!["wait".to_owned()]
    );
    // The same helpers on the real table: leaving one declared kind out of the list names it.
    let declared = declared_tags();
    let declared = as_strs(&declared);
    let without_wait: Vec<&str> = declared.iter().copied().filter(|t| *t != WAIT).collect();
    assert_eq!(missing(&without_wait, &declared), vec![WAIT.to_owned()]);
    // The readers of the two lists read a planted source too.
    let planted = "pub const FIELDS: &[(&str, &[Field])] = &[\n    (\"tempo\", &[fl(\"delay\", \"d\")]),\n    (\n        \"frobnicate\",\n        &[s(\"a\", \"b\")],\n    ),\n];\n";
    assert_eq!(fields_tags(planted), vec!["tempo", "frobnicate"]);
    let planted = "pub const TAGS: [&str; 2] = [\n    \"condition\",\n    \"frobnicate\",\n];\n";
    assert_eq!(family_tags(planted), vec!["condition", "frobnicate"]);
}

/// The reverse of the test above (G9): every declared kind has a form row, in the table-driven `FIELDS` or in
/// the families' `TAGS` (the kinds with calls of their own). A new kind, or Wait forgotten, would open an empty
/// dialog. It fails on today's tree (`FIELDS` has no `wait`, and `root` is not a kind) and passes once FORMS-A
/// has added Wait to `FIELDS`. On a correct tree FIELDS holds 21 table-driven kinds and Wait, `TAGS` 9 families,
/// 4 of them in both (dual-axis-deadzone, map-to-logical-device, map-to-xbox, merge-axis): 27 kinds.
#[test]
fn every_declared_kind_has_a_form_row() {
    let declared = declared_tags();
    let declared = as_strs(&declared);
    let fields = fields_tags(FIELDS_RS);
    assert!(
        fields.iter().any(|t| t == WAIT),
        "FIELDS has no row for Wait"
    );
    let mut rows: Vec<String> = fields;
    rows.extend(family_tags(FAMILIES_RS));
    rows.sort();
    rows.dedup();
    assert_eq!(
        missing(&as_strs(&rows), &declared),
        Vec::<String>::new(),
        "declared kinds with no form row"
    );
    assert_eq!(
        unlisted(&as_strs(&rows), &declared),
        Vec::<String>::new(),
        "form rows of kinds that are not declared"
    );
}
