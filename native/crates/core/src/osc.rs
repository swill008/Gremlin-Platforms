// SPDX-License-Identifier: GPL-3.0-only

//! OSC 1.0 packets and address patterns, as python-osc and `gremlin.osc_pattern` do them.
//!
//! Pure: bytes in, values out. No sockets and no clock (callers pass `now`).

use std::fmt;

const BUNDLE_PREFIX: &[u8; 8] = b"#bundle\0";
const IMMEDIATELY_BYTES: [u8; 8] = [0, 0, 0, 0, 0, 0, 0, 1];
/// Seconds from 1900-01-01 to 1970-01-01.
const NTP_DELTA: f64 = 2_208_988_800.0;
const TWO_32: f64 = 4_294_967_296.0;

/// A packet that cannot be read or built.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OscError(pub String);

impl fmt::Display for OscError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for OscError {}

fn err<T>(text: &str) -> Result<T, OscError> {
    Err(OscError(text.to_owned()))
}

/// One OSC argument. Python gets `int` for `Int`, `Int64`, `Rgba`; `float` for `Float`, `Double`.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int(i32),
    Int64(i64),
    Float(f32),
    Double(f64),
    Str(String),
    Blob(Vec<u8>),
    Rgba(u32),
    /// Port, status, data 1, data 2.
    Midi([u8; 4]),
    /// NTP seconds and fraction (python-osc's `(datetime, fraction)`); read only in practice.
    Timetag {
        seconds: u32,
        fraction: u32,
    },
    True,
    False,
    Nil,
    Array(Vec<Value>),
}

/// An OSC message: the address as sent (any case) and its values.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub address: String,
    pub args: Vec<Value>,
}

/// A bundle's time: now, or seconds since 1970-01-01.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Timestamp {
    Immediately,
    At(f64),
}

/// A message with the time it is due (seconds since 1970-01-01).
#[derive(Debug, Clone, PartialEq)]
pub struct TimedMessage {
    pub time: f64,
    pub message: Message,
}

// -- reading ---------------------------------------------------------------------

fn short<T>() -> Result<T, OscError> {
    err("Datagram is too short")
}

fn get_string(d: &[u8], start: usize) -> Result<(String, usize), OscError> {
    let tail = d.get(start..).unwrap_or(&[]);
    let Some(len) = tail.iter().position(|&b| b == 0) else {
        return err("Could not parse datagram: no end of string");
    };
    let total = (len + 1).div_ceil(4) * 4;
    if start + total > d.len() {
        return short();
    }
    let text = std::str::from_utf8(&tail[..len])
        .map_err(|_| OscError("Could not parse datagram: string is not UTF-8".to_owned()))?;
    Ok((text.to_owned(), start + total))
}

fn take<const N: usize>(d: &[u8], start: usize) -> Result<[u8; N], OscError> {
    match d.get(start..start + N) {
        Some(slice) => Ok(slice.try_into().unwrap_or([0; N])),
        None => short(),
    }
}

fn get_blob(d: &[u8], start: usize) -> Result<(Vec<u8>, usize), OscError> {
    let size = i32::from_be_bytes(take::<4>(d, start)?);
    if size < 0 {
        return err("Datagram is too short.");
    }
    let size = size as usize;
    let body = start + 4;
    // python-osc compares size + 4 with the bytes left, so it counts the length field too.
    if size + 4 > d.len() - start {
        return err("Datagram is too short.");
    }
    Ok((d[body..body + size].to_vec(), body + size.div_ceil(4) * 4))
}

