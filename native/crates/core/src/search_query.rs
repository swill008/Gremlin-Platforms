// SPDX-License-Identifier: GPL-3.0-only

//! Search text: parsing, matching, scoring and the "Did you mean" hint (Python
//! `gremlin/search_query.py`, 01 S159-S160, S164, S169-S170). Pure logic, no Qt: the one
//! owner the Search and Health screens use.
//!
//! Rows are anything with [`QueryRow`]'s accessors (`gremlin/search_index.py`
//! `SearchRow` in Python). Positions in spans are characters (Python code points), not
//! bytes. Scores are computed in the same order as Python so they are the same `f64`.
//! What the program supplies, the shown name of a control and of a device, comes through
//! [`Labels`]; the Python code falls back to a plain text when it has none, so does this.
//!
//! Two plug-in points as in Python: [`PREFIXES`] (one entry per prefix name) and
//! [`display`] (one entry per Reference target kind).
//!
//! Regular expressions run on `fancy_regex`, but the pattern is read the way Python's `re`
//! reads it and written out again (`pyre.rs`): the same errors and positions
//! ("Not a valid pattern: ..."), `\w` `\b` `\d` `\s` as Python defines them,
//! `IGNORECASE` as `sre` does it, look-behind width and conditional-group checks, `\N{name}`
//! from a compressed table of Python's names, and back-reference numbers kept right in the
//! retry pattern (`Pattern`). Known differences: a case-insensitive back-reference to a
//! letter with a non-ASCII case partner compares by `fancy_regex`'s rules (`(?i)(k)\1` on
//! "k" and the Kelvin sign U+212A matches in Python, not here); and `\N{name}` knows the
//! names `unicodedata` lists and the control-code and format-character aliases (`LINE FEED`,
//! `NBSP`, `ZWJ`), not every other Unicode name alias.

mod pychars;
mod pyre;
mod suggest;
#[cfg(test)]
mod tests;

use fancy_regex::{Regex, RegexBuilder};
use serde_json::Value;

pub use suggest::{did_you_mean, distance, suggestions};

use crate::py_repr::{str_repr, value_repr};
use crate::pytext;
use crate::search_tags;

/// The row fields free terms look at, with their weight in the score (Python `FIELDS`).
pub const FIELDS: [(&str, f64); 9] = [
    ("input_label", 1.0),
    ("custom_name", 1.0),
    ("action_name", 0.9),
    ("text", 0.7),
    ("notes", 0.7),
    ("targets", 0.8),
    ("mode", 0.6),
    ("device_name", 0.6),
    ("source_name", 0.5),
];

/// Scores of one term against one text (before the field weight).
pub const EXACT: f64 = 1000.0;
pub const WORD_START: f64 = 800.0;
pub const CONTIGUOUS: f64 = 600.0;
pub const SCATTERED: f64 = 200.0;

/// A matched stretch: character positions `start..end`.
pub type Span = (usize, usize);
/// Spans per text key, in the order the keys were first matched.
pub type SpanMap = Vec<(String, Vec<Span>)>;
/// A prefix's texts: (span key, text), the key naming where spans go.
pub type Texts = Vec<(String, String)>;
/// A target tuple of a Reference (`("vjoy", device, type, number)` ...).
pub type TargetKey = Vec<Value>;

// ---------------------------------------------------------------- labels

/// What the program knows that this module does not: how a control and a device are
/// named. `None` is "no label" (Python's exception path).
pub trait Labels {
    /// `references.input_label(InputType(input_type), input_id)`.
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String>;
    /// The shown name of a device from its guid or guid key, by the one naming rule
    /// (`references::device_name`, 02 S151); a part that is no device id reads as its own
    /// text, as the rule answers it.
    fn device_name(&self, guid: &Value) -> String;
}

/// No labels: controls read "<type> <id>" and devices as their guid.
pub struct NoLabels;

impl Labels for NoLabels {
    fn input_label(&self, _: i64, _: &Value) -> Option<String> {
        None
    }
    fn device_name(&self, guid: &Value) -> String {
        value_str(guid)
    }
}

/// `str(part)` of a target part. A nested list is a tuple, as the program's target keys
/// are tuples (a key's `(scan, extended)`).
pub fn value_str(part: &Value) -> String {
    match part {
        Value::String(s) => s.clone(),
        other => tuple_repr(other),
    }
}

