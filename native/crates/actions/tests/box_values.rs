// SPDX-License-Identifier: GPL-3.0-only

//! Each kind's `box_values` (the values its box shows and edits in place; contract 3.1, 3.2, 5.1): every kind
//! declares some, every value names a field the kind has, every number carries the step, range and decimals of its own
//! form's control, and `to_json` (so `actions.types` and the golden table) does not carry them.

use std::collections::BTreeSet;

use gremlin_actions::registry;
use gremlin_core::action_registry::{ActionDeclaration, BoxValue, SharedItem, ValueEditor};

const GOLDEN: &str = include_str!("../../../../test/golden_files/action_registry.json");
const STYLE: &str = include_str!("../../../../qml/Style.qml");

macro_rules! form {
    ($path:literal) => {
        include_str!(concat!("../../../../action_plugins/", $path))
    };
}

/// The kind's settings form, read at compile time like the golden table.
fn form_text(tag: &str) -> &'static str {
    match tag {
        "axis-delta" => form!("axis_delta/AxisDeltaAction.qml"),
        "axis-sensitivity" => form!("axis_sensitivity/AxisSensitivityAction.qml"),
        "chain" => form!("chain/ChainAction.qml"),
        "change-mode" => form!("change_mode/ChangeModeAction.qml"),
        "condition" => form!("condition/ConditionAction.qml"),
        "description" => form!("description/DescriptionAction.qml"),
        "double-tap" => form!("double_tap/DoubleTapAction.qml"),
        "dual-axis-deadzone" => form!("dual_axis_deadzone/DualAxisDeadzoneAction.qml"),
        "hat-buttons" => form!("hat_buttons/HatButtonsAction.qml"),
        "load-profile" => form!("load_profile/LoadProfileAction.qml"),
        "macro" => form!("macro/MacroAction.qml"),
        "map-to-keyboard" => form!("map_to_keyboard/MapToKeyboardAction.qml"),
        "map-to-logical-device" => form!("map_to_logical_device/MapToLogicalDeviceAction.qml"),
        "map-to-mouse" => form!("map_to_mouse/MapToMouseAction.qml"),
        "map-to-vjoy" => form!("map_to_vjoy/MapToVjoyAction.qml"),
        "map-to-xbox" => form!("map_to_xbox/MapToXboxAction.qml"),
        "merge-axis" => form!("merge_axis/MergeAxisAction.qml"),
        "pause-resume" => form!("pause_resume/PauseResumeAction.qml"),
        "play-sound" => form!("play_sound/PlaySoundAction.qml"),
        "response-curve" => form!("response_curve/ResponseCurveAction.qml"),
        "run-command" => form!("run_command/RunCommandAction.qml"),
        "send-osc" => form!("send_osc/SendOscAction.qml"),
        "smart-toggle" => form!("smart_toggle/SmartToggleAction.qml"),
        "split-axis" => form!("split_axis/SplitAxisAction.qml"),
        "tempo" => form!("tempo/TempoAction.qml"),
        "text-to-speech" => form!("text_to_speech/TextToSpeechAction.qml"),
        "wait" => form!("wait/WaitAction.qml"),
        other => panic!("no form listed for {other}"),
    }
}

/// The Rust files that read the kind's `<property>` names.
fn source_text(tag: &str) -> String {
    macro_rules! src {
        ($($path:literal),+) => {
            [$(include_str!(concat!("../src/", $path))),+].concat()
        };
    }
    match tag {
        "axis-delta" => src!("axis_delta.rs"),
        "axis-sensitivity" => src!("axis_sensitivity.rs"),
        "chain" => src!("chain.rs"),
        "change-mode" => src!("change_mode.rs"),
        "condition" => src!("condition.rs"),
        "description" => src!("description.rs"),
        "double-tap" => src!("double_tap.rs"),
        "dual-axis-deadzone" => src!("dual_axis_deadzone.rs"),
        "hat-buttons" => src!("hat_buttons.rs"),
        "load-profile" => src!("load_profile.rs"),
        "macro" => src!("macro_action.rs"),
        "map-to-keyboard" => src!("map_to_keyboard.rs"),
        "map-to-logical-device" => src!("map_to_logical_device.rs"),
        "map-to-mouse" => src!("map_to_mouse.rs"),
        "map-to-vjoy" => src!("map_to_vjoy.rs"),
        "map-to-xbox" => src!("map_to_xbox.rs"),
        "merge-axis" => src!("merge_axis.rs"),
        "pause-resume" => src!("pause_resume.rs"),
        "play-sound" => src!("play_sound.rs"),
        "response-curve" => src!("response_curve.rs"),
        "run-command" => src!("run_command.rs"),
        "send-osc" => src!("send_osc.rs"),
        "smart-toggle" => src!("smart_toggle.rs"),
        "split-axis" => src!("split_axis.rs"),
        "tempo" => src!("tempo.rs"),
        "text-to-speech" => src!("text_to_speech.rs"),
        "wait" => src!("wait.rs", "wait/rule.rs"),
        other => panic!("no source listed for {other}"),
    }
}