/// A message datagram (starts with `/`).
pub fn decode_message(d: &[u8]) -> Result<Message, OscError> {
    let (address, mut index) = get_string(d, 0)?;
    let mut message = Message {
        address,
        args: Vec::new(),
    };
    if index >= d.len() {
        return Ok(message);
    }
    let (tags, next) = get_string(d, index)?;
    index = next;
    let Some(tags) = tags.strip_prefix(',') else {
        return Err(OscError(format!(
            "OSC Type Tag String must start with a comma, got: {tags}"
        )));
    };
    let mut stack: Vec<Vec<Value>> = vec![Vec::new()];
    for tag in tags.chars() {
        let value = match tag {
            'i' => {
                let v = i32::from_be_bytes(take(d, index)?);
                index += 4;
                Value::Int(v)
            }
            'h' => {
                let v = i64::from_be_bytes(take(d, index)?);
                index += 8;
                Value::Int64(v)
            }
            'f' => {
                // A float cut short is read as if zero padded (python-osc, for Reaktor).
                let mut raw = [0u8; 4];
                let rest = d.get(index..).unwrap_or(&[]);
                let n = rest.len().min(4);
                raw[..n].copy_from_slice(&rest[..n]);
                index += 4;
                Value::Float(f32::from_be_bytes(raw))
            }
            'd' => {
                let v = f64::from_be_bytes(take(d, index)?);
                index += 8;
                Value::Double(v)
            }
            's' => {
                let (v, next) = get_string(d, index)?;
                index = next;
                Value::Str(v)
            }
            'b' => {
                let (v, next) = get_blob(d, index)?;
                index = next;
                Value::Blob(v)
            }
            'r' => {
                let v = u32::from_be_bytes(take(d, index)?);
                index += 4;
                Value::Rgba(v)
            }
            'm' => {
                let v = take::<4>(d, index)?;
                index += 4;
                Value::Midi(v)
            }
            't' => {
                let v = u64::from_be_bytes(take(d, index)?);
                index += 8;
                Value::Timetag {
                    seconds: (v >> 32) as u32,
                    fraction: v as u32,
                }
            }
            'T' => Value::True,
            'F' => Value::False,
            'N' => Value::Nil,
            '[' => {
                stack.push(Vec::new());
                continue;
            }
            ']' => {
                if stack.len() < 2 {
                    return Err(OscError(format!(
                        "Unexpected closing bracket in type tag: {tags}"
                    )));
                }
                let done = stack.pop().unwrap_or_default();
                Value::Array(done)
            }
            // python-osc logs "Unhandled parameter type" and carries on.
            _ => continue,
        };
        if let Some(top) = stack.last_mut() {
            top.push(value);
        }
    }
    if stack.len() != 1 {
        return Err(OscError(format!(
            "Missing closing bracket in type tag: {tags}"
        )));
    }
    message.args = stack.pop().unwrap_or_default();
    Ok(message)
}

fn decode_timestamp(d: &[u8], start: usize) -> Result<Timestamp, OscError> {
    if d.get(start..start + 8) == Some(&IMMEDIATELY_BYTES[..]) {
        return Ok(Timestamp::Immediately);
    }
    let raw = u64::from_be_bytes(take(d, start)?);
    Ok(Timestamp::At(raw as f64 * (1.0 / TWO_32) - NTP_DELTA))
}

enum Element {
    Message(Message),
    Bundle(Timestamp, Vec<Element>),
}

fn decode_bundle(d: &[u8]) -> Result<Element, OscError> {
    let mut index = BUNDLE_PREFIX.len();
    let timestamp = decode_timestamp(d, index)
        .map_err(|e| OscError(format!("Could not get the date from the datagram: {e}")))?;
    index += 8;
    let mut contents = Vec::new();
    while index < d.len() {
        let size = i32::from_be_bytes(
            take(d, index)
                .map_err(|e| OscError(format!("Could not parse a content datagram: {e}")))?,
        );
        index += 4;
        if size < 0 {
            return err("Could not parse a content datagram: negative size");
        }
        let end = (index + size as usize).min(d.len());
        let part = &d[index..end];
        index += size as usize;
        if part.starts_with(BUNDLE_PREFIX) {
            contents.push(decode_bundle(part)?);
        } else if part.starts_with(b"/") {
            let m = decode_message(part)
                .map_err(|e| OscError(format!("Could not parse a content datagram: {e}")))?;
            contents.push(Element::Message(m));
        }
        // Anything else is skipped (python-osc logs it).
    }
    Ok(Element::Bundle(timestamp, contents))
}

