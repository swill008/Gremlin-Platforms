// SPDX-License-Identifier: GPL-3.0-only

//! The one Undo list for the person's own binding edits (16 S88-S91; 05 S35-S37, S127; 06 S83):
//! owned by the open profile and shared by the Binding Flow Editor and the four binding pages, so
//! Ctrl+Z in any of them takes back the newest step made in any. A step is a model step (the
//! inputs and boxes an edit changed, `undo_record.rs`), a page's own layout step, which the page
//! puts back through the restore it registered, or both made in one gesture (a page's Delete:
//! its layout and the profile's inputs). The program-driven lists (the control API's
//! journal, the plugin Applier, Search's fix, Manage Modes) stay apart and never push here (16 S90).
//!
//! The list keeps [`BINDING_UNDO_STEPS`]; a new step clears Redo; another profile opened is a new
//! model, so its list starts empty (05 S37). While a settings dialog is open Undo and Redo wait
//! (16 S84); while the profile is running only a move of boxes and the OSC page's feedback steps
//! play (04 S49, 16 S93). One gesture is one step: the window or page that owns it calls
//! `record_step` (or `record_step_with_page`), and a `record_step` inside another one (or inside
//! the program-driven lists' `capture_change`) makes no step of its own (16 S89, S90).

use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Weak};

use serde_json::Value;

use crate::profile_xml::{Element, Profile};

use super::refusal::Refusal;
use super::undo_record::{rename_in, DeleteChanges, ModelChange, NotPlayed, Play};
use super::ProfileModel;

/// Steps the list keeps (16 S91).
pub const BINDING_UNDO_STEPS: usize = 50;

/// A step that can't be played (what it changed was changed since, or its page can't put it back):
/// today's words of the pages' Undo (06 S83: everything is left as it was).
pub const CANT_PUT_BACK: &str = "That change couldn't be put back.";

/// Where a step was made.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
pub enum StepPlace {
    FlowEditor,
    DeviceBindings,
    Keyboard,
    LogicalDevice,
    Osc,
}

impl StepPlace {
    /// The window's or page's name, as a label says where its step was made.
    pub fn words(self) -> &'static str {
        match self {
            Self::FlowEditor => "Binding Flow Editor",
            Self::DeviceBindings => "Device Bindings",
            Self::Keyboard => "Keyboard",
            Self::LogicalDevice => "Logical Device",
            Self::Osc => "OSC",
        }
    }
}

/// Wiring: boxes, connections and starts added, removed or reordered. Settings: a box's settings
/// (a dialog's OK), a Note, Treat as. Move: places only (a drag, Tidy, Align, Distribute: 16 S93,
/// S100; 04 S49), the one kind that runs while the profile is running. A page's own layout step is
/// not a `StepKind`: it comes through [`ProfileModel::push_page_step`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepKind {
    Wiring,
    Settings,
    Move,
}

/// What an Undo or Redo played: a model step, or a step with a page part its page put back (a
/// page step, or a profile change and a page's layout made together).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UndoOutcome {
    /// The profile's inputs and boxes only.
    Model,
    /// The page of `place` was handed its part. The profile may have changed too (a combined
    /// step, [`ProfileModel::record_step_with_page`]): whatever shows the profile refreshes as
    /// after [`Model`](Self::Model), not only the page.
    Page { place: StepPlace },
}

/// Puts a page's state back from a step's `before` (Undo) or `after` (Redo). It runs while the
/// model is held (under the lock of whoever holds it), so it must not call back into the model
/// and must take no lock: it hands the state to the page's own thread and queues a redraw.
pub type PageRestore = Box<dyn FnMut(&Value) + Send>;

/// A page's own part of a step: its layout before and after, put back through the page's restore.
#[derive(Clone, Debug, PartialEq)]
pub struct PagePart {
    /// The device whose layout it is (Device Bindings holds one per device); None on a page with
    /// one layout (Keyboard, Logical Device, OSC). A Discard of one device forgets only its parts
    /// (06 S83).
    pub device: Option<String>,
    /// The modes it names (16 S91: a step naming a deleted mode goes).
    pub modes: Vec<String>,
    pub before: Value,
    pub after: Value,
}

impl PagePart {
    /// It is `device`'s layout; every part is when `device` is None.
    fn is_layout_of(&self, device: Option<&str>) -> bool {
        device.is_none_or(|d| self.device.as_deref() == Some(d))
    }

