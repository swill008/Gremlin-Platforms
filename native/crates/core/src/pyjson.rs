// SPDX-License-Identifier: GPL-3.0-only

//! Python's `json` module, in one place: the error texts for a file that can't be read
//! ([`json_error_text`], a port of CPython 3.13's C scanner; [`utf8_error_text`]), the
//! values Python reads ([`parse`]) and the way it writes them ([`write_string`],
//! [`held_literal`]). Every Rust reader or writer of a file Python also reads or writes
//! (settings, module files, gremlin-ctl's endpoint file) goes through here.
//!
//! `serde_json::Value` can't hold everything `json.loads` reads, so [`parse`] holds it as
//! text that starts with a NUL character (the same way everywhere):
//! - `NaN`, `Infinity`, `-Infinity` and a number too big for a float (read as infinity):
//!   the string `\0py-float:NaN` and so on ([`non_finite_of`], [`json_float`]);
//! - an integer too big for 64 bits (Python's ints have no limit): `\0py-int:<digits>`;
//! - a lone surrogate (`"\ud800"`), inside any string or key: `\0py-surrogate:d800`.
//!
//! [`held_literal`] and [`write_string`] turn them back into what Python writes. A real
//! string that happens to hold exactly such text would be read the same way; that can't
//! come from a file Python wrote.
//!
//! Nesting is followed up to Python's own limit (2998 levels, then its `RecursionError`
//! text), without the 128-level limit `serde_json` has.

use serde_json::{Map, Number, Value};

/// What stops a scan: Python's `StopIteration(idx)` (no value starts there) or a
/// `JSONDecodeError(msg, pos)`.
enum Stop {
    Value(usize),
    Error(String, usize),
}

fn error<T>(msg: &str, pos: usize) -> Result<T, Stop> {
    Err(Stop::Error(msg.to_owned(), pos))
}

/// The deepest nesting Python 3.13's C scanner takes (2998 levels, found by trying) before it
/// gives up with a `RecursionError`; it depends on the C stack the caller has used, so it can
/// differ by a few levels.
const MAX_DEPTH: usize = 2998;

/// `sys.get_int_max_str_digits()`: the most digits Python turns into an `int`.
const MAX_INT_DIGITS: usize = 4300;

struct Scanner<'a> {
    s: &'a [char],
}

fn is_ws(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\r')
}