fn flatten(bundle: Element, now: f64, out: &mut Vec<TimedMessage>) {
    let Element::Bundle(timestamp, contents) = bundle else {
        return;
    };
    for item in contents {
        match item {
            Element::Message(message) => {
                let time = match timestamp {
                    Timestamp::At(t) if t >= now => t,
                    _ => now,
                };
                out.push(TimedMessage { time, message });
            }
            nested @ Element::Bundle(..) => flatten(nested, now, out),
        }
    }
}

/// A whole datagram: its messages (nested bundles flattened), earliest first. A message
/// is due `now` unless its bundle's time is still to come. Same-time messages keep order.
pub fn decode_packet(d: &[u8], now: f64) -> Result<Vec<TimedMessage>, OscError> {
    if d.starts_with(BUNDLE_PREFIX) {
        let mut out = Vec::new();
        flatten(decode_bundle(d)?, now, &mut out);
        out.sort_by(|a, b| a.time.total_cmp(&b.time));
        Ok(out)
    } else if d.starts_with(b"/") {
        Ok(vec![TimedMessage {
            time: now,
            message: decode_message(d)?,
        }])
    } else {
        err("OSC Packet should at least contain an OscMessage or an OscBundle.")
    }
}

// -- writing ---------------------------------------------------------------------

fn put_string(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(text.as_bytes());
    let pad = 4 - text.len() % 4;
    out.resize(out.len() + pad, 0);
}

fn tag_of(value: &Value, tags: &mut String) {
    match value {
        Value::Int(_) => tags.push('i'),
        Value::Int64(_) => tags.push('h'),
        Value::Float(_) => tags.push('f'),
        Value::Double(_) => tags.push('d'),
        Value::Str(_) => tags.push('s'),
        Value::Blob(_) => tags.push('b'),
        Value::Rgba(_) => tags.push('r'),
        Value::Midi(_) => tags.push('m'),
        Value::Timetag { .. } => tags.push('t'),
        Value::True => tags.push('T'),
        Value::False => tags.push('F'),
        Value::Nil => tags.push('N'),
        Value::Array(items) => {
            tags.push('[');
            items.iter().for_each(|v| tag_of(v, tags));
            tags.push(']');
        }
    }
}

fn put_value(out: &mut Vec<u8>, value: &Value) -> Result<(), OscError> {
    match value {
        Value::Int(v) => out.extend_from_slice(&v.to_be_bytes()),
        Value::Int64(v) => out.extend_from_slice(&v.to_be_bytes()),
        Value::Float(v) => out.extend_from_slice(&v.to_be_bytes()),
        Value::Double(v) => out.extend_from_slice(&v.to_be_bytes()),
        Value::Str(v) => put_string(out, v),
        Value::Blob(v) => {
            if v.is_empty() {
                return err("Could not build the message: Blob value cannot be empty");
            }
            out.extend_from_slice(&(v.len() as i32).to_be_bytes());
            out.extend_from_slice(v);
            out.resize(out.len().div_ceil(4) * 4, 0);
        }
        Value::Rgba(v) => out.extend_from_slice(&v.to_be_bytes()),
        Value::Midi(v) => out.extend_from_slice(v),
        Value::Timetag { seconds, fraction } => {
            out.extend_from_slice(
                &((u64::from(*seconds) << 32) | u64::from(*fraction)).to_be_bytes(),
            );
        }
        Value::True | Value::False | Value::Nil => {}
        Value::Array(items) => {
            for item in items {
                put_value(out, item)?;
            }
        }
    }
    Ok(())
}