    /// `before` when `back` (what Undo puts back), else `after`.
    fn side(&self, back: bool) -> &Value {
        if back {
            &self.before
        } else {
            &self.after
        }
    }
}

/// A page part whose page has no restore registered: nothing is played (06 S83).
fn no_restore(place: StepPlace) -> NotPlayed {
    NotPlayed {
        why: format!("the {} page can't put it back", place.words()),
        refusal: Refusal(CANT_PUT_BACK.to_owned()),
        stays: false,
    }
}

/// What one step puts back.
pub(super) enum Change {
    Model {
        kind: StepKind,
        change: Box<ModelChange>,
        /// The page's layout changed in the same gesture ([`ProfileModel::record_step_with_page`]).
        page: Option<PagePart>,
    },
    Page {
        part: PagePart,
        passes_lock: bool,
    },
}

/// One named step.
pub(super) struct Step {
    pub(super) label: String,
    pub(super) place: StepPlace,
    pub(super) change: Change,
}

impl Step {
    /// It names `mode`: a step naming a deleted mode goes (16 S91).
    fn names(&self, mode: &str) -> bool {
        let (own, page) = match &self.change {
            Change::Model { change, page, .. } => (change.modes(), page.as_ref()),
            Change::Page { part, .. } => (part.modes.as_slice(), None),
        };
        let page = page.map_or(&[][..], |p| p.modes.as_slice());
        own.iter().chain(page).any(|m| m == mode)
    }

    /// The step after the mode `mode` was deleted (see
    /// [`ProfileModel::forget_mode_in_binding_steps`]); None when it goes. `now`: the side of its
    /// change the profile is at (true: `before`, a Redo step).
    fn without_mode(
        mut self,
        mode: &str,
        now: bool,
        met: &Profile,
        changed: &DeleteChanges,
    ) -> Option<Self> {
        let names = self.names(mode);
        match self.change {
            Change::Page { .. } => (!names).then_some(self),
            Change::Model {
                kind,
                mut change,
                page,
            } => {
                let page = page.filter(|p| !p.modes.iter().any(|m| m == mode));
                if change.forget_mode(mode, now, met, changed) {
                    self.change = Change::Model { kind, change, page };
                    return Some(self);
                }
                // A box the delete took, or nothing of the profile part left: the page part, if
                // one is left and the delete took no box, is the step.
                match page {
                    Some(part) if change.is_empty() => {
                        self.change = Change::Page {
                            part,
                            passes_lock: false,
                        };
                        Some(self)
                    }
                    _ => None,
                }
            }
        }
    }

    /// This step's profile part played on `profile` (`back`: its Undo), for the steps older than
    /// it on the list (they meet the profile it leaves).
    fn play_on(&self, profile: &mut Profile, back: bool) {
        if let Change::Model { change, .. } = &self.change {
            change.put_on(profile, back);
        }
    }

    /// A page's own step made on `place`, of `device`'s layout (any layout when None).
    fn is_page_step_of(&self, place: StepPlace, device: Option<&str>) -> bool {
        self.place == place
            && matches!(&self.change, Change::Page { part, .. } if part.is_layout_of(device))
    }

    /// The edit lock lets it through (04 S49): a move of boxes, an OSC feedback step.
    fn passes_lock(&self) -> bool {
        match &self.change {
            Change::Model { kind, .. } => *kind == StepKind::Move,
            Change::Page { passes_lock, .. } => *passes_lock,
        }
    }

    /// Its label as `shown_in` shows it: where it was made when that is another window or page.
    fn label_in(&self, shown_in: StepPlace) -> String {
        if self.place == shown_in {
            self.label.clone()
        } else {
            format!("{} ({})", self.label, self.place.words())
        }
    }
}

/// A list of steps kept outside the profile (the control API's journal, 13 S70) that holds
/// steps of a model: the one owner of mode renames and deletes (the lead, review-undo-four S2)
/// tells it of each, whatever made it (Manage Modes' window, the API, a plugin), after the
/// person's own list followed. `profile` is the model's id: a list judges only its steps of it.
pub trait OutsideSteps: Send + Sync {
    /// The mode `old` is now `new`: the steps follow it (their keys, inputs, boxes, modes).
    fn mode_renamed(&self, profile: u64, old: &str, new: &str);
    /// The mode `mode` was deleted: `judge` rules on the steps, by the person's list's rule.
    fn mode_deleted(&self, profile: u64, mode: &str, judge: &DeleteJudge<'_>);
}

/// The person's list's rule for steps after a mode delete (16 S91, 04 S46; review-c-cleanup
/// SF1, SF2), for a list kept outside the profile: [`DeleteJudge::judge`].
pub struct DeleteJudge<'a> {
    mode: &'a str,
    /// The profile right after the delete.
    start: &'a Profile,
    changed: &'a DeleteChanges,
}