impl Scanner<'_> {
    fn skip_ws(&self, mut idx: usize) -> usize {
        while idx < self.s.len() && is_ws(self.s[idx]) {
            idx += 1;
        }
        idx
    }

    fn at(&self, idx: usize) -> Option<char> {
        self.s.get(idx).copied()
    }

    fn starts(&self, idx: usize, word: &str) -> bool {
        word.chars()
            .enumerate()
            .all(|(i, c)| self.at(idx + i) == Some(c))
    }

    /// `scan_once_unicode`: the index after the value that starts at `start`. Python's
    /// scanner calls itself for each nesting level; this keeps the open containers in a list
    /// instead (a damaged file may be nested thousands of levels deep), with the same
    /// errors at the same places (`_parse_object_unicode`, `_parse_array_unicode`; Python
    /// 3.13: a trailing comma has its own message).
    fn scan_once(&self, start: usize) -> Result<usize, Stop> {
        // The open containers: true for an object.
        let mut open: Vec<bool> = Vec::new();
        let mut idx = start;
        loop {
            let mut after = match self.at(idx) {
                None => return Err(Stop::Value(idx)),
                Some(open_char @ ('[' | '{')) => {
                    let object = open_char == '{';
                    if open.len() >= MAX_DEPTH {
                        return Err(too_deep(if object { "object" } else { "array" }));
                    }
                    open.push(object);
                    idx = self.skip_ws(idx + 1);
                    if self.at(idx) == Some(if object { '}' } else { ']' }) {
                        open.pop();
                        idx + 1
                    } else {
                        if object {
                            idx = self.key(idx)?;
                        }
                        continue;
                    }
                }
                Some(c) => {
                    // The names are read by a call into Python, which needs one more frame.
                    if matches!(c, 'N' | 'I' | '-')
                        && open.len() >= MAX_DEPTH
                        && NON_FINITE.iter().any(|(name, _)| self.starts(idx, name))
                    {
                        return error(
                            "maximum recursion depth exceeded while calling a Python object",
                            usize::MAX,
                        );
                    }
                    self.scalar(idx)?
                }
            };
            // A value is complete: close the containers it ends, or go on to the next one.
            loop {
                let Some(&object) = open.last() else {
                    return Ok(after);
                };
                let close = if object { '}' } else { ']' };
                idx = self.skip_ws(after);
                if self.at(idx) == Some(close) {
                    open.pop();
                    after = idx + 1;
                    continue;
                }
                if self.at(idx) != Some(',') {
                    return error("Expecting ',' delimiter", idx);
                }
                let comma = idx;
                idx = self.skip_ws(idx + 1);
                if self.at(idx) == Some(close) {
                    let what = if object { "object" } else { "array" };
                    return error(
                        &format!("Illegal trailing comma before end of {what}"),
                        comma,
                    );
                }
                if object {
                    idx = self.key(idx)?;
                }
                break;
            }
        }
    }

    /// An object's key, its `:` and the white space after it: where its value starts.
    fn key(&self, idx: usize) -> Result<usize, Stop> {
        if self.at(idx) != Some('"') {
            return error("Expecting property name enclosed in double quotes", idx);
        }
        let idx = self.skip_ws(self.string(idx + 1)?);
        if self.at(idx) != Some(':') {
            return error("Expecting ':' delimiter", idx);
        }
        Ok(self.skip_ws(idx + 1))
    }

    /// `scan_once_unicode` for what is not a container: a string, a name or a number.
    fn scalar(&self, idx: usize) -> Result<usize, Stop> {
        let length = self.s.len();
        match self.s[idx] {
            '"' => return self.string(idx + 1),
            'n' if idx + 3 < length && self.starts(idx, "null") => return Ok(idx + 4),
            't' if idx + 3 < length && self.starts(idx, "true") => return Ok(idx + 4),
            'f' if idx + 4 < length && self.starts(idx, "false") => return Ok(idx + 5),
            'N' if idx + 2 < length && self.starts(idx, "NaN") => return Ok(idx + 3),
            'I' if idx + 7 < length && self.starts(idx, "Infinity") => return Ok(idx + 8),
            '-' if idx + 8 < length && self.starts(idx, "-Infinity") => return Ok(idx + 9),
            _ => {}
        }
        self.number(idx)
    }

    /// `_match_number_unicode`.
    fn number(&self, start: usize) -> Result<usize, Stop> {
        let end_idx = self.s.len() - 1;
        let digit = |i: usize| self.at(i).is_some_and(|c| c.is_ascii_digit());
        let mut idx = start;
        if self.s[idx] == '-' {
            idx += 1;
            if idx > end_idx {
                return Err(Stop::Value(start));
            }
        }
        if matches!(self.s[idx], '1'..='9') {
            idx += 1;
            while idx <= end_idx && digit(idx) {
                idx += 1;
            }
        } else if self.s[idx] == '0' {
            idx += 1;
        } else {
            return Err(Stop::Value(start));
        }
        let int_end = idx;
        if idx < end_idx && self.s[idx] == '.' && digit(idx + 1) {
            idx += 2;
            while idx <= end_idx && digit(idx) {
                idx += 1;
            }
        }
        if idx < end_idx && matches!(self.s[idx], 'e' | 'E') {
            let e_start = idx;
            idx += 1;
            if idx < end_idx && matches!(self.s[idx], '-' | '+') {
                idx += 1;
            }
            while idx <= end_idx && digit(idx) {
                idx += 1;
            }
            if !digit(idx - 1) {
                idx = e_start;
            }
        }
        // Python 3.13 refuses to turn more than 4300 digits into an `int`.
        let digits = int_end - start - usize::from(self.s[start] == '-');
        if idx == int_end && digits > MAX_INT_DIGITS {
            let message = format!("Exceeds the limit ({MAX_INT_DIGITS} digits) for integer string conversion: value has {digits} digits; use sys.set_int_max_str_digits() to increase the limit");
            return error(&message, usize::MAX);
        }
        Ok(idx)
    }

    /// `scanstring_unicode` (strict): `end` is the index after the opening quote; the index
    /// after the closing one.
    fn string(&self, first: usize) -> Result<usize, Stop> {
        let begin = first - 1;
        let len = self.s.len();
        let hex = |c: char| c.is_ascii_hexdigit();
        let mut end = first;
        loop {
            let mut next = end;
            let mut c = '\0';
            while next < len {
                c = self.s[next];
                if c == '"' || c == '\\' {
                    break;
                }
                if (c as u32) <= 0x1f {
                    return error("Invalid control character at", next);
                }
                next += 1;
            }
            if next >= len || !(c == '"' || c == '\\') {
                return error("Unterminated string starting at", begin);
            }
            next += 1;
            if c == '"' {
                return Ok(next);
            }
            if next == len {
                return error("Unterminated string starting at", begin);
            }
            c = self.s[next];
            if c != 'u' {
                end = next + 1;
                if !matches!(c, '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't') {
                    return error("Invalid \\escape", end - 2);
                }
            } else {
                next += 1;
                end = next + 4;
                if end > len {
                    return error("Invalid \\uXXXX escape", next - 1);
                }
                let mut unit = 0u32;
                while next < end {
                    let Some(d) = self.s[next].to_digit(16).filter(|_| hex(self.s[next])) else {
                        return error("Invalid \\uXXXX escape", end - 5);
                    };
                    unit = (unit << 4) | d;
                    next += 1;
                }
                if (0xD800..0xDC00).contains(&unit)
                    && end + 6 < len
                    && self.s[next] == '\\'
                    && self.s[next + 1] == 'u'
                {
                    let mut low = 0u32;
                    end += 6;
                    next += 2;
                    while next < end {
                        let Some(d) = self.s[next].to_digit(16).filter(|_| hex(self.s[next]))
                        else {
                            return error("Invalid \\uXXXX escape", end - 5);
                        };
                        low = (low << 4) | d;
                        next += 1;
                    }
                    if !(0xDC00..0xE000).contains(&low) {
                        end -= 6;
                    }
                }
            }
        }
    }
}

