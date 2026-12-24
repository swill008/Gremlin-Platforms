// SPDX-License-Identifier: GPL-3.0-only

//! [`OscPage`]: the page over an [`OscBackend`], with the Feedback editor ([`Editor`]) and the
//! page's own helpers.

use gremlin_core::json_value::truthy_opt as truthy;
use gremlin_core::search_tags;
use serde_json::{json, Map, Value};

use super::backend::{
    extra_defaults, OscBackend, OscEvent, OscInput, ACTION_MISSING, FEEDBACK_GROUP,
    FEEDBACK_GROUP_TITLE, SHOW_UNDER_NONE,
};
use super::page_trait::index_of;
use super::store::OscStore;
use super::text::{
    action_missing, feedback_key, feedback_title, filtering, float_of, obj, pattern_line,
    placement, settings_line, source_ids, text_of,
};
use crate::binding_pages::control_layout::{Event, Filter, Item, PageError, Row};
use crate::osc_feedback_window as fw;

/// The Feedback form's editor (09 S198; the page's OSC Feedback form): the stored row and its draft.
#[derive(Debug, Clone, Default)]
pub struct Editor {
    pub id: String,
    pub saved: Option<Value>,
    pub draft: Option<Value>,
    pub error: String,
}

/// The page: the layout store, the feedback rows and the editor, over a backend.
pub struct OscPage<B: OscBackend> {
    pub b: B,
    pub store: OscStore,
    pub(super) patterns_only: bool,
    pub(super) seen: Vec<String>,
    /// Feedback rows of this rebuild: input uid to page entries; the rest go to the bottom group.
    fb_under: Vec<(String, Vec<Value>)>,
    fb_loose: Vec<Value>,
    pub(super) fb_actions: Vec<(String, String)>,
    fb_message: String,
    pub(super) fb_writing: bool,
    pub editor: Editor,
    pub(super) baseline: Option<Value>,
    pub(super) seen_edit: i64,
    live_uids: Vec<String>,
    pub(super) stamp: i64,
}

impl<B: OscBackend> OscPage<B> {
    /// `__init__` up to the first rebuild (the model connects its notices, then rebuilds).
    pub fn new(b: B) -> Self {
        let seen_edit = b.last_edit().0;
        let mut store = OscStore::default();
        store.load(&b);
        Self {
            b,
            store,
            patterns_only: false,
            seen: Vec::new(),
            fb_under: Vec::new(),
            fb_loose: Vec::new(),
            fb_actions: Vec::new(),
            fb_message: String::new(),
            fb_writing: false,
            editor: Editor::default(),
            baseline: None,
            seen_edit,
            live_uids: Vec::new(),
            stamp: 0,
        }
    }

    pub fn feedback_message(&self) -> &str {
        &self.fb_message
    }
    pub fn stamp(&self) -> i64 {
        self.stamp
    }
    /// How many inputs have a live index (`len(_live_uids)`).
    #[cfg(test)]
    pub fn live_count(&self) -> usize {
        self.live_uids.len()
    }
    pub fn patterns_only(&self) -> bool {
        self.patterns_only
    }

    pub(super) fn gremlin(&self, message: &str) -> PageError {
        self.b.event(&Event::Log("error", message.to_owned()));
        PageError::Refused(gremlin_core::py_repr::str_repr(message))
    }

    pub(super) fn osc_row(&self, item: Option<&Item>) -> Option<OscInput> {
        let item = item?;
        self.b
            .inputs()
            .into_iter()
            .find(|r| r.uid == item.identifier)
    }

    pub(super) fn subtitle_of(&self, row: &OscInput) -> String {
        let line = settings_line(row);
        if !row.is_pattern {
            return line;
        }
        let seen = self.b.seen_matching(&row.label, Some(&self.seen));
        format!("{} \u{b7} {line}", pattern_line(seen.len()))
    }

    pub(super) fn live_index(&mut self, uid: &str) -> i64 {
        let at = match self.live_uids.iter().position(|u| u == uid) {
            Some(at) => at,
            None => {
                self.live_uids.push(uid.to_owned());
                self.live_uids.len() - 1
            }
        };
        at as i64
    }

    /// `_live_at`.
    fn live_at(&self, index: i64) -> Option<Value> {
        let uid = usize::try_from(index)
            .ok()
            .and_then(|i| self.live_uids.get(i))?;
        self.b.live(uid)
    }

