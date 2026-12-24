// SPDX-License-Identifier: GPL-3.0-only

//! The page's text rules: the settings line, the live value and last seen, Feedback row titles and
//! what they say, address patterns and typed field edits.

use gremlin_core::event::InputType;
use gremlin_core::json_value::truthy_opt as truthy;
use gremlin_core::osc_files::{action_ids, set_action_ids};
use gremlin_core::py_repr::{format_g as num, value_str};
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::backend::{OscBackend, OscInput, FEEDBACK_PREFIX};
use crate::binding_pages::control_layout::{default_filtering, Filter};
use crate::binding_pages::hardware_layout::smap_get;
use crate::osc_feedback_window as fw;
use crate::osc_feedback_window::Arg;
use crate::py_value::{float_value, NumberError};

/// The boxes an Action state source names: one `action`, or every copy of a split Smart Toggle
/// or Tempo in `actions` (09 S157, S158; core's one reader of the two forms).
pub(super) fn source_ids(source: &Value) -> Vec<String> {
    source.as_object().map(action_ids).unwrap_or_default()
}

/// The first of the source's boxes that is in the profile, with its label.
fn first_known<'a>(source: &Value, actions: &'a [(String, String)]) -> Option<&'a String> {
    source_ids(source)
        .iter()
        .find_map(|id| smap_get(actions, id))
}

/// `is_axis_input(mode, enc_output)` (S161).
pub fn is_axis_input(mode: &str, enc_output: &str) -> bool {
    mode == "axis" || (mode == "encoder" && enc_output == "axis")
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        None => String::new(),
        Some(first) => first.to_uppercase().collect::<String>() + &pytext::lower(chars.as_str()),
    }
}

fn format_word(name: &str) -> String {
    match name {
        "auto" => "Auto".to_owned(),
        "direction" => "1 = clockwise, 0 = counter-clockwise".to_owned(),
        "signed" => "+n and \u{2212}n".to_owned(),
        other => other.to_owned(),
    }
}

fn output_word(name: &str) -> String {
    match name {
        "axis" => "Axis".to_owned(),
        "pulse_cw" => "Pulses clockwise".to_owned(),
        "pulse_ccw" => "Pulses counter-clockwise".to_owned(),
        other => other.to_owned(),
    }
}

/// `settings_line` (S134): "Axis · Source value: P1 · Min: 0 · Max: 1".
pub fn settings_line(row: &OscInput) -> String {
    let mut parts: Vec<String> = vec![capitalize(&row.mode)];
    let source = format!("Source value: P{}", row.source + 1);
    if row.mode == "axis" {
        parts.push(source);
        parts.push(format!("Min: {}", num(row.range_min)));
        parts.push(format!("Max: {}", num(row.range_max)));
    } else if row.mode == "encoder" {
        parts.push(format!("Format: {}", format_word(&row.enc_format)));
        parts.push(format!("Output: {}", output_word(&row.enc_output)));
        if row.enc_output == "axis" {
            parts.push(format!("Step size: {}", num(row.enc_step)));
        } else if let Some(delay) = row.delay_ms {
            parts.push(format!("Release after: {delay} ms"));
        }
        if row.enc_accel != "off" {
            parts.push(format!("Acceleration: {}", capitalize(&row.enc_accel)));
        }
    } else {
        if row.cmd_mode == "data" {
            let data = row.data.join(", ");
            parts.push(if data.is_empty() {
                "Message + data".to_owned()
            } else {
                format!("Message + data: {data}")
            });
        } else {
            parts.push("Message only".to_owned());
            parts.push(source);
        }
        if row.trigger {
            parts.push("Trigger on message".to_owned());
            if let Some(delay) = row.delay_ms {
                parts.push(format!("{delay} ms"));
            }
        }
    }
    if is_axis_input(&row.mode, &row.enc_output) {
        if row.invert {
            parts.push("Inverted".to_owned());
        }
        let (low, high) = row.deadzone;
        if low != 0.0 || high != 0.0 {
            parts.push(format!("Deadzone: {}..{}", num(low), num(high)));
        }
    }
    parts.join(" \u{b7} ")
}

