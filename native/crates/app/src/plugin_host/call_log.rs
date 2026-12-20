// SPDX-License-Identifier: GPL-3.0-only

//! The plugin calls' own log (control API `plugins.events`, 13): the last [`PER_PLUGIN`] steps
//! each plugin ran, with their times: the window's and the API's calls (`call`), the program's
//! own pushed calls (`push`: `event`, `files_changed`, `tick`) and the host's `start`/`stop`
//! (`own`). Kept in memory only, never History; the worker writes one entry after each step
//! (`Worker::send`), the API reads them. Bounded, so a busy plugin never grows it.

use std::collections::{HashMap, VecDeque};
use std::sync::{LazyLock, Mutex};

use gremlin_core::sync::lock;
use serde_json::{json, Value};

/// The most entries kept per plugin (the oldest go first).
pub(crate) const PER_PLUGIN: usize = 100;

/// One step a plugin ran.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Entry {
    pub plugin: String,
    pub method: String,
    /// `call` (a window's or the API's), `push` (the program's own) or `own` (start, stop).
    pub kind: &'static str,
    /// An `event` push's kind (`running`, `devices`, `profile`), else empty.
    pub detail: String,
    pub request_id: u64,
    /// Wall-clock milliseconds since 1970 when the step ended.
    pub at_ms: u64,
    pub took_ms: u64,
    pub ok: bool,
    /// The plugin's (or the host's) error code when not ok.
    pub code: String,
}

impl Entry {
    pub(crate) fn to_json(&self) -> Value {
        json!({
            "plugin": self.plugin, "method": self.method, "kind": self.kind,
            "detail": self.detail, "requestId": self.request_id, "atMs": self.at_ms,
            "tookMs": self.took_ms, "ok": self.ok, "code": self.code,
        })
    }
}

/// The class of a step: the host's own `start`/`stop`, a window/API call (it has an answer
/// waiting), or a pushed program call.
pub(crate) fn kind_of(method: &str, has_answer: bool) -> &'static str {
    if matches!(method, "start" | "stop") && !has_answer {
        "own"
    } else if has_answer {
        "call"
    } else {
        "push"
    }
}

static LOG: LazyLock<Mutex<HashMap<String, VecDeque<Entry>>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Adds one entry; the plugin's oldest go past [`PER_PLUGIN`].
pub(crate) fn record(entry: Entry) {
    let mut log = lock(&LOG);
    let list = log.entry(entry.plugin.clone()).or_default();
    list.push_back(entry);
    while list.len() > PER_PLUGIN {
        list.pop_front();
    }
}

/// The last `limit` entries of one plugin (or of every plugin when `plugin` is None), oldest
/// first (every plugin: ordered by time).
pub(crate) fn recent(plugin: Option<&str>, limit: usize) -> Vec<Entry> {
    let log = lock(&LOG);
    let mut all: Vec<Entry> = match plugin {
        Some(id) => log
            .get(id)
            .map(|l| l.iter().cloned().collect())
            .unwrap_or_default(),
        None => log.values().flat_map(|l| l.iter().cloned()).collect(),
    };
    all.sort_by_key(|e| e.at_ms);
    let skip = all.len().saturating_sub(limit);
    all.split_off(skip)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(plugin: &str, n: u64) -> Entry {
        Entry {
            plugin: plugin.to_owned(),
            method: "echo".to_owned(),
            kind: "call",
            detail: String::new(),
            request_id: n,
            at_ms: n,
            took_ms: 1,
            ok: true,
            code: String::new(),
        }
    }

    /// Fails on the old code: no call log existed, so `plugins.events` had nothing to read.
    #[test]
    fn the_log_keeps_the_last_entries_of_each_plugin_in_order() {
        for n in 0..(PER_PLUGIN as u64 + 20) {
            record(entry("log-a", n));
        }
        record(entry("log-b", 5));
        let a = recent(Some("log-a"), 1000);
        assert_eq!(a.len(), PER_PLUGIN, "bounded");
        assert_eq!(a[0].request_id, 20, "the oldest went");
        assert_eq!(recent(Some("log-a"), 3).len(), 3);
        assert_eq!(
            recent(Some("log-a"), 3)[2].request_id,
            PER_PLUGIN as u64 + 19
        );
        assert_eq!(recent(Some("log-b"), 10).len(), 1);
        assert!(recent(Some("log-none"), 10).is_empty());
    }

    #[test]
    fn a_step_is_a_call_a_push_or_the_hosts_own() {
        assert_eq!(kind_of("echo", true), "call");
        assert_eq!(kind_of("tick", false), "push");
        assert_eq!(kind_of("start", false), "own");
        assert_eq!(kind_of("stop", false), "own");
    }
}
