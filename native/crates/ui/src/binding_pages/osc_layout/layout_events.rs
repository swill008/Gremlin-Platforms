// SPDX-License-Identifier: GPL-3.0-only

//! The engine's side of the OSC page: its notices and the slots that follow live values and look
//! rows up.

use gremlin_core::json_value::truthy_opt as truthy;

use super::backend::{OscBackend, OscEvent, OscInput, OscNotice, LIVE_ROLES};
use super::page::OscPage;
use super::text::{follows_press, live_fields};
use crate::binding_pages::control_layout::{ControlLayout, Res};

impl<B: OscBackend> ControlLayout<OscPage<B>> {
    /// `_row_of_key`.
    pub(super) fn row_of_key(&self, key: &str) -> Option<OscInput> {
        let item = self.item_for(key);
        self.page.osc_row(item.as_ref())
    }

    pub(super) fn rows_for(&self, keys: &[String]) -> Vec<OscInput> {
        let mut found: Vec<OscInput> = Vec::new();
        for key in keys {
            if let Some(row) = self.row_of_key(key) {
                if !found.contains(&row) {
                    found.push(row);
                }
            }
        }
        found
    }

    /// `_feedback_step`: lets one feedback edit (or its Undo) through while running.
    pub(super) fn feedback_step<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        self.page.fb_unlocked = true;
        self.page.fb_writing = true;
        let out = f(self);
        self.page.fb_unlocked = false;
        self.page.fb_writing = false;
        out
    }

    // --- Notices.

    /// Runs the handlers of the notices a call into the program caused, in order (nested).
    pub(super) fn drain_notices(&mut self) {
        loop {
            let notices = self.page.b.take_notices();
            if notices.is_empty() {
                return;
            }
            for notice in notices {
                match notice {
                    OscNotice::Modified => self.on_osc_modified(),
                    OscNotice::FeedbackChanged => self.on_feedback_changed(),
                    OscNotice::LogicalChanged => self.on_logical_changed(),
                    OscNotice::FileRead => self.on_file_read(),
                    OscNotice::Live(uid) => self.on_live(&uid),
                }
            }
        }
    }

    /// `_on_feedback_changed`.
    pub fn on_feedback_changed(&mut self) {
        if self.writing() || self.page.fb_writing {
            return;
        }
        self.rebuild();
    }

    /// `_on_logical_changed`.
    pub fn on_logical_changed(&mut self) {
        if self.writing() || self.page.fb_writing {
            return;
        }
        let any_logical = self
            .page
            .b
            .read_feedback()
            .iter()
            .any(|r| r["source"]["kind"].as_str() == Some("logical"));
        if !self.page.editor.id.is_empty() || any_logical {
            self.rebuild();
        }
    }

    /// `_on_external` (`oscDeviceModified`): an edit made in a window becomes a page Undo step.
    pub fn on_osc_modified(&mut self) {
        if self.writing() {
            return;
        }
        let (serial, label) = self.page.b.last_edit();
        if !label.is_empty() && serial != self.page.seen_edit {
            if let Some(before) = self.page.baseline.clone() {
                let after = self.page.store.memento(&self.page.b);
                if after != before {
                    self.push_external_step(before, after, &label);
                }
            }
        }
        self.page.seen_edit = serial;
        self.rebuild();
    }

    /// `_on_file_read` (`oscDeviceReloaded`).
    pub fn on_file_read(&mut self) {
        let OscPage { store, b, .. } = &mut self.page;
        store.load(b);
        self.on_reloaded();
    }

    /// `_on_live(uid)`: only that input's row changes (S141).
    pub fn on_live(&mut self, uid: &str) {
        let tapped = self.page.b.take_press(uid);
        let at = self.rows().iter().position(|r| {
            r.row_kind == "parent"
                && r.get("uid").and_then(|v| v.as_str().map(str::to_owned)) == Some(uid.to_owned())
        });
        let Some(index) = at else {
            return;
        };
        let was_pressed = self.rows()[index]
            .get("livePressed")
            .is_some_and(|v| truthy(Some(&v)));
        let fields = live_fields(self.page.b.live(uid).as_ref(), self.page.b.now());
        let osc_row = self.page.b.inputs().into_iter().find(|r| r.uid == uid);
        let mut subtitle: Option<String> = None;
        if let Some(row) = &osc_row {
            if row.is_pattern {
                // A new address may have been seen: "Pattern · N addresses seen".
                self.page.seen = self.page.b.seen_addresses();
                subtitle = Some(self.page.subtitle_of(row));
            }
        }
        let mut names: Vec<&str> = LIVE_ROLES.to_vec();
        if subtitle.is_some() {
            names.push("subtitle");
        }
        self.update_row(index, &names, |row| {
            for (name, value) in fields {
                row.set(&name, value);
            }
            if let Some(text) = subtitle {
                row.subtitle = text;
            }
        });
        self.page.stamp += 1;
        self.page.b.osc_event(&OscEvent::StampChanged);
        if let Some(row) = osc_row {
            let live = self.page.b.live(uid);
            let b = &self.page.b;
            if follows_press(&row, live.as_ref(), was_pressed, tapped, || {
                b.highlighting_free()
            }) {
                let key = self.rows()[index].key.clone();
                self.page.b.osc_event(&OscEvent::FollowInput(key));
            }
        }
    }

    // --- Undo / Redo of a feedback step work while running too (S155, S156).

    pub fn osc_undo(&mut self) -> Res<()> {
        if self.top_feedback_only(false) {
            return self.feedback_step(|e| e.undo());
        }
        self.undo()
    }

    pub fn osc_redo(&mut self) -> Res<()> {
        if self.top_feedback_only(true) {
            return self.feedback_step(|e| e.redo());
        }
        self.redo()
    }
}
