// SPDX-License-Identifier: GPL-3.0-only

//! The page's side of the profile's one Undo list (3.5; 16 S88-S91; 05 S35): the edit lock, the
//! page's own layout steps (`apply`), the steps that change the profile with the layout or alone
//! (`apply_with_profile`, `apply_profile`), Undo and Redo through the profile, and the redraw when
//! the place's backend put a layout back (B1: the backend owns the restore, not the page).

use gremlin_core::event::InputType;
use gremlin_core::profile_model::{CreateEnv, PagePart, Refusal, StepKind};
use serde_json::Value;

use super::events::Event;
use super::page_error::PageError;
use super::rows::{InputKey, Item, Res};
use super::state::ControlLayout;
use super::traits::{Page, ProfileAccess, ProfileEdits};

/// A page step names no mode: a layout is the device's, for every mode (D2). `device`: the
/// page's [`Page::step_device`] (S1).
fn page_part(before: Value, after: Value, device: Option<String>) -> PagePart {
    PagePart {
        modes: Vec::new(),
        before,
        after,
        device,
    }
}

impl<P: Page> ControlLayout<P> {
    /// `_refused`: the edit lock (04 S49).
    pub fn refused(&mut self) -> bool {
        self.refused_unless(false)
    }

    /// The edit lock, which a step that passes it (an OSC feedback row's) goes through.
    fn refused_unless(&mut self, passes_lock: bool) -> bool {
        if passes_lock || !self.page.editing_locked() {
            return false;
        }
        self.emit(Event::Log(
            "info",
            "Edit refused: the profile is running".into(),
        ));
        true
    }

    /// `_apply`: `edit` changes the page's layout as one step on the one list named `label`
    /// (no step when nothing changed). `Ok(false)`: refused (running).
    pub fn apply(&mut self, label: &str, edit: impl FnOnce(&mut P) -> Res<()>) -> Res<bool> {
        self.page_step(label, false, |e| edit(&mut e.page))
    }

