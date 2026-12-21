// SPDX-License-Identifier: GPL-3.0-only

//! The page Undo engine: the edit lock check, `apply` (one Undo step), replaying a step's links,
//! `undo` and `redo`.

use gremlin_core::event::InputType;

use super::events::{Event, Link, Step};
use super::page_error::PageError;
use super::rows::Res;
use super::rows_build::take_own_items;
use super::state::ControlLayout;
use super::traits::Page;

impl<P: Page> ControlLayout<P> {
    // --- Undo.

    /// `_refused`: the edit lock.
    pub fn refused(&mut self) -> bool {
        if self.page.edit_lock_bypassed() || !self.page.editing_locked() {
            return false;
        }
        self.emit(Event::Log(
            "info",
            "Edit refused: the profile is running".into(),
        ));
        true
    }

    /// `_apply`: `edit` runs as one Undo step named `label`. `Ok(false)`: refused (running).
    pub fn apply(&mut self, label: &str, edit: impl FnOnce(&mut P) -> Res<Vec<Link>>) -> Res<bool> {
        self.apply_engine(label, |e| edit(&mut e.page))
    }

    /// [`Self::apply`] with the whole engine in `edit`: a notice the page's own write caused
    /// (Python ran its handler inside the write) can be handled at that point, nested in the
    /// step (the OSC page's `update_settings`).
    pub fn apply_engine(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut Self) -> Res<Vec<Link>>,
    ) -> Res<bool> {
        let size = self.undo.len();
        let done = self.apply_step(label, edit)?;
        if done && !self.undo.is_empty() && (self.undo.len() != size || self.redo.is_empty()) {
            let links = self
                .undo
                .last()
                .map(|s| s.links.clone())
                .unwrap_or_default();
            self.page.announce(&links);
        }
        Ok(done)
    }

    fn apply_step(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut Self) -> Res<Vec<Link>>,
    ) -> Res<bool> {
        if self.refused() {
            return Ok(false);
        }
        let before = self.page.memento();
        let links = edit(self)?;
        let after = self.page.memento();
        if before == after && links.is_empty() {
            self.changed();
            return Ok(true);
        }
        self.undo.push(Step {
            before,
            after,
            links,
            label: label.to_owned(),
            feedback_only: false,
        });
        self.pushed += 1;
        self.just_undid = false;
        if self.undo.len() > 50 {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.changed();
        Ok(true)
    }

    fn play(&mut self, links: &[Link], reverse: bool) -> Res<()> {
        let ordered: Vec<&Link> = if reverse {
            links.iter().rev().collect()
        } else {
            links.iter().collect()
        };
        for link in ordered {
            if link.op == "input" {
                if self.page.has_profile() {
                    if let Some(key) = &link.key {
                        let side = if reverse { &link.before } else { &link.after };
                        self.page.restore_input(key, side, false)?;
                    }
                }
                continue;
            }
            self.page.play_link(link, !reverse)?;
        }
        Ok(())
    }

    /// `_replay`: `Ok(false)` when the step couldn't be played (a damaged copy).
    fn replay(&mut self, step: &Step, reverse: bool) -> Res<bool> {
        let result = (|| -> Res<()> {
            if self.page.has_profile() {
                for link in &step.links {
                    if link.op == "input" {
                        if let Some(key) = &link.key {
                            let side = if reverse { &link.before } else { &link.after };
                            self.page.restore_input(key, side, true)?;
                        }
                    }
                }
            }
            let memento = if reverse { &step.before } else { &step.after };
            self.page.restore_memento(memento)?;
            self.play(&step.links, reverse)
        })();
        match result {
            Ok(()) => Ok(true),
            Err(PageError::ProfileData(text)) => {
                self.emit(Event::Log(
                    "warning",
                    format!("Undo step not played: {text}"),
                ));
                self.emit(Event::Notify(
                    "Undo".into(),
                    "That change couldn't be put back.".into(),
                ));
                Ok(false)
            }
            Err(e) => Err(e),
        }
    }

    pub fn undo(&mut self) -> Res<()> {
        if self.undo.is_empty() || self.refused() || self.page.undo_waits(self.pane.model) {
            return Ok(());
        }
        let Some(step) = self.undo.pop() else {
            return Ok(());
        };
        let mut moved = None;
        if self.replay(&step, true)? {
            moved = Some(step.links.clone());
            self.redo.push(step);
            self.just_undid = true;
        } else {
            self.undo.push(step);
        }
        self.changed();
        if let Some(links) = moved {
            self.page.announce(&links);
        }
        Ok(())
    }

    pub fn redo(&mut self) -> Res<()> {
        if self.redo.is_empty() || self.refused() || self.page.undo_waits(self.pane.model) {
            return Ok(());
        }
        let Some(step) = self.redo.pop() else {
            return Ok(());
        };
        let mut moved = None;
        if self.replay(&step, false)? {
            moved = Some(step.links.clone());
            self.undo.push(step);
            self.just_undid = false;
        } else {
            self.redo.push(step);
        }
        self.changed();
        if let Some(links) = moved {
            self.page.announce(&links);
        }
        Ok(())
    }

    /// `_take_own_items`: drops the device's own inputs of a parent, returns their Undo copies.
    pub fn take_own_items(&mut self, kind: InputType, id: i64) -> Vec<Link> {
        take_own_items(&mut self.page, kind, id)
    }
}