/// A message's datagram (python-osc's `OscMessageBuilder`). An empty address is refused;
/// no values writes the type tag `,`.
pub fn encode_message(message: &Message) -> Result<Vec<u8>, OscError> {
    if message.address.is_empty() {
        return err("OSC addresses cannot be empty");
    }
    let mut out = Vec::new();
    put_string(&mut out, &message.address);
    if message.args.is_empty() {
        put_string(&mut out, ",");
        return Ok(out);
    }
    let mut tags = String::from(",");
    message.args.iter().for_each(|v| tag_of(v, &mut tags));
    put_string(&mut out, &tags);
    for value in &message.args {
        put_value(&mut out, value)?;
    }
    Ok(out)
}

/// A bundle's datagram from already encoded elements (messages or bundles).
pub fn encode_bundle(timestamp: Timestamp, elements: &[Vec<u8>]) -> Result<Vec<u8>, OscError> {
    let mut out = BUNDLE_PREFIX.to_vec();
    match timestamp {
        Timestamp::At(t) if t != 0.0 => {
            let ntp = (t + NTP_DELTA) * TWO_32;
            if !(0.0..18_446_744_073_709_551_616.0).contains(&ntp) {
                return err("Could not build the bundle: time out of range");
            }
            out.extend_from_slice(&(ntp as u64).to_be_bytes());
        }
        _ => out.extend_from_slice(&IMMEDIATELY_BYTES),
    }
    for element in elements {
        let size = i32::try_from(element.len())
            .map_err(|_| OscError("Could not build the bundle: element too large".to_owned()))?;
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(element);
    }
    Ok(out)
}

// -- values as input values (gremlin.osc) --------------------------------------------

/// Python's `float(value)` on one argument; `None` where Python raises.
fn float_of(value: &Value) -> Option<f64> {
    match value {
        Value::Int(v) => Some(f64::from(*v)),
        Value::Int64(v) => Some(*v as f64),
        Value::Rgba(v) => Some(f64::from(*v)),
        Value::Float(v) => Some(f64::from(*v)),
        Value::Double(v) => Some(*v),
        Value::True => Some(1.0),
        Value::False => Some(0.0),
        Value::Str(v) => parse_float(v),
        Value::Blob(v) => std::str::from_utf8(v).ok().and_then(parse_float),
        Value::Nil | Value::Midi(_) | Value::Timetag { .. } | Value::Array(_) => None,
    }
}

fn parse_float(text: &str) -> Option<f64> {
    crate::pyfloat::python_float(text)
}

/// Python's `bool(value)` of an OSC argument (an `rosc`-style value, not JSON; `json_value::truthy`
/// owns the JSON rule).
fn truthy(value: &Value) -> bool {
    match value {
        Value::Int(v) => *v != 0,
        Value::Int64(v) => *v != 0,
        Value::Rgba(v) => *v != 0,
        Value::Float(v) => *v != 0.0,
        Value::Double(v) => *v != 0.0,
        Value::True | Value::Midi(_) | Value::Timetag { .. } => true,
        Value::False | Value::Nil => false,
        Value::Str(v) => !v.is_empty(),
        Value::Blob(v) => !v.is_empty(),
        Value::Array(v) => !v.is_empty(),
    }
}

/// Python's `repr(value)` of a received value (what an array's items and a tuple show).
fn py_repr_of(value: &Value) -> String {
    match value {
        Value::Str(s) => crate::py_repr::str_repr(s),
        Value::Blob(b) => crate::py_repr::bytes_repr(b),
        other => py_str(other),
    }
}

/// Python's `str(value)` of a received value: `1`, `0.5`, `True`, `None`, `abc`.
pub fn py_str(value: &Value) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Int64(n) => n.to_string(),
        Value::Rgba(n) => n.to_string(),
        Value::Float(n) => crate::py_repr::float_repr(f64::from(*n)),
        Value::Double(n) => crate::py_repr::float_repr(*n),
        Value::Str(s) => s.clone(),
        Value::True => "True".to_owned(),
        Value::False => "False".to_owned(),
        Value::Nil => "None".to_owned(),
        Value::Blob(b) => crate::py_repr::bytes_repr(b),
        Value::Midi(m) => format!("({}, {}, {}, {})", m[0], m[1], m[2], m[3]),
        Value::Array(items) => {
            let shown: Vec<String> = items.iter().map(py_repr_of).collect();
            format!("[{}]", shown.join(", "))
        }
        other @ Value::Timetag { .. } => format!("{other:?}"),
    }
}