    /// `kindAt`: "button" for a button input (its row tints while pressed), "axis" for a
    /// fader, else "" (an encoder: no tint, no bar).
    pub fn kind_at(&self, index: i64) -> String {
        let Some(live) = self.live_at(index) else {
            return String::new();
        };
        if live.get("pressed").is_some_and(|v| !v.is_null()) {
            return "button".to_owned();
        }
        if live.get("axis").is_some_and(|v| !v.is_null()) {
            "axis".to_owned()
        } else {
            String::new()
        }
    }

    /// `valueAt`: 1/0 for a button, the axis value for a fader.
    pub fn value_at(&self, index: i64) -> f64 {
        let Some(live) = self.live_at(index) else {
            return 0.0;
        };
        if live.get("pressed").is_some_and(|v| !v.is_null()) {
            return if truthy(live.get("pressed")) {
                1.0
            } else {
                0.0
            };
        }
        float_of(live.get("axis")).unwrap_or(0.0)
    }

    pub(super) fn say(&mut self, text: &str) {
        if text != self.fb_message {
            self.fb_message = text.to_owned();
            self.b.osc_event(&OscEvent::FeedbackMessageChanged);
        }
    }

    // --- Feedback rows (S153-S158).

    /// `_place_feedback`.
    pub(super) fn place_feedback(&mut self) {
        let rows = self.b.read_feedback();
        self.fb_actions = self.b.stateful_labels();
        let logical = if rows
            .iter()
            .any(|r| r["source"]["kind"].as_str() == Some("logical"))
        {
            self.b.logical_names()
        } else {
            Vec::new()
        };
        let targets = self.b.read_targets();
        let osc = self.b.inputs();
        self.fb_under = Vec::new();
        self.fb_loose = Vec::new();
        let action_inputs = self.b.action_inputs();
        for row in &rows {
            // `rows_for_page`: the entry and its placement.
            let mut entry = fw::entry(&obj(row));
            let under = placement(row, &action_inputs).filter(|p| osc.iter().any(|r| r.uid == *p));
            let title = feedback_title(
                row,
                under.as_deref(),
                &self.fb_actions,
                &logical,
                &targets,
                &osc,
            );
            entry["title"] = json!(title);
            entry["note"] = json!(if action_missing(row, &self.fb_actions) {
                ACTION_MISSING
            } else {
                ""
            });
            match under {
                Some(uid) => match self.fb_under.iter_mut().find(|(u, _)| *u == uid) {
                    Some((_, list)) => list.push(entry),
                    None => self.fb_under.push((uid, vec![entry])),
                },
                None => self.fb_loose.push(entry),
            }
        }
    }

    pub(super) fn feedback_row(
        &self,
        entry: &Value,
        parent: &str,
        group: &str,
        group_name: &str,
    ) -> Row {
        let mut row = Row::new(&extra_defaults());
        row.row_kind = "feedback".into();
        row.key = feedback_key(&text_of(entry.get("id")));
        row.title = text_of(entry.get("title"));
        row.subtitle = text_of(entry.get("note"));
        row.parent_key = parent.to_owned();
        row.group_key = group.to_owned();
        row.group_name = group_name.to_owned();
        row.set("enabled", json!(truthy(entry.get("enabled"))));
        row.set("feedbackId", json!(text_of(entry.get("id"))));
        row
    }

    pub(super) fn under(&self, uid: &str) -> &[Value] {
        self.fb_under
            .iter()
            .find(|(u, _)| u == uid)
            .map_or(&[][..], |(_, list)| list.as_slice())
    }

    /// `_loose_rows`: the bottom group "Feedback not tied to an input" and its rows.
    pub(super) fn loose_rows(&self, filter: &Filter) -> Vec<Row> {
        let mut entries: Vec<&Value> = self.fb_loose.iter().collect();
        if filtering(self.patterns_only, filter) {
            if self.patterns_only
                || !matches!(filter.type_filter.as_str(), "" | "all")
                || filter.ungrouped_only
                || filter.no_writer
                || filter.no_actions
            {
                return Vec::new();
            }
            entries.retain(|e| search_tags::finds(&filter.search, &text_of(e.get("title"))));
        }
        if entries.is_empty() {
            return Vec::new();
        }
        let count = entries.len();
        let mut head = Row::new(&extra_defaults());
        head.row_kind = "group".into();
        head.key = FEEDBACK_GROUP.into();
        head.title = FEEDBACK_GROUP_TITLE.into();
        head.subtitle = format!("{count} feedback row{}", if count == 1 { "" } else { "s" });
        head.group_key = FEEDBACK_GROUP.into();
        head.child_count = count as i64;
        head.set("fixedGroup", json!(true));
        let mut out = vec![head];
        out.extend(
            entries
                .iter()
                .map(|e| self.feedback_row(e, FEEDBACK_GROUP, FEEDBACK_GROUP, "")),
        );
        out
    }

