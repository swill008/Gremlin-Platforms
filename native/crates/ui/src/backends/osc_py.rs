// SPDX-License-Identifier: GPL-3.0-only

//! OSC values as the Python program saw them (python-osc's decoded values) and as its
//! `str` / `repr` show them, for the OSC Monitor and the Home OSC card. One owner: the
//! rules were in `gremlin/ui/rust_install.py` (`_osc_arg`, `osc_first_value_json`).

use gremlin_core::osc::Value;
use gremlin_core::py_repr::{bytes_repr, float_repr, str_repr};
use gremlin_core::pyfloat::python_float;
use serde_json::json;

use crate::osc_monitor_window::Arg;

/// `repr(value)` of the Python value a decoded OSC argument becomes.
pub fn py_repr(value: &Value) -> String {
    match value {
        Value::Str(text) => str_repr(text),
        other => py_str(other),
    }
}

/// `str(value)` of the Python value a decoded OSC argument becomes: ints and floats as
/// numbers, True / False / None, bytes as `b'..'`, a MIDI message as a 4-tuple and an array
/// as a list.
pub fn py_str(value: &Value) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Int64(n) => n.to_string(),
        Value::Rgba(n) => n.to_string(),
        Value::Float(n) => float_repr(f64::from(*n)),
        Value::Double(n) => float_repr(*n),
        Value::Str(text) => text.clone(),
        Value::Blob(bytes) => bytes_repr(bytes),
        Value::True => "True".to_owned(),
        Value::False => "False".to_owned(),
        Value::Nil => "None".to_owned(),
        Value::Midi(m) => format!("({}, {}, {}, {})", m[0], m[1], m[2], m[3]),
        Value::Timetag { seconds, fraction } => timetag_text(*seconds, *fraction),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(py_repr).collect();
            format!("[{}]", parts.join(", "))
        }
    }
}

/// `str((datetime, fraction))` of a time tag as python-osc decodes it: the naive UTC
/// `datetime(1900, 1, 1) + timedelta(seconds=seconds)` and the fraction. Its repr leaves a
/// second of 0 out (a whole minute reads `datetime.datetime(2023, 8, 2, 21, 20)`).
fn timetag_text(seconds: u32, fraction: u32) -> String {
    let (days, rest) = (i64::from(seconds) / 86_400, i64::from(seconds) % 86_400);
    // Civil date from days since 1900-01-01 (days since 1970-01-01 is days - 25567).
    let z = days - 25_567 + 719_468;
    let era = z.div_euclid(146_097);
    let day_of_era = z.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let (hour, minute, second) = (rest / 3600, rest % 3600 / 60, rest % 60);
    let second = if second == 0 {
        String::new()
    } else {
        format!(", {second}")
    };
    format!("(datetime.datetime({year}, {month}, {day}, {hour}, {minute}{second}), {fraction})")
}

/// One message value in the Monitor's form (`_osc_arg`): bool, int, float, str, bytes
/// (with `float(bytes)` when Python can make one) or `str(value)` of anything else.
pub fn arg_of(value: &Value) -> Arg {
    match value {
        Value::True => Arg::Bool(true),
        Value::False => Arg::Bool(false),
        Value::Int(n) => Arg::Int(i64::from(*n)),
        Value::Int64(n) => Arg::Int(*n),
        Value::Rgba(n) => Arg::Int(i64::from(*n)),
        Value::Float(n) => Arg::Float(f64::from(*n)),
        Value::Double(n) => Arg::Float(*n),
        Value::Str(text) => Arg::Str(text.clone()),
        Value::Blob(bytes) => Arg::Bytes(
            bytes.len(),
            std::str::from_utf8(bytes).ok().and_then(python_float),
        ),
        other => Arg::Other(py_str(other)),
    }
}

/// The first value of a message tagged for the card (`osc_first_value_json`): "" for none,
/// `["f", repr]` for a float, `["y", length]` for bytes, `["t", str(value)]` otherwise.
pub fn first_json(args: &[Value]) -> String {
    match args.first() {
        None => String::new(),
        Some(Value::Float(n)) => json!(["f", float_repr(f64::from(*n))]).to_string(),
        Some(Value::Double(n)) => json!(["f", float_repr(*n)]).to_string(),
        Some(Value::Blob(bytes)) => json!(["y", bytes.len()]).to_string(),
        Some(other) => json!(["t", py_str(other)]).to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn python_text_of_each_value() {
        assert_eq!(py_str(&Value::Int(3)), "3");
        assert_eq!(py_str(&Value::Float(0.1)), "0.10000000149011612");
        assert_eq!(py_str(&Value::Double(2.0)), "2.0");
        assert_eq!(py_str(&Value::True), "True");
        assert_eq!(py_str(&Value::Nil), "None");
        assert_eq!(py_str(&Value::Str("it's".into())), "it's");
        assert_eq!(py_str(&Value::Blob(b"1.5".to_vec())), "b'1.5'");
        assert_eq!(py_str(&Value::Midi([1, 2, 3, 4])), "(1, 2, 3, 4)");
        assert_eq!(
            py_str(&Value::Array(vec![
                Value::Int(1),
                Value::Str("a".into()),
                Value::Array(vec![Value::Nil, Value::False]),
            ])),
            "[1, 'a', [None, False]]"
        );
    }

    #[test]
    fn a_time_tag_reads_as_the_python_osc_tuple_does() {
        // Expected texts from Python: `str((datetime(1900, 1, 1) + timedelta(seconds=s), f))`.
        for (seconds, fraction, text) in [
            (0, 0, "(datetime.datetime(1900, 1, 1, 0, 0), 0)"),
            (1, 5, "(datetime.datetime(1900, 1, 1, 0, 0, 1), 5)"),
            (
                3_900_000_000,
                123,
                "(datetime.datetime(2023, 8, 2, 21, 20), 123)",
            ),
            (
                2_208_988_800,
                u32::MAX,
                "(datetime.datetime(1970, 1, 1, 0, 0), 4294967295)",
            ),
            (31_539_661, 7, "(datetime.datetime(1901, 1, 1, 1, 1, 1), 7)"),
            (u32::MAX, 1, "(datetime.datetime(2036, 2, 7, 6, 28, 15), 1)"),
        ] {
            assert_eq!(py_str(&Value::Timetag { seconds, fraction }), text);
        }
    }

    #[test]
    fn monitor_args_follow_the_python_types() {
        assert_eq!(arg_of(&Value::True), Arg::Bool(true));
        assert_eq!(arg_of(&Value::Rgba(7)), Arg::Int(7));
        assert_eq!(arg_of(&Value::Float(0.5)), Arg::Float(0.5));
        assert_eq!(arg_of(&Value::Str("x".into())), Arg::Str("x".into()));
        assert_eq!(
            arg_of(&Value::Blob(b" 2.5 ".to_vec())),
            Arg::Bytes(5, Some(2.5))
        );
        assert_eq!(arg_of(&Value::Blob(vec![0xff, 0])), Arg::Bytes(2, None));
        assert_eq!(arg_of(&Value::Nil), Arg::Other("None".into()));
    }

    #[test]
    fn the_cards_first_value_is_tagged() {
        assert_eq!(first_json(&[]), "");
        assert_eq!(first_json(&[Value::Double(0.5)]), r#"["f","0.5"]"#);
        assert_eq!(first_json(&[Value::Blob(vec![1, 2, 3])]), r#"["y",3]"#);
        assert_eq!(first_json(&[Value::Int(4), Value::Nil]), r#"["t","4"]"#);
        assert_eq!(first_json(&[Value::True]), r#"["t","True"]"#);
    }
}