fn too_deep(what: &str) -> Stop {
    Stop::Error(
        format!(
            "maximum recursion depth exceeded while decoding a JSON {what} from a unicode string"
        ),
        usize::MAX,
    )
}

/// `str(json.JSONDecodeError)` or `str(RecursionError)` for `json.loads(text)`; `None`
/// when Python reads the text. `text` is as `Path.read_text` gives it (line ends already
/// turned into `\n`).
pub fn json_error_text(text: &str) -> Option<String> {
    let chars: Vec<char> = text.chars().collect();
    let located = |msg: &str, pos: usize| -> String {
        if pos == usize::MAX {
            return msg.to_owned();
        }
        let before = &chars[..pos.min(chars.len())];
        let line = before.iter().filter(|c| **c == '\n').count() + 1;
        let column = match before.iter().rposition(|c| *c == '\n') {
            Some(last) => pos - last,
            None => pos + 1,
        };
        format!("{msg}: line {line} column {column} (char {pos})")
    };
    if chars.first() == Some(&'\u{feff}') {
        return Some(located("Unexpected UTF-8 BOM (decode using utf-8-sig)", 0));
    }
    let scan = Scanner { s: &chars };
    let start = scan.skip_ws(0);
    let end = match scan.scan_once(start) {
        Ok(end) => end,
        Err(Stop::Value(pos)) => return Some(located("Expecting value", pos)),
        Err(Stop::Error(msg, pos)) => return Some(located(&msg, pos)),
    };
    let end = scan.skip_ws(end);
    if end != chars.len() {
        return Some(located("Extra data", end));
    }
    None
}

/// `str(UnicodeDecodeError)` for `bytes.decode("utf-8")`; `None` when the bytes are UTF-8.
pub fn utf8_error_text(bytes: &[u8]) -> Option<String> {
    let error = std::str::from_utf8(bytes).err()?;
    let start = error.valid_up_to();
    let (end, reason) = match error.error_len() {
        None => (bytes.len(), "unexpected end of data"),
        Some(n) => {
            let lead = bytes[start];
            let reason = if matches!(lead, 0x80..=0xC1 | 0xF5..=0xFF) {
                "invalid start byte"
            } else {
                "invalid continuation byte"
            };
            (start + n, reason)
        }
    };
    Some(if end == start + 1 {
        format!(
            "'utf-8' codec can't decode byte 0x{:02x} in position {start}: {reason}",
            bytes[start]
        )
    } else {
        format!(
            "'utf-8' codec can't decode bytes in position {start}-{}: {reason}",
            end - 1
        )
    })
}