impl DeleteJudge<'_> {
    /// Rules on one list's changes, newest first (`redo`: a Redo list, whose profile is at each
    /// change's `before`): each change loses the parts it can't play, and the answer says
    /// whether each stays. A step without a change (None) stays as it is. Each staying change is
    /// played on a copy of the profile for the older ones, as for the person's list.
    pub fn judge(&self, changes: Vec<Option<&mut ModelChange>>, redo: bool) -> Vec<bool> {
        let mut met = Profile {
            inputs: self.start.inputs.clone(),
            library: self.start.library.clone(),
            ..Profile::default()
        };
        changes
            .into_iter()
            .map(|change| {
                let Some(change) = change else {
                    return true;
                };
                let stays = change.forget_mode(self.mode, redo, &met, self.changed);
                if stays {
                    change.put_on(&mut met, !redo);
                }
                stays
            })
            .collect()
    }
}

/// The list: Undo and Redo steps, newest last, and each page's restore.
#[derive(Default)]
pub struct BindingUndo {
    pub(super) undo: Vec<Step>,
    pub(super) redo: Vec<Step>,
    /// The newest thing done to the list was an Undo ("Undone: …").
    pub(super) just_undid: bool,
    pub(super) restores: HashMap<StepPlace, PageRestore>,
    /// A change is being captured (`record_step`, `capture_change`): a `record_step` inside it
    /// makes no step of its own.
    pub(super) capturing: Arc<AtomicBool>,
    /// S2: the list kept outside the profile that holds steps of this model (the control API's
    /// journal): told of every mode renamed or deleted, whichever window or call did it.
    pub(super) outside: Option<Weak<dyn OutsideSteps>>,
}

impl BindingUndo {
    /// A new step: Redo is cleared, the oldest goes past [`BINDING_UNDO_STEPS`].
    pub(super) fn push(&mut self, step: Step) {
        // The one push of a new step (record_step, record_step_with_page, push_page_step): a
        // step has a name, or Undo reads "Undo " and the bar "Last change: " (the lead: an
        // empty name is refused in debug).
        debug_assert!(
            !step.label.trim().is_empty(),
            "an Undo step needs a name ({} step)",
            step.place.words()
        );
        self.redo.clear();
        self.undo.push(step);
        if self.undo.len() > BINDING_UNDO_STEPS {
            self.undo.remove(0);
        }
        self.just_undid = false;
    }

    /// Drops the steps `keep` refuses from Undo and Redo. "Undone: …" no longer names the step
    /// that was undone last once that step goes.
    fn drop_steps(&mut self, keep: impl Fn(&Step) -> bool) {
        if self.redo.last().is_some_and(|s| !keep(s)) {
            self.just_undid = false;
        }
        self.undo.retain(&keep);
        self.redo.retain(&keep);
    }

    fn last_change(&self, name: impl Fn(&Step) -> String) -> Option<String> {
        match (self.just_undid, self.redo.last(), self.undo.last()) {
            (true, Some(step), _) => Some(format!("Undone: {}", name(step))),
            (_, _, Some(step)) => Some(format!("Last change: {}", name(step))),
            _ => None,
        }
    }
}

impl ProfileModel {
    /// A page's own layout step (groups, order, names; the OSC page's address and settings): its
    /// before and after. `device`: the device whose layout it is, as [`PagePart::device`] (None on
    /// a page with one layout). `passes_lock`: the OSC page's feedback steps, the one page step
    /// the edit lock lets through (04 S49). A change to nothing makes no step (06 S83).
    #[allow(clippy::too_many_arguments)]
    pub fn push_page_step(
        &mut self,
        place: StepPlace,
        device: Option<String>,
        label: &str,
        modes: Vec<String>,
        before: Value,
        after: Value,
        passes_lock: bool,
    ) {
        if before == after {
            return;
        }
        self.binding_undo.push(Step {
            label: label.to_owned(),
            place,
            change: Change::Page {
                part: PagePart {
                    device,
                    modes,
                    before,
                    after,
                },
                passes_lock,
            },
        });
    }

