// SPDX-License-Identifier: GPL-3.0-only

//! J2-W8: the History window's Rust backend (08 S12, S12b), the [`HistoryBackend`] over the
//! History owner (`gremlin_core::history::History`). It replaces
//! `rust_install._HistoryBackend`, which called `gremlin.history` and
//! `gremlin.history_restore` (`_title`, `_matches`, `_thing`, `_day`, `describe`, `restore`).
//!
//! What the window needs and where it comes from:
//! - **reading**: `History::entries` (every area, newest first), kept with a lookup by id; a
//!   reload forgets ids read earlier, a refresh keeps them;
//! - **rows**: `visible` (restores left out; the filter and the search words), `grouping`
//!   (`thing`, `day`), `text` (when, area, title, day, time, effect), `tags`;
//! - **details**: `describe` plus the row-for-row and word-for-word diff of Before and After
//!   (`gremlin_core::text_diff`);
//! - **Restore**, **summary** and **Clear History** are the owner's.
//!
//! The owner's writer tells the model after each write ([`install`] adds the listener).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gremlin_core::history::{at_shown, size_text, thing, Entry, History, CLEARED_KIND};
use gremlin_core::pyjson::{self, Style};
use gremlin_core::search_tags;
use gremlin_core::sync::lock;
use gremlin_core::text_diff;
use serde_json::{json, Map, Value};

use crate::history_window::{HistoryBackend, Item};

/// What was read: every entry (restores too), newest first, and by id.
#[derive(Default)]
struct Read {
    all: Vec<Entry>,
    by_id: HashMap<String, Entry>,
}

/// The History window's backend over the History owner.
pub struct RustHistoryBackend {
    history: Arc<History>,
    read: Mutex<Read>,
}

/// `str(value)` of an entry's id (`str(entry.get("id", ""))`).
fn id_text(entry: &Entry) -> String {
    match entry.get("id") {
        None => String::new(),
        Some(Value::String(s)) => s.clone(),
        Some(other) => pyjson::dumps(other, &Style::DEFAULT),
    }
}

fn dump(value: &Value) -> String {
    pyjson::dumps(value, &Style::DEFAULT)
}

impl RustHistoryBackend {
    pub fn new(history: Arc<History>) -> Self {
        Self {
            history,
            read: Mutex::new(Read::default()),
        }
    }

    fn entry(&self, id: &str) -> Entry {
        lock(&self.read).by_id.get(id).cloned().unwrap_or_default()
    }
}

impl HistoryBackend for RustHistoryBackend {
    fn read(&self, replace: bool) {
        let all = self.history.entries(None);
        let mut read = lock(&self.read);
        if replace {
            read.by_id.clear();
        }
        for entry in &all {
            read.by_id.insert(id_text(entry), entry.clone());
        }
        read.all = all;
    }

    fn tags(&self) -> Vec<(String, String)> {
        let all = lock(&self.read).all.clone();
        let mut tags: Vec<(String, String)> = self.history.tags(&all).into_iter().collect();
        tags.sort();
        tags
    }

    fn visible(&self, filter: &str, search: &str) -> Vec<Item> {
        let wanted: Entry = match pyjson::parse(filter) {
            Ok(Value::Object(map)) if !filter.is_empty() => map,
            _ => Entry::new(),
        };
        let asked = search_tags::split(search);
        let words: Vec<String> = asked
            .text
            .to_lowercase()
            .split_whitespace()
            .map(str::to_owned)
            .collect();
        let all = lock(&self.read).all.clone();
        all.iter()
            .filter(|e| !History::is_restore(e) && self.history.matches_filter(e, &wanted))
            .filter(|e| {
                if asked.is_blank() {
                    return true;
                }
                let subject = e.get("subject").cloned().unwrap_or(Value::Null);
                let shown = format!("{} {}", self.history.title_of(e), dump(&subject));
                let hay = shown.to_lowercase();
                asked.tags_in(&shown) && words.iter().all(|w| hay.contains(w.as_str()))
            })
            .map(|e| Item {
                id: id_text(e),
                danger: e.get("kind") == Some(&json!(CLEARED_KIND)),
            })
            .collect()
    }

