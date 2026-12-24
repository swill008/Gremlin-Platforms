// SPDX-License-Identifier: GPL-3.0-only

//! What makes each action type unfinished (the feedback entries of type Error,
//! which make an action invalid): registered with the core's [`ActionRules`] the way
//! `register_all` registers builders. A save leaves an unfinished action out of the
//! profile and the Run leaves it out (05 Q3, S34). Warnings never make an action
//! invalid, so they are not here.
//!
//! An action's data is its XML, so "not set" is a missing or empty property (the file can't hold a
//! `None`).

use gremlin_core::event::InputType;
use gremlin_core::osc;
use gremlin_core::profile_model::{actions::property, ActionRules, CreateCtx};
use gremlin_core::profile_xml::{Element, Node};
use gremlin_core::py_repr::float_repr;
use gremlin_core::pyfloat::python_float;

/// A property's value text; None when the property or its value is missing.
pub(crate) fn value(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
}

/// The value text, "" when missing (an empty string).
pub(crate) fn text(action: &Element, name: &str) -> String {
    value(action, name).unwrap_or_default()
}

/// An axis pair is set when the axis' device and number are both chosen.
fn axis_is_set(action: &Element, prefix: &str) -> bool {
    ["guid", "axis"]
        .iter()
        .all(|part| value(action, &format!("{prefix}-{part}")).is_some_and(|v| !v.is_empty()))
}

fn finished(_: &Element) -> Vec<String> {
    Vec::new()
}

/// The Condition's unfinished conditions: the ones the editor marks with the red "!"
/// and a save would drop. One error per condition.
/// Spec 05 S45, decision 2a of the 2026-12-14
/// full check. Every condition needs a comparator (a Current Input one too: a damaged file
/// can lack it, GC-ACTIONS-2-2); a Keyboard or Joystick one also needs at least one input.
pub(crate) fn condition_rule(action: &Element) -> Vec<String> {
    fn walk(node: &Element, errors: &mut Vec<String>) {
        for child in node.elements() {
            if child.tag == "condition" {
                let kind = text(child, "condition-type");
                let name = match kind.as_str() {
                    "keyboard" => "Keyboard",
                    "joystick" => "Joystick",
                    "vjoy" => "vJoy",
                    "logical_device" => "Logical Device",
                    "current_input" => "Current Input",
                    _ => "A",
                };
                let needs_input = matches!(kind.as_str(), "keyboard" | "joystick");
                if needs_input && !child.elements().any(|e| e.tag == "input") {
                    let what = if kind == "keyboard" {
                        "no key chosen"
                    } else {
                        "no input chosen"
                    };
                    errors.push(format!("{name} condition has {what}."));
                } else if !child.elements().any(|e| e.tag == "comparator") {
                    errors.push(format!("{name} condition has no test set."));
                }
            }
            walk(child, errors);
        }
    }
    let mut errors = Vec::new();
    walk(action, &mut errors);
    errors
}

/// Dual Axis Deadzone's errors.
pub(crate) fn dual_axis_deadzone(action: &Element) -> Vec<String> {
    let mut errors = Vec::new();
    if !(axis_is_set(action, "axis1") && axis_is_set(action, "axis2")) {
        errors.push("Choose both axes.".to_owned());
    }
    let limit = |name: &str, fallback: f64| {
        value(action, name)
            .and_then(|t| python_float(&t))
            .unwrap_or(fallback)
    };
    if (limit("outer-deadzone", 1.0) - limit("inner-deadzone", 0.0)).abs() < 0.01 {
        errors.push(
            "The outer and inner deadzones are too close together. Move them further apart."
                .to_owned(),
        );
    }
    errors
}

/// Load Profile's errors: no file
/// chosen is an error; a file missing now is only a warning.
fn load_profile(action: &Element) -> Vec<String> {
    if text(action, "load-profile").is_empty() {
        vec!["Choose a profile file.".to_owned()]
    } else {
        Vec::new()
    }
}

/// Map to Keyboard's errors.
pub(crate) fn map_to_keyboard(action: &Element) -> Vec<String> {
    if action.elements().any(|e| e.tag == "input") {
        Vec::new()
    } else {
        vec!["You haven't chosen any keys yet, so this action does nothing.".to_owned()]
    }
}