fn tuple_repr(part: &Value) -> String {
    match part {
        Value::Array(items) => match items.as_slice() {
            [one] => format!("({},)", tuple_repr(one)),
            _ => format!(
                "({})",
                items.iter().map(tuple_repr).collect::<Vec<_>>().join(", ")
            ),
        },
        Value::String(s) => str_repr(s),
        other => value_repr(other),
    }
}

/// Python `int(x)` of a target part, `None` where Python raises.
fn py_int(part: &Value) -> Option<i64> {
    match part {
        Value::Bool(b) => Some(i64::from(*b)),
        Value::Number(n) => n.as_i64(),
        Value::String(s) => {
            let t = pychars::strip(s);
            let digits = t.strip_prefix(['+', '-']).unwrap_or(t);
            let plain = !digits.is_empty()
                && !digits.starts_with('_')
                && !digits.ends_with('_')
                && !digits.contains("__")
                && digits.chars().all(|c| c.is_ascii_digit() || c == '_');
            if plain {
                t.replace('_', "").parse().ok()
            } else {
                None
            }
        }
        _ => None,
    }
}

fn input_label(labels: &dyn Labels, input_type: &Value, input_id: &Value) -> String {
    py_int(input_type)
        .and_then(|kind| labels.input_label(kind, input_id))
        .unwrap_or_else(|| format!("{} {}", value_str(input_type), value_str(input_id)))
}

/// `os.path.splitext(os.path.basename(path))[0] or path` with Windows path rules.
fn profile_name(path: &str) -> String {
    let rest = match path.char_indices().nth(2) {
        Some((at, _)) if path.chars().nth(1) == Some(':') => &path[at..],
        _ if path.chars().count() == 2 && path.chars().nth(1) == Some(':') => "",
        _ => path,
    };
    let base = rest.rsplit(['/', '\\']).next().unwrap_or(rest);
    let chars: Vec<char> = base.chars().collect();
    let stem = match chars.iter().rposition(|&c| c == '.') {
        Some(dot) if chars[..dot].iter().any(|&c| c != '.') => chars[..dot].iter().collect(),
        _ => base.to_owned(),
    };
    if stem.is_empty() {
        path.to_owned()
    } else {
        stem
    }
}

/// How one target kind's tuple reads; `None` when it is malformed (Python raises).
fn show(kind: &str, key: &[Value], labels: &dyn Labels) -> Option<String> {
    let part = |i: usize| key.get(i);
    match kind {
        "vjoy" => {
            let [_, device, input_type, number] = key else {
                return None;
            };
            Some(format!(
                "vJoy {} {}",
                value_str(device),
                input_label(labels, input_type, number)
            ))
        }
        "xbox" => {
            let [_, pad, control] = key else { return None };
            let pad = py_int(pad)?;
            let name = if pad == 1 {
                "Xbox 360 Controller".to_owned()
            } else {
                format!("Xbox 360 {pad}")
            };
            Some(format!("{name} {}", value_str(control)))
        }
        "input" => {
            let [_, guid, input_type, input_id] = key else {
                return None;
            };
            Some(format!(
                "{} {}",
                labels.device_name(guid),
                input_label(labels, input_type, input_id)
            ))
        }
        "mode" => Some(format!("Mode {}", value_str(part(1)?))),
        "action" => Some(value_str(part(1)?)),
        "osc-out" => {
            let [_, target, address] = key else {
                return None;
            };
            let text = format!("OSC {} {}", value_str(target), value_str(address));
            Some(pychars::strip(&text.replace("  ", " ")).to_owned())
        }
        "mouse" => Some(format!("Mouse {}", value_str(part(1)?))),
        "profile" => Some(profile_name(&value_str(part(1)?))),
        _ => None,
    }
}

/// A target tuple as the results show it; never fails (Python `display`).
pub fn display(key: &[Value], labels: &dyn Labels) -> String {
    let Some(kind) = key.first() else {
        return "()".to_owned();
    };
    if let Value::String(kind) = kind {
        if let Some(text) = show(kind, key, labels) {
            return text;
        }
    }
    key.iter().map(value_str).collect::<Vec<_>>().join(" ")
}

// --------------------------------------------------------------- rows

/// What the query reads of a row (Python's duck-typed `SearchRow` attributes).
pub trait QueryRow {
    /// One of `input_label`, `custom_name`, `action_name`, `action_tag`, `text`, `mode`,
    /// `device_name`, `source_name`.
    fn field(&self, name: &str) -> &str;
    fn notes(&self) -> &[String];
    fn targets(&self) -> &[String];
    fn target_keys(&self) -> &[TargetKey];
    fn kinds(&self) -> &[String];
}