fn kinds() -> Vec<ActionDeclaration> {
    registry::declarations()
}

/// Every declared (kind, key, value), in declaration order.
fn declared() -> Vec<(&'static str, BoxValue)> {
    kinds()
        .iter()
        .flat_map(|d| d.box_values.iter().map(move |v| (d.tag, *v)))
        .collect()
}

// ---- 5.1: every kind declares ---------------------------------------------------------------------------------

#[test]
fn every_kind_declares_its_box_values() {
    let kinds = kinds();
    assert_eq!(kinds.len(), 27);
    for d in &kinds {
        assert!(
            !d.box_values.is_empty(),
            "{}: no box_values (an empty list is not allowed: every box shows something)",
            d.tag
        );
        let mut keys = BTreeSet::new();
        for v in d.box_values {
            assert!(keys.insert(v.key), "{}: key {} twice", d.tag, v.key);
            assert!(!v.key.is_empty(), "{}: an empty key", d.tag);
            assert!(!v.label.is_empty(), "{}.{}: an empty label", d.tag, v.key);
            assert!(
                (1..=3).contains(&v.line),
                "{}.{}: line {} is not 1 to 3",
                d.tag,
                v.key,
                v.line
            );
        }
        // Line 1 is used: a box's first value line is never empty while a later one has text.
        assert!(
            d.box_values.iter().any(|v| v.line == 1),
            "{}: nothing on line 1",
            d.tag
        );
        // In order on the box: lines never go back.
        assert!(
            d.box_values.windows(2).all(|w| w[0].line <= w[1].line),
            "{}: values are not in line order",
            d.tag
        );
    }
}

#[test]
fn numbers_carry_a_step_inside_their_range() {
    let mut numbers = 0;
    for (tag, v) in declared() {
        if let ValueEditor::Number {
            step,
            min,
            max,
            decimals,
            scale,
            ..
        } = v.editor
        {
            numbers += 1;
            let at = format!("{tag}.{}", v.key);
            assert!(step.is_finite() && step > 0.0, "{at}: step {step}");
            assert!(
                min.is_finite() && max.is_finite() && min < max,
                "{at}: {min}..{max}"
            );
            assert!(
                step <= max - min,
                "{at}: step {step} is wider than the range"
            );
            assert!(scale.is_finite() && scale > 0.0, "{at}: scale {scale}");
            assert!(decimals <= 6, "{at}: decimals {decimals}");
        }
    }
    assert_eq!(numbers, 16, "the contract declares 16 numbers (3.2)");
}

/// 3.2: a value is a Number, a List, a Text or a Card; only the three shared values are shared, each with its item.
#[test]
fn shared_values_are_the_three_the_contract_names() {
    let shared: Vec<(&str, &str, SharedItem)> = declared()
        .iter()
        .filter_map(|(tag, v)| v.shared.map(|s| (*tag, v.key, s)))
        .collect();
    assert_eq!(
        shared,
        vec![
            ("change-mode", "target", SharedItem::Mode),
            ("map-to-logical-device", "name", SharedItem::LogicalInput),
            ("send-osc", "target_address", SharedItem::OscTarget),
        ]
    );
}

/// A value the box shows as a List is written in place from the box. A value whose write must also change another
/// (Response Curve's curve type: its points change with it) is refused in place, so it opens its settings window:
/// it is a Card. (key: kind, value key)
const CARDS: &[(&str, &str)] = &[("response-curve", "curve_type")];

#[test]
fn a_value_that_changes_others_opens_its_settings_window() {
    for (tag, key) in CARDS {
        let v = declared()
            .into_iter()
            .find(|(t, v)| t == tag && v.key == *key)
            .map(|(_, v)| v)
            .unwrap_or_else(|| panic!("{tag}.{key}: not declared"));
        assert!(
            matches!(v.editor, ValueEditor::Card),
            "{tag}.{key}: its in-place write is refused, so it must be a Card",
        );
    }
}