    /// S2: the list kept outside the profile that holds steps of this model (the control API's
    /// journal, set when it takes a step from it) is told of every mode renamed or deleted from
    /// now on ([`OutsideSteps`]). A model it never took a step from has none.
    pub fn watch_outside_steps(&mut self, list: Weak<dyn OutsideSteps>) {
        self.binding_undo.outside = Some(list);
    }

    /// Who puts a page's state back: the page registers its restore with each step it makes with
    /// a page part, before [`push_page_step`](Self::push_page_step) or
    /// [`record_step_with_page`](Self::record_step_with_page); the newest one of a place stands
    /// (None takes it away). Another profile opened is a new model with an empty list and no
    /// restores. A step whose page part's place has none can't be played and is dropped. Undo
    /// and Redo call it with the part's `before` or `after`, whichever window pressed Ctrl+Z
    /// (16 S88); see [`PageRestore`] for what it may do.
    pub fn set_page_restore(&mut self, place: StepPlace, restore: Option<PageRestore>) {
        match restore {
            Some(restore) => {
                self.binding_undo.restores.insert(place, restore);
            }
            None => {
                self.binding_undo.restores.remove(&place);
            }
        }
    }

    /// Takes back the newest step. `Ok(None)`: no step, or a settings dialog is open (16 S84).
    /// Refused while the profile is running unless the step is a move or an OSC feedback step, and
    /// the step stays (04 S49, 16 S93); a step that can't be played is logged, the profile is
    /// left as it is (06 S83) and the step stays (05 S39), so it plays once what blocks it is
    /// undone: [`CANT_PUT_BACK`], or "The mode '<name>' isn't in the profile." when it would put
    /// an input or box back into a mode that is gone (04 S48). A step whose page part's place has
    /// no restore is dropped (contract 3.5).
    pub fn binding_undo(&mut self) -> Result<Option<UndoOutcome>, Refusal> {
        self.play_binding_step(true)
    }

    /// Plays the step undone last again; as [`binding_undo`](Self::binding_undo).
    pub fn binding_redo(&mut self) -> Result<Option<UndoOutcome>, Refusal> {
        self.play_binding_step(false)
    }

    fn play_binding_step(&mut self, back: bool) -> Result<Option<UndoOutcome>, Refusal> {
        if self.settings_open {
            return Ok(None);
        }
        let list = &self.binding_undo;
        let newest = if back {
            list.undo.last()
        } else {
            list.redo.last()
        };
        let Some(passes) = newest.map(Step::passes_lock) else {
            return Ok(None);
        };
        if let Some(refusal) = self.lock_refusal(passes) {
            return Err(refusal);
        }
        let list = &mut self.binding_undo;
        let popped = if back {
            list.undo.pop()
        } else {
            list.redo.pop()
        };
        let Some(mut step) = popped else {
            return Ok(None);
        };
        let played = match &mut step.change {
            Change::Model { change, page, .. } => {
                self.play_model_step(step.place, change, page.as_ref(), back)
            }
            Change::Page { part, .. } => self.restore_page(step.place, part.side(back)),
        };
        match played {
            Ok(outcome) => {
                let list = &mut self.binding_undo;
                if back {
                    list.redo.push(step);
                } else {
                    list.undo.push(step);
                }
                list.just_undid = back;
                Ok(Some(outcome))
            }
            Err(NotPlayed {
                why,
                refusal,
                stays,
            }) => {
                log::warn!(target: "system", "Undo step not played: {}: {why}", step.label);
                let list = &mut self.binding_undo;
                if stays {
                    // 05 S39: it stays and says "That change couldn't be put back.", so it plays
                    // once what blocks it is undone (the API's change first, 16 S90).
                    if back {
                        list.undo.push(step);
                    } else {
                        list.redo.push(step);
                    }
                } else if !back {
                    // U-25: the Redo step that went was the one undone last; "Undone: …" names
                    // it no more.
                    list.just_undid = false;
                }
                Err(refusal)
            }
        }
    }