// ---- What Python reads --------------------------------------------------------------

const INT_PREFIX: &str = "\u{0}py-int:";
pub const SURROGATE_PREFIX: &str = "\u{0}py-surrogate:";

/// `NaN`, `Infinity` and `-Infinity`, with the text that holds each.
const NON_FINITE: [(&str, &str); 3] = [
    ("NaN", "\u{0}py-float:NaN"),
    ("Infinity", "\u{0}py-float:Infinity"),
    ("-Infinity", "\u{0}py-float:-Infinity"),
];

/// The constant a held non-finite float stands for (`NaN`, `Infinity`, `-Infinity`).
pub fn non_finite_of(text: &str) -> Option<&'static str> {
    NON_FINITE
        .iter()
        .find(|(_, held)| *held == text)
        .map(|(constant, _)| *constant)
}

/// The float a JSON value holds, counting the held `NaN` / `Infinity` / `-Infinity`
/// (what Python's `isinstance(v, float)` and `float(v)` see).
pub fn json_float(value: &Value) -> Option<f64> {
    match value {
        Value::Number(n) if n.is_f64() => n.as_f64(),
        Value::String(s) => match non_finite_of(s)? {
            "NaN" => Some(f64::NAN),
            "Infinity" => Some(f64::INFINITY),
            _ => Some(f64::NEG_INFINITY),
        },
        _ => None,
    }
}

/// What Python writes for a held value (`NaN`, `Infinity`, `-Infinity`, or the digits of
/// an integer too big for 64 bits), when `text` is one; the string is written with
/// [`write_string`] otherwise.
pub fn held_literal(text: &str) -> Option<&str> {
    if let Some(constant) = non_finite_of(text) {
        return Some(constant);
    }
    text.strip_prefix(INT_PREFIX)
}

/// `json.loads(text)`, or the text of the error Python raises. `text` is as
/// `Path.read_text` gives it.
pub fn parse(text: &str) -> Result<Value, String> {
    if let Some(why) = json_error_text(text) {
        return Err(why);
    }
    let chars: Vec<char> = text.chars().collect();
    Ok(Builder { s: &chars }.build())
}

/// `json.loads(text, parse_constant=_refuse_constant)` (`pipe_wire`, `control_api`): as
/// [`parse`], but `NaN`, `Infinity` and `-Infinity` are refused with Python's
/// `"<constant> is not valid JSON"`, the first one in document order.
pub fn parse_refusing_constants(text: &str) -> Result<Value, String> {
    let value = parse(text)?;
    match first_constant(&value) {
        Some(constant) => Err(format!("{constant} is not valid JSON")),
        None => Ok(value),
    }
}

/// The first held constant in document order, at any depth (iterative: a value may be
/// nested 2998 levels deep, as Python reads it).
fn first_constant(value: &Value) -> Option<&'static str> {
    let mut stack = vec![value];
    while let Some(value) = stack.pop() {
        match value {
            Value::String(s) => {
                if let Some(constant) = non_finite_of(s) {
                    return Some(constant);
                }
            }
            Value::Array(items) => stack.extend(items.iter().rev()),
            Value::Object(map) => stack.extend(map.values().rev()),
            _ => {}
        }
    }
    None
}

enum Open {
    Array(Vec<Value>),
    Object(Map<String, Value>, String),
}

/// Builds the value of a text the scanner has accepted, the same iterative way (no
/// recursion limit but Python's).
struct Builder<'a> {
    s: &'a [char],
}