/// Merge Axis' errors.
pub(crate) fn merge_axis(action: &Element) -> Vec<String> {
    if axis_is_set(action, "axis1") && axis_is_set(action, "axis2") {
        Vec::new()
    } else {
        vec!["Choose both axes.".to_owned()]
    }
}

/// Play Sound's errors: no file is an
/// error; a file not found is a warning.
pub(crate) fn play_sound(action: &Element) -> Vec<String> {
    if text(action, "filename").trim().is_empty() {
        vec!["Choose a sound file.".to_owned()]
    } else {
        Vec::new()
    }
}

/// Reference: always an error.
fn reference(_: &Element) -> Vec<String> {
    vec!["Always invalid, use to insert an existing action into the profile.".to_owned()]
}

/// Run Command's errors.
pub(crate) fn run_command(action: &Element) -> Vec<String> {
    if text(action, "executable").trim().is_empty() {
        vec!["Choose the program to run.".to_owned()]
    } else {
        Vec::new()
    }
}

/// Send OSC's errors: why the address
/// can't be sent to (the trimmed address checked as a plain address, no pattern).
pub(crate) fn send_osc(action: &Element) -> Vec<String> {
    let why = osc::check(text(action, "address").trim(), false);
    if why.is_empty() {
        Vec::new()
    } else {
        vec![why]
    }
}

/// Text to Speech's errors: empty
/// text is an error; speech not available is a warning.
pub(crate) fn text_to_speech(action: &Element) -> Vec<String> {
    if text(action, "text").trim().is_empty() {
        vec!["The text field is empty. Type some text.".to_owned()]
    } else {
        Vec::new()
    }
}

/// `root`: finished whatever it carries. The `plugin-command` property (the link to a program
/// plugin's command, 15-plugins S10) is neutral data and never makes a root unfinished: a
/// binding is not lost on a Save because a link looks odd.
pub(crate) fn root(_: &Element) -> Vec<String> {
    Vec::new()
}

/// The eight directions of a vJoy hat (`vjoy-hat-direction`).
const HAT_DIRECTIONS: [&str; 8] = [
    "north",
    "north-east",
    "east",
    "south-east",
    "south",
    "south-west",
    "west",
    "north-west",
];

/// Map to vJoy's two properties for a button that drives a hat direction or half an axis
/// (05 S185, S186): `vjoy-hat-direction` is one of the eight directions, `axis-button-end`
/// is `upper` or `lower`; both compared trimmed and in lower case, as the action and the
/// writer read them. Absent or empty: as before. A value on an output it doesn't apply to
/// is ignored (the editor keeps it while the output type changes; the action and the writer
/// ignore it too), so only an unknown value is an error. The action itself is `map_to_vjoy.rs`.
pub(crate) fn map_to_vjoy(action: &Element) -> Vec<String> {
    let mut errors = Vec::new();
    let clean = |name: &str| text(action, name).trim().to_lowercase();
    let direction = clean("vjoy-hat-direction");
    if !direction.is_empty() && !HAT_DIRECTIONS.contains(&direction.as_str()) {
        errors.push("Choose one of the eight hat directions.".to_owned());
    }
    let end = clean("axis-button-end");
    if !end.is_empty() && end != "upper" && end != "lower" {
        errors.push("Choose the upper or the lower end of the axis.".to_owned());
    }
    errors
}

// ---- new actions (made for an input type, with the label set to the name) ----

/// A new action element: its id (drawn here), then what `body` adds, then the label and
/// the activation mode every action ends with.
fn made(
    ctx: &mut CreateCtx<'_>,
    tag: &str,
    id: Option<String>,
    mode: &str,
    body: impl FnOnce(&mut Element, &CreateCtx<'_>),
) -> Option<Element> {
    let id = id.unwrap_or_else(|| ctx.next_id());
    let mut action = Element::new("action");
    action.set_attribute("id", &id);
    action.set_attribute("type", tag);
    body(&mut action, ctx);
    action
        .children
        .push(Node::Element(property("string", "action-label", ctx.name)));
    action.children.push(Node::Element(property(
        "activation-mode",
        "activation-mode",
        mode,
    )));
    Some(action)
}

fn add(action: &mut Element, kind: &str, name: &str, value: &str) {
    action
        .children
        .push(Node::Element(property(kind, name, value)));
}

fn list(action: &mut Element, tag: &str) {
    action.children.push(Node::Element(Element::new(tag)));
}

fn axis_delta(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "axis-delta", None, "disallowed", |a, c| {
        // `Configuration().value("action", "axis-delta", "threshold")`.
        let threshold = c.env.defaults.axis_delta_threshold.unwrap_or(0.1);
        add(a, "float", "threshold", &float_repr(threshold));
        list(a, "positive-actions");
        list(a, "negative-actions");
    })
}

