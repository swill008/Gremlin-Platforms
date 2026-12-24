// SPDX-License-Identifier: GPL-3.0-only

//! The file texts the clean-up and Clear History write: lone surrogates the old program can't
//! encode, `prune_area`, `clear_area`, and the kept-file names.

use super::*;

/// A History line the old program can't write: `json.dumps(ensure_ascii=False)` keeps a lone
/// surrogate, and encoding the line as UTF-8 raises `UnicodeEncodeError` at it.
#[derive(Debug, Clone, PartialEq)]
pub struct Unwritable {
    /// The line (the held surrogates shown as their escapes).
    pub line: String,
    /// Code point index of the first lone surrogate in the old program's line, and the end of
    /// the run of surrogates that follow it (exclusive), as the old program's error names them.
    pub start: usize,
    pub end: usize,
    /// The surrogates of the run (`0xD800`...).
    pub units: Vec<u32>,
}

impl Unwritable {
    /// The words the user sees for this refusal.
    pub fn plain(&self) -> String {
        UNWRITABLE_PLAIN.to_owned()
    }

    /// `str(UnicodeEncodeError)` as the old program words it: for the log only, never shown to the
    /// user or a caller (questions 13 a / 22 a); the shown words are [`Unwritable::plain`].
    pub fn text(&self) -> String {
        if self.end - self.start == 1 {
            format!(
                "'utf-8' codec can't encode character '\\u{:04x}' in position {}: surrogates not allowed",
                self.units.first().copied().unwrap_or(0),
                self.start
            )
        } else {
            format!(
                "'utf-8' codec can't encode characters in position {}-{}: surrogates not allowed",
                self.start,
                self.end - 1
            )
        }
    }
}

/// What Clear History shows when an entry can't be saved (the detail is in the log).
pub const UNWRITABLE_PLAIN: &str =
    "History couldn't be cleared: one entry holds a character that can't be saved.";

/// A character no History text holds: where a held lone surrogate stands while its
/// position in the line is found.
const SENTINEL: char = '\u{10FFFF}';

/// The held lone surrogates of a string, each replaced by [`SENTINEL`]; their units in
/// order.
fn mark_surrogates(text: &str, units: &mut Vec<u32>) -> Option<String> {
    let prefix = crate::pyjson::SURROGATE_PREFIX;
    if !text.contains(prefix) {
        return None;
    }
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find(prefix) {
        out.push_str(&rest[..at]);
        let after = &rest[at + prefix.len()..];
        match after.get(..4).and_then(|h| u32::from_str_radix(h, 16).ok()) {
            Some(unit) => {
                units.push(unit);
                out.push(SENTINEL);
                rest = &after[4..];
            }
            None => {
                out.push_str(prefix);
                rest = after;
            }
        }
    }
    out.push_str(rest);
    Some(out)
}

