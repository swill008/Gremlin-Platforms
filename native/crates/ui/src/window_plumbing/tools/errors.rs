// SPDX-License-Identifier: GPL-3.0-only

//! `window.errors`: Qt's warnings and QML's errors, kept in a ring.

use gremlin_core::pytext;
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::Mutex;

use super::bad;
use super::popup_calls::opt_text;
use super::seam::{done, find, Done, Seam};
use crate::window_plumbing::windows::CallError;

/// How many messages the ring keeps.
pub const ERROR_RING_MAX: usize = 500;

/// Messages known to be harmless (a part of the line, any case); listed only with `all`.
/// The off-screen platform's notes; more are added as the first full run shows them.
pub const BENIGN: [&str; 2] = [
    "This plugin does not support propagateSizeHints",
    "This plugin does not support grabbing the keyboard",
];

/// One recorded Qt message.
#[derive(Clone, Debug, PartialEq)]
pub struct ErrorEntry {
    pub seq: u64,
    /// "warning", "critical" or "fatal".
    pub level: &'static str,
    /// The QML file the line names ("WindowHistory.qml"), "" for none.
    pub component: String,
    pub line: u32,
    pub text: String,
}

/// The last [`ERROR_RING_MAX`] warnings, criticals and fatals Qt wrote.
#[derive(Debug, Default)]
pub struct ErrorRing {
    pub(super) last: u64,
    entries: VecDeque<ErrorEntry>,
}

/// The QML file and line a message names (`file:///x/Foo.qml:12:5: TypeError ...`).
fn split_location(line: &str) -> (String, u32) {
    let Some(at) = line.find(".qml:") else {
        return (String::new(), 0);
    };
    let head = &line[..at + 4];
    let start = head
        .char_indices()
        .rev()
        .find(|(_, c)| c.is_whitespace())
        .map_or(0, |(i, c)| i + c.len_utf8());
    let path = &head[start..];
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let digits: String = line[at + 5..]
        .chars()
        .take_while(char::is_ascii_digit)
        .collect();
    (file.to_owned(), digits.parse().unwrap_or(0))
}

impl ErrorRing {
    pub const fn new() -> Self {
        Self {
            last: 0,
            entries: VecDeque::new(),
        }
    }

    /// Notes a Qt message: `level` is Qt's `QtMsgType` (1 warning, 2 critical, 3 fatal; debug
    /// and info lines are not kept).
    pub fn record(&mut self, level: i32, line: &str) {
        let level = match level {
            1 => "warning",
            2 => "critical",
            3 => "fatal",
            _ => return,
        };
        self.last += 1;
        let (component, at) = split_location(line);
        if self.entries.len() >= ERROR_RING_MAX {
            self.entries.pop_front();
        }
        self.entries.push_back(ErrorEntry {
            seq: self.last,
            level,
            component,
            line: at,
            text: line.to_owned(),
        });
    }

    /// The highest number given so far (0: none yet).
    pub fn last(&self) -> u64 {
        self.last
    }

    /// The entries after `since`.
    pub fn after(&self, since: u64) -> Vec<ErrorEntry> {
        self.entries
            .iter()
            .filter(|e| e.seq > since)
            .cloned()
            .collect()
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Qt's messages since the program started.
static ERRORS: Mutex<ErrorRing> = Mutex::new(ErrorRing::new());

fn ring() -> std::sync::MutexGuard<'static, ErrorRing> {
    ERRORS
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

/// Qt's message handler calls this with every message (any thread).
pub fn record_message(level: i32, line: &str) {
    ring().record(level, line);
}

fn is_benign(text: &str, allow: &[String]) -> bool {
    let low = pytext::casefold(text);
    BENIGN
        .iter()
        .map(|b| pytext::casefold(b))
        .chain(allow.iter().map(|a| pytext::casefold(a)))
        .any(|b| !b.is_empty() && low.contains(&b))
}

/// `window.errors {since?, clear?, all?, window?, component?, allow?}`.
pub(super) fn errors_call(seam: &dyn Seam, args: &Value, program: &str) -> Result<Done, CallError> {
    let since = match args.get("since") {
        None | Some(Value::Null) => 0,
        Some(v) => v
            .as_u64()
            .ok_or_else(|| bad("window.errors since is a number from 0 up.".into()))?,
    };
    let flag = |key: &str| -> Result<bool, CallError> {
        match args.get(key) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(bad(format!("window.errors {key} is true or false."))),
        }
    };
    let (clear, all) = (flag("clear")?, flag("all")?);
    let allow: Vec<String> = match args.get("allow") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|v| {
                v.as_str()
                    .map(str::to_owned)
                    .ok_or_else(|| bad("window.errors allow is a list of texts.".into()))
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(bad("window.errors allow is a list of texts.".into())),
    };
    let component = opt_text(args, "component").map(pytext::casefold);
    // A window's errors: lines naming the QML file it was made from, or its title.
    let window = match opt_text(args, "window") {
        Some(_) => {
            let w = find(seam, args, "window.errors", program)?;
            Some((
                seam.window_source(w.ptr).map(|s| pytext::casefold(&s)),
                pytext::casefold(&w.title),
            ))
        }
        None => None,
    };
    let (entries, last) = {
        let mut ring = ring();
        let entries = ring.after(since);
        let last = ring.last();
        if clear {
            ring.clear();
        }
        (entries, last)
    };
    let mut hidden = 0;
    let mut rows = Vec::new();
    for e in entries {
        if let Some(c) = &component {
            if !pytext::casefold(&e.component).contains(c.as_str()) {
                continue;
            }
        }
        if let Some((source, title)) = &window {
            let by_file = source
                .as_ref()
                .is_some_and(|s| !e.component.is_empty() && pytext::casefold(&e.component) == *s);
            let by_title = !title.is_empty() && pytext::casefold(&e.text).contains(title.as_str());
            if !by_file && !by_title {
                continue;
            }
        }
        let benign = is_benign(&e.text, &allow);
        if benign && !all {
            hidden += 1;
            continue;
        }
        rows.push(json!({
            "seq": e.seq, "level": e.level, "component": e.component, "line": e.line,
            "text": e.text, "benign": benign,
        }));
    }
    done(
        json!({"errors": rows, "next": last, "hidden_benign": hidden}),
        None,
    )
}