fn axis_sensitivity(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "axis-sensitivity", None, "disallowed", |a, _| {
        add(a, "string", "shape", "center");
        add(a, "string", "gentle-end", "start");
        add(a, "int", "curvature", "0");
        add(a, "int", "output-range", "100");
    })
}

fn chain(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "chain", None, "disallowed", |a, _| {
        list(a, "chain-0");
        add(a, "float", "timeout", "0.0");
    })
}

fn change_mode(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "change-mode", None, "press", |a, c| {
        add(a, "string", "change-type", "Switch");
        let mut target = Element::new("target-mode");
        target
            .children
            .push(Node::Element(property("string", "name", c.first_mode)));
        a.children.push(Node::Element(target));
    })
}

fn condition(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "condition", None, "both", |a, _| {
        add(a, "string", "logical-operator", "all");
        list(a, "true-actions");
        list(a, "false-actions");
    })
}

fn description(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "description", None, "disallowed", |a, _| {
        add(a, "string", "description", "");
    })
}

fn double_tap(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "double-tap", None, "disallowed", |a, c| {
        list(a, "single-actions");
        list(a, "double-actions");
        // `Configuration().value("action", "double-tap", "duration")`.
        let duration = c.env.defaults.double_tap_duration.unwrap_or(0.5);
        add(a, "float", "threshold", &float_repr(duration));
        add(a, "string", "activate-on", "exclusive");
    })
}

/// Dual Axis Deadzone before its axes are chosen: it can't be written yet; the axes are empty values here.
fn dual_axis_deadzone_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "dual-axis-deadzone", None, "disallowed", |a, _| {
        add(a, "string", "label", "");
        add(a, "float", "inner-deadzone", "0.0");
        add(a, "float", "outer-deadzone", "1.0");
        for prefix in ["axis1", "axis2"] {
            add(a, "uuid", &format!("{prefix}-guid"), "");
            add(a, "int", &format!("{prefix}-axis"), "");
        }
        list(a, "output1-actions");
        list(a, "output2-actions");
    })
}

fn hat_buttons(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "hat-buttons", None, "disallowed", |a, _| {
        add(a, "int", "button-count", "4");
        for direction in ["North", "East", "South", "West", "Center"] {
            list(a, direction);
        }
    })
}

fn load_profile_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "load-profile", None, "press", |a, _| {
        add(a, "string", "load-profile", "");
    })
}

fn macro_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "macro", None, "press", |a, _| {
        add(a, "bool", "is-exclusive", "False");
        add(a, "bool", "is-preemptive", "False");
        add(a, "string", "repeat-mode", "Single");
        add(a, "int", "repeat-count", "1");
        add(a, "float", "repeat-delay", "0.1");
    })
}

fn map_to_keyboard_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "map-to-keyboard", None, "both", |_, _| {})
}

/// The input type a Logical Device or vJoy control has for a binding of `behavior` (a key is
/// a button).
fn control_type(behavior: InputType) -> InputType {
    if behavior == InputType::Keyboard {
        InputType::JoystickButton
    } else {
        behavior
    }
}

/// Map to Logical Device: the first control of the type, else number 1 with a new uid (drawn before the action's
/// own id).
fn map_to_logical_device_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    let kind = control_type(ctx.behavior);
    let (number, uid, id) = match ctx.env.logical_first.clone() {
        Some((number, uid)) => (number, uid, None),
        None => {
            let uid = ctx.next_id().replace('-', "");
            (1, uid, Some(ctx.next_id()))
        }
    };
    made(ctx, "map-to-logical-device", id, "both", |a, _| {
        add(a, "int", "logical-input-id", &number.to_string());
        add(a, "input_type", "logical-input-type", kind.name());
        add(a, "string", "logical-input-uid", &uid);
        match kind {
            InputType::JoystickAxis => {
                add(a, "axis_mode", "axis-mode", "absolute");
                add(a, "float", "axis-scaling", "1.0");
            }
            InputType::JoystickButton => add(a, "bool", "button-inverted", "False"),
            _ => {}
        }
    })
}