/// `last_seen_text`: "never", or "last seen 3 s ago" (min, h for older).
pub fn last_seen_text(at: f64, now: f64) -> String {
    if at == 0.0 || at.is_nan() {
        return "never".to_owned();
    }
    let gone = (now - at).max(0.0);
    if gone < 60.0 {
        format!("last seen {} s ago", gone as i64)
    } else if gone < 3600.0 {
        format!("last seen {} min ago", (gone / 60.0).floor() as i64)
    } else {
        format!("last seen {} h ago", (gone / 3600.0).floor() as i64)
    }
}

pub(super) fn float_of(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64(),
        Some(Value::Bool(b)) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// `live_fields(uid)`: the live roles of one input from `OscRuntime.live` (S141).
pub fn live_fields(live: Option<&Value>, now: f64) -> Vec<(String, Value)> {
    let f = |n: &str, v: Value| (n.to_owned(), v);
    let Some(live) = live else {
        return vec![
            f("liveValue", json!("")),
            f("livePressed", json!(false)),
            f("liveAxis", json!(0.0)),
            f("lastSeenAt", json!(0.0)),
            f("lastSeen", json!(last_seen_text(0.0, now))),
            f("liveSynthetic", json!(false)),
        ];
    };
    let pressed = live.get("pressed").filter(|v| !v.is_null());
    let axis = live.get("axis").filter(|v| !v.is_null());
    let text = if let Some(p) = pressed {
        if truthy(Some(p)) {
            "Pressed"
        } else {
            "Released"
        }
        .to_owned()
    } else if let Some(a) = axis {
        format!("{:.2}", float_of(Some(a)).unwrap_or(0.0))
    } else {
        match live.get("value") {
            None | Some(Value::Null) => String::new(),
            Some(v) => value_str(v),
        }
    };
    let at = if truthy(live.get("last_seen")) {
        float_of(live.get("last_seen")).unwrap_or(0.0)
    } else {
        0.0
    };
    vec![
        f("liveValue", json!(text)),
        f("livePressed", json!(truthy(pressed))),
        f(
            "liveAxis",
            json!(axis.map_or(0.0, |a| float_of(Some(a)).unwrap_or(0.0))),
        ),
        f("lastSeenAt", json!(at)),
        f("lastSeen", json!(last_seen_text(at, now))),
        f("liveSynthetic", json!(truthy(live.get("synthetic")))),
    ]
}

/// The text at the right end of an input's row (S141, D-OSC-ROW-NUMBERS): its live value
/// and when a message last reached it, "Released · last seen: never" before any message. A
/// button input reads Released until a message presses it; an axis has no value until one
/// comes; Send Test's value carries " (test)".
pub fn live_line(row: &OscInput, live: Option<&Value>, now: f64) -> String {
    let fields = live_fields(live, now);
    let field = |name: &str| {
        fields
            .iter()
            .find(|(n, _)| n == name)
            .map_or(Value::Null, |(_, v)| v.clone())
    };
    let mut value = field("liveValue").as_str().unwrap_or("").to_owned();
    if value.is_empty() && !is_axis_input(&row.mode, &row.enc_output) {
        value = "Released".to_owned();
    }
    if !value.is_empty() && truthy(Some(&field("liveSynthetic"))) {
        value.push_str(" (test)");
    }
    let seen = field("lastSeen").as_str().unwrap_or("").to_owned();
    let seen = if seen == "never" {
        "last seen: never".to_owned()
    } else {
        seen
    };
    if value.is_empty() {
        seen
    } else {
        format!("{value}  \u{b7}  {seen}")
    }
}

/// `follows_press`: whether a live change should move the page to the input's row
/// (D-09-OSC-ROW-FOLLOW). `highlighting_free` is the program's answer (Options "Input
/// highlighting" on, nothing holding it).
pub fn follows_press(
    row: &OscInput,
    live: Option<&Value>,
    was_pressed: bool,
    tapped: bool,
    highlighting_free: impl FnOnce() -> bool,
) -> bool {
    let Some(live) = live else {
        return false;
    };
    if !tapped && (!truthy(live.get("pressed")) || was_pressed || truthy(live.get("synthetic"))) {
        return false;
    }
    if row.input_type != InputType::JoystickButton || row.mode == "encoder" {
        return false;
    }
    highlighting_free()
}

/// `pattern_line`: the start of a pattern input's subtitle (S147).
pub fn pattern_line(count: usize) -> String {
    let word = if count == 1 { "address" } else { "addresses" };
    format!("Pattern \u{b7} {count} {word} seen")
}

pub fn feedback_key(row_id: &str) -> String {
    format!("{FEEDBACK_PREFIX}{row_id}")
}

pub fn feedback_id(key: &str) -> String {
    key.strip_prefix(FEEDBACK_PREFIX).unwrap_or("").to_owned()
}

pub(super) fn obj(v: &Value) -> Map<String, Value> {
    v.as_object().cloned().unwrap_or_default()
}

pub(super) fn text_of(v: Option<&Value>) -> String {
    match v {
        None | Some(Value::Null) => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => value_str(other),
    }
}

fn target_text(target: &str, targets: &[Value]) -> String {
    if target == fw::REPLY {
        return "the sender".to_owned();
    }
    for entry in targets {
        if entry.get("id").and_then(Value::as_str) == Some(target) {
            let name = text_of(entry.get("name"));
            return if name.is_empty() {
                format!(
                    "{}:{}",
                    text_of(entry.get("host")),
                    text_of(entry.get("port"))
                )
            } else {
                name
            };
        }
    }
    "a target that no longer exists".to_owned()
}

/// `placement`: the OSC input uid a row shows under (S153); `None`: the group "Feedback not
/// tied to an input".
pub fn placement(row: &Value, actions: &[(String, String)]) -> Option<String> {
    if truthy(row.get("input")) {
        return Some(value_str(&row["input"]));
    }
    let empty = Value::Null;
    let source = row
        .get("source")
        .filter(|s| truthy(Some(s)))
        .unwrap_or(&empty);
    let kind = source.get("kind").and_then(Value::as_str);
    let input = source.get("input");
    if kind == Some("osc_input") && !matches!(input, None | Some(Value::Null)) {
        let text = value_str(input.unwrap_or(&empty));
        if !text.is_empty() {
            return Some(text);
        }
    }
    if kind == Some("action_state") {
        return first_known(source, actions).cloned();
    }
    None
}

/// What a feedback row sends, in words ("this input's value"). `osc` is OSC's inputs.
pub fn feedback_what(
    row: &Value,
    under: Option<&str>,
    actions: &[(String, String)],
    logical: &[(String, String)],
    osc: &[OscInput],
) -> String {
    let source = &row["source"];
    let kind = source["kind"].as_str().unwrap_or("");
    let device = source.get("device").unwrap_or(&Value::Null);
    let number = source.get("input").unwrap_or(&Value::Null);
    let shown = |v: &Value| value_str(v);
    match kind {
        "mode" => "the mode".to_owned(),
        "vjoy_button" => format!("vJoy {} button {}", shown(device), shown(number)),
        "vjoy_axis" => format!("vJoy {} axis {}", shown(device), shown(number)),
        "logical" => smap_get(logical, &shown(number))
            .cloned()
            .unwrap_or_else(|| "a Logical Device control".to_owned()),
        "osc_input" => {
            if under.is_some_and(|u| !u.is_empty() && shown(number) == u) {
                return "this input's value".to_owned();
            }
            let other = if truthy(Some(number)) {
                osc.iter().find(|r| r.uid == shown(number))
            } else {
                None
            };
            match other {
                Some(r) => format!("{}'s value", r.label),
                None => "an OSC input's value".to_owned(),
            }
        }
        "action_state" => match first_known(source, actions).filter(|l| !l.is_empty()) {
            Some(label) => format!("{label}'s state"),
            None => "an action's state".to_owned(),
        },
        "paused" => "Running / Paused".to_owned(),
        other => other.to_owned(),
    }
}

/// `feedback_title`: "Sends <what> to <target> · <address>" (S153).
pub fn feedback_title(
    row: &Value,
    under: Option<&str>,
    actions: &[(String, String)],
    logical: &[(String, String)],
    targets: &[Value],
    osc: &[OscInput],
) -> String {
    format!(
        "Sends {} to {} \u{b7} {}",
        feedback_what(row, under, actions, logical, osc),
        target_text(row["target"].as_str().unwrap_or(""), targets),
        text_of(row.get("address"))
    )
}

/// `action_missing`: an Action state row none of whose boxes is in the current profile (S158).
pub fn action_missing(row: &Value, actions: &[(String, String)]) -> bool {
    let source = &row["source"];
    if source["kind"].as_str() != Some("action_state") {
        return false;
    }
    first_known(source, actions).is_none()
}

pub(super) fn arg_text(arg: &Arg) -> String {
    if arg.truthy {
        arg.text.clone()
    } else {
        String::new()
    }
}

/// `check_address(text)`: why text can't be an outgoing OSC address ("" when it can).
pub(super) fn check_address(check_pattern: impl FnOnce(&str) -> String, text: &str) -> String {
    let address = pytext::strip(text);
    if !address.starts_with('/') || address.contains(' ') {
        return "An OSC address starts with / and has no spaces, for example /fire.".to_owned();
    }
    check_pattern(address)
}

/// The filter rule the page shares: patterns only, or the base's.
pub fn filtering(patterns_only: bool, filter: &Filter) -> bool {
    patterns_only || default_filtering(filter)
}

/// `set_field`: puts one editor field into a stored feedback row (in place); "" or why it
/// was refused. The same checks as Module Setup's rows. `Err`: a number with no whole number.
pub fn set_field(
    be: &dyn OscBackend,
    row: &mut Value,
    name: &str,
    value: &Arg,
) -> Result<String, NumberError> {
    let mut source = obj(&row["source"]);
    let text = |v: &Arg| pytext::strip(&arg_text(v)).to_owned();
    match name {
        "enabled" => row["enabled"] = json!(value.truthy),
        "kind" => {
            let kind = value.text.clone();
            if !fw::SOURCE_KINDS.contains(&kind.as_str()) {
                return Ok("Pick a source.".to_owned());
            }
            if Some(kind.as_str()) != source.get("kind").and_then(Value::as_str) {
                source = Map::new();
                source.insert("kind".into(), json!(kind));
                source.insert("device".into(), Value::Null);
                source.insert("input".into(), Value::Null);
                if kind == "vjoy_button" || kind == "vjoy_axis" {
                    source.insert("device".into(), json!(be.vjoy_ids()[0]));
                    source.insert("input".into(), json!(1));
                }
            }
        }
        "device" => {
            let number = fw::whole(&value.text)?;
            match number {
                Some(n) if n.at_least(1) && !n.at_least(17) => {
                    source.insert("device".into(), n.value());
                }
                _ => return Ok("Pick a vJoy device.".to_owned()),
            }
        }
        "input" => {
            let vjoy = matches!(
                source.get("kind").and_then(Value::as_str),
                Some("vjoy_button" | "vjoy_axis")
            );
            if vjoy {
                match fw::whole(&value.text)? {
                    Some(n) if n.at_least(1) => {
                        source.insert("input".into(), n.value());
                    }
                    _ => return Ok("Use a whole number, 1 or higher.".to_owned()),
                }
            } else {
                let t = arg_text(value);
                source.insert(
                    "input".into(),
                    if t.is_empty() { Value::Null } else { json!(t) },
                );
            }
        }
        "action" => {
            let t = text(value);
            let ids: &[String] = if t.is_empty() {
                &[]
            } else {
                std::slice::from_ref(&t)
            };
            set_action_ids(&mut source, ids);
        }
        "showUnder" => {
            let t = text(value);
            if t.is_empty() {
                if let Some(o) = row.as_object_mut() {
                    o.remove("input");
                }
            } else {
                row["input"] = json!(t);
            }
        }
        "target" => {
            let t = arg_text(value);
            row["target"] = json!(if t.is_empty() {
                fw::REPLY.to_owned()
            } else {
                t
            });
        }
        "address" => {
            let why = check_address(|a| be.check_pattern(a), &value.text);
            if !why.is_empty() {
                return Ok(why);
            }
            row["address"] = json!(pytext::strip(&value.text));
        }
        "min" | "max" => match fw::number(&value.text) {
            None => return Ok("Use numbers for Min and Max, for example 0 or 1.5.".to_owned()),
            Some(n) => row[name] = float_value(n),
        },
        "offValue" | "onValue" => {
            let stored = if name == "offValue" {
                "off_value"
            } else {
                "on_value"
            };
            match fw::off_on(&value.text) {
                None => {
                    if let Some(o) = row.as_object_mut() {
                        o.remove(stored);
                    }
                }
                Some(given) => row[stored] = given,
            }
        }
        "type" => {
            if !fw::VALUE_TYPES.contains(&value.text.as_str()) {
                return Ok("Pick a value type.".to_owned());
            }
            row["type"] = json!(value.text);
        }
        other => return Ok(format!("Unknown field {other}.")),
    }
    row["source"] = Value::Object(source);
    Ok(String::new())
}