impl Builder<'_> {
    fn skip_ws(&self, mut i: usize) -> usize {
        while i < self.s.len() && is_ws(self.s[i]) {
            i += 1;
        }
        i
    }

    /// An object's key, its `:` and the white space after it: (key, where its value starts).
    fn key(&self, i: usize) -> (String, usize) {
        let (key, after) = self.string(i + 1);
        (key, self.skip_ws(self.skip_ws(after) + 1))
    }

    fn build(&self) -> Value {
        let mut open: Vec<Open> = Vec::new();
        let mut i = self.skip_ws(0);
        loop {
            let mut value = match self.s[i] {
                '[' => {
                    i = self.skip_ws(i + 1);
                    if self.s[i] == ']' {
                        i += 1;
                        Value::Array(Vec::new())
                    } else {
                        open.push(Open::Array(Vec::new()));
                        continue;
                    }
                }
                '{' => {
                    i = self.skip_ws(i + 1);
                    if self.s[i] == '}' {
                        i += 1;
                        Value::Object(Map::new())
                    } else {
                        let (key, at) = self.key(i);
                        i = at;
                        open.push(Open::Object(Map::new(), key));
                        continue;
                    }
                }
                _ => {
                    let (value, after) = self.scalar(i);
                    i = after;
                    value
                }
            };
            // A value is complete: give it to its container, close what it ends.
            loop {
                match open.last_mut() {
                    None => return value,
                    Some(Open::Array(items)) => {
                        items.push(value);
                        i = self.skip_ws(i);
                        if self.s[i] == ',' {
                            i = self.skip_ws(i + 1);
                            break;
                        }
                        i += 1;
                        let Some(Open::Array(items)) = open.pop() else {
                            return Value::Null;
                        };
                        value = Value::Array(items);
                    }
                    Some(Open::Object(map, key)) => {
                        // A repeated key keeps its first place and takes the last value.
                        map.insert(std::mem::take(key), value);
                        i = self.skip_ws(i);
                        if self.s[i] == ',' {
                            let (next, at) = self.key(self.skip_ws(i + 1));
                            *key = next;
                            i = at;
                            break;
                        }
                        i += 1;
                        let Some(Open::Object(map, _)) = open.pop() else {
                            return Value::Null;
                        };
                        value = Value::Object(map);
                    }
                }
            }
        }
    }

    fn starts(&self, i: usize, word: &str) -> bool {
        word.chars()
            .enumerate()
            .all(|(k, c)| self.s.get(i + k) == Some(&c))
    }

    /// A string, a name or a number: (the value, the index after it).
    fn scalar(&self, i: usize) -> (Value, usize) {
        match self.s[i] {
            '"' => {
                let (text, after) = self.string(i + 1);
                return (Value::String(text), after);
            }
            'n' if self.starts(i, "null") => return (Value::Null, i + 4),
            't' if self.starts(i, "true") => return (Value::Bool(true), i + 4),
            'f' if self.starts(i, "false") => return (Value::Bool(false), i + 5),
            _ => {}
        }
        for (constant, held) in NON_FINITE {
            if self.starts(i, constant) {
                return (Value::String(held.to_owned()), i + constant.chars().count());
            }
        }
        let end = self.number_end(i);
        let text: String = self.s[i..end].iter().collect();
        (number_value(&text), end)
    }

    /// The end of the number at `start` (the scanner has checked it).
    fn number_end(&self, start: usize) -> usize {
        let digit = |i: usize| self.s.get(i).is_some_and(char::is_ascii_digit);
        let mut i = start;
        if self.s[i] == '-' {
            i += 1;
        }
        if self.s[i] == '0' {
            i += 1;
        } else {
            while digit(i) {
                i += 1;
            }
        }
        if self.s.get(i) == Some(&'.') && digit(i + 1) {
            i += 2;
            while digit(i) {
                i += 1;
            }
        }
        if matches!(self.s.get(i), Some('e' | 'E')) {
            let mut j = i + 1;
            if matches!(self.s.get(j), Some('-' | '+')) {
                j += 1;
            }
            if digit(j) {
                while digit(j) {
                    j += 1;
                }
                i = j;
            }
        }
        i
    }

    /// A string's text and the index after its closing quote; `first` is the index after
    /// the opening one. A lone surrogate is held (see the module words).
    fn string(&self, first: usize) -> (String, usize) {
        let hex4 = |at: usize| -> u32 {
            self.s[at..at + 4]
                .iter()
                .fold(0, |v, c| v << 4 | c.to_digit(16).unwrap_or(0))
        };
        let mut out = String::new();
        let mut i = first;
        loop {
            match self.s[i] {
                '"' => return (out, i + 1),
                '\\' => {
                    let e = self.s[i + 1];
                    if e != 'u' {
                        out.push(match e {
                            'b' => '\u{8}',
                            'f' => '\u{c}',
                            'n' => '\n',
                            'r' => '\r',
                            't' => '\t',
                            other => other,
                        });
                        i += 2;
                        continue;
                    }
                    let unit = hex4(i + 2);
                    i += 6;
                    if (0xD800..0xDC00).contains(&unit)
                        && self.s.get(i) == Some(&'\\')
                        && self.s.get(i + 1) == Some(&'u')
                    {
                        let low = hex4(i + 2);
                        if (0xDC00..0xE000).contains(&low) {
                            i += 6;
                            let code = 0x10000 + ((unit - 0xD800) << 10) + (low - 0xDC00);
                            out.extend(char::from_u32(code));
                            continue;
                        }
                    }
                    match char::from_u32(unit) {
                        Some(c) => out.push(c),
                        None => {
                            out.push_str(SURROGATE_PREFIX);
                            out.push_str(&format!("{unit:04x}"));
                        }
                    }
                }
                c => {
                    out.push(c);
                    i += 1;
                }
            }
        }
    }
}

