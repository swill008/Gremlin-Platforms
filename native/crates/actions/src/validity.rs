// SPDX-License-Identifier: GPL-3.0-only

//! What makes each action type unfinished (Python `user_feedback` entries of type Error,
//! which make `is_valid` false): registered with the core's [`ActionRules`] the way
//! `register_all` registers builders. A save leaves an unfinished action out of the
//! profile and the Run leaves it out (05 Q3, S34). Warnings never make an action
//! invalid, so they are not here.
//!
//! An action's data is its XML, so "not set" is a missing or empty property (Python's
//! `None`, which the file can't hold).

use gremlin_core::event::InputType;
use gremlin_core::osc;
use gremlin_core::profile_model::{actions::property, ActionRules, CreateCtx};
use gremlin_core::profile_xml::{parse_py_float, py_float, Element, Node};

/// A property's value text; None when the property or its value is missing.
pub(crate) fn value(action: &Element, name: &str) -> Option<String> {
    action
        .elements()
        .filter(|e| e.tag == "property")
        .find(|p| p.child("name").and_then(Element::text).as_deref() == Some(name))
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
}

/// The value text, "" when missing (Python's empty string).
pub(crate) fn text(action: &Element, name: &str) -> String {
    value(action, name).unwrap_or_default()
}

/// Python `axis_pair.is_set`: the axis' device and number are both chosen.
fn axis_is_set(action: &Element, prefix: &str) -> bool {
    ["guid", "axis"]
        .iter()
        .all(|part| value(action, &format!("{prefix}-{part}")).is_some_and(|v| !v.is_empty()))
}

fn finished(_: &Element) -> Vec<String> {
    Vec::new()
}

/// The Condition's unfinished conditions: the ones the editor marks with the red "!"
/// (`AbstractCondition.is_valid` false) and a save would drop. One error per condition.
/// Not Python's `user_feedback` (it has none); spec 05 S45, decision 2a of the 2026-12-14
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

/// `DualAxisDeadzoneData.user_feedback` (action_plugins/dual_axis_deadzone/__init__.py:201).
pub(crate) fn dual_axis_deadzone(action: &Element) -> Vec<String> {
    let mut errors = Vec::new();
    if !(axis_is_set(action, "axis1") && axis_is_set(action, "axis2")) {
        errors.push("Choose both axes.".to_owned());
    }
    let limit = |name: &str, fallback: f64| {
        value(action, name)
            .and_then(|t| parse_py_float(&t))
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

/// `LoadProfileData.user_feedback` (action_plugins/load_profile/__init__.py:140): no file
/// chosen is an error; a file missing now is only a warning.
fn load_profile(action: &Element) -> Vec<String> {
    if text(action, "load-profile").is_empty() {
        vec!["Choose a profile file.".to_owned()]
    } else {
        Vec::new()
    }
}

/// `MapToKeyboardData.user_feedback` (action_plugins/map_to_keyboard/__init__.py:115).
pub(crate) fn map_to_keyboard(action: &Element) -> Vec<String> {
    if action.elements().any(|e| e.tag == "input") {
        Vec::new()
    } else {
        vec!["You haven't chosen any keys yet, so this action does nothing.".to_owned()]
    }
}

/// `MergeAxisData.user_feedback` (action_plugins/merge_axis/__init__.py:255).
pub(crate) fn merge_axis(action: &Element) -> Vec<String> {
    if axis_is_set(action, "axis1") && axis_is_set(action, "axis2") {
        Vec::new()
    } else {
        vec!["Choose both axes.".to_owned()]
    }
}

/// `PlaySoundData.user_feedback` (action_plugins/play_sound/__init__.py:127): no file is an
/// error; a file not found is a warning.
pub(crate) fn play_sound(action: &Element) -> Vec<String> {
    if text(action, "filename").trim().is_empty() {
        vec!["Choose a sound file.".to_owned()]
    } else {
        Vec::new()
    }
}

/// `ReferenceData.user_feedback` (action_plugins/reference/__init__.py:79): always an error.
fn reference(_: &Element) -> Vec<String> {
    vec!["Always invalid, use to insert an existing action into the profile.".to_owned()]
}

/// `RunCommandData.user_feedback` (action_plugins/run_command/__init__.py:136).
pub(crate) fn run_command(action: &Element) -> Vec<String> {
    if text(action, "executable").trim().is_empty() {
        vec!["Choose the program to run.".to_owned()]
    } else {
        Vec::new()
    }
}

/// `SendOscData.user_feedback` (action_plugins/send_osc/__init__.py:267): why the address
/// can't be sent to (`address_error`: `osc_pattern.check(address.strip(), allow_pattern=False)`).
pub(crate) fn send_osc(action: &Element) -> Vec<String> {
    let why = osc::check(text(action, "address").trim(), false);
    if why.is_empty() {
        Vec::new()
    } else {
        vec![why]
    }
}

/// `TextToSpeechData.user_feedback` (action_plugins/text_to_speech/__init__.py:131): empty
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

// ---- new actions (Python `Library.create`: `cls(behavior)` with the label set to the name) ----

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
        add(a, "float", "threshold", &py_float(threshold));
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
        add(a, "float", "threshold", &py_float(duration));
        add(a, "string", "activate-on", "exclusive");
    })
}