/// `_norm_value`: numbers compare as numbers ("1" == 1.0), everything else as text.
#[derive(Clone, Debug, PartialEq)]
pub enum Norm {
    Num(f64),
    Text(String),
}

/// `_norm_value` of a row's data text (a string: `float(value.strip())`).
pub fn norm_text(text: &str) -> Norm {
    match crate::pyfloat::python_float(text) {
        Some(n) if n.is_finite() => Norm::Num(n),
        _ => Norm::Text(text.to_owned()),
    }
}

/// `_norm_value` of a received value (a bool is text, never a number).
pub fn norm_value(value: &Value) -> Norm {
    match value {
        Value::True | Value::False => Norm::Text(py_str(value)),
        Value::Str(s) => norm_text(s),
        Value::Blob(_) | Value::Nil | Value::Midi(_) | Value::Timetag { .. } | Value::Array(_) => {
            Norm::Text(py_str(value))
        }
        other => match number(other) {
            Some(n) => Norm::Num(n),
            None => Norm::Text(py_str(other)),
        },
    }
}

/// `gremlin.osc.is_pressed`: no values is pressed; else the first is non-zero.
pub fn is_pressed(args: &[Value]) -> bool {
    match args.first() {
        None => true,
        Some(v) => float_of(v).map_or_else(|| truthy(v), |n| n != 0.0),
    }
}

/// `gremlin.osc._number`: the value as a finite number, else `None`.
pub fn number(value: &Value) -> Option<f64> {
    float_of(value).filter(|n| n.is_finite())
}

/// What a message with no row yet looks like (`gremlin.osc.guess_input_type`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuessedInput {
    Button,
    Axis,
}

pub fn guess_input_type(args: &[Value]) -> GuessedInput {
    let Some(value) = args.first().and_then(float_of) else {
        return GuessedInput::Button;
    };
    if value == 0.0 || value == 1.0 || value.abs() > 1.0 {
        GuessedInput::Button
    } else {
        GuessedInput::Axis
    }
}

// -- address patterns (gremlin.osc_pattern) ------------------------------------------

const BLANK: &str = "Enter an address.";
const NO_SLASH: &str = "An OSC address must start with /.";
const NO_PATTERN: &str =
    "An OSC address you send to can't contain pattern characters (* ? [ ] { }).";

/// True when the address uses any pattern character.
pub fn is_pattern(text: &str) -> bool {
    text.chars().any(|c| "?*[]{}".contains(c))
}

/// Why `text` can't be an OSC address (empty when it can). Python's `check`.
pub fn check(text: &str, allow_pattern: bool) -> String {
    if text.trim().is_empty() {
        return BLANK.to_owned();
    }
    if !text.starts_with('/') {
        return NO_SLASH.to_owned();
    }
    if text.contains(' ') {
        return "An OSC address can't contain a space.".to_owned();
    }
    if text.contains('#') {
        return "An OSC address can't contain #.".to_owned();
    }
    if is_pattern(text) {
        if !allow_pattern {
            return NO_PATTERN.to_owned();
        }
        return Pattern::compile(text).err().unwrap_or_default();
    }
    String::new()
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Token {
    Lit(char),
    /// `*`: any run without `/`.
    Star,
    /// `?`: one character other than `/`.
    One,
    /// `[..]`: members and ranges; `negated` never matches `/` either.
    Set {
        negated: bool,
        items: Vec<(char, char)>,
    },
    /// `{a,b}`: one of the words.
    Words(Vec<Vec<char>>),
}

/// A compiled address pattern; matching ignores case (both sides are lowercased).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pattern {
    tokens: Vec<Token>,
}