#[test]
fn the_types_answer_is_unchanged() {
    let want: Vec<serde_json::Value> = serde_json::from_str(GOLDEN).unwrap_or_default();
    let mut got: Vec<serde_json::Value> = kinds().iter().map(|d| d.to_json()).collect();
    got.sort_by(|a, b| a["tag"].as_str().cmp(&b["tag"].as_str()));
    assert_eq!(got, want, "to_json no longer equals the golden table");
    let walk = |value: &serde_json::Value| value.to_string().contains("box_values");
    assert!(
        !got.iter().any(walk),
        "to_json carries box_values: actions.types would change"
    );
    // The golden's keys are exactly to_json's keys, row by row (nothing added beside the table's own).
    for (row, d) in want.iter().zip(&got) {
        let a: Vec<&String> = row.as_object().into_iter().flat_map(|o| o.keys()).collect();
        let b: Vec<&String> = d.as_object().into_iter().flat_map(|o| o.keys()).collect();
        assert_eq!(a, b);
    }
}

// ---- every value names a field the kind has -------------------------------------------------------------------

/// (kind, key, the `<property>` or element name the box stores it under). "" is a value that is not one property of
/// the box: a shared item kept in another file, or a set of the box's own children or connections. The name must be
/// read by the kind's own Rust source, so the key cannot be one the kind doesn't have.
const STORED: &[(&str, &str, &str)] = &[
    ("axis-delta", "threshold", "threshold"),
    ("axis-sensitivity", "shape", "shape"),
    ("axis-sensitivity", "curvature", "curvature"),
    ("chain", "steps", "steps"),
    ("chain", "timeout", "timeout"),
    ("change-mode", "change_type", "change-type"),
    ("change-mode", "target", "target-mode"),
    ("condition", "tests", "condition"),
    ("condition", "operator", "logical-operator"),
    ("description", "description", "description"),
    ("double-tap", "threshold", "threshold"),
    ("double-tap", "activate_on", "activate-on"),
    ("dual-axis-deadzone", "inner_deadzone", "inner-deadzone"),
    ("dual-axis-deadzone", "outer_deadzone", "outer-deadzone"),
    ("dual-axis-deadzone", "axes", ""),
    ("hat-buttons", "button_count", "button-count"),
    ("load-profile", "profile", "load-profile"),
    ("macro", "steps", ""),
    ("map-to-keyboard", "keys", "scan-code"),
    ("map-to-logical-device", "input", "logical-input-id"),
    ("map-to-logical-device", "name", ""),
    ("map-to-mouse", "mode", "mode"),
    ("map-to-mouse", "button", "button"),
    ("map-to-mouse", "direction", "direction"),
    ("map-to-mouse", "speeds", "max-speed"),
    ("map-to-vjoy", "device", "vjoy-device-id"),
    ("map-to-vjoy", "output", "vjoy-input-id"),
    ("map-to-xbox", "pad", "xbox-device-id"),
    ("map-to-xbox", "target", "xbox-target"),
    ("merge-axis", "operation", "operation"),
    ("merge-axis", "axes", ""),
    ("pause-resume", "operation", "operation"),
    ("play-sound", "file", "filename"),
    ("play-sound", "volume", "volume"),
    ("response-curve", "curve_type", "curve-type"),
    ("response-curve", "points", "control-points"),
    ("run-command", "executable", "executable"),
    ("run-command", "arguments", "arguments"),
    ("send-osc", "target", "target"),
    ("send-osc", "target_address", ""),
    ("send-osc", "address", "address"),
    ("send-osc", "values", "values"),
    ("send-osc", "min", "input-min"),
    ("send-osc", "max", "input-max"),
    ("smart-toggle", "delay", "delay"),
    ("split-axis", "split_value", "split-value"),
    ("tempo", "threshold", "threshold"),
    ("tempo", "activate_on", "activate-on"),
    ("text-to-speech", "text", "text"),
    // One Card whose summary reads the rate, volume and pitch; it names the first of the three.
    ("text-to-speech", "voice", "playback-rate"),
    ("wait", "wait_ms", "wait-ms"),
    ("wait", "repeat_mode", "repeat-mode"),
    ("wait", "repeat_count", "repeat-count"),
];

#[test]
fn every_declared_value_names_a_field_the_kind_has() {
    let declared = declared();
    // The table and the declarations hold the same (kind, key) pairs.
    let have: BTreeSet<(&str, &str)> = declared.iter().map(|(t, v)| (*t, v.key)).collect();
    let want: BTreeSet<(&str, &str)> = STORED.iter().map(|(t, k, _)| (*t, *k)).collect();
    assert_eq!(have, want);
    for (tag, key, property) in STORED {
        if property.is_empty() {
            continue;
        }
        assert!(
            source_text(tag).contains(&format!("\"{property}\"")),
            "{tag}.{key}: the kind's source never reads \"{property}\""
        );
    }
}