/// A plain row: every attribute of Python's `SearchRow` that the query reads.
#[derive(Clone, Debug, Default)]
pub struct Row {
    pub input_label: String,
    pub custom_name: String,
    pub action_name: String,
    pub action_tag: String,
    pub text: String,
    pub notes: Vec<String>,
    pub targets: Vec<String>,
    pub target_keys: Vec<TargetKey>,
    pub mode: String,
    pub device_name: String,
    pub source_name: String,
    pub kinds: Vec<String>,
}

impl QueryRow for Row {
    fn field(&self, name: &str) -> &str {
        match name {
            "input_label" => &self.input_label,
            "custom_name" => &self.custom_name,
            "action_name" => &self.action_name,
            "action_tag" => &self.action_tag,
            "text" => &self.text,
            "mode" => &self.mode,
            "device_name" => &self.device_name,
            "source_name" => &self.source_name,
            _ => "",
        }
    }
    fn notes(&self) -> &[String] {
        &self.notes
    }
    fn targets(&self) -> &[String] {
        &self.targets
    }
    fn target_keys(&self) -> &[TargetKey] {
        &self.target_keys
    }
    fn kinds(&self) -> &[String] {
        &self.kinds
    }
}

// --------------------------------------------------------------- prefixes

/// What a prefix looks at in a row.
#[derive(Clone, Copy)]
pub enum Look {
    /// The targets of one kind.
    Targets(&'static str),
    /// A field and the targets of one kind.
    Both(&'static str, &'static str),
    /// Keyboard rows' own key and every input the row sends or reads.
    Key,
    Osc,
    Action,
}

/// PLUG-IN POINT: prefix name, what it looks at, the line the ? popup shows (Python
/// `PREFIXES`, in its order).
pub const PREFIXES: [(&str, Look, &str); 9] = [
    (
        "key",
        Look::Key,
        "a keyboard key or a control, pressed or sent, e.g. key:F5",
    ),
    (
        "vjoy",
        Look::Targets("vjoy"),
        "a vJoy output, e.g. vjoy:\"vJoy 1 Button 3\"",
    ),
    (
        "xbox",
        Look::Targets("xbox"),
        "an Xbox 360 output, e.g. xbox:A",
    ),
    (
        "osc",
        Look::Osc,
        "an OSC input or output address, e.g. osc:/fader1",
    ),
    (
        "mouse",
        Look::Targets("mouse"),
        "a mouse output, e.g. mouse:Left",
    ),
    (
        "mode",
        Look::Both("mode", "mode"),
        "the mode a binding is in or changes to, e.g. mode:Combat",
    ),
    (
        "profile",
        Look::Both("source_name", "profile"),
        "the profile or setup name, or a profile loaded, e.g. profile:DCS",
    ),
    (
        "device",
        Look::Both("device_name", "input"),
        "the device, e.g. device:\"T.16000M\"",
    ),
    (
        "action",
        Look::Action,
        "the action, e.g. action:\"Map to vJoy\"",
    ),
];

fn is_prefix(name: &str) -> bool {
    PREFIXES.iter().any(|(n, _, _)| *n == name)
}

fn own(row: &dyn QueryRow, name: &str) -> Texts {
    vec![(name.to_owned(), row.field(name).to_owned())]
}

fn targets_of(row: &dyn QueryRow, kind: &str, labels: &dyn Labels) -> Texts {
    let shown = row.targets();
    let mut out = Texts::new();
    for (i, key) in row.target_keys().iter().enumerate() {
        if key.first().and_then(Value::as_str) == Some(kind) {
            let text = shown
                .get(i)
                .cloned()
                .unwrap_or_else(|| display(key, labels));
            out.push((format!("targets:{i}"), text));
        }
    }
    out
}

fn has_kind(row: &dyn QueryRow, kind: &str) -> bool {
    row.kinds().iter().any(|k| k == kind)
}

/// The texts of a row the prefix looks at (Python `prefix_texts`); none for an unknown
/// prefix name.
pub fn prefix_texts(name: &str, row: &dyn QueryRow, labels: &dyn Labels) -> Texts {
    let Some((_, look, _)) = PREFIXES.iter().find(|(n, _, _)| *n == name) else {
        return Texts::new();
    };
    match *look {
        Look::Targets(kind) => targets_of(row, kind, labels),
        Look::Both(field, kind) => {
            let mut out = own(row, field);
            out.extend(targets_of(row, kind, labels));
            out
        }
        Look::Key => {
            let mut out = targets_of(row, "input", labels);
            if has_kind(row, "key") {
                out.extend(own(row, "input_label"));
                out.extend(own(row, "custom_name"));
            }
            out
        }
        Look::Osc => {
            let mut out = targets_of(row, "osc-out", labels);
            if has_kind(row, "osc") {
                out.extend(own(row, "input_label"));
                out.extend(own(row, "custom_name"));
            }
            out
        }
        Look::Action => {
            let mut out = own(row, "action_name");
            out.extend(own(row, "action_tag"));
            out.extend(targets_of(row, "action", labels));
            out
        }
    }
}

/// Every searched text of a row: tuple fields' texts go to "<field>:<index>".
fn row_texts(row: &dyn QueryRow) -> Texts {
    let mut out = Texts::new();
    for (name, _) in FIELDS {
        let many: Option<&[String]> = match name {
            "targets" => Some(row.targets()),
            "notes" => Some(row.notes()),
            _ => None,
        };
        match many {
            Some(items) => {
                for (i, text) in items.iter().enumerate() {
                    out.push((format!("{name}:{i}"), text.clone()));
                }
            }
            None => out.push((name.to_owned(), row.field(name).to_owned())),
        }
    }
    out
}

fn weight(key: &str) -> f64 {
    let name = key.split(':').next().unwrap_or(key);
    FIELDS
        .iter()
        .find(|(n, _)| *n == name)
        .map_or(0.5, |(_, w)| *w)
}

// ------------------------------------------------------------------ query

/// One search word or quoted phrase; `prefix` empty for a free term.
#[derive(Clone, Debug)]
pub struct Term {
    pub text: String,
    pub prefix: String,
    pub pattern: Option<Pattern>,
    pub folded: String,
    /// From a tag: matches exactly what it says ([`crate::search_tags`]).
    pub exact: bool,
}

/// A compiled regular expression (a term of a regular expression or whole-word search).
/// Two forms of the same pattern: one for text that has only ASCII characters (where
/// Python's `\w`, `\b`, `\d` and `\s` are short classes, so it compiles fast) and one for
/// any text; each is built when first used.
#[derive(Clone, Debug)]
pub struct Pattern {
    ascii: Variant,
    full: Variant,
}

#[derive(Clone, Debug)]
struct Variant {
    re: std::sync::OnceLock<Option<Regex>>,
    source: String,
    /// The same pattern made to match something, built when `re` first finds an empty
    /// match. Python's `finditer` tries again for a longer match where the first was
    /// empty (`a*?` finds the `a`s); the plain engine moves on instead.
    non_empty: std::sync::OnceLock<Option<Regex>>,
    retry_source: String,
}

impl Variant {
    fn new(tree: &pyre::Tree, ascii_text: bool) -> Self {
        Self {
            re: std::sync::OnceLock::new(),
            source: pyre::emit(tree, 0, ascii_text),
            non_empty: std::sync::OnceLock::new(),
            // Its own capture group comes first, so the pattern's group numbers move up
            // by one.
            retry_source: format!(
                r"(?=(?s:(?P<nonempty_start_text>.*)))(?:{})(?!\k<nonempty_start_text>\z)",
                pyre::emit(tree, 1, ascii_text)
            ),
        }
    }

