// SPDX-License-Identifier: GPL-3.0-only

//! A box's settings dialog drafts one box (05 S21, S63): the dialog edits a copy of the box's
//! settings, and nothing reaches the box until OK ([`ProfileModel::commit_box_draft`]), which
//! writes only the settings (`flow::with_settings`, through `set_box_settings`). OK is refused
//! when the box's inputs changed while the dialog was open (16 S87; 05 S194); a place is not part
//! of what is compared, so moving boxes never makes OK fail (16 S53, S98).

use std::collections::{BTreeSet, HashSet};
use std::result::Result;

use super::*;
use crate::action_registry;
use crate::flow::{self, FlowGraph};

/// The sentence for a draft that is no longer open (today's text).
const DRAFT_CLOSED: &str = "That action editor copy is closed.";
/// The sentence for an id that is no box of the library.
const NO_BOX: &str = "That box isn't in the profile.";

/// One open settings dialog's copy of a box's settings.
#[derive(Debug, Clone)]
struct BoxDraft {
    id: DraftId,
    box_id: String,
    /// The settings the dialog shows: the box without its place, connections and lane.
    settings: Element,
    /// What the box's inputs were when the dialog opened ([`fingerprint`]).
    base: String,
}

/// The open box drafts, oldest first: one per open settings dialog.
#[derive(Debug, Clone, Default)]
pub struct BoxDrafts {
    open: Vec<BoxDraft>,
    /// The number of the newest draft; numbers start at 1 (0 is no draft, 3.10's control box).
    newest: u64,
    /// The control box dialogs (16 S85; USER 1 a)) that hold edits not applied, each named by
    /// its dialog model ([`ProfileModel::set_held_edits`]).
    held: BTreeSet<u64>,
}

impl DraftId {
    /// The draft as QML holds it.
    pub fn number(self) -> u64 {
        self.0
    }

    /// The draft QML names by its number.
    pub fn from_number(n: u64) -> Self {
        Self(n)
    }
}

/// What an open draft is compared with (16 S87, S98; today's rule): every input whose starts
/// reach the box, and every box those inputs' starts reach (the box itself when no start reaches
/// it), each with its connections and lane, without its place.
fn fingerprint(model: &ProfileModel, box_id: &str) -> String {
    let graph = FlowGraph::of(&model.doc);
    let reaching: HashSet<String> = graph
        .starts_reaching(box_id)
        .into_iter()
        .map(|s| s.start)
        .collect();
    let inputs: Vec<&Input> = model
        .doc
        .inputs
        .iter()
        .filter(|i| i.bindings.iter().any(|b| reaching.contains(&b.id)))
        .collect();
    let mut from: Vec<&str> = inputs
        .iter()
        .flat_map(|i| i.bindings.iter().map(|b| b.id.as_str()))
        .collect();
    from.push(box_id);
    let mut chunks: Vec<String> = inputs
        .iter()
        .map(|i| actions::et_tostring(&flow::strip_places(&input_element(i))))
        .collect();
    chunks.extend(
        graph
            .reach(&from)
            .iter()
            .filter_map(|id| model.doc.action(id))
            .map(|a| actions::et_tostring(&flow::strip_places(a))),
    );
    chunks.join("\n")
}

impl ProfileModel {
    fn box_draft(&self, draft: DraftId) -> Option<&BoxDraft> {
        self.box_drafts.open.iter().find(|d| d.id == draft)
    }

    /// Opens a settings dialog's draft of a box: a copy of its settings (05 S21, S63). It changes
    /// nothing in the profile (04 S9). Undo and Redo wait while a draft is open (16 S84).
    pub fn open_box_draft(&mut self, box_id: &str) -> Result<DraftId, Refusal> {
        let Some(action) = self.doc.action(box_id) else {
            return Err(Refusal(NO_BOX.to_owned()));
        };
        let settings = flow::settings_of(action);
        let base = fingerprint(self, box_id);
        self.box_drafts.newest += 1;
        let id = DraftId(self.box_drafts.newest);
        self.box_drafts.open.push(BoxDraft {
            id,
            box_id: box_id.to_owned(),
            settings,
            base,
        });
        self.set_settings_open(true);
        Ok(id)
    }

    /// The settings a draft holds now; None for a draft that isn't open.
    pub fn draft_settings(&self, draft: DraftId) -> Option<&Element> {
        self.box_draft(draft).map(|d| &d.settings)
    }

    /// The dialog's edit: the draft takes these settings (a place, connections or lane in them
    /// are not settings and are dropped). Nothing reaches the box until OK (05 S21).
    pub fn set_draft_settings(&mut self, draft: DraftId, settings: Element) {
        if let Some(open) = self.box_drafts.open.iter_mut().find(|d| d.id == draft) {
            open.settings = flow::settings_of(&settings);
        }
    }

