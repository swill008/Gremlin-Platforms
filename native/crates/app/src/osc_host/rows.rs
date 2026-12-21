// SPDX-License-Identifier: GPL-3.0-only

//! OSC's input rows (`Row`, `OscRows`: lookup by uid, number and address) and the axis,
//! encoder and delay maths the host applies to a row's messages.

use super::MAX_DELAY_MS;
use gremlin_core::event::InputType;
use gremlin_core::osc::{self, norm_text, norm_value, Norm, Pattern, Value};
use gremlin_os_win::osc_manager::OscRow;
use serde_json::Value as Json;
use std::collections::{BTreeMap, BTreeSet};

// ---- Rows ------------------------------------------------------------------------------

/// One OSC input (`osc_rows.OscRow`).
#[derive(Clone, Debug, PartialEq)]
pub struct Row {
    pub uid: String,
    pub input_type: InputType,
    pub id: u32,
    pub label: String,
    pub mode: String,
    pub cmd_mode: String,
    pub data: Vec<String>,
    pub source: usize,
    pub range_min: f64,
    pub range_max: f64,
    pub trigger: Option<bool>,
    pub delay_ms: Option<i64>,
    pub enc_format: String,
    pub enc_step: f64,
    pub enc_output: String,
    pub invert: bool,
    pub deadzone: (f64, f64),
    pub enc_accel: String,
    pub is_pattern: bool,
}

impl Row {
    /// `osc.input_name`: "OSC Axis 3".
    pub fn name(&self) -> String {
        let kind = if self.input_type == InputType::JoystickAxis {
            "Axis"
        } else {
            "Button"
        };
        format!("OSC {kind} {}", self.id)
    }

    pub(super) fn for_manager(&self) -> OscRow {
        OscRow {
            uid: self.uid.clone(),
            name: self.name(),
            is_axis: self.input_type == InputType::JoystickAxis,
            is_encoder: self.mode == "encoder",
            is_pattern: self.is_pattern,
            label: self.label.clone(),
            wants: self.data.join(" "),
        }
    }

    /// `state_key`: per address for a pattern input (any case), once for an exact one.
    pub(super) fn state_key(&self, address: &str) -> Key {
        if self.is_pattern {
            (
                self.uid.clone(),
                gremlin_core::pytext::casefold(address.trim()),
            )
        } else {
            (self.uid.clone(), String::new())
        }
    }
}

/// Where a message's state is kept: the input's uid and, for a pattern input, the address.
pub(super) type Key = (String, String);

/// A message without a value, or with an empty one, as the trace shows it.
pub(super) const NO_VALUE: &str = "(empty)";

/// A received value as text.
pub(super) fn text_of(value: &Value) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Int64(n) => n.to_string(),
        Value::Rgba(n) => n.to_string(),
        Value::Float(n) => f64::from(*n).to_string(),
        Value::Double(n) => n.to_string(),
        Value::Str(s) => s.clone(),
        Value::True => "True".to_owned(),
        Value::False => "False".to_owned(),
        Value::Nil => NO_VALUE.to_owned(),
        other => format!("{other:?}"),
    }
}