fn map_to_mouse_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "map-to-mouse", None, "both", |a, c| {
        if control_type(c.behavior) == InputType::JoystickButton {
            add(a, "string", "mode", "Button");
            add(a, "string", "button", "Left");
        } else {
            add(a, "string", "mode", "Motion");
            add(a, "int", "direction", "0");
            add(a, "int", "min-speed", "50");
            add(a, "int", "max-speed", "250");
            add(a, "float", "time-to-max-speed", "1.0");
        }
    })
}

/// Map to vJoy: the first vJoy output device (and, for an axis, its first axis); with none it
/// can't be created.
fn map_to_vjoy_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    let (device, first_axis) = ctx.env.vjoy_first?;
    let kind = control_type(ctx.behavior);
    let input = if kind == InputType::JoystickAxis {
        first_axis.unwrap_or(1)
    } else {
        1
    };
    made(ctx, "map-to-vjoy", None, "both", |a, c| {
        add(a, "int", "vjoy-device-id", &device.to_string());
        add(a, "int", "vjoy-input-id", &input.to_string());
        add(a, "input_type", "vjoy-input-type", c.behavior.name());
        match c.behavior {
            InputType::JoystickAxis => {
                add(a, "axis_mode", "axis-mode", "absolute");
                add(a, "float", "axis-scaling", "1.0");
            }
            InputType::JoystickButton => add(a, "bool", "button-inverted", "False"),
            _ => {}
        }
    })
}

fn map_to_xbox_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "map-to-xbox", None, "both", |a, c| {
        add(a, "int", "xbox-device-id", "1");
        let target = match c.behavior {
            InputType::JoystickAxis => "left_stick_x",
            InputType::JoystickHat => "dpad",
            _ => "a",
        };
        add(a, "string", "xbox-target", target);
        add(a, "bool", "button-inverted", "False");
        add(a, "string", "trigger-range", "full");
    })
}

/// Merge Axis before its axes are chosen: it can't be written yet; the axes are empty
/// values here.
fn merge_axis_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "merge-axis", None, "disallowed", |a, _| {
        add(a, "string", "label", "");
        for prefix in ["axis1", "axis2"] {
            add(a, "uuid", &format!("{prefix}-guid"), "");
            add(a, "int", &format!("{prefix}-axis"), "");
        }
        add(a, "string", "operation", "average");
        list(a, "actions");
    })
}

fn pause_resume(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "pause-resume", None, "press", |a, _| {
        add(a, "string", "operation", "Pause");
    })
}

fn play_sound_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "play-sound", None, "press", |a, _| {
        add(a, "string", "filename", "");
        add(a, "int", "volume", "50");
    })
}

/// `ReferenceData`: a placeholder that has no file form; just its label and mode.
fn reference_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "reference", None, "disallowed", |_, _| {})
}

fn response_curve(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "response-curve", None, "disallowed", |a, _| {
        let mut zone = Element::new("deadzone");
        for (name, value) in [
            ("low", "-1.0"),
            ("center-low", "0.0"),
            ("center-high", "0.0"),
            ("high", "1.0"),
        ] {
            zone.children
                .push(Node::Element(property("float", name, value)));
        }
        a.children.push(Node::Element(zone));
        let mut points = Element::new("control-points");
        for point in ["-1.0,-1.0", "1.0,1.0"] {
            points
                .children
                .push(Node::Element(property("point2d", "point", point)));
        }
        a.children.push(Node::Element(points));
        add(a, "string", "curve-type", "PiecewiseLinear");
        add(a, "bool", "symmetric", "False");
    })
}

fn root_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    let id = ctx.next_id();
    Some(gremlin_core::profile_model::actions::new_root(&id))
}

fn run_command_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "run-command", None, "press", |a, _| {
        add(a, "string", "executable", "");
        add(a, "string", "arguments", "");
    })
}

/// Send OSC: OSC's first target, else
/// the reply target.
fn send_osc_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "send-osc", None, "press", |a, c| {
        let (target, name) = c
            .env
            .osc_target
            .clone()
            .unwrap_or_else(|| ("reply".to_owned(), String::new()));
        add(a, "string", "target", &target);
        add(a, "string", "target-name", &name);
        add(a, "string", "address", "");
        add(
            a,
            "string",
            "values",
            r#"[{"source": "input", "value": "", "type": "auto"}]"#,
        );
        add(a, "float", "input-min", "0.0");
        add(a, "float", "input-max", "1.0");
    })
}

