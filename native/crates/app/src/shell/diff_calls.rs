// SPDX-License-Identifier: GPL-3.0-only

//! The control API's compare calls (13 S150): `profile.diff` and `history.diff`.
//!
//! Both only read. The compare itself has one owner, `gremlin_core::profile_diff`; these calls
//! find the two profile texts and shape the answer. `profile.diff` takes a path or `"open"`
//! (the open profile as it would be saved now). `history.diff` takes two History entry numbers
//! and compares the profile as each entry left it (its "after" version), read through
//! History's owner. An entry number is the entry's place in `history.list`, 1 for the newest.

use std::sync::Arc;

use gremlin_core::control::{Arg, ArgType, CallError, CallSpec, Code, ControlApi};
use gremlin_core::history::Entry;
use gremlin_core::profile_diff::{self, Diff};
use serde_json::{json, Map, Value};

/// The most a profile file read by `profile.diff` may hold.
const FILE_LIMIT: u64 = 32 << 20;
/// What `a` or `b` of `profile.diff` says for the open profile.
const OPEN: &str = "open";

/// Where the profile texts come from.
pub(crate) trait DiffSources: Send + Sync {
    /// The open profile as profile XML text, as it would be saved now; `None` with none open.
    fn open_text(&self) -> Option<String>;
    /// History's entries, newest first, all areas (the order `history.list` answers).
    fn entries(&self) -> Vec<Entry>;
    /// The profile text of one side (`"before"` or `"after"`) of an entry, as History's owner
    /// unpacks it; `None` when the entry holds no whole profile.
    fn profile_text(&self, entry: &Entry, which: &str) -> Option<String>;
}

/// What the program gives the calls.
pub(crate) struct Parts {
    pub sources: Arc<dyn DiffSources>,
}

/// Reads a file's text; the tests give a fake.
type ReadFile = fn(&str) -> Result<String, CallError>;

struct Env {
    sources: Arc<dyn DiffSources>,
    read_file: ReadFile,
}

/// Registers the compare calls (in the normal program and in test mode).
pub(crate) fn register(api: &ControlApi, parts: Parts) {
    register_with(
        api,
        Env {
            sources: parts.sources,
            read_file: read_profile_file,
        },
    );
}

fn register_with(api: &ControlApi, env: Env) {
    let env = Arc::new(env);
    let add = |name: &str,
               spec: CallSpec,
               run: fn(&Env, &Map<String, Value>) -> Result<Value, CallError>| {
        let env = Arc::clone(&env);
        api.register(name, spec, Arc::new(move |args| run(&env, args)));
    };
    let side = |what: &str| Arg::new(ArgType::Str).required().help(what);
    add(
        "profile.diff",
        CallSpec::new(
            "What differs between two profile files {a, b}, field by field: each difference \
             has its path (e.g. modes.Default.bindings[<device>/button/20].configs[0].boxes[1].property) \
             and both values (null where a field is missing on that side), and how many fields \
             are the same. Bindings, boxes (in the order a press reaches them), connections \
             (from where to where, with their order numbers), modes, devices and settings are \
             compared; a box's place and every id are never a difference, and a file in the \
             old layout is converted in memory first. A box no start reaches is named by its \
             place among such boxes, so one more of them renumbers the later ones. Only reads.",
        )
        .reads()
        .arg("a", side("A profile file's path, or 'open' for the open profile."))
        .arg("b", side("A profile file's path, or 'open' for the open profile.")),
        profile_diff_call,
    );
    let entry = |what: &str| Arg::new(ArgType::Int).required().min(1.0).help(what);
    add(
        "history.diff",
        CallSpec::new(
            "What differs between the profile as two History entries {a, b} left it, in the \
             same shape as profile.diff. Only reads.",
        )
        .reads()
        .arg(
            "a",
            entry("A History entry's number: its place in history.list, 1 for the newest."),
        )
        .arg(
            "b",
            entry("A History entry's number: its place in history.list, 1 for the newest."),
        ),
        history_diff_call,
    );
}

fn text<'a>(args: &'a Map<String, Value>, key: &str) -> &'a str {
    args.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn number(args: &Map<String, Value>, key: &str) -> usize {
    args.get(key)
        .and_then(Value::as_u64)
        .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX))
}

/// A profile file's text: a file that can't be read is `not_found`, one too big `too_large`.
fn read_profile_file(path: &str) -> Result<String, CallError> {
    let unreadable = |why: &dyn std::fmt::Display| {
        CallError::new(
            format!("The file '{path}' can't be read: {why}."),
            Code::NotFound,
        )
    };
    let meta = std::fs::metadata(path).map_err(|e| unreadable(&e))?;
    if !meta.is_file() {
        return Err(unreadable(&"it is not a file"));
    }
    if meta.len() > FILE_LIMIT {
        return Err(CallError::new(
            format!(
                "The file '{path}' is over {} MiB, too big for a profile.",
                FILE_LIMIT >> 20
            ),
            Code::TooLarge,
        ));
    }
    let bytes = std::fs::read(path).map_err(|e| unreadable(&e))?;
    String::from_utf8(bytes)
        .map_err(|_| CallError::new(format!("The file '{path}' isn't text."), Code::BadArgs))
}

/// The compare's answer, `a` and `b` as the caller named the two sides.
fn answer(a: Value, b: Value, texts: (&str, &str)) -> Result<Value, CallError> {
    let diff: Diff = profile_diff::diff_texts(texts.0, texts.1)
        .map_err(|e| CallError::new(format!("A profile can't be compared: {e}"), Code::BadArgs))?;
    Ok(json!({
        "a": a,
        "b": b,
        "differences": diff.differences_json(),
        "same": diff.same,
    }))
}

fn side_text(env: &Env, which: &str) -> Result<String, CallError> {
    if which == OPEN {
        return env
            .sources
            .open_text()
            .ok_or_else(|| CallError::new("No profile is open.", Code::NotReady));
    }
    (env.read_file)(which)
}

fn profile_diff_call(env: &Env, args: &Map<String, Value>) -> Result<Value, CallError> {
    let (a, b) = (text(args, "a"), text(args, "b"));
    let (left, right) = (side_text(env, a)?, side_text(env, b)?);
    answer(json!(a), json!(b), (&left, &right))
}

fn history_diff_call(env: &Env, args: &Map<String, Value>) -> Result<Value, CallError> {
    let (a, b) = (number(args, "a"), number(args, "b"));
    let entries = env.sources.entries();
    let text_of = |n: usize| -> Result<String, CallError> {
        let entry = n
            .checked_sub(1)
            .and_then(|i| entries.get(i))
            .ok_or_else(|| {
                CallError::new(
                    format!(
                        "There is no History entry {n}; History has {} entries.",
                        entries.len()
                    ),
                    Code::NotFound,
                )
            })?;
        env.sources.profile_text(entry, "after").ok_or_else(|| {
            CallError::new(
                format!("History entry {n} holds no whole profile to compare."),
                Code::NotFound,
            )
        })
    };
    let (left, right) = (text_of(a)?, text_of(b)?);
    answer(json!(a), json!(b), (&left, &right))
}

#[cfg(test)]
mod tests;
