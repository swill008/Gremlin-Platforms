// SPDX-License-Identifier: GPL-3.0-only

//! `health.list`, `history.list`, `history.restore` and `search.query`.

use std::collections::HashSet;
use std::sync::Arc;

use gremlin_core::control::{CallError, Code};
use gremlin_core::history::Entry;
use gremlin_core::search_query;
use gremlin_ui::search_window::WindowRow;
use serde_json::{json, Map, Value};

use super::{bad_args, flag, limit_of, not_ready, str_arg, HealthCheck, HistoryPort, Parts};

/// The setting only the user changes (13 S2): its key's name.
const SWITCH_NAME: &str = "allow-other-programs";

// --- health.list -------------------------------------------------------------------------------

pub(super) fn health_list(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = p.health.as_ref().ok_or_else(not_ready)?;
    let rows = port.rows()?;
    let only = args.get("check").and_then(Value::as_str);
    let limit = limit_of(args, 200);
    let mut by_check: Map<String, Value> = Map::new();
    let mut shown: Vec<Value> = Vec::new();
    let mut count = 0usize;
    for row in &rows {
        let checks: Vec<&HealthCheck> = row
            .checks
            .iter()
            .filter(|c| only.is_none_or(|o| o == c.check))
            .collect();
        if checks.is_empty() {
            continue;
        }
        count += 1;
        for c in &checks {
            let n = by_check.get(&c.check).and_then(Value::as_u64).unwrap_or(0);
            by_check.insert(c.check.clone(), json!(n + 1));
        }
        if shown.len() < limit {
            let found: Vec<Value> = checks
                .iter()
                .map(|c| {
                    json!({
                        "check": c.check,
                        "label": gremlin_core::health::label(&c.check),
                        "detail": c.why,
                        "fix": gremlin_core::health::fix(&c.check),
                    })
                })
                .collect();
            shown.push(json!({"binding": row.binding, "checks": found}));
        }
    }
    Ok(json!({
        "count": count,
        "by_check": by_check,
        "rows": shown,
        "truncated": count > shown.len(),
        "plugins": port.notices(),
    }))
}

// --- history.list ------------------------------------------------------------------------------

fn text_of<'a>(entry: &'a Entry, key: &str) -> &'a str {
    entry.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn at_of(entry: &Entry) -> f64 {
    entry.get("at").and_then(Value::as_f64).unwrap_or(0.0)
}

fn entry_json(port: &dyn HistoryPort, entry: &Entry) -> Value {
    let facts = port.describe(entry);
    json!({
        "id": text_of(entry, "id"),
        "at": at_of(entry),
        "when": facts.when,
        "area": text_of(entry, "area"),
        "kind": text_of(entry, "kind"),
        "title": text_of(entry, "title"),
        "by": text_of(entry, "by"),
        "can_restore_before": facts.can_restore_before,
        "can_restore_after": facts.can_restore_after,
        "danger": facts.danger,
    })
}

pub(super) fn history_list(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = p.history.as_ref().ok_or_else(not_ready)?;
    let area = args.get("area").and_then(Value::as_str);
    let offset = args
        .get("offset")
        .and_then(Value::as_u64)
        .map_or(0, |n| usize::try_from(n).unwrap_or(usize::MAX));
    let mut entries = port.entries(area);
    if let Some(since) = args.get("since").and_then(Value::as_f64) {
        entries.retain(|e| at_of(e) >= since);
    }
    let count = entries.len();
    let page: Vec<Value> = entries
        .iter()
        .skip(offset)
        .take(limit_of(args, 50))
        .map(|e| entry_json(&**port, e))
        .collect();
    Ok(json!({"count": count, "entries": page}))
}

// --- history.restore ---------------------------------------------------------------------------

/// The entry (or a part of a group) holds a setting of the control switch.
fn touches_switch(entry: &Entry) -> bool {
    serde_json::to_string(entry).is_ok_and(|text| text.contains(SWITCH_NAME))
}

/// Restoring the entry puts an input back into the open profile (not a copy of a file).
fn into_open_profile(entry: &Entry) -> bool {
    let is_input = |e: &Entry| text_of(e, "area") == "profile" && text_of(e, "kind") == "input";
    if is_input(entry) {
        return true;
    }
    text_of(entry, "kind") == "group"
        && entry
            .get("before")
            .and_then(Value::as_array)
            .is_some_and(|parts| parts.iter().filter_map(Value::as_object).any(is_input))
}