fn smart_toggle(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "smart-toggle", None, "disallowed", |a, c| {
        list(a, "actions");
        // `Configuration().value("action", "smart-toggle", "duration")`.
        let delay = c.env.defaults.smart_toggle_duration.unwrap_or(0.5);
        add(a, "float", "delay", &float_repr(delay));
    })
}

fn split_axis(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "split-axis", None, "disallowed", |a, _| {
        add(a, "float", "split-value", "0.0");
        list(a, "lower-actions");
        list(a, "upper-actions");
    })
}

fn tempo(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "tempo", None, "disallowed", |a, c| {
        list(a, "short-actions");
        list(a, "long-actions");
        // `Configuration().value("action", "tempo", "duration")`.
        let duration = c.env.defaults.tempo_duration.unwrap_or(0.5);
        add(a, "float", "threshold", &float_repr(duration));
        add(a, "string", "activate-on", "release");
    })
}

fn text_to_speech_new(ctx: &mut CreateCtx<'_>) -> Option<Element> {
    made(ctx, "text-to-speech", None, "press", |a, _| {
        add(a, "string", "text", "");
        add(a, "string", "queue-mode", "queue-back");
        add(a, "float", "playback-rate", "0.0");
        add(a, "float", "playback-volume", "1.0");
        add(a, "float", "playback-pitch", "0.0");
    })
}

/// Registers the validity rule of every action type: its tag, the name shown for it
/// and its errors. Types whose feedback is only warnings (or
/// nothing) are registered with a rule that finds none, so their name is known.
pub fn register_rules(rules: &mut ActionRules) {
    for (tag, name) in [
        ("axis-delta", "Axis Delta"),
        ("axis-sensitivity", "Axis Sensitivity"),
        ("chain", "Chain"),
        ("change-mode", "Change Mode"),
        ("description", "Description"),
        ("double-tap", "Double Tap"),
        ("hat-buttons", "Hat as Buttons"),
        ("macro", "Macro"),
        ("map-to-logical-device", "Map to Logical Device"),
        ("map-to-mouse", "Map to Mouse"),
        ("map-to-xbox", "Map to Xbox"),
        ("pause-resume", "Pause and Resume"),
        ("response-curve", "Response Curve"),
        ("smart-toggle", "Smart Toggle"),
        ("split-axis", "Split Axis"),
        ("tempo", "Tempo"),
    ] {
        rules.register(tag, name, finished);
    }
    rules.register("condition", "Condition", condition_rule);
    rules.register("map-to-vjoy", "Map to vJoy", map_to_vjoy);
    rules.register("root", "Root", root);
    rules.register(
        "dual-axis-deadzone",
        "Dual Axis Deadzone",
        dual_axis_deadzone,
    );
    rules.register("load-profile", "Load Profile", load_profile);
    rules.register("map-to-keyboard", "Map to Keyboard", map_to_keyboard);
    rules.register("merge-axis", "Merge Axis", merge_axis);
    rules.register("play-sound", "Play Sound", play_sound);
    rules.register("reference", "Reference", reference);
    rules.register("run-command", "Run Command", run_command);
    rules.register("send-osc", "Send OSC", send_osc);
    rules.register("text-to-speech", "Text to Speech", text_to_speech);
    register_templates(rules);
    crate::gmap_write::register(rules);
}

/// How a new action of every type is made, with its defaults.
fn register_templates(rules: &mut ActionRules) {
    for (tag, template) in [
        (
            "axis-delta",
            axis_delta as gremlin_core::profile_model::Template,
        ),
        ("axis-sensitivity", axis_sensitivity),
        ("chain", chain),
        ("change-mode", change_mode),
        ("condition", condition),
        ("description", description),
        ("double-tap", double_tap),
        ("dual-axis-deadzone", dual_axis_deadzone_new),
        ("hat-buttons", hat_buttons),
        ("load-profile", load_profile_new),
        ("macro", macro_new),
        ("map-to-keyboard", map_to_keyboard_new),
        ("map-to-logical-device", map_to_logical_device_new),
        ("map-to-mouse", map_to_mouse_new),
        ("map-to-vjoy", map_to_vjoy_new),
        ("map-to-xbox", map_to_xbox_new),
        ("merge-axis", merge_axis_new),
        ("pause-resume", pause_resume),
        ("play-sound", play_sound_new),
        ("reference", reference_new),
        ("response-curve", response_curve),
        ("root", root_new),
        ("run-command", run_command_new),
        ("send-osc", send_osc_new),
        ("smart-toggle", smart_toggle),
        ("split-axis", split_axis),
        ("tempo", tempo),
        ("text-to-speech", text_to_speech_new),
    ] {
        rules.register_template(tag, template);
    }
    // `ActionProperty.ReuseByDefault`.
    rules.register_reuse_by_default("merge-axis");
}

