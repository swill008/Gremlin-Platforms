// SPDX-License-Identifier: GPL-3.0-only

//! Readable text for results, as the command line prints it.

use serde_json::Value;

use crate::client::{py_str, truthy};

/// `"%g" % value` (six significant digits).
pub fn g(value: f64) -> String {
    if value == 0.0 {
        return "0".into();
    }
    if !value.is_finite() {
        return if value.is_nan() {
            "nan".into()
        } else if value < 0.0 {
            "-inf".into()
        } else {
            "inf".into()
        };
    }
    let sci = format!("{value:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let strip = |s: &str| -> String {
        if s.contains('.') {
            s.trim_end_matches('0').trim_end_matches('.').to_string()
        } else {
            s.to_string()
        }
    };
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{}e{sign}{:02}", strip(mantissa), exp.abs())
    } else {
        let decimals = usize::try_from(5 - exp).unwrap_or(0);
        strip(&format!("{value:.decimals$}"))
    }
}

/// `repr()` of a str, as argparse shows a bad value.
pub use gremlin_core::py_repr::str_repr as py_repr;

/// One value as text: `-` for nothing or empty, yes/no, floats rounded to
/// two places (19.73366 -> 19.73, 2.0 -> 2).
pub fn scalar(value: &Value) -> String {
    match value {
        Value::Null => "-".into(),
        Value::String(s) if s.is_empty() => "-".into(),
        Value::Array(a) if a.is_empty() => "-".into(),
        Value::Object(o) if o.is_empty() => "-".into(),
        Value::Bool(b) => if *b { "yes" } else { "no" }.into(),
        Value::Number(n) if n.is_f64() => {
            let f = n.as_f64().unwrap_or(0.0);
            let text = format!("{f:.2}");
            let text = text.trim_end_matches('0').trim_end_matches('.');
            if text == "-0" || text.is_empty() {
                "0".into()
            } else {
                text.into()
            }
        }
        other => py_str(Some(other)),
    }
}

fn json_string(text: &str) -> String {
    let mut out = String::new();
    gremlin_core::pyjson::write_string_utf8(text, &mut out);
    out
}

/// A key=value row's value; text with spaces is quoted so the two-space
/// separator stays readable.
fn row_value(value: &Value) -> String {
    if let Value::String(s) = value {
        if !s.is_empty() && (s != s.trim() || s.contains(' ')) {
            return json_string(s);
        }
    }
    scalar(value)
}

fn nested(value: &Value) -> bool {
    matches!(value, Value::Object(_) | Value::Array(_)) && truthy(Some(value))
}

/// Lines of readable text for any JSON result.
pub fn format_result(value: &Value, indent: usize) -> Vec<String> {
    let pad = "  ".repeat(indent);
    match value {
        Value::Object(map) => {
            if map.is_empty() {
                return vec![format!("{pad}-")];
            }
            let mut lines = Vec::new();
            for (key, item) in map {
                if nested(item) {
                    lines.push(format!("{pad}{key}:"));
                    lines.extend(format_result(item, indent + 1));
                } else {
                    lines.push(format!("{pad}{key}: {}", scalar(item)));
                }
            }
            lines
        }
        Value::Array(list) => {
            if list.is_empty() {
                return vec![format!("{pad}none")];
            }
            let mut lines = Vec::new();
            for item in list {
                if let Value::Object(map) = item {
                    let row: Vec<String> = map
                        .iter()
                        .filter(|(_, v)| !nested(v))
                        .map(|(k, v)| format!("{k}={}", row_value(v)))
                        .collect();
                    lines.push(format!("{pad}{}", row.join("  ")));
                    for (k, v) in map {
                        if nested(v) {
                            lines.push(format!("{pad}  {k}:"));
                            lines.extend(format_result(v, indent + 2));
                        }
                    }
                } else {
                    lines.push(format!("{pad}{}", scalar(item)));
                }
            }
            lines
        }
        other => vec![format!("{pad}{}", scalar(other))],
    }
}

/// `str(x or "")`.
fn text_or_empty(v: Option<&Value>) -> String {
    if truthy(v) {
        py_str(v)
    } else {
        String::new()
    }
}

fn present(v: Option<&Value>) -> bool {
    v.is_some_and(|v| !v.is_null())
}