    /// [`Self::apply`] with the whole engine in `edit`: a notice the page's own write caused
    /// can be handled at that point, nested in the step (the OSC page's `update_settings`).
    pub fn apply_engine(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<bool> {
        self.page_step(label, false, edit)
    }

    /// [`Self::apply_engine`] for the one page step the edit lock lets through: the OSC page's
    /// feedback rows (09 S131, S155, S156; 04 S49).
    pub fn apply_passing_lock(
        &mut self,
        label: &str,
        edit: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<bool> {
        self.page_step(label, true, edit)
    }

    fn page_step(
        &mut self,
        label: &str,
        passes_lock: bool,
        edit: impl FnOnce(&mut Self) -> Res<()>,
    ) -> Res<bool> {
        if self.refused_unless(passes_lock) {
            return Ok(false);
        }
        self.layout_refused()?;
        let before = self.page.memento();
        edit(self)?;
        let after = self.page.memento();
        if before != after {
            let place = self.page.step_place();
            let part = page_part(before, after, self.page.step_device());
            self.page.push_page_step(place, label, part, passes_lock);
        }
        self.changed();
        Ok(true)
    }

    /// One gesture that changes the page's layout and the profile together, as ONE step
    /// (09 S26, S27; 16 S88): the layout part first (its memento after is the step's page part),
    /// then `edits` inside the profile's step. A refusal puts the layout back and is
    /// `Err(PageError::Refused(sentence))`. `Ok(false)`: refused (running).
    pub fn apply_with_profile(
        &mut self,
        label: &str,
        kind: StepKind,
        layout: impl FnOnce(&mut P) -> Res<()>,
        edits: &mut dyn FnMut(&mut dyn ProfileEdits) -> Result<(), Refusal>,
    ) -> Res<bool> {
        if self.refused() {
            return Ok(false);
        }
        let before = self.page.memento();
        layout(&mut self.page)?;
        let after = self.page.memento();
        let place = self.page.step_place();
        let part =
            (before != after).then(|| page_part(before.clone(), after, self.page.step_device()));
        let with_layout = part.is_some();
        if let Err(e) = self.page.edit_step(place, kind, label, part, edits) {
            if with_layout {
                self.page.restore_memento(&before)?;
                self.changed();
            }
            return Err(e);
        }
        if with_layout {
            self.changed();
        } else {
            self.rebuild();
        }
        Ok(true)
    }

    /// The page's layout can't be changed now (Device Bindings with no device shown): every
    /// layout step is refused with the page's sentence, from any caller (the rows' menus and the
    /// control API call the same slots).
    fn layout_refused(&self) -> Res<()> {
        match self.page.layout_refusal() {
            Some(why) => Err(PageError::Refused(why)),
            None => Ok(()),
        }
    }

    /// A profile step with no layout part (Delete actions…, Insert).
    pub fn apply_profile(
        &mut self,
        label: &str,
        kind: StepKind,
        edits: &mut dyn FnMut(&mut dyn ProfileEdits) -> Result<(), Refusal>,
    ) -> Res<bool> {
        self.apply_with_profile(label, kind, |_| Ok(()), edits)
    }

    /// Deletes parent rows as one step (09 S26, S27): each row's layout part
    /// ([`Page::delete_parent_layout`]) and its profile part ([`Page::delete_parent_edits`]).
    /// The hooks' profile edits are worked out first, from the profile as it is, so no hook runs
    /// inside the profile's lock.
    pub fn delete_items(&mut self, label: &str, items: &[Item]) -> Res<bool> {
        // A delete also takes the rows out of the layout (the lock's refusal stays the step's).
        if !self.page.editing_locked() {
            self.layout_refused()?;
        }
        let mode = self.mode.clone();
        let mut plan = Planned::new(&self.page);
        for item in items {
            self.page
                .delete_parent_edits(item, &mode, &mut plan)
                .map_err(|r| PageError::Refused(r.0))?;
        }
        let ops = plan.ops;
        self.apply_with_profile(
            label,
            StepKind::Wiring,
            |page| {
                for item in items {
                    if page.exists(&item.identifier) {
                        page.delete_parent_layout(item, &mode)?;
                    }
                }
                Ok(())
            },
            &mut |edits: &mut dyn ProfileEdits| ops.iter().try_for_each(|op| op.play(edits)),
        )
    }

    /// A layout change the page did not make in a step of its own (the OSC page's file edited in
    /// one of its windows, 09 S131): pushed as a page step with its before and after.
    pub fn push_external_step(&mut self, before: Value, after: Value, label: &str) {
        if before == after {
            return;
        }
        let place = self.page.step_place();
        let part = page_part(before, after, self.page.step_device());
        self.page.push_page_step(place, label, part, false);
    }

    // --- Undo and Redo: the profile's one list, from whichever window (16 S88).

    pub fn undo(&mut self) -> Res<()> {
        self.play_step(true)
    }

    pub fn redo(&mut self) -> Res<()> {
        self.play_step(false)
    }

    fn play_step(&mut self, back: bool) -> Res<()> {
        let state = self.page.undo_state(self.page.step_place());
        let (can, named) = if back {
            (state.can_undo, state.undo_label.is_some())
        } else {
            (state.can_redo, state.redo_label.is_some())
        };
        if !can {
            if named && self.page.editing_locked() {
                self.refused();
            }
            return Ok(());
        }
        // A note an earlier Redo left unread (the control API's) isn't this one's.
        let _ = self.page.take_note();
        let played = if back {
            self.page.undo()
        } else {
            self.page.redo()
        };
        match played {
            Ok(_) => {}
            Err(PageError::Refused(text)) => {
                let title = if back { "Undo" } else { "Redo" };
                self.emit(Event::Notify(title.into(), text));
            }
            Err(e) => return Err(e),
        }
        // The place's backend wrote any page layout back into its saved layout (B1).
        self.page.reload_saved()?;
        self.changed();
        // A Redo that put an insert's input back under another label says so, in the change line (the one
        // `take_note`, as the Binding Flow Editor's status bar); the next change clears it.
        if !back {
            if let Some(note) = self.page.take_note() {
                self.note = note;
                self.emit(Event::RevisionChanged);
            }
        }
        Ok(())
    }

    /// `BaseCall::RestoreQueued`, on the redraw notice (B1): the place's backend put a layout
    /// back (an Undo pressed in another window, or on another tab's page): the store reads its
    /// saved layout again, then the rows are rebuilt.
    pub fn redraw_saved(&mut self) -> Res<()> {
        self.page.reload_saved()?;
        self.rebuild();
        Ok(())
    }
}

/// A profile edit a page hook asked for, kept to be played inside the step.
#[derive(Debug, Clone)]
enum PlannedEdit {
    CreateInput(String, InputType, i64, String),
    DropInputs(Vec<InputKey>),
    DropControl(String, InputType, i64),
    RemoveStarts(InputKey),
    InsertItem(String, InputType, i64, String, String, CreateEnv),
    DetachLogicalLinks(InputType, i64),
    AddLogicalLink(Vec<Value>, CreateEnv),
    RemoveLogicalLink(Vec<Value>, CreateEnv),
}

impl PlannedEdit {
    fn play(&self, edits: &mut dyn ProfileEdits) -> Result<(), Refusal> {
        match self {
            Self::CreateInput(guid, kind, id, mode) => {
                edits.create_input(guid, *kind, *id, mode).map(|_| ())
            }
            Self::DropInputs(keys) => edits.drop_inputs(keys),
            Self::DropControl(guid, kind, id) => edits.drop_control(guid, *kind, *id),
            Self::RemoveStarts(real) => edits.remove_starts(real).map(|_| ()),
            Self::InsertItem(guid, kind, id, mode, tag, env) => edits
                .insert_item(guid, *kind, *id, mode, tag, env)
                .map(|_| ()),
            Self::DetachLogicalLinks(kind, id) => edits.detach_logical_links(*kind, *id),
            Self::AddLogicalLink(records, env) => edits.add_logical_link(records, env),
            Self::RemoveLogicalLink(records, env) => edits.remove_logical_link(records, env),
        }
    }
}

/// The edits a page hook asks for, read against the profile as it is and kept, so the hook runs
/// before the profile's lock and the step plays them (R7).
struct Planned<'a, A: ProfileAccess + ?Sized> {
    reads: &'a A,
    ops: Vec<PlannedEdit>,
}

impl<'a, A: ProfileAccess + ?Sized> Planned<'a, A> {
    fn new(reads: &'a A) -> Self {
        Self {
            reads,
            ops: Vec::new(),
        }
    }
}

impl<A: ProfileAccess + ?Sized> ProfileEdits for Planned<'_, A> {
    fn find_input(&self, guid: &str, kind: InputType, id: i64, mode: &str) -> Option<InputKey> {
        self.reads.find_input(guid, kind, id, mode)
    }
    fn start_count(&self, real: &InputKey) -> usize {
        self.reads.start_count(real)
    }
    fn create_input(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
    ) -> Result<InputKey, Refusal> {
        self.ops.push(PlannedEdit::CreateInput(
            guid.to_owned(),
            kind,
            id,
            mode.to_owned(),
        ));
        Ok(InputKey {
            device: guid.to_owned(),
            kind,
            id,
            mode: mode.to_owned(),
        })
    }
    fn drop_inputs(&mut self, keys: &[InputKey]) -> Result<(), Refusal> {
        self.ops.push(PlannedEdit::DropInputs(keys.to_vec()));
        Ok(())
    }
    fn drop_control(&mut self, guid: &str, kind: InputType, id: i64) -> Result<(), Refusal> {
        self.ops
            .push(PlannedEdit::DropControl(guid.to_owned(), kind, id));
        Ok(())
    }
    fn remove_starts(&mut self, real: &InputKey) -> Result<usize, Refusal> {
        self.ops.push(PlannedEdit::RemoveStarts(real.clone()));
        Ok(self.reads.start_count(real))
    }
    fn insert_item(
        &mut self,
        guid: &str,
        kind: InputType,
        id: i64,
        mode: &str,
        tag: &str,
        env: &CreateEnv,
    ) -> Result<String, Refusal> {
        self.ops.push(PlannedEdit::InsertItem(
            guid.to_owned(),
            kind,
            id,
            mode.to_owned(),
            tag.to_owned(),
            env.clone(),
        ));
        Ok(String::new())
    }
    fn detach_logical_links(&mut self, kind: InputType, id: i64) -> Result<(), Refusal> {
        self.ops.push(PlannedEdit::DetachLogicalLinks(kind, id));
        Ok(())
    }
    fn add_logical_link(&mut self, records: &[Value], env: &CreateEnv) -> Result<(), Refusal> {
        self.ops
            .push(PlannedEdit::AddLogicalLink(records.to_vec(), env.clone()));
        Ok(())
    }
    fn remove_logical_link(&mut self, records: &[Value], env: &CreateEnv) -> Result<(), Refusal> {
        self.ops.push(PlannedEdit::RemoveLogicalLink(
            records.to_vec(),
            env.clone(),
        ));
        Ok(())
    }
}