/// The value of a number literal the scanner has accepted.
fn number_value(text: &str) -> Value {
    if !text.contains(['.', 'e', 'E']) {
        if let Ok(n) = text.parse::<i64>() {
            return Value::Number(n.into());
        }
        if let Ok(n) = text.parse::<u64>() {
            return Value::Number(n.into());
        }
        return Value::String(format!("{INT_PREFIX}{text}"));
    }
    match text.parse::<f64>() {
        Ok(f) if f.is_finite() => Number::from_f64(f).map_or(Value::Null, Value::Number),
        // Python reads a number too big for a float as infinity.
        Ok(f) if f > 0.0 => Value::String(NON_FINITE[1].1.to_owned()),
        _ => Value::String(NON_FINITE[2].1.to_owned()),
    }
}

// ---- What Python writes -------------------------------------------------------------

/// A string as `json.dumps` writes it with `ensure_ascii`: `\uXXXX` (lower case, UTF-16
/// units) for anything but printable ASCII, and a held lone surrogate as its own escape.
pub fn write_string(text: &str, out: &mut String) {
    use std::fmt::Write as _;
    out.push('"');
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix(SURROGATE_PREFIX) {
            if let Some(unit) = after
                .get(..4)
                .filter(|u| u.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                out.push_str("\\u");
                out.push_str(unit);
                rest = &after[4..];
                continue;
            }
        }
        let Some(c) = rest.chars().next() else { break };
        rest = &rest[c.len_utf8()..];
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (' '..='~').contains(&c) => out.push(c),
            c => {
                let mut units = [0u16; 2];
                for unit in c.encode_utf16(&mut units) {
                    let _ = write!(out, "\\u{unit:04x}");
                }
            }
        }
    }
    out.push('"');
}

/// How `json.dumps` / `json.dump` is called: `indent`, `separators`, `ensure_ascii`,
/// `sort_keys`. Held values (NaN, big ints, lone surrogates) are written as Python writes
/// them; a NaN or Infinity is written as the constant (`allow_nan=True`).
#[derive(Clone, Copy, Debug)]
pub struct Style {
    pub indent: Option<usize>,
    pub item_sep: &'static str,
    pub key_sep: &'static str,
    pub ensure_ascii: bool,
    pub sort_keys: bool,
}

impl Style {
    /// `json.dumps(v)`.
    pub const DEFAULT: Style = Style {
        indent: None,
        item_sep: ", ",
        key_sep: ": ",
        ensure_ascii: true,
        sort_keys: false,
    };
    /// `json.dumps(v, separators=(",", ":"))`.
    pub const COMPACT: Style = Style {
        item_sep: ",",
        key_sep: ":",
        ..Style::DEFAULT
    };
    /// `json.dumps(v, indent=step)`.
    pub const fn indent(step: usize) -> Style {
        Style {
            indent: Some(step),
            item_sep: ",",
            ..Style::DEFAULT
        }
    }
    /// The same with `ensure_ascii=False`.
    pub const fn utf8(self) -> Style {
        Style {
            ensure_ascii: false,
            ..self
        }
    }
    /// The same with `sort_keys=True`.
    pub const fn sorted(self) -> Style {
        Style {
            sort_keys: true,
            ..self
        }
    }
}