/// `DualAxisDeadzoneData` before its axes are chosen: Python can't write it yet
/// (`to_xml(True)` is None); the axes are empty values here.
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

/// `MapToLogicalDeviceData.__init__` (action_plugins/map_to_logical_device/__init__.py:217):
/// the first control of the type, else number 1 with a new uid (drawn before the action's
/// own id, as the Python run shows).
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

/// `MapToVjoyData.__init__` and `can_create` (action_plugins/map_to_vjoy/__init__.py:178,
/// 207): the first vJoy output device (and, for an axis, its first axis); with none it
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

/// `MergeAxisData` before its axes are chosen: Python can't write it yet; the axes are empty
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

/// `SendOscData.__init__` (action_plugins/send_osc/__init__.py:179): OSC's first target, else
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
        add(a, "float", "delay", &py_float(delay));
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
        add(a, "float", "threshold", &py_float(duration));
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

/// Registers the validity rule of every action type: its tag, the name Python shows for it
/// (`AbstractActionData.name`) and its errors. Types whose feedback is only warnings (or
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

/// How a new action of every type is made, with Python's defaults.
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
    // `ActionProperty.ReuseByDefault` (action_plugins/merge_axis/__init__.py:167).
    rules.register_reuse_by_default("merge-axis");
}

/// The rules of every ported action type.
pub fn rules() -> ActionRules {
    let mut rules = ActionRules::new();
    register_rules(&mut rules);
    rules
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::profile_xml::parse_element;
    use std::collections::BTreeMap;
    use std::path::Path;

    fn action(tag: &str, body: &str) -> Element {
        parse_element(&format!(
            "<action id=\"11111111-1111-4111-8111-111111111111\" type=\"{tag}\">{body}</action>"
        ))
        .unwrap()
    }

    fn prop(kind: &str, name: &str, value: &str) -> String {
        format!("<property type=\"{kind}\"><name>{name}</name><value>{value}</value></property>")
    }

    fn errors(tag: &str, body: &str) -> Vec<String> {
        rules().errors(&action(tag, body))
    }

    /// Every action type the Python plugins declare has a rule with the name Python shows
    /// (`name = "..."` next to `tag = "..."` in each plugin), and nothing else is
    /// registered.
    #[test]
    fn every_python_action_type_has_its_name() {
        let dir =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../reference/python/action_plugins");
        let mut python: BTreeMap<String, String> = BTreeMap::new();
        for entry in std::fs::read_dir(&dir).unwrap() {
            let init = entry.unwrap().path().join("__init__.py");
            let Ok(source) = std::fs::read_to_string(&init) else {
                continue;
            };
            let mut tag = None;
            let mut name = None;
            for line in source.lines() {
                if let Some(t) = line
                    .strip_prefix("    tag = \"")
                    .and_then(|l| l.strip_suffix('"'))
                {
                    tag = Some(t.to_owned());
                }
                if let Some(n) = line
                    .strip_prefix("    name = \"")
                    .and_then(|l| l.strip_suffix('"'))
                {
                    name = Some(n.to_owned());
                }
            }
            python.insert(tag.unwrap(), name.unwrap());
        }
        let rules = rules();
        let ours: BTreeMap<String, String> = rules
            .tags()
            .into_iter()
            .map(|t| (t.to_owned(), rules.name_of(t).unwrap().to_owned()))
            .collect();
        assert_eq!(ours, python);
    }

    #[test]
    fn a_finished_action_has_no_errors_and_an_unknown_one_neither() {
        assert!(errors("tempo", "").is_empty());
        assert!(errors("something-new", "").is_empty());
    }

    /// An unfinished condition (no key, no input, no comparator) makes the Condition
    /// unfinished (05 S45, decision 2a); a complete one does not. Fails on the old code:
    /// "condition" was registered with the rule that never finds an error.
    #[test]
    fn a_condition_with_an_unfinished_condition_is_unfinished() {
        let empty_keyboard = format!(
            "<condition>{}</condition>",
            prop("string", "condition-type", "keyboard")
        );
        assert_eq!(
            errors("condition", &empty_keyboard),
            ["Keyboard condition has no key chosen."]
        );
        let key = format!(
            "<input>{}{}</input>",
            prop("int", "scan-code", "30"),
            prop("bool", "is-extended", "False")
        );
        let comparator = format!(
            "<comparator>{}{}</comparator>",
            prop("string", "comparator-type", "pressed"),
            prop("bool", "is-pressed", "True")
        );
        let keyboard_no_test = format!(
            "<condition>{}{key}</condition>",
            prop("string", "condition-type", "keyboard")
        );
        assert_eq!(
            errors("condition", &keyboard_no_test),
            ["Keyboard condition has no test set."]
        );
        let complete = format!(
            "<condition>{}{comparator}{key}</condition>",
            prop("string", "condition-type", "keyboard")
        );
        assert!(errors("condition", &complete).is_empty());
        assert!(errors("condition", "").is_empty());
        // 29: a Current Input condition with no test is unfinished too (fails on the old
        // rule, which skipped Current Input).
        let current_no_test = format!(
            "<condition>{}</condition>",
            prop("string", "condition-type", "current_input")
        );
        assert_eq!(
            errors("condition", &current_no_test),
            ["Current Input condition has no test set."]
        );
        let current = format!(
            "<condition>{}{comparator}</condition>",
            prop("string", "condition-type", "current_input")
        );
        assert!(errors("condition", &current).is_empty());
        assert_eq!(
            errors("condition", &format!("{complete}{empty_keyboard}")).len(),
            1
        );
    }

    /// `PlaySoundData.user_feedback`: "Choose a sound file." for a blank file name; a file
    /// that doesn't exist is only a warning.
    #[test]
    fn play_sound_needs_a_file() {
        assert_eq!(
            errors("play-sound", &prop("string", "filename", "  ")),
            ["Choose a sound file."]
        );
        assert!(errors("play-sound", &prop("string", "filename", "C:\\gone.wav")).is_empty());
    }

    #[test]
    fn run_command_load_profile_and_speech_need_their_text() {
        assert_eq!(
            errors("run-command", &prop("string", "executable", " ")),
            ["Choose the program to run."]
        );
        assert_eq!(
            errors("load-profile", &prop("string", "load-profile", "")),
            ["Choose a profile file."]
        );
        // The file name isn't trimmed (Python `not self.profile_filename`).
        assert!(errors("load-profile", &prop("string", "load-profile", " ")).is_empty());
        assert_eq!(
            errors("text-to-speech", &prop("string", "text", "\t")),
            ["The text field is empty. Type some text."]
        );
        assert!(errors("text-to-speech", &prop("string", "text", "hello")).is_empty());
    }

    #[test]
    fn map_to_keyboard_needs_a_key() {
        assert_eq!(
            errors("map-to-keyboard", ""),
            ["You haven't chosen any keys yet, so this action does nothing."]
        );
        assert!(errors("map-to-keyboard", "<input></input>").is_empty());
    }

    /// `send_osc.address_error`: an address sent out is exact, never a pattern.
    #[test]
    fn send_osc_needs_an_exact_address() {
        assert_eq!(errors("send-osc", ""), ["Enter an address."]);
        assert_eq!(
            errors("send-osc", &prop("string", "address", "fire")),
            ["An OSC address must start with /."]
        );
        assert_eq!(
            errors("send-osc", &prop("string", "address", "/a/*")),
            ["An OSC address you send to can't contain pattern characters (* ? [ ] { })."]
        );
        assert!(errors("send-osc", &prop("string", "address", " /fire ")).is_empty());
    }

    fn axes(first: bool, second: bool) -> String {
        let mut body = String::new();
        for (prefix, set) in [("axis1", first), ("axis2", second)] {
            if set {
                body += &prop(
                    "uuid",
                    &format!("{prefix}-guid"),
                    "7e570001-0001-7e57-7e57-000000000001",
                );
                body += &prop("int", &format!("{prefix}-axis"), "1");
            } else {
                body += &prop("uuid", &format!("{prefix}-guid"), "");
            }
        }
        body
    }

    #[test]
    fn merge_axis_needs_both_axes() {
        assert_eq!(
            errors("merge-axis", &axes(true, false)),
            ["Choose both axes."]
        );
        assert!(errors("merge-axis", &axes(true, true)).is_empty());
    }

    #[test]
    fn dual_axis_deadzone_needs_both_axes_and_apart_limits() {
        let limits = |inner: &str, outer: &str| {
            prop("float", "inner-deadzone", inner) + &prop("float", "outer-deadzone", outer)
        };
        assert!(errors(
            "dual-axis-deadzone",
            &(axes(true, true) + &limits("0.1", "0.9"))
        )
        .is_empty());
        assert_eq!(
            errors(
                "dual-axis-deadzone",
                &(axes(false, true) + &limits("0.5", "0.505"))
            ),
            [
                "Choose both axes.",
                "The outer and inner deadzones are too close together. Move them further apart."
            ]
        );
        // Limits left out are Python's defaults, 0.0 and 1.0.
        assert!(errors("dual-axis-deadzone", &axes(true, true)).is_empty());
    }

    #[test]
    fn a_reference_is_never_finished() {
        assert_eq!(
            errors("reference", ""),
            ["Always invalid, use to insert an existing action into the profile."]
        );
    }

    /// `Library.unfinished_actions`: "<name>: <first error>".
    #[test]
    fn the_unfinished_text_names_the_action_type() {
        let rules = rules();
        let play = action("play-sound", "");
        assert_eq!(
            rules.unfinished_text(&play).as_deref(),
            Some("Play Sound: Choose a sound file.")
        );
        assert_eq!(rules.unfinished_text(&action("chain", "")), None);
    }

    /// The real rules on the shared scenario: what Python's `_xml_text`, `unfinished_actions`
    /// and `prune_for_save` give (`test/golden_files/make_profile_model_edits.py`).
    #[test]
    fn the_real_rules_leave_out_and_prune_what_python_does() {
        use gremlin_core::profile_model::{LoadContext, ProfileModel};
        use std::sync::Arc;
        let input = include_str!("../../core/src/profile_model/testdata/ops_in.xml");
        let ctx = LoadContext {
            rules: Some(Arc::new(rules())),
            ..LoadContext::default()
        };
        let mut model = ProfileModel::load(input, None, &ctx).unwrap();
        assert_eq!(
            model.xml_text(),
            include_str!("../../core/src/profile_model/testdata/ops_filter.xml")
        );
        assert_eq!(
            model.unfinished_actions().join(
                "
"
            ),
            include_str!("../../core/src/profile_model/testdata/ops_unfinished.txt")
        );
        model.prune_for_save();
        assert_eq!(
            model.xml_text(),
            include_str!("../../core/src/profile_model/testdata/ops_pruned.xml")
        );
    }

    // ---- the builders leave unfinished actions out (Python `is_unfinished`, 05 Q3) ----

    static BUILT: std::sync::Mutex<Vec<(String, bool)>> = std::sync::Mutex::new(Vec::new());

    /// Builds every `<action>` inside it and notes whether the builder made one.
    fn spy(
        element: &Element,
        ctx: &gremlin_core::wiring::BuildContext<'_>,
    ) -> gremlin_core::error::Result<Option<Box<dyn gremlin_core::wiring::Action>>> {
        for inner in element.elements().filter(|e| e.tag == "action") {
            let built = ctx.build(inner)?;
            BUILT.lock().unwrap().push((
                inner.attribute("id").unwrap_or_default().to_owned(),
                built.is_some(),
            ));
        }
        Ok(None)
    }

    fn built(actions: &[(&str, &str, String)]) -> Vec<(String, bool)> {
        use gremlin_core::profile_xml::read;
        use gremlin_core::wiring::{ActionFactory, Wiring};
        let inner: String = actions
            .iter()
            .map(|(id, tag, body)| format!("<action id=\"{id}\" type=\"{tag}\">{body}</action>"))
            .collect();
        let xml = format!(
            "<profile version=\"16\"><inputs><input><device-id>11111111-1111-4111-8111-111111111111</device-id><input-type>button</input-type><mode>Default</mode><input-id>1</input-id><action-configuration><root-action>r</root-action><behavior>button</behavior></action-configuration></input></inputs><library><action id=\"r\" type=\"root\"><actions><action-id>s</action-id></actions></action><action id=\"s\" type=\"spy\">{inner}</action></library><modes><mode>Default</mode></modes></profile>"
        );
        let mut factory = ActionFactory::new();
        crate::register_all(&mut factory);
        factory.register("spy", spy);
        let _lock = BUILD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        BUILT.lock().unwrap().clear();
        Wiring::build(&read(&xml).unwrap(), &factory).unwrap();
        std::mem::take(&mut *BUILT.lock().unwrap())
    }

    static BUILD_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn the_builders_leave_unfinished_actions_out() {
        let guid = "33333333-3333-4333-8333-333333333333";
        let merge = |first: &str| {
            prop("string", "label", "m")
                + &prop("uuid", "axis1-guid", first)
                + &prop("int", "axis1-axis", "1")
                + &prop("uuid", "axis2-guid", guid)
                + &prop("int", "axis2-axis", "2")
                + &prop("string", "operation", "bidirectional")
                + "<actions/>"
                + &prop("activation-mode", "activation-mode", "both")
        };
        let tts = |text: &str| {
            prop("string", "text", text)
                + &prop("string", "queue-mode", "queue-front")
                + &prop("float", "playback-rate", "0.0")
                + &prop("float", "playback-volume", "1.0")
                + &prop("float", "playback-pitch", "0.0")
                + &prop("activation-mode", "activation-mode", "both")
        };
        let act = prop("activation-mode", "activation-mode", "both");
        let got = built(&[
            ("kb0", "map-to-keyboard", act.clone()),
            ("ma0", "merge-axis", merge("")),
            ("ma1", "merge-axis", merge(guid)),
            (
                "ps0",
                "play-sound",
                prop("string", "filename", " ") + &prop("int", "volume", "50") + &act,
            ),
            (
                "ps1",
                "play-sound",
                prop("string", "filename", "a.wav") + &prop("int", "volume", "50") + &act,
            ),
            (
                "rc0",
                "run-command",
                prop("string", "executable", "") + &prop("string", "arguments", "") + &act,
            ),
            (
                "rc1",
                "run-command",
                prop("string", "executable", "x.exe") + &prop("string", "arguments", "") + &act,
            ),
            ("so0", "send-osc", prop("string", "address", "nope") + &act),
            ("so1", "send-osc", prop("string", "address", "/fire") + &act),
            ("tt0", "text-to-speech", tts(" ")),
            ("tt1", "text-to-speech", tts("hi")),
        ]);
        let want: Vec<(String, bool)> = [
            ("kb0", false),
            ("ma0", false),
            ("ma1", true),
            ("ps0", false),
            ("ps1", true),
            ("rc0", false),
            ("rc1", true),
            ("so0", false),
            ("so1", true),
            ("tt0", false),
            ("tt1", true),
        ]
        .iter()
        .map(|(id, ok)| ((*id).to_owned(), *ok))
        .collect();
        assert_eq!(got, want);
    }

    /// `Library.create` (gremlin/profile.py:671): every type's defaults as Python writes them
    /// (`to_xml(True)`), per input type, with the ids drawn in the same order. Merge Axis,
    /// Dual Axis Deadzone and Reference are not writable in Python before they are set up
    /// (`NONE unwritable`); theirs are checked for what Python's `__init__` sets.
    #[test]
    fn new_actions_follow_python() {
        use gremlin_core::event::InputType;
        use gremlin_core::profile_model::CreateEnv;
        let env = CreateEnv {
            osc_target: Some(("296f02b125fa584ea2f77f94cd8de38d".into(), "Default".into())),
            ..CreateEnv::default()
        };
        let rules = rules();
        let mut n = 0u64;
        let mut ids = move || {
            n += 1;
            format!("00000000-0000-4000-8000-{n:012}")
        };
        let text = include_str!("../../core/src/profile_model/testdata/create_all.txt");
        let mut checked = 0;
        for block in text.split("\n== ").map(|b| b.trim_start_matches("== ")) {
            let (head, body) = block.split_once('\n').unwrap();
            let mut words = head.split(' ');
            let (tag, kind) = (words.next().unwrap(), words.next().unwrap());
            let behavior = InputType::from_name(kind).unwrap();
            let made = rules.create(tag, behavior, "Default", &env, &mut ids);
            if body.starts_with("NONE can't create") {
                assert!(made.is_none(), "{tag}");
                continue;
            }
            let made = made.unwrap_or_else(|| panic!("{tag} {kind} can be created"));
            assert_eq!(
                made.attribute("id"),
                words.next(),
                "{tag} {kind}: the ids drawn"
            );
            if body.starts_with("NONE unwritable") {
                assert_eq!(made.attribute("type"), Some(tag));
                // Not set up yet: unfinished, as Python's `is_valid` says.
                assert!(!rules.is_valid(&made), "{tag}");
                continue;
            }
            assert_eq!(
                gremlin_core::profile_model::actions::et_tostring(&made),
                body,
                "{tag} {kind}"
            );
            checked += 1;
        }
        assert!(checked >= 30, "{checked}");
        // Map to vJoy starts on the first output device (a fake one in the Python run).
        let env = CreateEnv {
            vjoy_first: Some((2, Some(3))),
            ..env
        };
        let text = include_str!("../../core/src/profile_model/testdata/create_vjoy.txt");
        for block in text.split("\n== ").map(|b| b.trim_start_matches("== ")) {
            let (head, body) = block.split_once('\n').unwrap();
            let mut words = head.split(' ');
            let (tag, kind) = (words.next().unwrap(), words.next().unwrap());
            let made = rules
                .create(
                    tag,
                    InputType::from_name(kind).unwrap(),
                    "Default",
                    &env,
                    &mut ids,
                )
                .unwrap();
            assert_eq!(made.attribute("id"), words.next());
            assert_eq!(
                gremlin_core::profile_model::actions::et_tostring(&made),
                body,
                "{kind}"
            );
        }
    }

    /// Checks every block of a Python `create` file against what the rules make.
    fn compare_created(
        text: &str,
        env_for: impl Fn(&str) -> gremlin_core::profile_model::CreateEnv,
    ) {
        use gremlin_core::event::InputType;
        let rules = rules();
        let mut n = 0u64;
        let mut ids = move || {
            n += 1;
            format!("00000000-0000-4000-8000-{n:012}")
        };
        for block in text.split("\n== ").map(|b| b.trim_start_matches("== ")) {
            let (head, body) = block.split_once('\n').unwrap();
            let mut words = head.split(' ');
            let (tag, kind) = (words.next().unwrap(), words.next().unwrap());
            let made = rules
                .create(
                    tag,
                    InputType::from_name(kind).unwrap(),
                    "Default",
                    &env_for(kind),
                    &mut ids,
                )
                .unwrap();
            assert_eq!(made.attribute("id"), words.next(), "{tag} {kind}: ids");
            assert_eq!(
                gremlin_core::profile_model::actions::et_tostring(&made),
                body,
                "{tag} {kind}"
            );
        }
    }

    /// Map to Logical Device when the Logical Device already has its first control: the
    /// action takes it and draws only its own id (Python run after the controls exist).
    #[test]
    fn new_logical_device_action_takes_the_existing_control() {
        use gremlin_core::profile_model::CreateEnv;
        // The first control of each type is number 1; its uid is the one the first
        // `create_all.txt` run made (drawn 17, 19 and 21).
        let text =
            include_str!("../../core/src/profile_model/testdata/create_logical_existing.txt");
        compare_created(text, |kind| CreateEnv {
            logical_first: Some((
                1,
                match kind {
                    "axis" => "00000000000040008000000000000017",
                    "button" => "00000000000040008000000000000019",
                    _ => "00000000000040008000000000000021",
                }
                .to_owned(),
            )),
            ..CreateEnv::default()
        });
    }

    /// Send OSC with no OSC target: the reply target with an empty name.
    #[test]
    fn new_send_osc_without_a_target_uses_reply() {
        let text = include_str!("../../core/src/profile_model/testdata/create_osc_no_target.txt");
        compare_created(text, |_| gremlin_core::profile_model::CreateEnv::default());
    }

    /// `Library.create` through the model: the new action is in the library but no input
    /// uses it; Merge Axis hands back one an input uses (`ReuseByDefault`).
    #[test]
    fn the_model_creates_and_reuses() {
        use gremlin_core::event::InputType;
        use gremlin_core::profile_model::{
            CreateEnv, InputKey, ItemRef, LoadContext, ProfileModel,
        };
        use std::sync::Arc;
        let ctx = LoadContext {
            rules: Some(Arc::new(rules())),
            ..LoadContext::default()
        };
        let mut model = ProfileModel::load(
            "<profile version=\"16\"><settings><startup-mode>Last Active</startup-mode>\
             <macro-default-delay>0.05</macro-default-delay></settings>\
             <modes><mode>Default</mode></modes></profile>",
            None,
            &ctx,
        )
        .unwrap();
        let env = CreateEnv::default();
        let key = InputKey::new(
            "11111111-1111-4111-8111-111111111111",
            InputType::JoystickAxis,
            1,
            "Default",
        );
        let play = model
            .create_action("play-sound", InputType::JoystickButton, None, true, &env)
            .unwrap();
        assert_eq!(
            model.action(&play).unwrap().attribute("type"),
            Some("play-sound")
        );
        assert!(!model.in_use().contains(&play));
        // No vJoy output: can't be created; an unknown type neither.
        assert!(model
            .create_action("map-to-vjoy", InputType::JoystickButton, None, true, &env)
            .is_none());
        assert!(model
            .create_action("gizmo", InputType::JoystickButton, None, true, &env)
            .is_none());
        // Merge Axis: nothing uses one yet, so a new one; once an input uses it, reuse hands
        // it back, a pane gets a copy until OK, and reuse=false makes another.
        let root = model.add_binding(&key);
        let merge = model
            .create_action("merge-axis", InputType::JoystickAxis, None, true, &env)
            .unwrap();
        model.insert_action(&root, "actions", None, &merge).unwrap();
        let again = model
            .create_action("merge-axis", InputType::JoystickAxis, None, true, &env)
            .unwrap();
        assert_eq!(again, merge);
        let other = model
            .create_action("merge-axis", InputType::JoystickAxis, None, false, &env)
            .unwrap();
        assert_ne!(other, merge);
        let draft = model.open_draft(Some(&key), Some(0), None, false).unwrap();
        let copy = model
            .create_action(
                "merge-axis",
                InputType::JoystickAxis,
                Some(&ItemRef::Draft(draft)),
                true,
                &env,
            )
            .unwrap();
        assert_ne!(copy, merge);
        assert_eq!(
            model.draft(draft).unwrap().original_of(&copy),
            Some(merge.as_str())
        );
        // An action no binding holds yet works as the type it was made with, and a
        // Duplicate's copy as its original's (Python `behavior_type`).
        assert_eq!(model.behavior_of(&play), Some(InputType::JoystickButton));
        let dup = model.duplicate(&play).unwrap();
        assert_eq!(model.behavior_of(&dup), Some(InputType::JoystickButton));
        assert_eq!(model.behavior_of(&other), Some(InputType::JoystickAxis));
        // A new Change Mode starts on the profile's first mode.
        let change = model
            .create_action("change-mode", InputType::JoystickButton, None, true, &env)
            .unwrap();
        assert!(
            gremlin_core::profile_model::actions::et_tostring(model.action(&change).unwrap())
                .contains("<value>Default</value>")
        );
    }

    /// 05 (Options > Action defaults): a new Axis Delta, Double Tap, Tempo and Smart Toggle start
    /// from the saved defaults (Python `Configuration().value("action", <tag>, ..)`), not from
    /// fixed numbers. The old templates ignored them.
    #[test]
    fn new_timed_actions_start_from_the_options_defaults() {
        use gremlin_core::event::InputType;
        use gremlin_core::profile_model::{ActionDefaults, CreateEnv};
        let env = CreateEnv {
            defaults: ActionDefaults {
                axis_delta_threshold: Some(0.25),
                double_tap_duration: Some(0.75),
                tempo_duration: Some(1.5),
                smart_toggle_duration: Some(2.0),
            },
            ..CreateEnv::default()
        };
        let rules = rules();
        let mut n = 0u64;
        let mut ids = move || {
            n += 1;
            format!("00000000-0000-4000-8000-{n:012}")
        };
        let mut shown = |tag: &str, kind: InputType, name: &str| {
            let made = rules
                .create(tag, kind, "Default", &env, &mut ids)
                .unwrap_or_else(|| panic!("{tag} can be created"));
            value(&made, name).unwrap_or_default()
        };
        assert_eq!(
            shown("axis-delta", InputType::JoystickAxis, "threshold"),
            "0.25"
        );
        assert_eq!(
            shown("double-tap", InputType::JoystickButton, "threshold"),
            "0.75"
        );
        assert_eq!(
            shown("tempo", InputType::JoystickButton, "threshold"),
            "1.5"
        );
        assert_eq!(
            shown("smart-toggle", InputType::JoystickButton, "delay"),
            "2.0"
        );
    }
}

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