    /// OK: the draft's settings go onto the box and the draft closes (05 S22). `Ok(false)` when
    /// the settings are the box's already: nothing changes, so `record_step` makes no step
    /// (05 S24). When the new settings give the box fewer points (the Chain's `steps`, Hat as
    /// Buttons' 4-way), the connections of the points that went are removed too (16 S23).
    ///
    /// Refused, with the draft left open: while the profile is running (04 S49); with
    /// [`DRAFT_OUTDATED`] when the box's inputs changed since the dialog opened (16 S87; places
    /// don't count, 16 S53); and for a draft that isn't open.
    pub fn commit_box_draft(&mut self, draft: DraftId) -> Result<bool, Refusal> {
        self.commit_box_drafts(&[draft])
    }

    /// OK of several drafts as one write (the several-box window, 16 S83, S328; contract 3.9):
    /// every draft is checked first ([`DRAFT_OUTDATED`], 16 S87), then each is written as
    /// [`Self::commit_box_draft`] writes one. So a draft's write never makes the next draft look
    /// outdated when their boxes share a start (each one's inputs hold the other box). `Ok(true)`
    /// when any box changed. Refused before anything is written, every draft left open.
    pub fn commit_box_drafts(&mut self, drafts: &[DraftId]) -> Result<bool, Refusal> {
        if self.refuse_edit() {
            return Err(Refusal::running());
        }
        for draft in drafts {
            let Some(open) = self.box_draft(*draft) else {
                return Err(Refusal(DRAFT_CLOSED.to_owned()));
            };
            if fingerprint(self, &open.box_id) != open.base {
                return Err(Refusal(DRAFT_OUTDATED.to_owned()));
            }
        }
        let mut changed = false;
        for draft in drafts {
            changed |= self.write_box_draft(*draft)?;
        }
        Ok(changed)
    }

    /// One checked draft onto its box, and the draft closed (the rest of OK, 05 S22, 16 S23).
    fn write_box_draft(&mut self, draft: DraftId) -> Result<bool, Refusal> {
        let Some(open) = self.box_draft(draft).cloned() else {
            return Err(Refusal(DRAFT_CLOSED.to_owned()));
        };
        let outdated = || Refusal(DRAFT_OUTDATED.to_owned());
        let Some(action) = self.doc.action(&open.box_id).cloned() else {
            return Err(outdated());
        };
        let now = actions::et_tostring(&flow::settings_of(&action));
        if now == actions::et_tostring(&open.settings) {
            self.close_box_draft(draft);
            return Ok(false);
        }
        let kind = action.attribute("type").unwrap_or_default();
        let after = flow::with_settings(&action, &open.settings);
        let kept: HashSet<String> = action_registry::point_names(kind, &after)
            .into_iter()
            .collect();
        let gone: Vec<String> = flow::connections_of(&action)
            .into_iter()
            .filter(|c| !kept.contains(&c.point))
            .map(|c| c.id)
            .collect();
        self.set_box_settings(&open.box_id, &open.settings)?;
        for connection in &gone {
            let still_there = self
                .doc
                .action(&open.box_id)
                .is_some_and(|a| flow::connections_of(a).iter().any(|c| c.id == *connection));
            if still_there {
                self.disconnect(connection)?;
            }
        }
        self.close_box_draft(draft);
        Ok(true)
    }

    /// Cancel, or the dialog closed: the draft goes and the profile is exactly as before the
    /// dialog opened (05 S27).
    pub fn discard_box_draft(&mut self, draft: DraftId) {
        self.close_box_draft(draft);
    }

    fn close_box_draft(&mut self, draft: DraftId) {
        self.box_drafts.open.retain(|d| d.id != draft);
        self.set_settings_open(!self.box_drafts.open.is_empty());
    }

    /// A box's settings dialog has edits not applied (13 S58 (4), S68 `settings_open`; 05 S21,
    /// S26: closing asks first; 15 S9 PLG-PANE-CHECK; 16 S85): an open draft whose settings differ
    /// from its box's, or a control box dialog that holds edits ([`Self::set_held_edits`]). The
    /// one fact every reader asks: the editor's leave check, the Sensitivity window's Save, the
    /// plugin Applier and the control API's writes.
    pub fn settings_have_edits(&self) -> bool {
        !self.box_drafts.held.is_empty() || self.box_drafts_have_edits()
    }

    /// A box's or the control box's settings dialog is open, with edits or not (05 S36: Undo and
    /// Redo wait while one is open; 16 S84). Not [`Self::settings_have_edits`]: a dialog open
    /// with nothing changed yet holds Undo too, and refuses no write. The pages' Undo bar says
    /// why Undo is greyed from it; the profile's owner tells both turns with one notice.
    pub fn settings_open(&self) -> bool {
        self.settings_open
    }