#[test]
fn a_shared_value_is_kept_outside_the_box_and_a_box_value_is_not() {
    for (tag, v) in declared() {
        let property = STORED
            .iter()
            .find(|(t, k, _)| *t == tag && *k == v.key)
            .map(|(_, _, p)| *p);
        if v.shared.is_some() && v.key != "target" {
            assert_eq!(
                property,
                Some(""),
                "{tag}.{}: a shared item has no box property",
                v.key
            );
        }
    }
}

// ---- the numbers are the forms' own ---------------------------------------------------------------------------

/// (kind, key, the control's objectName in the form).
const CONTROLS: &[(&str, &str, &str)] = &[
    ("axis-delta", "threshold", "axisDeltaThreshold"),
    ("axis-sensitivity", "curvature", "axisSensitivityCurvature"),
    ("chain", "steps", "chainSteps"),
    ("chain", "timeout", "chainTimeout"),
    ("double-tap", "threshold", "doubleTapThreshold"),
    (
        "dual-axis-deadzone",
        "inner_deadzone",
        "dualAxisDeadzoneInner",
    ),
    (
        "dual-axis-deadzone",
        "outer_deadzone",
        "dualAxisDeadzoneOuter",
    ),
    ("map-to-mouse", "direction", "mapToMouseButtonDirection"),
    ("play-sound", "volume", "playSoundVolume"),
    ("send-osc", "min", "sendOscInputMin"),
    ("send-osc", "max", "sendOscInputMax"),
    ("smart-toggle", "delay", "smartToggleDelay"),
    ("split-axis", "split_value", "splitAxisValue"),
    ("tempo", "threshold", "tempoThreshold"),
    ("wait", "wait_ms", "waitTime"),
    ("wait", "repeat_count", "waitRounds"),
];

