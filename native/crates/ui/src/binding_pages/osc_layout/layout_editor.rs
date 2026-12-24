// SPDX-License-Identifier: GPL-3.0-only

//! The Feedback form's editor on [`ControlLayout`] (09 S198): begin, edit, commit and discard. OK
//! is one step on the one Undo list that passes the edit lock (09 S131, S155).

use serde_json::{json, Value};

use super::backend::{OscBackend, OscEvent};
use super::page::{Editor, OscPage};
use super::text::{check_address, feedback_id, feedback_key, set_field, text_of};
use crate::binding_pages::control_layout::{ControlLayout, Res};
use crate::osc_feedback_window::Arg;

impl<B: OscBackend> ControlLayout<OscPage<B>> {
    // --- The Feedback form's editor.

    /// `beginFeedback`: opens the editor on a feedback row; {} when it is gone.
    pub fn begin_feedback(&mut self, key: &str) -> Value {
        let row_id = feedback_id(key);
        let stored = if row_id.is_empty() {
            None
        } else {
            self.page.stored_row(&row_id)
        };
        let Some(stored) = stored else {
            self.page.end_feedback();
            return json!({});
        };
        self.page.editor = Editor {
            id: row_id,
            saved: Some(stored.clone()),
            draft: Some(stored),
            error: String::new(),
        };
        self.page.fb_actions = self.page.b.stateful_labels();
        self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
        self.page.editor_json()
    }

    /// `setFeedbackField`: changes one field of the draft; "" or why it was refused.
    pub fn set_feedback_field(
        &mut self,
        name: &str,
        value: &Arg,
    ) -> Result<String, crate::py_value::NumberError> {
        let Some(draft) = self.page.editor.draft.clone() else {
            return Ok("No feedback row is open, so there's nothing to change.".to_owned());
        };
        let mut draft = draft;
        let why = set_field(&self.page.b, &mut draft, name, value)?;
        if why.is_empty() {
            self.page.editor.draft = Some(draft);
        }
        self.page.editor.error.clone_from(&why);
        self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
        Ok(why)
    }

    pub fn feedback_dirty(&self) -> bool {
        self.page.editor.draft.is_some() && self.page.editor.draft != self.page.editor.saved
    }

    /// `commitFeedback`: writes the draft as one Undo step; true when written or when nothing
    /// changed.
    pub fn commit_feedback(&mut self) -> Res<bool> {
        let Some(draft) = self.page.editor.draft.clone() else {
            return Ok(false);
        };
        if self.page.editor.draft == self.page.editor.saved {
            return Ok(true);
        }
        let why = check_address(
            |a| self.page.b.check_pattern(a),
            &text_of(draft.get("address")),
        );
        if !why.is_empty() {
            self.page.editor.error = why;
            self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
            return Ok(false);
        }
        let new = draft;
        let key = feedback_key(&self.page.editor.id);
        let wrote = self.edit_row(&key, "Edit Feedback", move |_, rows, index| {
            rows[index] = new;
            "done".to_owned()
        })?;
        if wrote.is_empty() {
            if self.page.stored_row(&self.page.editor.id.clone()).is_none() {
                self.page.say("That feedback row isn't there anymore.");
                self.page.end_feedback();
            }
            return Ok(false);
        }
        let stored = self.page.stored_row(&self.page.editor.id.clone());
        self.page.editor.saved.clone_from(&stored);
        self.page.editor.draft = stored;
        self.page.editor.error = String::new();
        self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
        Ok(true)
    }

    pub fn discard_feedback(&mut self) {
        let Some(saved) = self.page.editor.saved.clone() else {
            return;
        };
        self.page.editor.draft = Some(saved);
        self.page.editor.error = String::new();
        self.page.b.osc_event(&OscEvent::FeedbackEditorChanged);
    }

    pub fn end_feedback(&mut self) {
        self.page.end_feedback();
    }
}
