// SPDX-License-Identifier: GPL-3.0-only

// Python value rules (the saved settings are JSON values) ---------------------------------

/// Python `str.strip()`: Unicode white space plus U+001C..U+001F.
pub fn py_strip(text: &str) -> &str {
    text.trim_matches(|c: char| c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c))
}

pub fn py_truthy(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_none_or(|f| f != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Python `str(value)` (core's `py_repr`: floats print as Python's repr does).
fn py_str(v: &Value) -> String {
    gremlin_core::py_repr::value_str(v)
}

/// `str(row.get(key, "") or "")`.
fn text_of(row: &Map<String, Value>, key: &str) -> String {
    match row.get(key) {
        Some(v) if py_truthy(v) => py_str(v),
        _ => String::new(),
    }
}

/// Python `int(value)`; `None` where Python raises `TypeError` or `ValueError`.
fn py_int(v: &Value) -> Option<i64> {
    match v {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64().or_else(|| {
            let f = n.as_f64()?;
            f.is_finite().then_some(f.trunc() as i64)
        }),
        Value::String(s) => python_int(s),
        _ => None,
    }
}

/// `_float`: `float(value or 0.0)`, 0.0 when it isn't a number.
fn py_float(v: &Value) -> f64 {
    if !py_truthy(v) {
        return 0.0;
    }
    match v {
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(0.0),
        Value::String(s) => python_float(s).unwrap_or(0.0),
        _ => 0.0,
    }
}

/// `_saved_int`: a saved whole number, clamped; an unreadable one is the default.
pub fn saved_int(value: &Value, default: i64, low: i64, high: i64) -> i64 {
    let v = if py_truthy(value) {
        py_int(value)
    } else {
        Some(default)
    };
    match v {
        Some(n) => n.max(low).min(high),
        None => default,
    }
}

/// `saved_wait_s`: a timer's typed wait in seconds (0 = none).
pub fn saved_wait_s(value: &Value) -> i64 {
    let v = if py_truthy(value) {
        py_int(value)
    } else {
        Some(0)
    };
    v.map_or(0, |n| n.clamp(0, MAX_WAIT_S))
}

/// `saved_devices_wait_s`: 1-60 (default 10).
pub fn saved_devices_wait_s(value: &Value) -> i64 {
    saved_int(
        value,
        DEVICES_WAIT_DEFAULT,
        DEVICES_WAIT_MIN,
        DEVICES_WAIT_MAX,
    )
}

/// `saved_controller_movement_pct`: 1-50 (default 5).
pub fn saved_controller_movement_pct(value: &Value) -> i64 {
    saved_int(
        value,
        CONTROLLER_MOVEMENT_DEFAULT,
        CONTROLLER_MOVEMENT_MIN,
        CONTROLLER_MOVEMENT_MAX,
    )
}

/// `saved_controller_hold_min`: 1-60 (default 5).
pub fn saved_controller_hold_min(value: &Value) -> i64 {
    saved_int(
        value,
        CONTROLLER_HOLD_DEFAULT,
        CONTROLLER_HOLD_MIN,
        CONTROLLER_HOLD_MAX,
    )
}

// Texts of times -------------------------------------------------------------------------

/// `duration_text`: "45 s", "2 min 41 s", "5 min", "1 h 30 min".
pub fn duration_text(seconds: f64) -> String {
    let s = (seconds as i64).max(0);
    if s < 60 {
        return format!("{s} s");
    }
    if s < 3600 {
        let (m, rest) = (s / 60, s % 60);
        return if rest != 0 {
            format!("{m} min {rest} s")
        } else {
            format!("{m} min")
        };
    }
    let (h, rest) = (s / 3600, s % 3600);
    let m = rest / 60;
    if m != 0 {
        format!("{h} h {m} min")
    } else {
        format!("{h} h")
    }
}

fn trim_zeros(text: &str) -> String {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        text.to_owned()
    }
}

/// Python's `f"{x:g}"`.
pub fn fmt_g(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    if !x.is_finite() {
        return if x.is_nan() {
            "nan".into()
        } else if x > 0.0 {
            "inf".into()
        } else {
            "-inf".into()
        };
    }
    let sci = format!("{x:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", trim_zeros(mantissa), exp.abs());
    }
    let decimals = (5 - exp).max(0) as usize;
    trim_zeros(&format!("{x:.decimals$}"))
}

/// `_minutes_text`: a typed wait as its box shows it, in minutes; "" when none.
pub fn minutes_text(seconds: i64) -> String {
    if seconds == 0 {
        return String::new();
    }
    if seconds % 60 == 0 {
        (seconds / 60).to_string()
    } else {
        fmt_g(seconds as f64 / 60.0)
    }
}

/// `_parse_minutes`: seconds for a typed time in minutes ("10", "10 min", "2.5"); 0 for ""
/// (cleared); `None` for text that isn't a time.
pub fn parse_minutes(text: &str) -> Option<i64> {
    let lowered = py_strip(text).to_lowercase();
    let raw = match lowered.strip_suffix("min") {
        Some(rest) => py_strip(rest),
        None => lowered.as_str(),
    };
    if raw.is_empty() {
        return Some(0);
    }
    let minutes = python_float(&raw.replace(',', "."))?;
    if !(minutes > 0.0 && minutes <= MAX_WAIT_MIN) {
        return None;
    }
    Some(((minutes * 60.0).round_ties_even() as i64).max(1))
}

/// A local date and time, as the window reads the clock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    pub year: i32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

impl LocalTime {
    /// `datetime.isoformat(timespec="seconds")`.
    pub fn iso(&self) -> String {
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.year, self.month, self.day, self.hour, self.minute, self.second
        )
    }
}