pub(super) fn history_restore(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = p.history.as_ref().ok_or_else(not_ready)?;
    let id = str_arg(args, "id");
    let which = args
        .get("which")
        .and_then(Value::as_str)
        .unwrap_or("before");
    // A restore reaches the open profile through the main window: not before it is up.
    if p.state.as_ref().is_some_and(|s| !s.window_up()) {
        return Err(CallError::new(
            "The main window isn't up yet. Wait a moment, then try again.",
            Code::NotReady,
        ));
    }
    let entry = port
        .entry(id)
        .ok_or_else(|| CallError::new("That change isn't in History anymore.", Code::NotFound))?;
    if touches_switch(&entry) {
        return Err(CallError::new(
            "That change includes 'Allow control from other programs'. Only the user changes it, in Options \u{203a} General.",
            Code::Refused,
        ));
    }
    if into_open_profile(&entry) {
        if let Some(state) = p.state.as_ref() {
            if state.run_active() {
                return Err(CallError::new(
                    "The profile is running. Stop it first: nothing in it can change while it runs.",
                    Code::NotReady,
                ));
            }
            if state.unsaved() && !flag(args, "discard") {
                return Err(CallError::new(
                    "The open profile has unsaved changes that this could replace. Save it first, or give discard: true.",
                    Code::NotReady,
                ));
            }
        }
    }
    let result =
        gremlin_core::history::made_by("api", || port.restore(id, which, flag(args, "outside_ok")));
    if result.ask {
        return Err(CallError::new(
            format!(
                "{} Call again with outside_ok: true to allow it.",
                result.message
            ),
            Code::Refused,
        ));
    }
    if !result.ok {
        let text = if result.message.trim().is_empty() {
            "It couldn't be restored.".to_owned()
        } else {
            result.message
        };
        return Err(CallError::failed(text));
    }
    Ok(json!({"ok": true, "message": result.message}))
}

// --- search.query ------------------------------------------------------------------------------

fn in_scope(rows: &[Arc<WindowRow>], source: &str) -> Vec<Arc<WindowRow>> {
    match source {
        "open" | "profile" | "library" => rows
            .iter()
            .filter(|r| r.source == source)
            .cloned()
            .collect(),
        _ => {
            // The open profile stands for its file.
            let open: HashSet<&str> = rows
                .iter()
                .filter(|r| r.source == "open")
                .map(|r| r.source_path.as_str())
                .collect();
            rows.iter()
                .filter(|r| !(r.source == "profile" && open.contains(r.source_path.as_str())))
                .cloned()
                .collect()
        }
    }
}

fn row_json(row: &WindowRow, score: f64, spans: &[(String, Vec<(usize, usize)>)]) -> Value {
    let spans: Map<String, Value> = spans
        .iter()
        .map(|(key, list)| {
            let pairs: Vec<Value> = list.iter().map(|(a, b)| json!([a, b])).collect();
            (key.clone(), Value::Array(pairs))
        })
        .collect();
    json!({
        "score": score,
        "source": row.source,
        "source_name": row.source_name,
        "source_path": row.source_path,
        "device_name": row.device_name,
        "device_guid": row.device_guid,
        "mode": row.mode,
        "input_type": row.input_type,
        "input_id": row.input_id,
        "input_label": row.input_label,
        "custom_name": row.custom_name,
        "action_tag": row.action_tag,
        "action_name": row.action_name,
        "text": row.text,
        "targets": row.targets,
        "spans": spans,
    })
}

pub(super) fn search_query(p: &Parts, args: &Map<String, Value>) -> Result<Value, CallError> {
    let port = p.search.as_ref().ok_or_else(not_ready)?;
    let text = str_arg(args, "query").trim();
    if text.is_empty() {
        return Err(bad_args("Give something to search for."));
    }
    let query = search_query::parse(
        text,
        flag(args, "case"),
        flag(args, "word"),
        flag(args, "regex"),
    );
    if !query.error.is_empty() {
        return Err(bad_args(query.error));
    }
    let snap = port.snapshot().ok_or_else(|| {
        CallError::new(
            "Search isn't ready yet. Wait a moment, then try again.",
            Code::NotReady,
        )
    })?;
    let source = args.get("source").and_then(Value::as_str).unwrap_or("all");
    let mut found = Vec::new();
    for row in in_scope(&snap.rows, source) {
        if let Some(m) = search_query::match_one(&*row, &query, &*snap.labels) {
            found.push((m, row));
        }
    }
    found.sort_by(|a, b| b.0.score.total_cmp(&a.0.score));
    let count = found.len();
    let rows: Vec<Value> = found
        .iter()
        .take(limit_of(args, 100))
        .map(|(m, row)| row_json(row, m.score, &m.spans))
        .collect();
    let unreadable: Vec<Value> = snap
        .status
        .unreadable
        .iter()
        .map(|(path, why)| json!({"path": path, "why": why}))
        .collect();
    Ok(json!({
        "status": if snap.status.state == "ready" { "ready" } else { "reading" },
        "done": snap.status.done,
        "total": snap.status.total,
        "unreadable": unreadable,
        "count": count,
        "rows": rows,
    }))
}