/// The value with every held lone surrogate (keys and strings, in document order) as
/// [`SENTINEL`].
fn marked(value: &Value, units: &mut Vec<u32>) -> Value {
    match value {
        Value::String(s) => Value::String(mark_surrogates(s, units).unwrap_or_else(|| s.clone())),
        Value::Array(a) => Value::Array(a.iter().map(|v| marked(v, units)).collect()),
        Value::Object(m) => Value::Object(
            m.iter()
                .map(|(k, v)| {
                    let key = mark_surrogates(k, units).unwrap_or_else(|| k.clone());
                    (key, marked(v, units))
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

/// `json.dumps(entry, ensure_ascii=False) + "\n"`, or where the old program's `.encode("utf-8")`
/// of it fails.
pub fn writable_line(entry: &Entry) -> Result<String, Unwritable> {
    let line = history_line(entry);
    if !line.contains('\\') {
        return Ok(line);
    }
    let mut units = Vec::new();
    let shown = history_line(match &marked(&Value::Object(entry.clone()), &mut units) {
        Value::Object(m) => m,
        _ => return Ok(line),
    });
    if units.is_empty() {
        return Ok(line);
    }
    let chars: Vec<char> = shown.chars().collect();
    let Some(start) = chars.iter().position(|c| *c == SENTINEL) else {
        return Ok(line);
    };
    let run = chars[start..]
        .iter()
        .take_while(|c| **c == SENTINEL)
        .count();
    Err(Unwritable {
        line,
        start,
        end: start + run,
        units: units.into_iter().take(run).collect(),
    })
}

/// Why the clean-up stopped: a file it could not write, or an entry
/// that could not be encoded.
#[derive(Debug)]
pub enum PruneError {
    Os(io::Error),
    Unwritable(Unwritable),
}

impl PruneError {
    /// `str(exception)` as the old program words it.
    pub fn text(&self) -> String {
        match self {
            PruneError::Os(e) => e.to_string(),
            PruneError::Unwritable(e) => e.text(),
        }
    }
}

/// What the clean-up does to one area file.
#[derive(Debug, Clone, PartialEq)]
pub enum PruneStep {
    /// The file stays as it is; the kept files its entries need.
    Same(HashSet<String>),
    /// The file is rewritten with these bytes; the kept files its entries need.
    Write(Vec<u8>, HashSet<String>),
    /// The old program's clean-up raised here: nothing more is written, no kept file removed.
    Fail(Unwritable),
}

/// The size an area file may have (`megabytes * 1024 * 1024`): the old program's int, or a
/// float when the limit came as one (a float Options value or a test's).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Limit {
    Int(i128),
    Float(f64),
}

impl Limit {
    /// `total <= limit` as the old program compares an int with an int or a float.
    fn holds(self, total: i128) -> bool {
        match self {
            Limit::Int(limit) => total <= limit,
            Limit::Float(limit) => (total as f64) <= limit,
        }
    }
}

/// One area file's clean-up (`history.prune`'s loop body): entries older than
/// `oldest` (`clock.now() - days * 86400`) go ("History cleared" ones stay), only the
/// newest [`SNAPSHOTS`] whole profiles of each profile stay whole, then the oldest go
/// until the file fits `limit`. `data` is the file's bytes as read.
///
/// A line with bytes that aren't UTF-8 (read with each one replaced) is written again from its
/// own bytes, never with U+FFFD, and never trimmed (the lead's H2 words): it stays whole.
pub fn prune_area(data: &(impl AsRef<[u8]> + ?Sized), oldest: f64, limit: Limit) -> PruneStep {
    let data = data.as_ref();
    // Each line read: its entry and, when a byte had to be replaced, its own bytes.
    let mut kept: Vec<Entry> = Vec::new();
    let mut raw: Vec<Option<&[u8]>> = Vec::new();
    for line in data.split(|b| *b == b'\n') {
        let text = String::from_utf8_lossy(line);
        let replaced = matches!(text, std::borrow::Cow::Owned(_));
        for entry in history_parse(&text) {
            if at_of(&entry) >= oldest || is_cleared(&entry) {
                kept.push(entry);
                raw.push(replaced.then_some(line));
            }
        }
    }
    let read = kept.clone();
    trim_snapshots(&mut kept);
    for (i, own) in raw.iter().enumerate() {
        if own.is_some() {
            kept[i].clone_from(&read[i]);
        }
    }
    let mut lines: Vec<Vec<u8>> = Vec::with_capacity(kept.len());
    for (entry, own) in kept.iter().zip(&raw) {
        match own {
            Some(bytes) => {
                let mut line = bytes.to_vec();
                line.push(b'\n');
                lines.push(line);
            }
            None => match writable_line(entry) {
                Ok(line) => lines.push(line.into_bytes()),
                Err(e) => return PruneStep::Fail(e),
            },
        }
    }
    let mut total: i128 = lines.iter().map(|l| l.len() as i128).sum();
    let mut dropped: HashSet<usize> = HashSet::new();
    for (i, item) in kept.iter().enumerate() {
        if limit.holds(total) {
            break;
        }
        if is_cleared(item) {
            continue;
        }
        total -= lines[i].len() as i128;
        dropped.insert(i);
    }
    let new_text: Vec<u8> = lines
        .iter()
        .enumerate()
        .filter(|(i, _)| !dropped.contains(i))
        .flat_map(|(_, l)| l.iter().copied())
        .collect();
    let mut needed = HashSet::new();
    for (i, item) in kept.iter().enumerate() {
        if !dropped.contains(&i) {
            file_refs(&Value::Object(item.clone()), &mut needed);
        }
    }
    if new_text == data {
        PruneStep::Same(needed)
    } else {
        PruneStep::Write(new_text, needed)
    }
}

/// What Clear History leaves of one area file (`clear_all`): its "History cleared"
/// entries, or `None` when it has none (the file is deleted).
pub fn clear_area(text: &str) -> Result<Option<String>, Unwritable> {
    let mut out = String::new();
    let mut any = false;
    for entry in history_parse(text).iter().filter(|e| is_cleared(e)) {
        out.push_str(&writable_line(entry)?);
        any = true;
    }
    Ok(any.then_some(out))
}

/// `_whole`: a kept copy named by its content (40 lower-case hex before the first dot) is
/// the content its name says; any other name has nothing to check.
pub fn kept_copy_whole(name: &str, data: &[u8]) -> bool {
    whole(name, data)
}

/// `_KEPT_NAME`: one of History's own kept copies (Clear History deletes only these).
pub fn is_kept_copy_name(name: &str) -> bool {
    is_kept_name(name)
}