    fn re(&self) -> Option<&Regex> {
        self.re
            .get_or_init(|| RegexBuilder::new(&self.source).build().ok())
            .as_ref()
    }

    fn non_empty(&self) -> Option<&Regex> {
        self.non_empty
            .get_or_init(|| RegexBuilder::new(&self.retry_source).build().ok())
            .as_ref()
    }
}

impl Pattern {
    /// The non-empty matches in the text, as character spans (`finditer` without the
    /// empty ones).
    fn spans(&self, text: &str) -> Vec<Span> {
        let variant = if text.is_ascii() {
            &self.ascii
        } else {
            &self.full
        };
        let Some(plain) = variant.re() else {
            return Vec::new();
        };
        let mut at = vec![0usize; text.len() + 1];
        let mut count = 0;
        for (ci, (bi, c)) in text.char_indices().enumerate() {
            for slot in at.iter_mut().skip(bi).take(c.len_utf8()) {
                *slot = ci;
            }
            count = ci + 1;
        }
        at[text.len()] = count;
        let mut found = Vec::new();
        let mut pos = 0;
        let mut retry = false;
        while pos <= text.len() {
            let re = match (retry, variant.non_empty()) {
                (true, Some(re)) => re,
                _ => plain,
            };
            let Ok(Some(m)) = re.find_from_pos(text, pos) else {
                break;
            };
            if m.end() > m.start() {
                found.push((at[m.start()], at[m.end()]));
                pos = m.end();
            } else if variant.non_empty().is_some() && !retry {
                retry = true;
                pos = m.start();
            } else {
                match text[m.end()..].chars().next() {
                    Some(c) => pos = m.end() + c.len_utf8(),
                    None => break,
                }
            }
        }
        found
    }
}

#[derive(Clone, Debug, Default)]
pub struct Query {
    pub text: String,
    pub terms: Vec<Term>,
    pub case: bool,
    pub word: bool,
    pub regex: bool,
    pub error: String,
}

impl Query {
    pub fn is_empty(&self) -> bool {
        self.terms.is_empty() && self.error.is_empty()
    }