    pub(super) fn stored_row(&self, row_id: &str) -> Option<Value> {
        let rows = self.b.read_feedback();
        index_of(&rows, row_id).map(|i| rows[i].clone())
    }

    /// `_refresh_editor`: after a write (Undo, another window): an unchanged draft follows
    /// the stored row; a deleted row closes the editor.
    pub(super) fn refresh_editor(&mut self) {
        if self.editor.id.is_empty() {
            return;
        }
        let Some(stored) = self.stored_row(&self.editor.id.clone()) else {
            self.end_feedback();
            return;
        };
        if self.editor.saved.as_ref() != Some(&stored) {
            if self.editor.draft == self.editor.saved {
                self.editor.draft = Some(stored.clone());
            }
            self.editor.saved = Some(stored);
        }
        self.b.osc_event(&OscEvent::FeedbackEditorChanged);
    }

    pub fn end_feedback(&mut self) {
        if self.editor.id.is_empty() && self.editor.draft.is_none() {
            return;
        }
        self.editor = Editor::default();
        self.b.osc_event(&OscEvent::FeedbackEditorChanged);
    }

    /// The editor's pickers (`_choices()`): the Rust feedback rules' lists.
    pub fn choices_json(&self) -> Value {
        let pairs = |labels: &[(&str, &str)]| -> Vec<Value> {
            labels
                .iter()
                .map(|(v, t)| json!({"value": v, "text": t}))
                .collect()
        };
        let mut targets: Vec<Value> = self
            .b
            .read_targets()
            .iter()
            .map(|t| {
                let name = text_of(t.get("name"));
                let text = if name.is_empty() {
                    format!("{}:{}", text_of(t.get("host")), text_of(t.get("port")))
                } else {
                    name
                };
                json!({"value": t.get("id").cloned().unwrap_or(Value::Null), "text": text})
            })
            .collect();
        targets.push(json!({"value": fw::REPLY, "text": fw::REPLY_LABEL}));
        let osc = self.b.osc_choices();
        let mut show_under = vec![json!({"value": "", "text": SHOW_UNDER_NONE})];
        show_under.extend(osc.iter().cloned());
        json!({
            "kinds": pairs(&fw::KIND_LABELS),
            "targets": targets,
            "types": pairs(&fw::TYPE_LABELS),
            "vjoy": self
                .b
                .vjoy_ids()
                .iter()
                .map(|i| json!({"value": i, "text": format!("vJoy {i}")}))
                .collect::<Vec<_>>(),
            "logical": self.b.logical_choices(),
            "osc": osc,
            "actions": self.b.action_choices(),
            "showUnder": show_under,
        })
    }

    /// `_editor()` with `choices` ({} with no draft).
    pub fn editor_full(&self) -> Value {
        let mut editor = self.editor_json();
        if let Some(o) = editor.as_object_mut() {
            if !o.is_empty() {
                o.insert("choices".into(), self.choices_json());
            }
        }
        editor
    }

    /// `_editor()` without `choices` (the golden file's form).
    pub fn editor_json(&self) -> Value {
        let Some(draft) = &self.editor.draft else {
            return json!({});
        };
        let entry = fw::entry(&obj(draft));
        let mut out = Map::new();
        out.insert("key".into(), json!(feedback_key(&self.editor.id)));
        out.insert("id".into(), json!(self.editor.id));
        for name in [
            "kind",
            "device",
            "input",
            "action",
            "target",
            "address",
            "min",
            "max",
            "type",
            "offValue",
            "onValue",
            "showUnder",
            "enabled",
        ] {
            out.insert(name.into(), entry[name].clone());
        }
        // The other copies a converted split box left (09 S157; OSC's editor says "(+n copies)").
        let copies = source_ids(&draft["source"]).len().saturating_sub(1);
        out.insert("copies".into(), json!(copies));
        out.insert(
            "dirty".into(),
            json!(self.editor.draft != self.editor.saved),
        );
        out.insert("error".into(), json!(self.editor.error));
        out.insert(
            "note".into(),
            json!(if action_missing(draft, &self.fb_actions) {
                ACTION_MISSING
            } else {
                ""
            }),
        );
        Value::Object(out)
    }
}