/// A string as `json.dumps(ensure_ascii=False)` writes it: only `"`, `\` and control
/// characters are escaped (DEL stays); a held lone surrogate is its own escape.
pub fn write_string_utf8(text: &str, out: &mut String) {
    use std::fmt::Write as _;
    out.push('"');
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(after) = rest.strip_prefix(SURROGATE_PREFIX) {
            if let Some(unit) = after
                .get(..4)
                .filter(|u| u.bytes().all(|b| b.is_ascii_hexdigit()))
            {
                out.push_str("\\u");
                out.push_str(unit);
                rest = &after[4..];
                continue;
            }
        }
        let Some(c) = rest.chars().next() else { break };
        rest = &rest[c.len_utf8()..];
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if c < ' ' => {
                let _ = write!(out, "\\u{:04x}", c as u32);
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

/// `json.dumps(value, ...)` as `style` says. Iterative, so nesting as deep as Python reads
/// (2998 levels) is written too.
pub fn dumps(value: &Value, style: &Style) -> String {
    enum Level<'a> {
        Array(std::slice::Iter<'a, Value>),
        Object(std::vec::IntoIter<(&'a String, &'a Value)>),
    }
    let put_string = |s: &str, out: &mut String| {
        if style.ensure_ascii {
            write_string(s, out);
        } else {
            write_string_utf8(s, out);
        }
    };
    let newline = |out: &mut String, depth: usize| {
        if let Some(step) = style.indent {
            out.push('\n');
            out.push_str(&" ".repeat(step * depth));
        }
    };
    let mut out = String::new();
    let mut open: Vec<Level<'_>> = Vec::new();
    let mut next = Some(value);
    loop {
        if let Some(value) = next.take() {
            match value {
                Value::Null => out.push_str("null"),
                Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
                Value::Number(n) => {
                    if let Some(i) = n.as_i64() {
                        out.push_str(&i.to_string());
                    } else if let Some(u) = n.as_u64() {
                        out.push_str(&u.to_string());
                    } else if let Some(f) = n.as_f64() {
                        out.push_str(&crate::stores::python_float_text(f));
                    }
                }
                Value::String(s) => match held_literal(s) {
                    Some(literal) => out.push_str(literal),
                    None => put_string(s, &mut out),
                },
                Value::Array(items) if items.is_empty() => out.push_str("[]"),
                Value::Object(map) if map.is_empty() => out.push_str("{}"),
                Value::Array(items) => {
                    out.push('[');
                    open.push(Level::Array(items.iter()));
                }
                Value::Object(map) => {
                    out.push('{');
                    let mut entries: Vec<_> = map.iter().collect();
                    if style.sort_keys {
                        entries.sort_by(|a, b| a.0.cmp(b.0));
                    }
                    open.push(Level::Object(entries.into_iter()));
                }
            }
        }
        let depth = open.len();
        let Some(level) = open.last_mut() else {
            return out;
        };
        let first = out.ends_with(['[', '{']);
        let (item, close) = match level {
            Level::Array(items) => (items.next(), ']'),
            Level::Object(entries) => match entries.next() {
                Some((key, item)) => {
                    if !first {
                        out.push_str(style.item_sep);
                    }
                    newline(&mut out, depth);
                    put_string(key, &mut out);
                    out.push_str(style.key_sep);
                    (Some(item), '}')
                }
                None => (None, '}'),
            },
        };
        match item {
            Some(item) => {
                if close == ']' {
                    if !first {
                        out.push_str(style.item_sep);
                    }
                    newline(&mut out, depth);
                }
                next = Some(item);
            }
            None => {
                open.pop();
                newline(&mut out, depth - 1);
                out.push(close);
            }
        }
    }
}

#[cfg(test)]
#[path = "pyjson_writers_tests.rs"]
mod writers_tests;