    pub fn free(&self) -> impl Iterator<Item = &Term> {
        self.terms.iter().filter(|t| t.prefix.is_empty())
    }

    pub fn prefixed(&self) -> impl Iterator<Item = &Term> {
        self.terms.iter().filter(|t| !t.prefix.is_empty())
    }
}

/// A row's match: the score and the spans per text key, in the order found.
#[derive(Clone, Debug, PartialEq)]
pub struct Match {
    pub score: f64,
    pub spans: SpanMap,
}

fn is_word_char(c: char) -> bool {
    pychars::is_alnum(c) || c == '_'
}

/// (prefix, value) pairs; prefix empty when not a known prefix name (Python `tokens`,
/// the regular expression `(?:(\w[\w-]*):)?(?:"([^"]*)"?|(\S*))` walked by hand).
pub fn tokens(text: &str) -> Vec<(String, String)> {
    let cs: Vec<char> = text.chars().collect();
    let n = cs.len();
    let mut out = Vec::new();
    let mut p = 0;
    while p < n {
        let mut name_end = None;
        if is_word_char(cs[p]) {
            let mut q = p + 1;
            while q < n && (is_word_char(cs[q]) || cs[q] == '-') {
                q += 1;
            }
            if q < n && cs[q] == ':' {
                name_end = Some(q);
            }
        }
        let start = name_end.map_or(p, |q| q + 1);
        let (value, end): (String, usize) = if start < n && cs[start] == '"' {
            let mut j = start + 1;
            while j < n && cs[j] != '"' {
                j += 1;
            }
            (cs[start + 1..j].iter().collect(), (j + 1).min(n))
        } else {
            let mut j = start;
            while j < n && !pychars::is_space(cs[j]) {
                j += 1;
            }
            (cs[start..j].iter().collect(), j)
        };
        if end == p {
            p += 1;
            continue;
        }
        if let Some(q) = name_end {
            let name: String = cs[p..q].iter().collect();
            let lower = pytext::lower(&name);
            if is_prefix(&lower) {
                out.push((lower, value));
            } else {
                let whole: String = cs[p..end].iter().filter(|&&c| c != '"').collect();
                out.push((String::new(), whole));
            }
        } else if !value.is_empty() {
            out.push((String::new(), value));
        }
        p = end;
    }
    out
}

/// Python's `re.escape`: the text as a literal in a Python pattern (for the error scan).
fn py_escape(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if "()[]{}?*+-|^$\\.&~# \t\n\r\u{b}\u{c}".contains(c) {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

fn compile(text: &str, case: bool, word: bool, regex: bool) -> Result<Pattern, String> {
    let body = if regex {
        text.to_owned()
    } else {
        py_escape(text)
    };
    let python = if word {
        format!(r"\b(?:{body})\b")
    } else {
        body
    };
    let tree = pyre::parse(&python, !case)?;
    let pattern = Pattern {
        ascii: Variant::new(&tree, true),
        full: Variant::new(&tree, false),
    };
    // The form for ASCII text is built now, so a pattern the engine cannot take is an
    // error the user sees when typing it.
    if let Err(e) = RegexBuilder::new(&pattern.ascii.source).build() {
        return Err(e.to_string());
    }
    Ok(pattern)
}

/// A tag's terms, all exact. A prefix and quotes read as in typed text (`key:F5`,
/// `device:"T.16000M" "Button 5"`); words with no quotes stay together.
fn tag_terms(tag: &str) -> Vec<Term> {
    let mut pairs: Vec<(String, String)> = Vec::new();
    for (prefix, value) in tokens(tag) {
        match pairs.last_mut() {
            Some((before, words))
                if before.is_empty() && prefix.is_empty() && !tag.contains('"') =>
            {
                words.push(' ');
                words.push_str(&value);
            }
            _ => pairs.push((prefix, value)),
        }
    }
    pairs
        .into_iter()
        .map(|(prefix, text)| Term {
            folded: pytext::casefold(&text),
            text,
            prefix,
            pattern: None,
            exact: true,
        })
        .collect()
}

/// The search box's query as a Query; a bad regular expression gives `Query::error`, no
/// failure (Python `parse`). Match case counts for tags too; Whole word and Regular
/// expression are for the typed text only.
pub fn parse(query: &str, case: bool, word: bool, regex: bool) -> Query {
    let search = search_tags::split(query);
    let text = search.text.as_str();
    let mut pairs = tokens(text);
    if regex {
        // The free text is one pattern, spaces included.
        let free = pairs
            .iter()
            .filter(|(p, _)| p.is_empty())
            .map(|(_, v)| v.as_str())
            .collect::<Vec<_>>()
            .join(" ");
        let free = pychars::strip(&free).to_owned();
        pairs.retain(|(p, _)| !p.is_empty());
        if !free.is_empty() {
            pairs.push((String::new(), free));
        }
    }
    let mut terms: Vec<Term> = search.tags.iter().flat_map(|t| tag_terms(t)).collect();
    for (prefix, value) in pairs {
        let mut pattern = None;
        if regex || word {
            match compile(&value, case, word, regex) {
                Ok(re) => pattern = Some(re),
                Err(err) => {
                    return Query {
                        text: text.to_owned(),
                        case,
                        word,
                        regex,
                        error: format!("Not a valid pattern: {err}"),
                        ..Query::default()
                    };
                }
            }
        }
        if !value.is_empty() || !prefix.is_empty() {
            let folded = pytext::casefold(&value);
            terms.push(Term {
                text: value,
                prefix,
                pattern,
                folded,
                exact: false,
            });
        }
    }
    Query {
        text: text.to_owned(),
        terms,
        case,
        word,
        regex,
        error: String::new(),
    }
}

// --------------------------------------------------------------- matching

/// A word starts at `i`: after a non-letter, or a capital after a small.
fn is_start(text: &[char], i: usize) -> bool {
    if i == 0 {
        return true;
    }
    let (ch, prev) = (text[i], text[i - 1]);
    if !pychars::is_alnum(prev) {
        return pychars::is_alnum(ch);
    }
    pychars::is_upper(ch) && pychars::is_lower(prev)
}

fn find_char(hay: &[char], ch: char, from: usize) -> Option<usize> {
    (from..hay.len()).find(|&i| hay[i] == ch)
}

fn find_sub(hay: &[char], needle: &[char], from: usize) -> Option<usize> {
    if needle.len() > hay.len() || from > hay.len() - needle.len() {
        return None;
    }
    (from..=hay.len() - needle.len()).find(|&i| hay[i..i + needle.len()] == *needle)
}

/// Positions of the term's characters in order in `text`, the first at `start`, then
/// preferring contiguous runs (and word starts when `starts`); `None` when not all are
/// there (Python `_subsequence`).
fn subsequence(
    term: &[char],
    text: &[char],
    shown: &[char],
    start: usize,
    starts: bool,
) -> Option<Vec<usize>> {
    let mut out = vec![start];
    for &ch in &term[1..] {
        let nxt = out[out.len() - 1] + 1;
        if nxt < text.len() && text[nxt] == ch {
            out.push(nxt);
            continue;
        }
        let first = find_char(text, ch, nxt)?;
        let mut pick = first;
        if starts && !is_start(shown, first) {
            let mut at = first;
            while let Some(found) = find_char(text, ch, at + 1) {
                at = found;
                if is_start(shown, at) {
                    pick = at;
                    break;
                }
            }
        }
        out.push(pick);
    }
    Some(out)
}

/// How many places of the term's first letter fuzzy matching tries.
const ANCHORS: usize = 12;

fn runs(positions: &[usize]) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    for &p in positions {
        match spans.last_mut() {
            Some(last) if last.1 == p => last.1 = p + 1,
            _ => spans.push((p, p + 1)),
        }
    }
    spans
}

/// The best in-order scattered match that isn't too scattered (Python `_fuzzy`).
fn fuzzy(needle: &[char], hay: &[char], text: &[char]) -> Option<(f64, Vec<Span>)> {
    let limit = 1 + needle.len().div_ceil(2);
    let mut best: Option<(f64, Vec<Span>)> = None;
    let mut start = find_char(hay, needle[0], 0);
    let mut tries = 0;
    while let Some(at) = start {
        if tries >= ANCHORS {
            break;
        }
        if tries == 0 || is_start(text, at) {
            tries += 1;
            let mut seen: Option<Vec<usize>> = None;
            for starts in [true, false] {
                let Some(positions) = subsequence(needle, hay, text, at, starts) else {
                    return best; // no later place can fit either
                };
                if seen.as_ref() == Some(&positions) {
                    continue;
                }
                let spans = runs(&positions);
                seen = Some(positions);
                if spans.len() > limit {
                    continue; // too scattered to mean anything
                }
                let bonus: f64 = spans
                    .iter()
                    .filter(|(s, _)| is_start(text, *s))
                    .map(|_| 30.0)
                    .sum();
                let score = SCATTERED + bonus - 20.0 * spans.len() as f64 - at as f64 * 0.01;
                if best.as_ref().is_none_or(|(b, _)| score > *b) {
                    best = Some((score, spans));
                }
            }
        }
        start = find_char(hay, needle[0], at + 1);
    }
    best
}

/// How well one term matches one text: (score, spans) or `None` (Python `score_text`).
/// `folded`: the text's `casefold()` when the caller has it already.
pub fn score_text(
    term: &Term,
    text: &str,
    case: bool,
    folded: Option<&str>,
) -> Option<(f64, Vec<Span>)> {
    if text.is_empty() {
        return None;
    }
    let tchars: Vec<char> = text.chars().collect();
    if term.exact {
        let found = search_tags::tag_spans(&term.text, text, case);
        let first = *found.first()?;
        let score = if first == (0, tchars.len()) {
            EXACT
        } else {
            WORD_START - first.0 as f64 * 0.01
        };
        return Some((score, found));
    }
    if let Some(re) = &term.pattern {
        let found = re.spans(text);
        let first = *found.first()?;
        let exact = first == (0, tchars.len());
        return Some((
            (if exact { EXACT } else { CONTIGUOUS }) - first.0 as f64 * 0.01,
            found,
        ));
    }
    let mut needle: Vec<char> = if case { &term.text } else { &term.folded }
        .chars()
        .collect();
    let mut hay: Vec<char> = if case {
        tchars.clone()
    } else {
        folded
            .map_or_else(|| pytext::casefold(text), str::to_owned)
            .chars()
            .collect()
    };
    if hay.len() != tchars.len() {
        // casefold changed lengths (e.g. "ß")
        needle = pytext::lower(&term.text).chars().collect();
        hay = pytext::lower(text).chars().collect();
        if hay.len() != tchars.len() {
            return None;
        }
    }
    if needle.is_empty() {
        return None;
    }
    if needle == hay {
        return Some((EXACT, vec![(0, tchars.len())]));
    }
    if let Some(at) = find_sub(&hay, &needle, 0) {
        let mut best = Some(at);
        while let Some(b) = best {
            if is_start(&tchars, b) {
                break;
            }
            best = find_sub(&hay, &needle, b + 1);
        }
        return Some(match best {
            Some(b) => (WORD_START - b as f64 * 0.01, vec![(b, b + needle.len())]),
            None => (CONTIGUOUS - at as f64 * 0.01, vec![(at, at + needle.len())]),
        });
    }
    if needle.len() < 2 {
        return None;
    }
    fuzzy(&needle, &hay, &tchars)
}

/// A text with its folded form and field weight.
#[derive(Clone, Debug)]
pub struct Folded {
    pub key: String,
    pub text: String,
    pub folded: String,
    pub weight: f64,
}

fn fold(texts: Texts) -> Vec<Folded> {
    texts
        .into_iter()
        .filter(|(_, t)| !t.is_empty())
        .map(|(key, text)| Folded {
            weight: weight(&key),
            folded: pytext::casefold(&text),
            key,
            text,
        })
        .collect()
}

/// Python's `_is_subsequence`: the needle's characters in order in the haystack.
fn is_subsequence(needle: &str, hay: &str) -> bool {
    let mut hay = hay.chars();
    needle.chars().all(|c| hay.any(|h| h == c))
}

/// A row's free texts, folded: build once per row and reuse for every query (Python's
/// `_free` cache; the owner of the rows keeps these and drops them when it rebuilds).
#[derive(Clone, Debug)]
pub struct Prepared {
    pub texts: Vec<Folded>,
    pub joined: String,
    pub joined_folded: String,
}

impl Prepared {
    pub fn new(row: &dyn QueryRow) -> Self {
        let texts = fold(row_texts(row));
        let joined = texts
            .iter()
            .map(|t| t.text.as_str())
            .collect::<Vec<_>>()
            .join("\0");
        let joined_folded = texts
            .iter()
            .map(|t| t.folded.as_str())
            .collect::<Vec<_>>()
            .join("\0");
        Self {
            texts,
            joined,
            joined_folded,
        }
    }
}

fn spans_for<'a>(spans: &'a mut SpanMap, key: &str) -> &'a mut Vec<Span> {
    let at = match spans.iter().position(|(k, _)| k == key) {
        Some(at) => at,
        None => {
            spans.push((key.to_owned(), Vec::new()));
            spans.len() - 1
        }
    };
    &mut spans[at].1
}