    /// A model step: its profile part put back, then its page part, if any, through the restore
    /// of `place` (one step, both halves). Nothing is played when either can't be. A box the
    /// play lets go of (held before it, held by nothing after it) goes too, and the step keeps it
    /// as one of its parts, so the other play puts it back (16 S91).
    fn play_model_step(
        &mut self,
        place: StepPlace,
        change: &mut ModelChange,
        page: Option<&PagePart>,
        back: bool,
    ) -> Result<UndoOutcome, NotPlayed> {
        self.can_put_back(change, back)?;
        if page.is_some() && !self.binding_undo.restores.contains_key(&place) {
            return Err(no_restore(place));
        }
        let held_before = change.lets_go(back).then(|| self.held_boxes());
        self.put_back_change(change, back, Play::UndoRedo);
        // 16 S91: a box a mode delete pruned out of the step, which nothing holds after the play,
        // goes too, and the step keeps it (the other play puts it back).
        if let Some(held_before) = held_before {
            self.let_go_of_unheld(change, &held_before, back);
        }
        match page {
            Some(part) => self.restore_page(place, part.side(back)),
            None => Ok(UndoOutcome::Model),
        }
    }

    /// Hands `state` to the restore of `place`.
    fn restore_page(&mut self, place: StepPlace, state: &Value) -> Result<UndoOutcome, NotPlayed> {
        let restore = self
            .binding_undo
            .restores
            .get_mut(&place)
            .ok_or_else(|| no_restore(place))?;
        restore(state);
        Ok(UndoOutcome::Page { place })
    }

    /// False while a settings dialog is open (16 S84); while the profile is running, true only
    /// when the newest step is a move or passes the lock (04 S49).
    pub fn can_binding_undo(&self) -> bool {
        self.can_play(self.binding_undo.undo.last())
    }

    /// The same rule on the newest Redo step (04 S49: "Redo then works for the move it took back").
    pub fn can_binding_redo(&self) -> bool {
        self.can_play(self.binding_undo.redo.last())
    }

    fn can_play(&self, newest: Option<&Step>) -> bool {
        !self.settings_open && newest.is_some_and(|s| s.passes_lock() || !self.edits_locked())
    }

    /// The bare label of the step Undo takes back; the UI writes "Undo <label>".
    pub fn binding_undo_label(&self) -> Option<String> {
        self.binding_undo.undo.last().map(|s| s.label.clone())
    }

    /// The bare label of the step Redo plays.
    pub fn binding_redo_label(&self) -> Option<String> {
        self.binding_undo.redo.last().map(|s| s.label.clone())
    }

    /// The Undo label as `shown_in` shows it: "Rename Button 3 (Device Bindings)" in the editor
    /// for a page's step, the bare label for its own (16 S88).
    pub fn binding_undo_label_in(&self, shown_in: StepPlace) -> Option<String> {
        self.binding_undo.undo.last().map(|s| s.label_in(shown_in))
    }

    /// The Redo label as `shown_in` shows it.
    pub fn binding_redo_label_in(&self, shown_in: StepPlace) -> Option<String> {
        self.binding_undo.redo.last().map(|s| s.label_in(shown_in))
    }

    /// The newest change, as the status bar and the pages' Undo bar name it (16 S66; 05 S35;
    /// 01 S143): "Last change: <label>", or "Undone: <label>" right after an Undo.
    pub fn last_change(&self) -> Option<String> {
        self.binding_undo.last_change(|s| s.label.clone())
    }

    /// [`last_change`](Self::last_change) as `shown_in` shows it.
    pub fn last_change_in(&self, shown_in: StepPlace) -> Option<String> {
        self.binding_undo.last_change(|s| s.label_in(shown_in))
    }

    /// 16 S84 only: greys Undo and Redo while a settings dialog is open.
    pub fn set_settings_open(&mut self, open: bool) {
        self.settings_open = open;
    }

    /// A mode was renamed (04 S44): the steps follow it, so Undo and Redo still find their inputs
    /// and boxes. `rename_box` is the change the rename made to every box of the library; it is
    /// made to the steps' copies too.
    pub fn rename_mode_in_binding_steps(
        &mut self,
        old: &str,
        new: &str,
        rename_box: &dyn Fn(&mut Element),
    ) {
        let BindingUndo { undo, redo, .. } = &mut self.binding_undo;
        for step in undo.iter_mut().chain(redo.iter_mut()) {
            match &mut step.change {
                Change::Model { change, page, .. } => {
                    change.rename_mode(old, new, rename_box);
                    if let Some(part) = page {
                        rename_in(&mut part.modes, old, new);
                    }
                }
                Change::Page { part, .. } => rename_in(&mut part.modes, old, new),
            }
        }
        // S2: the list kept outside the profile (the API journal) follows too.
        if let Some(list) = self.binding_undo.outside.as_ref().and_then(Weak::upgrade) {
            list.mode_renamed(self.id(), old, new);
        }
    }

