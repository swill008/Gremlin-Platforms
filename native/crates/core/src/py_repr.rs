// SPDX-License-Identifier: GPL-3.0-only

//! Python's `repr` and `str` of text and of parsed JSON values: the one owner. Strings
//! escape what `str.__repr__` escapes (quote choice, backslash, `\n \r \t`, control
//! characters, and every non-printable code point as `\xNN` / `\uNNNN` / `\UNNNNNNNN`); a float is
//! the shortest text that reads back, in Python's fixed or `e+NN` form; `format(x, "g")` too.

use serde_json::Value;

/// `repr(text)`.
pub fn str_repr(text: &str) -> String {
    let quote = if text.contains('\'') && !text.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::new();
    out.push(quote);
    for c in text.chars() {
        let n = c as u32;
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c == quote => {
                out.push('\\');
                out.push(c);
            }
            // Python's own printable test (`str.isprintable`, from core::pytext).
            _ if !crate::pytext::is_printable(c) => {
                if n < 0x100 {
                    out.push_str(&format!("\\x{n:02x}"));
                } else if n < 0x10000 {
                    out.push_str(&format!("\\u{n:04x}"));
                } else {
                    out.push_str(&format!("\\U{n:08x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push(quote);
    out
}

/// `repr(float)`: `1.0`, `0.1`, `1e+16`, `1.5e-07`.
pub fn float_repr(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_owned();
    }
    if value == 0.0 {
        return if value.is_sign_negative() {
            "-0.0"
        } else {
            "0.0"
        }
        .to_owned();
    }
    let sci = format!("{value:e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    if (-4..16).contains(&exp) {
        let fixed = value.to_string();
        if fixed.contains('.') {
            fixed
        } else {
            format!("{fixed}.0")
        }
    } else {
        let sign = if exp < 0 { '-' } else { '+' };
        format!("{mantissa}e{sign}{:02}", exp.abs())
    }
}

/// `format(value, "g")` / `f"{value:g}"`: six significant digits, no trailing zeros, the
/// `e+NN` form below 1e-4 and from 1e6 (`1e+06`), `-0` for a negative zero.
pub fn format_g(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_owned();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-inf" } else { "inf" }.to_owned();
    }
    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    // Six significant digits; the exponent after rounding picks the form.
    let sci = format!("{value:.5e}");
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let strip = |text: &str| -> String {
        if text.contains('.') {
            text.trim_end_matches('0').trim_end_matches('.').to_owned()
        } else {
            text.to_owned()
        }
    };
    if !(-4..6).contains(&exp) {
        let sign = if exp < 0 { '-' } else { '+' };
        return format!("{}e{sign}{:02}", strip(mantissa), exp.abs());
    }
    let decimals = usize::try_from(5 - exp).unwrap_or(0);
    strip(&format!("{value:.decimals$}"))
}

/// `repr(value)` of a parsed JSON value (an object is a dict, in file order).
pub fn value_repr(value: &Value) -> String {
    match value {
        Value::Null => "None".to_owned(),
        Value::Bool(true) => "True".to_owned(),
        Value::Bool(false) => "False".to_owned(),
        Value::Number(n) if n.is_f64() => float_repr(n.as_f64().unwrap_or(0.0)),
        Value::Number(n) => n.to_string(),
        Value::String(s) => held_repr(s).unwrap_or_else(|| str_repr(s)),
        Value::Array(items) => {
            let parts: Vec<String> = items.iter().map(value_repr).collect();
            format!("[{}]", parts.join(", "))
        }
        Value::Object(map) => {
            let parts: Vec<String> = map
                .iter()
                .map(|(k, v)| format!("{}: {}", str_repr(k), value_repr(v)))
                .collect();
            format!("{{{}}}", parts.join(", "))
        }
    }
}

/// What `repr` writes for a number `pyjson::parse` holds as a string: a non-finite float
/// (`nan`, `inf`, `-inf`) or an integer too big for 64 bits (its digits).
fn held_repr(text: &str) -> Option<String> {
    Some(match crate::pyjson::held_literal(text)? {
        "NaN" => "nan".to_owned(),
        "Infinity" => "inf".to_owned(),
        "-Infinity" => "-inf".to_owned(),
        digits => digits.to_owned(),
    })
}

/// `str(value)`: a string as itself, everything else as its repr.
pub fn value_str(value: &Value) -> String {
    match value {
        Value::String(s) => held_repr(s).unwrap_or_else(|| s.clone()),
        other => value_repr(other),
    }
}

/// `repr(bytes)`: `b'1.5\x00'`.
pub fn bytes_repr(data: &[u8]) -> String {
    let quote = if data.contains(&b'\'') && !data.contains(&b'"') {
        '"'
    } else {
        '\''
    };
    let mut out = String::from("b");
    out.push(quote);
    for &b in data {
        match b {
            b'\\' => out.push_str("\\\\"),
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            _ if char::from(b) == quote => {
                out.push('\\');
                out.push(quote);
            }
            0x20..=0x7e => out.push(char::from(b)),
            _ => out.push_str(&format!("\\x{b:02x}")),
        }
    }
    out.push(quote);
    out
}

/// What Python's `winreg.QueryValueEx` hands back for a registry value of type `kind` with
/// bytes `data`, as `(str(value), bool(value))`. Text types give the text up to the first
/// NUL; DWORD and QWORD an unsigned int (0 when empty); MULTI_SZ a list of strings; an
/// empty value of any other type `None`; any other type `bytes`.
pub fn winreg_text(kind: u32, data: &[u8]) -> (String, bool) {
    const REG_SZ: u32 = 1;
    const REG_EXPAND_SZ: u32 = 2;
    const REG_DWORD: u32 = 4;
    const REG_MULTI_SZ: u32 = 7;
    const REG_QWORD: u32 = 11;
    let units = |bytes: &[u8]| -> Vec<u16> {
        let (pairs, _) = bytes.as_chunks::<2>();
        pairs.iter().map(|b| u16::from_le_bytes(*b)).collect()
    };
    let number = |n: u64| (n.to_string(), n != 0);
    match kind {
        REG_SZ | REG_EXPAND_SZ => {
            let all = units(data);
            let end = all.iter().position(|&u| u == 0).unwrap_or(all.len());
            let text = String::from_utf16_lossy(&all[..end]);
            let truthy = !text.is_empty();
            (text, truthy)
        }
        REG_DWORD => match data.first_chunk::<4>() {
            Some(b) => number(u64::from(u32::from_le_bytes(*b))),
            None => number(0),
        },
        REG_QWORD => match data.first_chunk::<8>() {
            Some(b) => number(u64::from_le_bytes(*b)),
            None => number(0),
        },
        REG_MULTI_SZ => {
            let mut items = Vec::new();
            for part in units(data).split(|&u| u == 0) {
                if part.is_empty() {
                    break;
                }
                items.push(str_repr(&String::from_utf16_lossy(part)));
            }
            (format!("[{}]", items.join(", ")), !items.is_empty())
        }
        _ if data.is_empty() => ("None".to_owned(), false),
        _ => (bytes_repr(data), true),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// The removed copies of this function (`stores::python_float_text`, the
    /// body of `profile_xml::py_float`) gave these results; `py_float` is now
    /// this function, and `py_bool` is the one bool spelling.
    #[test]
    fn float_repr_gives_what_the_removed_copies_gave() {
        for (value, text) in [
            (1e-05, "1e-05"),
            (1e16, "1e+16"),
            (1.5e16, "1.5e+16"),
            (1e15, "1000000000000000.0"),
            (0.0001, "0.0001"),
            (0.30000000000000004, "0.30000000000000004"),
            (123.456, "123.456"),
            (-2.5, "-2.5"),
            (1.2345e-7, "1.2345e-07"),
            (1e100, "1e+100"),
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
            (f64::NAN, "nan"),
        ] {
            assert_eq!(float_repr(value), text);
            assert_eq!(crate::profile_xml::py_float(value), text);
        }
        assert_eq!(crate::profile_xml::py_bool(true), "True");
        assert_eq!(crate::profile_xml::py_bool(false), "False");
    }

    #[test]
    fn matches_python() {
        // Expected texts are what CPython prints.
        assert_eq!(str_repr("it's"), "\"it's\"");
        assert_eq!(str_repr("a'b\"c"), "'a\\'b\"c'");
        assert_eq!(str_repr("a\\b\n\u{7f}\u{2028}"), "'a\\\\b\\n\\x7f\\u2028'");
        // Unprintable per Python 3.13 beyond the old short list: unassigned, private use,
        // no-break space, an interlinear mark, a non-character; CJK and emoji stay.
        assert_eq!(
            str_repr("\u{378}\u{e000}\u{a0}\u{fff9}\u{10ffff}\u{1f600}\u{4e2d}"),
            "'\\u0378\\ue000\\xa0\\ufff9\\U0010ffff\u{1f600}\u{4e2d}'"
        );
        assert_eq!(float_repr(1.0), "1.0");
        assert_eq!(float_repr(0.1), "0.1");
        assert_eq!(float_repr(1e16), "1e+16");
        assert_eq!(float_repr(1.5e-7), "1.5e-07");
        assert_eq!(float_repr(123456789012345.0), "123456789012345.0");
        assert_eq!(float_repr(0.0001), "0.0001");
        assert_eq!(float_repr(0.00001), "1e-05");
        let doc: Value =
            serde_json::from_str(r#"{"a": [1, 2.5, null, true, "x'y"], "b": {}}"#).unwrap();
        assert_eq!(
            value_repr(&doc),
            "{'a': [1, 2.5, None, True, \"x'y\"], 'b': {}}"
        );
        assert_eq!(value_str(&json!("t")), "t");
        // numbers `pyjson::parse` holds as strings read as Python prints them
        let held =
            crate::pyjson::parse(r#"{"a": [NaN, -Infinity, 123456789012345678901234567890]}"#)
                .unwrap();
        assert_eq!(
            value_repr(&held),
            "{'a': [nan, -inf, 123456789012345678901234567890]}"
        );
        assert_eq!(value_str(&held["a"][0]), "nan");
    }
    /// The cases of the removed private `format(x, "g")` copies (control API, Device Helper
    /// scan, Screen Saver Mode window, OSC device rows, OSC layout and Monitor texts).
    #[test]
    fn format_g_matches_the_removed_copies() {
        for (value, text) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.0, "1"),
            (2.5, "2.5"),
            (7.6, "7.6"),
            (30.0, "30"),
            (0.5, "0.5"),
            (0.2, "0.2"),
            (0.01, "0.01"),
            (4.123456789, "4.12346"),
            (100.0, "100"),
            (123_456.0, "123456"),
            (1_234_567.0, "1.23457e+06"),
            (1_000_000.0, "1e+06"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (0.0166666666, "0.0166667"),
            (1234.5678, "1234.57"),
            (-0.25, "-0.25"),
            (0.1 + 0.2, "0.3"),
            (1e16, "1e+16"),
            (f64::NAN, "nan"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
        ] {
            assert_eq!(format_g(value), text, "{value}");
        }
    }

    /// The removed `send_osc` (`.gmap` writer) `repr` / `str` copy and the thin `py_str`
    /// wrappers: `str(value)` of every kind of JSON value.
    #[test]
    fn value_str_matches_the_removed_copies() {
        assert_eq!(value_str(&json!(null)), "None");
        assert_eq!(value_str(&json!(true)), "True");
        assert_eq!(value_str(&json!(3)), "3");
        assert_eq!(value_str(&json!(3.0)), "3.0");
        assert_eq!(value_str(&json!(1e16)), "1e+16");
        assert_eq!(value_str(&json!("it's")), "it's");
        assert_eq!(value_str(&json!(["a", 1])), "['a', 1]");
        assert_eq!(value_str(&json!({"k": false})), "{'k': False}");
        let held = crate::pyjson::parse("[Infinity, 123456789012345678901234567890]").unwrap();
        assert_eq!(value_str(&held[0]), "inf");
        assert_eq!(value_str(&held[1]), "123456789012345678901234567890");
    }

    #[test]
    fn winreg_text_matches_python() {
        // `str(winreg.QueryValueEx(...)[0])` of Python 3.13 for each type.
        let utf16 =
            |text: &str| -> Vec<u8> { text.encode_utf16().flat_map(u16::to_le_bytes).collect() };
        assert_eq!(
            winreg_text(1, &utf16("1.5.230\0junk")),
            ("1.5.230".into(), true)
        );
        assert_eq!(winreg_text(2, &utf16("%X%")), ("%X%".into(), true));
        assert_eq!(winreg_text(1, &utf16("")), (String::new(), false));
        assert_eq!(winreg_text(4, &5u32.to_le_bytes()), ("5".into(), true));
        assert_eq!(winreg_text(4, &0u32.to_le_bytes()), ("0".into(), false));
        assert_eq!(
            winreg_text(4, &u32::MAX.to_le_bytes()),
            ("4294967295".into(), true)
        );
        assert_eq!(
            winreg_text(11, &u64::MAX.to_le_bytes()),
            (u64::MAX.to_string(), true)
        );
        assert_eq!(
            winreg_text(7, &utf16("1.5\0it\'s\0\0")),
            ("['1.5', \"it's\"]".into(), true)
        );
        assert_eq!(winreg_text(7, &utf16("\0")), ("[]".into(), false));
        assert_eq!(
            winreg_text(3, b"1.5\0\xff\'"),
            ("b\"1.5\\x00\\xff'\"".into(), true)
        );
        assert_eq!(winreg_text(3, b""), ("None".into(), false));
        assert_eq!(winreg_text(0, b""), ("None".into(), false));
    }
}