/// One block per device: its name and whether it is plugged in, then its id
/// and counts (S21).
pub fn device_lines(devices: &[Value]) -> Vec<String> {
    let mut lines = Vec::new();
    for dev in devices {
        let Value::Object(dev) = dev else {
            lines.push(scalar(dev));
            continue;
        };
        let name = text_or_empty(dev.get("name")).trim().to_string();
        let name = if name.is_empty() {
            "-".to_string()
        } else {
            name
        };
        let label = text_or_empty(dev.get("label")).trim().to_string();
        let head = if label.is_empty() || label == name {
            name
        } else {
            format!("{name} ({label})")
        };
        let state = if truthy(dev.get("plugged_in")) {
            "plugged in"
        } else {
            "not plugged in"
        };
        lines.push(format!("{head}  [{state}]"));
        let none = Value::Null;
        let mut details = vec![format!("id {}", scalar(dev.get("guid").unwrap_or(&none)))];
        if truthy(dev.get("virtual")) {
            details.push(format!(
                "vJoy {}",
                scalar(dev.get("vjoy_id").unwrap_or(&none))
            ));
        }
        for key in ["axes", "buttons", "hats"] {
            if present(dev.get(key)) {
                details.push(format!("{key} {}", scalar(dev.get(key).unwrap_or(&none))));
            }
        }
        lines.push(format!("  {}", details.join("  ")));
    }
    if lines.is_empty() {
        lines.push("none".into());
    }
    lines
}

/// One line per menu command: id, name and group; "none" for none.
fn command_lines(list: &[Value]) -> Vec<String> {
    let mut lines: Vec<String> = list
        .iter()
        .filter_map(Value::as_object)
        .map(|c| {
            let id = c.get("id").map_or_else(String::new, |v| py_str(Some(v)));
            let text = c.get("text").map_or_else(String::new, |v| py_str(Some(v)));
            let group = if truthy(c.get("group")) {
                format!("  ({})", py_str(c.get("group")))
            } else {
                String::new()
            };
            format!("{id}  {text}{group}")
        })
        .collect();
    if lines.is_empty() {
        lines.push("none".into());
    }
    lines
}

/// The text printed for a call's result (without --json).
pub fn result_text(call: &str, result: &Value) -> String {
    let lines = match result {
        // 13 S143: the menu commands, then the page and editor ids `window.open` also takes.
        Value::Object(answer) if call == "commands" => {
            let list = answer.get("commands").and_then(Value::as_array);
            let mut lines = command_lines(list.map_or(&[][..], Vec::as_slice));
            let ids = answer.get("open_ids").and_then(Value::as_array);
            for row in ids.into_iter().flatten().filter_map(Value::as_object) {
                let id = row.get("id").map_or_else(String::new, |v| py_str(Some(v)));
                let kind = row
                    .get("kind")
                    .map_or_else(String::new, |v| py_str(Some(v)));
                lines.push(format!("{id}  ({kind})"));
            }
            lines
        }
        Value::Array(list) if call == "devices" => device_lines(list),
        other => format_result(other, 0),
    };
    lines.join("\n") + "\n"
}

/// `json.dumps(value, indent=2, ensure_ascii=False)`.
pub fn json_pretty(value: &Value) -> String {
    gremlin_core::pyjson::dumps(value, &gremlin_core::pyjson::Style::indent(2).utf8())
}

#[cfg(test)]
mod json_writer_tests {
    use gremlin_core::pyjson::parse;
    use serde_json::Value;

    fn cases() -> serde_json::Map<String, Value> {
        let raw = include_str!("../../core/src/pyjson_writers_testdata/expected.json");
        let Ok(Value::Object(mut doc)) = parse(raw) else {
            panic!("expected.json");
        };
        let Some(Value::Object(cases)) = doc.remove("cases") else {
            panic!("cases");
        };
        cases
    }

    #[test]
    fn json_pretty_and_json_string_write_what_python_writes() {
        let raw = include_str!("../../core/src/pyjson_writers_testdata/expected.json");
        let Ok(Value::Object(doc)) = parse(raw) else {
            panic!("expected.json");
        };
        let plain = parse(doc["plain"].as_str().unwrap()).unwrap();
        let cases = cases();
        assert_eq!(
            super::json_pretty(&plain),
            cases["indent2_utf8"].as_str().unwrap()
        );
        assert_eq!(
            super::json_string("caf\u{e9} \u{7f} \u{1} \"q\" \\ \n\t"),
            cases["string_utf8"].as_str().unwrap()
        );
    }
}

#[cfg(test)]
mod commands_text_tests {
    use super::result_text;

    #[test]
    fn commands_answer_lists_menu_commands_then_open_ids() {
        let answer = serde_json::json!({
            "commands": [
                {"id": "a.b", "text": "Do it", "group": "Tools"},
                {"id": "c", "text": "Other", "group": ""}
            ],
            "open_ids": [{"id": "settings", "kind": "page"}]
        });
        assert_eq!(
            result_text("commands", &answer),
            "a.b  Do it  (Tools)\nc  Other\nsettings  (page)\n"
        );
    }

    #[test]
    fn empty_commands_answer_prints_none() {
        let answer = serde_json::json!({"commands": [], "open_ids": []});
        assert_eq!(result_text("commands", &answer), "none\n");
    }
}
