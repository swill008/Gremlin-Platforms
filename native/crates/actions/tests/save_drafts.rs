// SPDX-License-Identifier: GPL-3.0-only

//! What a save leaves out of an action the editor holds half made (the old program keeps these as
//! objects, the Rust profile holds the action's XML): a draft Condition (`is_valid` false:
//! no comparator, or no states: the old program's __init__ code `_to_xml`), a Macro
//! step marked `unfinished="true"` (`_never_filled_in`, the old program's __init__ code)
//! and Merge Axis / Dual Axis Deadzone with an axis not chosen (`is_valid` false, so the
//! action is left out). Each case is compared with the action written without the draft.

use gremlin_core::profile_model::{NoWriteEnv, WriteCtx, Written};
use gremlin_core::profile_xml::{parse_element, Element};

fn written(xml: &str) -> Option<String> {
    let rules = gremlin_actions::validity::rules();
    let action: Element = parse_element(xml).unwrap_or_else(|e| panic!("case parses: {e}"));
    let has = |_: &str| true;
    let ctx = WriteCtx {
        has_action: &has,
        env: &NoWriteEnv,
    };
    match rules.write(&action, &ctx) {
        Written::Node(node) => Some(gremlin_core::profile_model::actions::et_tostring(&node)),
        Written::Dropped => None,
        Written::Unknown => panic!("no write hook"),
    }
}

fn prop(name: &str, kind: &str, value: &str) -> String {
    format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
}

const ID: &str = "aaaaaaaa-0000-4000-8000-000000000001";

fn tail() -> String {
    format!(
        "{}{}",
        prop("action-label", "string", "x"),
        prop("activation-mode", "activation-mode", "both")
    )
}

fn pressed(extra: &str) -> String {
    format!(
        "<condition>{}<comparator>{}{}{}</comparator>{extra}</condition>",
        prop("condition-type", "string", "joystick"),
        prop("comparator-type", "string", "pressed"),
        prop("is-pressed", "bool", "True"),
        prop("test", "string", "pressed")
    )
}

fn stick() -> String {
    format!(
        "<input>{}{}{}</input>",
        prop(
            "device-guid",
            "uuid",
            "11111111-1111-4111-8111-111111111111"
        ),
        prop("input-type", "input_type", "button"),
        prop("input-id", "int", "1")
    )
}

fn condition_action(conditions: &str) -> String {
    format!(
        "<action id=\"{ID}\" type=\"condition\">{}{conditions}<true-actions/><false-actions/>{}</action>",
        prop("logical-operator", "string", "all"),
        tail()
    )
}

#[test]
fn a_condition_action_with_a_draft_condition_is_left_out_whole() {
    // 05 S45, decision 2a (full check 2026-12-14): a draft condition (no states, or no
    // comparator at all) makes the Condition action unfinished, and a save leaves the
    // whole action out. A finished one is written.
    let good = pressed(&stick());
    let want = written(&condition_action(&good)).unwrap_or_default();
    assert!(want.contains("<condition>"));
    let no_states = pressed("");
    let no_comparator = format!(
        "<condition>{}{}</condition>",
        prop("condition-type", "string", "keyboard"),
        stick()
    );
    for draft in [&no_states, &no_comparator] {
        assert_eq!(
            written(&condition_action(&format!("{good}{draft}"))),
            None,
            "{draft}"
        );
    }
    assert_eq!(written(&condition_action(&no_comparator)), None);
}

fn macro_action(steps: &str) -> String {
    format!(
        "<action id=\"{ID}\" type=\"macro\">{}{}{}{}{}{steps}{}</action>",
        prop("is-exclusive", "bool", "False"),
        prop("is-preemptive", "bool", "False"),
        prop("repeat-mode", "string", "single"),
        prop("repeat-count", "int", "1"),
        prop("repeat-delay", "float", "0.1"),
        tail()
    )
}

#[test]
fn a_macro_step_marked_unfinished_is_left_out() {
    let pause = format!(
        "<macro-action type=\"pause\">{}</macro-action>",
        prop("duration", "float", "0.5")
    );
    let want = written(&macro_action(&pause)).unwrap_or_default();
    assert!(want.contains("pause"));
    // A joystick step with nothing chosen, and a key step with no key.
    let drafts = "<macro-action type=\"joystick\" unfinished=\"true\"></macro-action>\
                  <macro-action type=\"key\" unfinished=\"true\"></macro-action>";
    assert_eq!(
        written(&macro_action(&format!("{drafts}{pause}"))).as_deref(),
        Some(want.as_str())
    );
    assert!(!want.contains("unfinished"));
}

#[test]
fn an_axis_pair_action_with_an_axis_not_chosen_is_left_out_of_the_save() {
    for (tag, extra) in [
        ("merge-axis", String::new()),
        (
            "dual-axis-deadzone",
            format!(
                "{}{}",
                prop("outer-deadzone", "float", "1.0"),
                prop("inner-deadzone", "float", "0.0")
            ),
        ),
    ] {
        let axes = |g2: &str, a2: &str| {
            format!(
                "<action id=\"{ID}\" type=\"{tag}\">{}{}{}{}{extra}{}</action>",
                prop("axis1-guid", "uuid", "11111111-1111-4111-8111-111111111111"),
                prop("axis1-axis", "int", "1"),
                prop("axis2-guid", "uuid", g2),
                prop("axis2-axis", "int", a2),
                tail()
            )
        };
        assert_eq!(written(&axes("", "")), None, "{tag}: axis 2 not chosen");
        assert_eq!(written(&axes("", "2")), None, "{tag}: device missing");
    }
}
