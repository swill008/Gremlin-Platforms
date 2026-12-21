// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page's Feedback rows: each edit is a page Undo step and works while running.

use gremlin_core::json_value::truthy_opt as truthy;
use serde_json::{json, Value};

use super::backend::OscBackend;
use super::page::OscPage;
use super::page_trait::index_of;
use super::text::{feedback_id, feedback_key, text_of};
use crate::binding_pages::control_layout::{ControlLayout, Raise, Res};
use crate::osc_feedback_window as fw;

impl<B: OscBackend> ControlLayout<OscPage<B>> {
    // --- Feedback rows (S153-S156): each edit is a page Undo step and works while running.

    /// `_apply_feedback`: `change(rows)` edits the stored rows in place and returns what to hand
    /// back ("": nothing to write).
    fn apply_feedback(
        &mut self,
        label: &str,
        change: impl FnOnce(&B, &mut Vec<Value>) -> String,
    ) -> Res<String> {
        let top = self.pushed();
        let mut result: Option<String> = None;
        let outcome = self.feedback_step(|e| {
            e.apply_engine(label, |e| {
                let mut rows = e.page.b.read_feedback();
                let out = change(&e.page.b, &mut rows);
                if !out.is_empty() {
                    e.page
                        .b
                        .write_feedback(&rows)
                        .map_err(|m| Raise::new("OSError", &m))?;
                    e.drain_notices();
                }
                result = Some(out);
                Ok(Vec::new())
            })
        });
        match outcome {
            Err(e) if e.kind == "OSError" => {
                self.page
                    .say(&gremlin_core::stores::last_write_failure_notice());
                self.rebuild();
                return Ok(String::new());
            }
            Err(e) => return Err(e),
            Ok(_) => {}
        }
        if self.pushed() != top {
            self.mark_top_feedback_only();
        }
        Ok(result.unwrap_or_default())
    }

    fn add_row(&mut self, row: &Value, label: &str) -> Res<String> {
        let mut cleaned = self.page.b.clean_row(row);
        let id = self.page.b.new_id();
        cleaned["id"] = json!(id);
        let stored = cleaned.clone();
        let new_id = self.apply_feedback(label, move |_, rows| {
            rows.push(stored);
            id
        })?;
        Ok(if new_id.is_empty() {
            String::new()
        } else {
            feedback_key(&new_id)
        })
    }

    /// `addFeedback`: its value back to the sender, at its own address (a pattern input:
    /// /gremlin/feedback, S149). The new row's key, "" when refused.
    pub fn add_feedback(&mut self, parent: &str) -> Res<String> {
        let Some(osc_row) = self.row_of_key(parent) else {
            return Ok(String::new());
        };
        let mut row = self.page.b.new_row();
        row["source"] = json!({"kind": "osc_input", "device": null, "input": osc_row.uid});
        row["target"] = json!(fw::REPLY);
        row["address"] = json!(if osc_row.is_pattern {
            "/gremlin/feedback".to_owned()
        } else {
            osc_row.label.clone()
        });
        self.page.say("");
        self.add_row(&row, &format!("Add Feedback to {}", osc_row.label))
    }

    /// `addCompanionFeedback`: Companion Key text ("text") or Key color ("color") for an
    /// input. The new row's key or "".
    pub fn add_companion_feedback(&mut self, parent: &str, kind: &str) -> Res<String> {
        let osc_row = self.row_of_key(parent);
        let template = match kind {
            "text" => Some("companion_text"),
            "color" => Some("companion_color"),
            _ => None,
        };
        let (Some(osc_row), Some(template)) = (osc_row, template) else {
            return Ok(String::new());
        };
        let found = match self.page.b.companion_target() {
            Ok(id) => id,
            Err(_) => {
                self.page
                    .say(&gremlin_core::stores::last_write_failure_notice());
                return Ok(String::new());
            }
        };
        let mut row = match self.page.b.template_row(template, &found) {
            Ok(row) => row,
            Err(why) => {
                self.page.say(&why);
                return Ok(String::new());
            }
        };
        row["source"] = json!({"kind": "osc_input", "device": null, "input": osc_row.uid});
        let word = if kind == "text" {
            "Key text"
        } else {
            "Key color"
        };
        let key = self.add_row(&row, &format!("Add Companion {word} to {}", osc_row.label))?;
        if !key.is_empty() {
            let note = self.page.b.key_note();
            self.page.say(&note);
        }
        Ok(key)
    }

    pub(super) fn edit_row(
        &mut self,
        key: &str,
        label: &str,
        edit: impl FnOnce(&B, &mut Vec<Value>, usize) -> String,
    ) -> Res<String> {
        let row_id = feedback_id(key);
        let stored = if row_id.is_empty() {
            None
        } else {
            self.page.stored_row(&row_id)
        };
        let Some(stored) = stored else {
            return Ok(String::new());
        };
        let label = format!("{label} \u{b7} {}", text_of(stored.get("address")));
        self.apply_feedback(&label, move |b, rows| match index_of(rows, &row_id) {
            Some(index) => edit(b, rows, index),
            None => String::new(),
        })
    }

    pub fn set_feedback_enabled(&mut self, key: &str, on: bool) -> Res<bool> {
        let word = if on { "On" } else { "Off" };
        self.edit_row(key, &format!("Turn Feedback {word}"), |_, rows, index| {
            if truthy(rows[index].get("enabled")) == on {
                return String::new();
            }
            rows[index]["enabled"] = json!(on);
            "done".to_owned()
        })?;
        let stored = self.page.stored_row(&feedback_id(key));
        Ok(stored.is_some_and(|s| truthy(s.get("enabled")) == on))
    }

    /// `duplicateFeedback`: a copy (new id) right after the row; its key or "".
    pub fn duplicate_feedback(&mut self, key: &str) -> Res<String> {
        let new_id = self.edit_row(key, "Duplicate Feedback", move |b, rows, index| {
            let id = b.new_id();
            let mut twin = rows[index].clone();
            twin["id"] = json!(id);
            rows.insert(index + 1, twin);
            id
        })?;
        Ok(if new_id.is_empty() {
            String::new()
        } else {
            feedback_key(&new_id)
        })
    }

    pub fn delete_feedback(&mut self, key: &str) -> Res<bool> {
        let id = feedback_id(key);
        if !id.is_empty() && id == self.page.editor.id {
            self.page.end_feedback();
        }
        let done = self.edit_row(key, "Delete Feedback", |_, rows, index| {
            rows.remove(index);
            "done".to_owned()
        })?;
        Ok(!done.is_empty())
    }
}