    /// The control box dialog `holder` (16 S85: it keeps its changes until OK; USER 1 a)) holds
    /// edits not applied (`held`), or holds none (its edits were dropped, or it closed).
    pub fn set_held_edits(&mut self, holder: u64, held: bool) {
        if held {
            self.box_drafts.held.insert(holder);
        } else {
            self.box_drafts.held.remove(&holder);
        }
    }

    /// True when an open draft's settings differ from its box's. A draft whose box is gone has
    /// nothing to apply.
    fn box_drafts_have_edits(&self) -> bool {
        self.box_drafts.open.iter().any(|d| {
            self.doc.action(&d.box_id).is_some_and(|a| {
                actions::et_tostring(&flow::settings_of(a)) != actions::et_tostring(&d.settings)
            })
        })
    }

    /// The box a draft edits.
    pub fn draft_box(&self, draft: DraftId) -> Option<&str> {
        self.box_draft(draft).map(|d| d.box_id.as_str())
    }

    /// The input an editor works for: `Input(key)` that input; `Draft(d)` the input of the first
    /// start that reaches the draft's box (16 S6: its input type is what reaches the box). None
    /// when no start reaches the box (it has only its `<lane>`), or the draft or the input is
    /// gone.
    pub fn item_input(&self, item: &ItemRef) -> Option<&Input> {
        match item {
            ItemRef::Input(key) => self.input(key),
            ItemRef::Draft(draft) => {
                let box_id = self.draft_box(*draft)?;
                let start = FlowGraph::of(&self.doc)
                    .starts_reaching(box_id)
                    .into_iter()
                    .next()?;
                self.inputs()
                    .find(|i| i.bindings.iter().any(|b| b.id == start.start))
            }
        }
    }

    /// The boxes open settings dialogs edit: a save leaves them in the open profile (05 S34).
    pub fn draft_held(&self) -> HashSet<String> {
        self.box_drafts
            .open
            .iter()
            .map(|d| d.box_id.clone())
            .collect()
    }

    /// Puts back the open drafts `change` kept (a failed change); the held control box edits
    /// are the dialogs' own and stay as they are.
    pub(super) fn put_box_drafts(&mut self, drafts: BoxDrafts) {
        let held = std::mem::take(&mut self.box_drafts.held);
        self.box_drafts = BoxDrafts { held, ..drafts };
        self.set_settings_open(!self.box_drafts.open.is_empty());
    }

    /// The drafts that match their box's inputs now: the start of keeping drafts current
    /// through a change the person made elsewhere that must not make OK fail (a mode rename, a
    /// save's pruning).
    pub(super) fn drafts_current(&self) -> Vec<DraftId> {
        self.box_drafts
            .open
            .iter()
            .filter(|d| fingerprint(self, &d.box_id) == d.base)
            .map(|d| d.id)
            .collect()
    }

    /// The end of keeping drafts current: a draft that matched its box's inputs before still
    /// matches after, so OK isn't refused for it.
    pub(super) fn keep_drafts_current(&mut self, current: &[DraftId]) {
        let bases: Vec<(DraftId, String)> = current
            .iter()
            .filter_map(|id| {
                let d = self.box_draft(*id)?;
                Some((*id, fingerprint(self, &d.box_id)))
            })
            .collect();
        for (id, base) in bases {
            if let Some(d) = self.box_drafts.open.iter_mut().find(|d| d.id == id) {
                d.base = base;
            }
        }
    }

    /// A mode renamed (04 S44): the settings every open dialog holds follow it as the boxes do
    /// (`rename_box` is the change the rename made to every box of the library), so OK writes the
    /// new name, not the old one.
    pub(super) fn rename_mode_in_box_drafts(&mut self, rename_box: &dyn Fn(&mut Element)) {
        for draft in &mut self.box_drafts.open {
            rename_box(&mut draft.settings);
        }
    }

    /// Each open dialog's box settings as they are now (for `drafts_follow_boxes`); a draft whose
    /// box is gone is left out.
    pub(super) fn draft_boxes_shown(&self) -> Vec<(DraftId, Element)> {
        self.box_drafts
            .open
            .iter()
            .filter_map(|d| Some((d.id, flow::settings_of(self.doc.action(&d.box_id)?))))
            .collect()
    }

    /// After boxes were put back as they were (the Undo of a mode rename, 04 S44): a dialog that
    /// showed its box's settings as `shown` holds them as the box holds them now; one with edits
    /// of its own keeps them, as a box edited since a rename keeps its own on that Undo.
    pub(super) fn drafts_follow_boxes(&mut self, shown: &[(DraftId, Element)]) {
        for (id, was) in shown {
            let Some(at) = self.box_drafts.open.iter().position(|d| d.id == *id) else {
                continue;
            };
            let draft = &self.box_drafts.open[at];
            if draft.settings != *was {
                continue;
            }
            if let Some(action) = self.doc.action(&draft.box_id) {
                self.box_drafts.open[at].settings = flow::settings_of(action);
            }
        }
    }
}

#[cfg(test)]
mod tests;