/// The term's best score over the texts and its spans in each; `containing`: only the
/// texts that have this (already folded) text (Python `_best`).
fn best_over(
    term: &Term,
    texts: &[Folded],
    case: bool,
    containing: &str,
) -> Option<(f64, SpanMap)> {
    let mut best = 0.0f64;
    let mut spans: SpanMap = Vec::new();
    for t in texts {
        let hay = if case { &t.text } else { &t.folded };
        if !containing.is_empty() && !hay.contains(containing) {
            continue;
        }
        let Some((score, found)) = score_text(term, &t.text, case, Some(&t.folded)) else {
            continue;
        };
        spans_for(&mut spans, &t.key).extend(found);
        best = best.max(score * t.weight);
    }
    if spans.is_empty() {
        return None;
    }
    Some((best, spans))
}

fn merge(mut spans: Vec<Span>) -> Vec<Span> {
    spans.sort_unstable();
    let mut out: Vec<Span> = Vec::new();
    for (start, end) in spans {
        match out.last_mut() {
            Some(last) if start <= last.1 => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

/// The row's Match for the query (every term must match), or `None` (Python `match`).
pub fn match_row(
    row: &dyn QueryRow,
    prepared: &Prepared,
    query: &Query,
    labels: &dyn Labels,
) -> Option<Match> {
    if !query.error.is_empty() {
        return None;
    }
    let mut total = 0.0f64;
    let mut spans: SpanMap = Vec::new();
    for term in &query.terms {
        let mut containing = "";
        let own_texts;
        let texts: &[Folded] = if term.prefix.is_empty() {
            if term.pattern.is_none() && !term.exact {
                let (needle, hay) = if query.case {
                    (term.text.as_str(), prepared.joined.as_str())
                } else {
                    (term.folded.as_str(), prepared.joined_folded.as_str())
                };
                if hay.contains(needle) {
                    // A whole match beats any scattered one: skip fuzzy.
                    containing = needle;
                } else if needle.chars().count() < 2 || !is_subsequence(needle, hay) {
                    return None; // not even scattered over all the texts
                }
            }
            &prepared.texts
        } else {
            let raw = prefix_texts(&term.prefix, row, labels);
            if term.text.is_empty() {
                // "vjoy:" alone: rows that have one
                if raw.iter().all(|(_, t)| t.is_empty()) {
                    return None;
                }
                continue;
            }
            own_texts = fold(raw);
            &own_texts
        };
        let (score, found) = best_over(term, texts, query.case, containing)?;
        total += score;
        for (key, spans_found) in found {
            spans_for(&mut spans, &key).extend(spans_found);
        }
    }
    for (_, found) in &mut spans {
        *found = merge(std::mem::take(found));
    }
    Some(Match {
        score: total,
        spans,
    })
}

/// `match_row` for one row on its own (builds the folded texts each time).
pub fn match_one(row: &dyn QueryRow, query: &Query, labels: &dyn Labels) -> Option<Match> {
    match_row(row, &Prepared::new(row), query, labels)
}