    /// A mode was deleted (16 S91; 04 S46), called after the delete took its inputs and boxes: a
    /// step that names it stays while every box it changes is still there (04 S46 keeps a box
    /// another mode's binding reaches), with only the parts it can't put back dropped: a part
    /// whose side put back names the mode (an input of it, a box in its lane or whose settings
    /// name it: a Change Mode target, a Condition's mode test), a part the delete itself changed,
    /// then, for every step, a part whose Undo or Redo would connect to a box that won't be there,
    /// a box part nothing would hold after the play, and a page part naming the mode. A step goes
    /// when the delete took a box it changes, when nothing else is left of it, and a page step
    /// naming the mode goes. Each step is judged against the profile it will meet: the list is
    /// walked newest first, with each kept newer step's Undo (or Redo) played on a copy of the
    /// profile (the lead, review-c-cleanup SF1). Called on its own (no delete), nothing counts as
    /// changed by a delete.
    pub fn forget_mode_in_binding_steps(&mut self, mode: &str) {
        self.forget_mode_steps(mode, &DeleteChanges::default());
    }

    /// [`forget_mode_in_binding_steps`](Self::forget_mode_in_binding_steps) with what the delete
    /// changed (`delete_mode`).
    pub(super) fn forget_mode_steps(&mut self, mode: &str, changed: &DeleteChanges) {
        // The graph of what a play would leave reads the inputs, which follow the lists.
        self.sync();
        let start = Profile {
            inputs: self.doc.inputs.clone(),
            library: self.doc.library.clone(),
            ..Profile::default()
        };
        let list = &mut self.binding_undo;
        // An Undo step's profile is at its `after`, and its Undo puts back its `before`.
        let mut met = start.clone();
        let mut undo: Vec<Step> = Vec::new();
        for step in std::mem::take(&mut list.undo).into_iter().rev() {
            if let Some(step) = step.without_mode(mode, false, &met, changed) {
                step.play_on(&mut met, true);
                undo.push(step);
            }
        }
        undo.reverse();
        list.undo = undo;
        // A Redo step's profile is at its `before`; the top meets the profile now.
        let mut met = start;
        let mut redo: Vec<Step> = Vec::new();
        for (at, step) in std::mem::take(&mut list.redo).into_iter().rev().enumerate() {
            match step.without_mode(mode, true, &met, changed) {
                Some(step) => {
                    step.play_on(&mut met, false);
                    redo.push(step);
                }
                // "Undone: …" no longer names the step that was undone last once it goes.
                None if at == 0 => list.just_undid = false,
                None => {}
            }
        }
        redo.reverse();
        list.redo = redo;
        // S2: the list kept outside the profile (the API journal) follows, by the same rule.
        if let Some(list) = self.binding_undo.outside.as_ref().and_then(Weak::upgrade) {
            let judge = DeleteJudge {
                mode,
                start: &self.doc,
                changed,
            };
            list.mode_deleted(self.id(), mode, &judge);
        }
    }

    /// A page's own steps go, from Undo and Redo: its Discard, and its file read again (Restore,
    /// Import, History Restore) (06 S83; the OSC page, 09 S131). `device`: None, every layout of
    /// the page; a device, only the steps of its layout (Device Bindings' Discard of one device's
    /// held layout). The steps it made in the profile's inputs and boxes stay, and so do the
    /// other layouts', the other pages' and the editor's; a step that changed the profile and a
    /// forgotten layout together keeps only its profile part.
    pub fn forget_page_steps(&mut self, place: StepPlace, device: Option<&str>) {
        let list = &mut self.binding_undo;
        list.drop_steps(|s| !s.is_page_step_of(place, device));
        let steps = list.undo.iter_mut().chain(list.redo.iter_mut());
        for step in steps.filter(|s| s.place == place) {
            if let Change::Model { page, .. } = &mut step.change {
                page.take_if(|part| part.is_layout_of(device));
            }
        }
    }
}