fn json_f64(value: &Json) -> Option<f64> {
    match value {
        Json::Number(n) => n.as_f64(),
        Json::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// OSC's inputs as `OscRows.load_dict` loads them, with their settings.
#[derive(Clone, Debug, Default)]
pub struct OscRows {
    rows: Vec<Row>,
    /// Exact addresses by `casefold`, in file order.
    exact: BTreeMap<String, Vec<usize>>,
    patterns: Vec<(Pattern, usize)>,
}

impl OscRows {
    /// The module file's `"inputs"` (`gremlin_core::osc_rows` decides which entries load and
    /// their type and number; the settings come from the same entries).
    pub fn load(doc: &Json) -> Self {
        let Some(entries) = doc.get("inputs") else {
            return Self::default();
        };
        let loaded = gremlin_core::osc_rows::load_inputs(entries);
        let skipped: BTreeSet<usize> = loaded.skipped.iter().map(|(place, _)| *place).collect();
        let kept = entries
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(place, _)| !skipped.contains(place))
            .map(|(_, entry)| entry);
        let mut rows = Vec::new();
        for (number, (input, entry)) in loaded.rows.iter().zip(kept).enumerate() {
            let get = |key: &str| entry.get(key);
            let text = |key: &str, default: &str| {
                get(key)
                    .and_then(Json::as_str)
                    .unwrap_or(default)
                    .to_owned()
            };
            let float = |key: &str, default: f64| get(key).and_then(json_f64).unwrap_or(default);
            let deadzone = match get("deadzone").and_then(Json::as_array).map(Vec::as_slice) {
                Some([low, high]) => (json_f64(low).unwrap_or(0.0), json_f64(high).unwrap_or(0.0)),
                _ => (0.0, 0.0),
            };
            let default_mode = if input.input_type == InputType::JoystickAxis {
                "axis"
            } else {
                "button"
            };
            rows.push(Row {
                uid: input
                    .uid_text()
                    .map_or_else(|| format!("row-{number}"), str::to_owned),
                input_type: input.input_type,
                id: u32::try_from(input.id).unwrap_or(0),
                label: input.address.clone(),
                mode: text("mode", default_mode),
                cmd_mode: text("cmd_mode", "message"),
                data: get("data")
                    .and_then(Json::as_array)
                    .map(|items| items.iter().map(gremlin_core::py_repr::value_str).collect())
                    .unwrap_or_default(),
                source: get("source")
                    .and_then(Json::as_u64)
                    .and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(0),
                range_min: float("range_min", 0.0),
                range_max: float("range_max", 1.0),
                trigger: get("trigger").and_then(Json::as_bool),
                delay_ms: get("delay_ms").and_then(Json::as_i64),
                enc_format: text("enc_format", "auto"),
                enc_step: float("enc_step", 0.05),
                enc_output: text("enc_output", "axis"),
                invert: get("invert").and_then(Json::as_bool).unwrap_or(false),
                deadzone,
                enc_accel: text("enc_accel", "off"),
                is_pattern: osc::is_pattern(&input.address),
            });
        }
        Self::from_rows(rows)
    }

    /// The rows indexed (`_reindex`).
    pub fn from_rows(rows: Vec<Row>) -> Self {
        let mut exact: BTreeMap<String, Vec<usize>> = BTreeMap::new();
        let mut patterns = Vec::new();
        for (index, row) in rows.iter().enumerate() {
            if row.is_pattern {
                if let Ok(pattern) = Pattern::compile(&row.label) {
                    patterns.push((pattern, index));
                }
            } else {
                exact
                    .entry(gremlin_core::pytext::casefold(&row.label))
                    .or_default()
                    .push(index);
            }
        }
        Self {
            rows,
            exact,
            patterns,
        }
    }

    /// Every input, in OSC's order.
    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub fn by_uid(&self, uid: &str) -> Option<&Row> {
        self.rows.iter().find(|r| r.uid == uid)
    }

    /// `by_number`.
    pub fn by_number(&self, input_type: InputType, id: u32) -> Option<&Row> {
        self.rows
            .iter()
            .find(|r| r.input_type == input_type && r.id == id)
    }

    fn wanted(row: &Row, values: &[Norm]) -> bool {
        row.cmd_mode != "data"
            || row.data.iter().map(|d| norm_text(d)).collect::<Vec<_>>() == values
    }

    /// `OscRows.matches` (S147, S148): exact-address rows win; only when none answers do
    /// pattern rows (all that match). An incoming address that is itself a pattern reaches
    /// exact rows only. A "data" row also needs the message's values to equal its data.
    pub fn matches(&self, address: &str, args: &[Value]) -> Vec<&Row> {
        let text = address.trim();
        let values: Vec<Norm> = args.iter().map(norm_value).collect();
        if osc::is_pattern(text) {
            let Ok(pattern) = Pattern::compile(text) else {
                return Vec::new();
            };
            if !osc::check(text, true).is_empty() {
                return Vec::new();
            }
            return self
                .exact
                .iter()
                .filter(|(key, _)| pattern.matches(&gremlin_core::pytext::lower(key)))
                .flat_map(|(_, group)| group)
                .map(|&i| &self.rows[i])
                .filter(|row| Self::wanted(row, &values))
                .collect();
        }
        let found: Vec<&Row> = self
            .exact
            .get(&gremlin_core::pytext::casefold(text))
            .into_iter()
            .flatten()
            .map(|&i| &self.rows[i])
            .filter(|row| Self::wanted(row, &values))
            .collect();
        if !found.is_empty() {
            return found;
        }
        self.patterns
            .iter()
            .filter(|(pattern, _)| pattern.matches(text))
            .map(|(_, i)| &self.rows[*i])
            .filter(|row| Self::wanted(row, &values))
            .collect()
    }

    /// `answered_by`: rows (exact or pattern) whose address answers this one, whatever the
    /// data.
    pub fn answered_by(&self, address: &str) -> Vec<&Row> {
        let text = address.trim();
        self.exact
            .get(&gremlin_core::pytext::casefold(text))
            .into_iter()
            .flatten()
            .map(|&i| &self.rows[i])
            .chain(
                self.patterns
                    .iter()
                    .filter(|(pattern, _)| pattern.matches(text))
                    .map(|(_, i)| &self.rows[*i]),
            )
            .collect()
    }
}

// ---- Maths (osc.py, axis_shaping.py) -------------------------------------------------------

/// `scale_axis`: value from [low, high] to -1..1, clamped.
pub(super) fn scale_axis(value: f64, low: f64, high: f64) -> f64 {
    if high == low {
        return 0.0;
    }
    ((value - low) / (high - low) * 2.0 - 1.0).clamp(-1.0, 1.0)
}

/// `axis_shaping.deadzone`.
fn deadzone(value: f64, low: f64, low_center: f64, high_center: f64, high: f64) -> f64 {
    if value >= 0.0 {
        ((value - high_center) / (high - high_center).abs().max(0.01)).clamp(0.0, 1.0)
    } else {
        ((value - low_center) / (low - low_center).abs().max(0.01)).clamp(-1.0, 0.0)
    }
}

/// `shape_axis` / `axis_shaping.shape`: the centre deadzone, then Invert.
pub(super) fn shape_axis(row: &Row, value: f64) -> f64 {
    let (low, high) = row.deadzone;
    let shaped = if low != 0.0 || high != 0.0 {
        deadzone(value, -1.0, low, high, 1.0)
    } else {
        value
    };
    if row.invert {
        -shaped
    } else {
        shaped
    }
}

/// `encoder_turn`: steps turned (+ clockwise) for a format.
pub(super) fn encoder_turn(format: &str, value: f64) -> f64 {
    if format == "direction" {
        if value == 0.0 {
            -1.0
        } else {
            1.0
        }
    } else {
        value
    }
}

pub(super) fn accel_factor(name: &str) -> f64 {
    match name {
        "low" => 0.5,
        "medium" => 1.0,
        "high" => 2.0,
        _ => 0.0,
    }
}

/// `parse_delay_ms` of a number: whole milliseconds, 0..=10000.
pub(super) fn clamp_delay(ms: i64) -> u64 {
    u64::try_from(ms.clamp(0, MAX_DELAY_MS)).unwrap_or(0)
}

/// Python's `format(value, "g")` (six significant digits).
pub(crate) fn g(value: f64) -> String {
    if value == 0.0 || !value.is_finite() {
        return if value.is_nan() {
            "nan".to_owned()
        } else if value.is_infinite() {
            if value < 0.0 { "-inf" } else { "inf" }.to_owned()
        } else {
            "0".to_owned()
        };
    }
    let exponent = value.abs().log10().floor();
    if !(-4.0..6.0).contains(&exponent) {
        let text = format!("{value:.5e}");
        let (mantissa, exp) = text.split_once('e').unwrap_or((&text, "0"));
        let mantissa = if mantissa.contains('.') {
            mantissa.trim_end_matches('0').trim_end_matches('.')
        } else {
            mantissa
        };
        let exp: i32 = exp.parse().unwrap_or(0);
        return format!(
            "{mantissa}e{}{:02}",
            if exp < 0 { '-' } else { '+' },
            exp.abs()
        );
    }
    let decimals = usize::try_from((5.0 - exponent) as i64).unwrap_or(0);
    let text = format!("{value:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text
    }
}