impl Pattern {
    /// The pattern, or the reason it is bad (the same text Python gives).
    pub fn compile(text: &str) -> Result<Self, String> {
        let chars: Vec<char> = crate::pytext::lower(text).chars().collect();
        let mut tokens = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let ch = chars[i];
            match ch {
                '*' => tokens.push(Token::Star),
                '?' => tokens.push(Token::One),
                '[' => {
                    let Some(close) = find(&chars, ']', i + 1) else {
                        return Err(format!("\"[\" at position {} is never closed.", i + 1));
                    };
                    tokens.push(bracket(&chars[i + 1..close])?);
                    i = close;
                }
                '{' => {
                    let Some(close) = find(&chars, '}', i + 1) else {
                        return Err(format!("\"{{\" at position {} is never closed.", i + 1));
                    };
                    let body = &chars[i + 1..close];
                    if body.contains(&'{') {
                        return Err("A {..} can't hold another {.".to_owned());
                    }
                    if body.contains(&'/') {
                        return Err("A {..} can't hold a \"/\".".to_owned());
                    }
                    if body.is_empty() {
                        return Err("A {..} can't be empty.".to_owned());
                    }
                    tokens.push(Token::Words(
                        body.split(|&c| c == ',').map(<[char]>::to_vec).collect(),
                    ));
                    i = close;
                }
                ']' => {
                    return Err(format!(
                        "\"]\" at position {} has no \"[\" before it.",
                        i + 1
                    ))
                }
                '}' => {
                    return Err(format!(
                        "\"}}\" at position {} has no \"{{\" before it.",
                        i + 1
                    ))
                }
                other => tokens.push(Token::Lit(other)),
            }
            i += 1;
        }
        Ok(Self { tokens })
    }

    /// True when the whole address (any case) matches.
    pub fn matches(&self, address: &str) -> bool {
        let chars: Vec<char> = crate::pytext::lower(address).chars().collect();
        match_from(&self.tokens, &chars)
    }
}

/// Python's `osc_pattern.matches`: compile, then match.
pub fn matches(pattern: &str, address: &str) -> Result<bool, String> {
    Pattern::compile(pattern).map(|p| p.matches(address))
}

fn find(chars: &[char], wanted: char, from: usize) -> Option<usize> {
    chars
        .iter()
        .enumerate()
        .skip(from)
        .find(|(_, &c)| c == wanted)
        .map(|(i, _)| i)
}

fn bracket(body: &[char]) -> Result<Token, String> {
    let (negated, body) = match body.split_first() {
        Some(('!', rest)) => (true, rest),
        _ => (false, body),
    };
    if body.is_empty() {
        return Err("A [..] can't be empty.".to_owned());
    }
    if body.contains(&'/') {
        return Err("A [..] can't hold a \"/\".".to_owned());
    }
    let mut items = Vec::new();
    let mut j = 0;
    while j < body.len() {
        // "-" first or last is a plain "-" (OSC 1.0).
        if j + 2 < body.len() && body[j + 1] == '-' {
            let (low, high) = (body[j], body[j + 2]);
            if low > high {
                return Err(format!("The range \"{low}-{high}\" runs backwards."));
            }
            items.push((low, high));
            j += 3;
        } else {
            items.push((body[j], body[j]));
            j += 1;
        }
    }
    Ok(Token::Set { negated, items })
}