    fn grouping(&self, ids: &[String]) -> Vec<(String, String)> {
        ids.iter()
            .map(|id| {
                let entry = self.entry(id);
                (thing(&entry), self.history.day(at_shown(&entry)))
            })
            .collect()
    }

    fn text(&self, id: &str, name: &str) -> String {
        let entry = self.entry(id);
        let at = at_shown(&entry);
        match name {
            "when" => self.history.when(at),
            "areaName" => self.history.area_label(&entry),
            "title" => self.history.title_of(&entry),
            "day" => self.history.day(at),
            "time" => self.history.time(at),
            "effect" => self.history.describe(&entry).effect,
            _ => String::new(),
        }
    }

    fn normalise_filter(&self, text: &str) -> String {
        let wanted = match pyjson::parse(text) {
            Ok(Value::Object(map)) if !text.is_empty() => Value::Object(map),
            _ => json!({}),
        };
        dump(&wanted)
    }

    fn detail(&self, id: &str, tag: Option<&str>) -> (String, String, String) {
        let found = lock(&self.read)
            .all
            .iter()
            .find(|e| e.get("id") == Some(&json!(id)))
            .cloned();
        let mut shown = Map::new();
        let (mut rows, mut blocks) = (Vec::new(), Vec::new());
        if let Some(entry) = found {
            let d = self.history.describe(&entry);
            let diff = text_diff::rows(&d.before, &d.after);
            blocks = text_diff::blocks(&diff)
                .into_iter()
                .map(|b| json!(b))
                .collect();
            rows = diff.iter().map(text_diff::Row::to_json).collect();
            let at = at_shown(&entry);
            shown.insert("title".into(), d.title.into());
            shown.insert("when".into(), d.when.into());
            shown.insert("area".into(), d.area.into());
            shown.insert("danger".into(), d.danger.into());
            shown.insert("before".into(), d.before.into());
            shown.insert("after".into(), d.after.into());
            shown.insert("canRestoreBefore".into(), d.can_restore_before.into());
            shown.insert("canRestoreAfter".into(), d.can_restore_after.into());
            shown.insert("note".into(), d.note.into());
            shown.insert("closesPanes".into(), d.closes_panes.into());
            shown.insert("diffRows".into(), Value::Array(rows.clone()));
            shown.insert("diffBlocks".into(), Value::Array(blocks.clone()));
            shown.insert("effect".into(), d.effect.into());
            shown.insert("effectAfter".into(), d.effect_after.into());
            shown.insert("tag".into(), tag.unwrap_or("").into());
            shown.insert("time".into(), self.history.time(at).into());
            shown.insert("day".into(), self.history.day(at).into());
        }
        (
            dump(&Value::Object(shown)),
            dump(&Value::Array(rows)),
            dump(&Value::Array(blocks)),
        )
    }

    fn restore(&self, id: &str, which: &str, outside: bool) -> (String, bool) {
        let result = self.history.restore(id, which, outside);
        let mut out = Map::new();
        out.insert("ok".into(), result.ok.into());
        if result.ask {
            out.insert("ask".into(), true.into());
        }
        out.insert("message".into(), result.message.into());
        (dump(&Value::Object(out)), result.ok)
    }

    fn summary(&self) -> String {
        let (entries, bytes) = self.history.summary();
        dump(&json!({
            "entries": entries,
            "bytes": bytes,
            "size": size_text(i64::try_from(bytes).unwrap_or(i64::MAX)),
        }))
    }

    fn clear_all(&self) -> String {
        let (ok, error, entries, bytes) = self.history.clear_all();
        dump(&json!({"ok": ok, "error": error, "entries": entries, "bytes": bytes}))
    }
}

/// Installs the Rust backend as the window's (replaces any earlier one) and tells every live
/// model after each write the owner's writer makes (the models read again once the writes
/// settle); the app calls it once at start-up, before any QML loads.
#[cfg(feature = "qt_base")]
pub fn install(history: Arc<History>) {
    history.add_written_listener(crate::history_model::written);
    crate::history_window::set_backend(Arc::new(RustHistoryBackend::new(history)));
}

#[cfg(test)]
mod tests;