/// The form's text from the control's objectName to its `onValueModified`, one space between words.
fn control(form: &str, name: &str) -> String {
    let at = form
        .find(&format!("\"{name}\""))
        .unwrap_or_else(|| panic!("no control named {name} in its form"));
    let rest = &form[at..];
    let end = rest.find("onValueModified").unwrap_or(rest.len().min(900));
    rest[..end].split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The number set by `name` as `name: 5` or `item.name = 5` (a word boundary before the name).
fn setting(window: &str, names: &[&str]) -> Option<String> {
    for name in names {
        for separator in [": ", " = "] {
            let pattern = format!("{name}{separator}");
            let mut from = 0;
            while let Some(found) = window[from..].find(&pattern) {
                let at = from + found;
                let boundary = window[..at]
                    .chars()
                    .next_back()
                    .is_none_or(|c| !c.is_alphanumeric());
                if boundary {
                    let tail = &window[at + pattern.len()..];
                    return Some(tail.split(' ').next().unwrap_or("").to_owned());
                }
                from = at + pattern.len();
            }
        }
    }
    None
}

fn number(text: &str) -> f64 {
    if text == "Style.decimalsPrecise" {
        let at = STYLE
            .find("decimalsPrecise: ")
            .unwrap_or_else(|| panic!("no decimalsPrecise in Style.qml"));
        let tail = &STYLE[at + "decimalsPrecise: ".len()..];
        let digits: String = tail.chars().take_while(char::is_ascii_digit).collect();
        return digits
            .parse()
            .unwrap_or_else(|_| panic!("decimalsPrecise is not a number"));
    }
    text.parse()
        .unwrap_or_else(|_| panic!("not a number: {text}"))
}

/// (step, min, max, decimals) of a form control, with the defaults of the spin box the form uses: a FloatSpinBox
/// (`minValue` / `maxValue`) steps 0.1 with 2 decimals; a whole-number box (`from` / `to`) steps 1 with none.
fn form_numbers(form: &str, name: &str) -> (f64, f64, f64, f64) {
    let w = control(form, name);
    let float_box = setting(&w, &["minValue"]).is_some();
    let (low, high) = if float_box {
        (&["minValue"][..], &["maxValue"][..])
    } else {
        (&["from"][..], &["to"][..])
    };
    let min = number(&setting(&w, low).unwrap_or_else(|| panic!("{name}: no minimum")));
    let max = number(&setting(&w, high).unwrap_or_else(|| panic!("{name}: no maximum")));
    let step = setting(&w, &["stepSize"]).map_or(if float_box { 0.1 } else { 1.0 }, |t| number(&t));
    let decimals =
        setting(&w, &["decimals"]).map_or(if float_box { 2.0 } else { 0.0 }, |t| number(&t));
    (step, min, max, decimals)
}

#[test]
fn the_numbers_are_their_forms_own() {
    let declared = declared();
    let numbers: BTreeSet<(&str, &str)> = declared
        .iter()
        .filter(|(_, v)| matches!(v.editor, ValueEditor::Number { .. }))
        .map(|(t, v)| (*t, v.key))
        .collect();
    let controls: BTreeSet<(&str, &str)> = CONTROLS.iter().map(|(t, k, _)| (*t, *k)).collect();
    assert_eq!(
        numbers, controls,
        "every declared number names its form's control, and the reverse"
    );
    for (tag, key, object) in CONTROLS {
        let (_, v) = declared
            .iter()
            .find(|(t, v)| t == tag && v.key == *key)
            .expect("declared");
        let ValueEditor::Number {
            step,
            min,
            max,
            decimals,
            scale,
            ..
        } = v.editor
        else {
            panic!("{tag}.{key} is not a Number");
        };
        let (f_step, f_min, f_max, f_decimals) = form_numbers(form_text(tag), object);
        // `decimals` is the SHOWN count: the form's decimals are of the stored value, and a scale of 10^n moves n of
        // them into the unit (seconds with 2 decimals, scale 1000, show whole ms: 2 - 3 -> 0).
        let shown = (f_decimals - scale.log10().round()).max(0.0);
        assert_eq!(
            (step, min, max, f64::from(decimals)),
            (f_step, f_min, f_max, shown),
            "{tag}.{key} (step, min, max, decimals) differs from {object} in its form"
        );
    }
}

/// A number's own words around it (scale and unit) are the contract's: Tempo and Double Tap store seconds and show
/// ms; the unit is a shown word and is listed here so a change to one is seen.
#[test]
fn scales_and_units_are_the_contracts() {
    let mut seen: Vec<(String, f64, &str)> = Vec::new();
    for (tag, v) in declared() {
        if let ValueEditor::Number { scale, unit, .. } = v.editor {
            if scale != 1.0 || !unit.is_empty() {
                seen.push((format!("{tag}.{}", v.key), scale, unit));
            }
        }
    }
    let want = vec![
        ("chain.timeout".to_owned(), 1.0, " s"),
        ("double-tap.threshold".to_owned(), 1000.0, " ms"),
        ("map-to-mouse.direction".to_owned(), 1.0, "\u{b0}"),
        ("smart-toggle.delay".to_owned(), 1.0, " s"),
        ("tempo.threshold".to_owned(), 1000.0, " ms"),
        ("wait.wait_ms".to_owned(), 1.0, " ms"),
    ];
    assert_eq!(seen, want);
}

// ---- the labels are the forms' own words ------------------------------------------------------------------------

/// Values whose label is not a word of the kind's form: the form has no word for the field (a radio group with no
/// heading, a placeholder only). Each is named to the lead; the test keeps the list honest (a word that IS in the
/// form must leave it).
const NOT_IN_THE_FORM: &[(&str, &str)] = &[
    ("change-mode", "change_type"),
    ("condition", "tests"),
    ("dual-axis-deadzone", "axes"),
    ("macro", "steps"),
    ("map-to-logical-device", "input"),
    ("map-to-logical-device", "name"),
    ("map-to-mouse", "speeds"),
    ("map-to-vjoy", "device"),
    ("map-to-vjoy", "output"),
    ("merge-axis", "axes"),
    ("pause-resume", "operation"),
    ("response-curve", "curve_type"),
    ("response-curve", "points"),
    ("send-osc", "target_address"),
    ("text-to-speech", "text"),
    ("text-to-speech", "voice"),
];

#[test]
fn a_label_is_a_word_of_the_kinds_form() {
    for (tag, v) in declared() {
        let in_form = form_text(tag)
            .lines()
            .filter(|l| {
                l.contains("text:")
                    || l.contains("Label")
                    || l.contains("label:")
                    || l.contains("title:")
            })
            .any(|l| l.contains(v.label));
        let exempt = NOT_IN_THE_FORM.contains(&(tag, v.key));
        assert!(
            in_form != exempt,
            "{tag}.{}: label {:?} {}",
            v.key,
            v.label,
            if exempt {
                "is a form word now: take it off NOT_IN_THE_FORM"
            } else {
                "is not a word of the form: add it to NOT_IN_THE_FORM or use the form's word"
            }
        );
    }
}