/// The rules of every ported action type.
pub fn rules() -> ActionRules {
    let mut rules = ActionRules::new();
    register_rules(&mut rules);
    rules
}

#[cfg(test)]
#[path = "../tests/common/mod.rs"]
mod test_common;

#[cfg(test)]
mod tests;

/// The root's link and Map to vJoy's two button properties (15-plugins S10; 05 S185, S186).
#[cfg(test)]
mod link_and_vjoy_property_tests {
    use super::*;
    use gremlin_core::profile_xml::parse_element;

    fn errors_of(tag: &str, body: &str) -> Vec<String> {
        let text = format!(
            "<action id=\"11111111-1111-4111-8111-111111111111\" type=\"{tag}\">{body}</action>"
        );
        rules().errors(&parse_element(&text).unwrap())
    }

    fn prop(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    fn vjoy(output: &str, extra: &str) -> Vec<String> {
        let body = format!(
            "{}{}{}{extra}",
            prop("int", "vjoy-device-id", "1"),
            prop("int", "vjoy-input-id", "1"),
            prop("input_type", "vjoy-input-type", output)
        );
        errors_of("map-to-vjoy", &body)
    }

    #[test]
    fn a_root_with_a_link_is_finished() {
        let link = prop(
            "string",
            "plugin-command",
            "elite-dangerous:LandingGearToggle",
        );
        assert!(errors_of("root", &link).is_empty());
        // Even an odd value is only data: a Save never drops the binding for it.
        assert!(errors_of("root", &prop("string", "plugin-command", "odd")).is_empty());
        assert!(errors_of("root", "").is_empty());
    }

    #[test]
    fn a_hat_output_accepts_each_of_the_eight_directions() {
        for direction in HAT_DIRECTIONS {
            let extra = prop("string", "vjoy-hat-direction", direction);
            assert!(vjoy("hat", &extra).is_empty(), "{direction}");
        }
    }

    #[test]
    fn a_hat_direction_is_ignored_elsewhere_and_refused_when_unknown() {
        let north = prop("string", "vjoy-hat-direction", "north");
        // Kept while the output type changes in the editor; ignored where it doesn't apply.
        assert!(vjoy("axis", &north).is_empty());
        assert!(vjoy("button", &north).is_empty());
        // Read trimmed and in lower case, as the action and the writer read it.
        assert!(vjoy("hat", &prop("string", "vjoy-hat-direction", " North-East ")).is_empty());
        let odd = prop("string", "vjoy-hat-direction", "up");
        assert_eq!(vjoy("hat", &odd).len(), 1);
        assert_eq!(vjoy("button", &odd).len(), 1);
        // No property or an empty one: as today.
        assert!(vjoy("hat", "").is_empty());
        assert!(vjoy("hat", &prop("string", "vjoy-hat-direction", "")).is_empty());
    }

    #[test]
    fn an_axis_output_accepts_the_upper_and_lower_end() {
        for end in ["upper", "lower"] {
            let extra = prop("string", "axis-button-end", end);
            assert!(vjoy("axis", &extra).is_empty(), "{end}");
        }
    }

    #[test]
    fn an_axis_end_is_ignored_elsewhere_and_refused_when_unknown() {
        let upper = prop("string", "axis-button-end", "upper");
        assert!(vjoy("hat", &upper).is_empty());
        assert!(vjoy("button", &upper).is_empty());
        assert!(vjoy("axis", &prop("string", "axis-button-end", "Lower")).is_empty());
        let odd = prop("string", "axis-button-end", "middle");
        assert_eq!(vjoy("axis", &odd).len(), 1);
        assert!(vjoy("axis", "").is_empty());
        assert!(vjoy("button", "").is_empty());
    }
}