fn match_from(tokens: &[Token], text: &[char]) -> bool {
    let Some((first, rest)) = tokens.split_first() else {
        return text.is_empty();
    };
    match first {
        Token::Lit(c) => text.first() == Some(c) && match_from(rest, &text[1..]),
        Token::One => text.first().is_some_and(|&c| c != '/') && match_from(rest, &text[1..]),
        Token::Star => {
            let run = text.iter().take_while(|&&c| c != '/').count();
            (0..=run).rev().any(|n| match_from(rest, &text[n..]))
        }
        Token::Set { negated, items } => text.first().is_some_and(|&c| {
            let inside = items.iter().any(|&(low, high)| low <= c && c <= high);
            let ok = if *negated {
                c != '/' && !inside
            } else {
                inside
            };
            ok && match_from(rest, &text[1..])
        }),
        Token::Words(words) => words
            .iter()
            .any(|w| text.starts_with(w) && match_from(rest, &text[w.len()..])),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::Value as Json;

    fn vectors() -> Json {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../../test/golden_files/osc_vectors.json"
        );
        let text = std::fs::read_to_string(path).expect("osc_vectors.json");
        serde_json::from_str(&text).expect("valid json")
    }

    fn list<'a>(v: &'a Json, key: &str) -> &'a [Json] {
        v[key].as_array().unwrap_or_else(|| panic!("{key} missing"))
    }

    fn spec(j: &Json) -> Value {
        let tag = j["t"].as_str().expect("tag");
        let v = &j["v"];
        match tag {
            "i" => Value::Int(v.as_i64().expect("i") as i32),
            "h" => Value::Int64(v.as_i64().expect("h")),
            "f" => Value::Float(v.as_f64().expect("f") as f32),
            "d" => Value::Double(v.as_f64().expect("d")),
            "s" => Value::Str(v.as_str().expect("s").to_owned()),
            "b" => Value::Blob(hex::decode(v.as_str().expect("b")).expect("hex")),
            "r" => Value::Rgba(v.as_u64().expect("r") as u32),
            "m" => {
                let a = v.as_array().expect("m");
                Value::Midi([0, 1, 2, 3].map(|k| a[k].as_u64().expect("byte") as u8))
            }
            "t" => Value::Timetag {
                seconds: v[0].as_u64().expect("sec") as u32,
                fraction: v[1].as_u64().expect("frac") as u32,
            },
            "T" => Value::True,
            "F" => Value::False,
            "N" => Value::Nil,
            "[" => Value::Array(v.as_array().expect("array").iter().map(spec).collect()),
            other => panic!("tag {other}"),
        }
    }

    fn specs(j: &Json) -> Vec<Value> {
        j.as_array().expect("args").iter().map(spec).collect()
    }

    fn bytes(j: &Json) -> Vec<u8> {
        hex::decode(j.as_str().expect("hex")).expect("hex")
    }

    fn name(j: &Json) -> &str {
        j["name"].as_str().unwrap_or("?")
    }

    #[test]
    fn messages_encode_and_decode_byte_for_byte() {
        let v = vectors();
        for case in list(&v, "messages") {
            let message = Message {
                address: case["address"].as_str().expect("address").to_owned(),
                args: specs(&case["args"]),
            };
            let want = bytes(&case["hex"]);
            assert_eq!(
                encode_message(&message).expect("encode"),
                want,
                "{}",
                name(case)
            );
            assert_eq!(
                decode_message(&want).expect("decode"),
                message,
                "{}",
                name(case)
            );
        }
    }

    #[test]
    fn messages_written_by_hand_decode() {
        let v = vectors();
        for case in list(&v, "decode_only") {
            let got = decode_message(&bytes(&case["hex"]))
                .unwrap_or_else(|e| panic!("{}: {e}", name(case)));
            assert_eq!(
                got.address,
                case["address"].as_str().expect("address"),
                "{}",
                name(case)
            );
            assert_eq!(got.args, specs(&case["args"]), "{}", name(case));
        }
    }

    #[test]
    fn bad_messages_are_refused() {
        let v = vectors();
        for case in list(&v, "decode_errors") {
            assert!(
                decode_message(&bytes(&case["hex"])).is_err(),
                "{}",
                name(case)
            );
        }
    }

    #[test]
    fn packets_flatten_in_time_order() {
        let v = vectors();
        let now = v["now"].as_f64().expect("now");
        for case in list(&v, "packets") {
            let got = decode_packet(&bytes(&case["hex"]), now)
                .unwrap_or_else(|e| panic!("{}: {e}", name(case)));
            let want = case["messages"].as_array().expect("messages");
            assert_eq!(got.len(), want.len(), "{}", name(case));
            for (g, w) in got.iter().zip(want) {
                assert_eq!(g.time, w["time"].as_f64().expect("time"), "{}", name(case));
                assert_eq!(g.message.address, w["address"].as_str().expect("address"));
                assert_eq!(g.message.args, specs(&w["args"]), "{}", name(case));
            }
        }
    }

    #[test]
    fn bad_packets_are_refused() {
        let v = vectors();
        let now = v["now"].as_f64().expect("now");
        for case in list(&v, "packet_errors") {
            assert!(
                decode_packet(&bytes(&case["hex"]), now).is_err(),
                "{}",
                name(case)
            );
        }
    }

    #[test]
    fn bundles_encode_byte_for_byte() {
        let v = vectors();
        for case in list(&v, "bundle_encode") {
            let stamp = case["timestamp"]
                .as_f64()
                .map_or(Timestamp::Immediately, Timestamp::At);
            let elements: Vec<Vec<u8>> = list(case, "elements").iter().map(bytes).collect();
            assert_eq!(
                encode_bundle(stamp, &elements).expect("encode"),
                bytes(&case["hex"]),
                "{}",
                name(case)
            );
        }
    }

    #[test]
    fn encode_refuses_what_python_refuses() {
        let empty_blob = Message {
            address: "/a".into(),
            args: vec![Value::Blob(vec![])],
        };
        assert!(encode_message(&empty_blob).is_err());
        let no_address = Message {
            address: String::new(),
            args: vec![],
        };
        assert!(encode_message(&no_address).is_err());
        assert!(encode_bundle(Timestamp::At(-1e12), &[]).is_err());
    }

    #[test]
    fn patterns_match_like_python() {
        let v = vectors();
        for case in list(&v, "patterns") {
            let pattern = case["pattern"].as_str().expect("pattern");
            let address = case["address"].as_str().expect("address");
            let got = matches(pattern, address);
            match case["error"].as_str() {
                Some(reason) => assert_eq!(got, Err(reason.to_owned()), "{pattern}"),
                None => assert_eq!(
                    got,
                    Ok(case["matches"].as_bool().expect("matches")),
                    "{pattern} vs {address}"
                ),
            }
        }
    }

    #[test]
    fn address_checks_match_python() {
        let v = vectors();
        for case in list(&v, "checks") {
            let text = case["text"].as_str().expect("text");
            let allow = case["allow_pattern"].as_bool().expect("allow");
            assert_eq!(
                check(text, allow),
                case["result"].as_str().expect("result"),
                "{text:?} {allow}"
            );
        }
        for case in list(&v, "is_pattern") {
            let text = case["text"].as_str().expect("text");
            assert_eq!(
                is_pattern(text),
                case["result"].as_bool().expect("result"),
                "{text:?}"
            );
        }
    }

    #[test]
    fn values_become_input_values_like_python() {
        let v = vectors();
        for case in list(&v, "values") {
            let args = specs(&case["args"]);
            let shown = format!("{:?}", case["args"]);
            assert_eq!(
                is_pressed(&args),
                case["is_pressed"].as_bool().expect("pressed"),
                "{shown}"
            );
            let guess = if case["guess"] == "axis" {
                GuessedInput::Axis
            } else {
                GuessedInput::Button
            };
            assert_eq!(guess_input_type(&args), guess, "{shown}");
            let got = args.first().and_then(number);
            assert_eq!(got, case["number_first"].as_f64(), "{shown}");
        }
    }
}

#[cfg(test)]
mod py_text_tests {
    use super::*;

    #[test]
    fn float_text_is_read_as_python() {
        assert_eq!(parse_float("1_0.5"), Some(10.5));
        assert_eq!(parse_float("\u{ff11}\u{ff12}"), Some(12.0));
    }
}
