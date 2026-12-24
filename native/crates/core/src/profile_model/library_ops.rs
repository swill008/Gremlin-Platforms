// SPDX-License-Identifier: GPL-3.0-only

//! The rest of the library: what an editor works for (`ItemRef`, the box drafts' `DraftId`; the
//! drafts themselves are in `box_drafts`), who else a box's edit reaches (`shared_with`), making
//! a box from its kind's template (`create_action`), the all-or-nothing `change`, what a save
//! leaves out (`unfinished_actions`, `prune_for_save`), and the vJoy outputs inputs send to
//! (`vjoy_outputs_used`). Boxes are XML data ([`Element`]s), so "the object a box stands for" is
//! its library id.

use std::collections::HashSet;
use std::panic::{catch_unwind, resume_unwind, AssertUnwindSafe};

use super::*;
use crate::flow::FlowGraph;

/// The sentence `commit_box_draft` refuses with when the box's inputs changed while its settings
/// dialog was open (16 S87; 05 S194; today's text).
pub const DRAFT_OUTDATED: &str = "This input was changed while its action editor was open.";

/// An open box draft: a settings dialog's copy of one box's settings, written back on OK
/// (`box_drafts`). QML holds it as its number ([`DraftId::number`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DraftId(pub(super) u64);

/// What an editor works for: an input itself, or a box draft (the box a settings dialog edits;
/// [`ProfileModel::item_input`] gives the input it works for).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemRef {
    Input(InputKey),
    Draft(DraftId),
}

/// A vJoy control.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VjoyInput {
    pub vjoy_id: i64,
    pub input_type: InputType,
    pub input_id: i64,
}

impl ProfileModel {
    // ---- who uses what -------------------------------------------------------------

    /// The inputs an edit to this box reaches other than the one `item` works for: the inputs
    /// whose starts reach the box (05 S62: OK changes it for all of them, one box with one
    /// memory, 16 S10), each once, in start order.
    pub fn shared_with(&self, action: &str, item: Option<&ItemRef>) -> Vec<InputKey> {
        let own = item.and_then(|i| self.item_input(i)).map(InputKey::of);
        let mut users: Vec<InputKey> = Vec::new();
        for start in FlowGraph::of(&self.doc).starts_reaching(action) {
            let Some(input) = self
                .doc
                .inputs
                .iter()
                .find(|i| i.bindings.iter().any(|b| b.id == start.start))
            else {
                continue;
            };
            let key = InputKey::of(input);
            if Some(&key) != own.as_ref() && !users.contains(&key) {
                users.push(key);
            }
        }
        users
    }

    // ---- the library's order ---------------------------------------------------------

    /// A copy of the library's boxes, in the saved file's order.
    pub fn entries(&self) -> Vec<Element> {
        self.doc.library.clone()
    }

    /// The released boxes go back, each in its place in `order` (the ids as `entries` listed
    /// them before); boxes added since keep their place after them.
    pub fn put_back(&mut self, released: &[Element], order: &[String]) {
        let now = std::mem::take(&mut self.doc.library);
        let id_of = |e: &Element| e.attribute("id").unwrap_or_default().to_owned();
        let mut ordered: Vec<Element> = Vec::with_capacity(now.len() + released.len());
        let mut placed: HashSet<String> = HashSet::new();
        for key in order {
            if !placed.insert(key.clone()) {
                continue;
            }
            if let Some(e) = now.iter().find(|e| id_of(e) == *key) {
                ordered.push(e.clone());
            } else if let Some(e) = released.iter().find(|e| id_of(e) == *key) {
                ordered.push(e.clone());
            } else {
                placed.remove(key);
            }
        }
        for e in now {
            if placed.insert(id_of(&e)) {
                ordered.push(e);
            }
        }
        self.doc.library = ordered;
        self.note_edit();
    }

    // ---- creating ------------------------------------------------------------------

    /// A new box of this kind from its template for `behavior` (the input type it gets), the only
    /// way one is made: the template step of `add_box`. Every new box is its own box (16 S16: no
    /// kind reuses one). `env` gives what the defaults read from the rest of the program. The box
    /// is stored in the library; None when the kind can't be created here (no vJoy for Map to
    /// vJoy), or has no registered template.
    pub fn create_action(
        &mut self,
        tag: &str,
        behavior: InputType,
        env: &CreateEnv,
    ) -> Option<String> {
        self.note_edit();
        let rules = self.rules.clone()?;
        let first_mode = self.first_mode();
        let element = rules.create(tag, behavior, &first_mode, env, &mut *self.new_id)?;
        let id = element.attribute("id").unwrap_or_default().to_owned();
        self.add_action(element);
        self.made_types.insert(id.clone(), behavior);
        Some(id)
    }

    // ---- all-or-nothing change -----------------------------------------------------

    /// Registers something outside the model that [`change`](Self::change) must put back:
    /// `guard` takes a snapshot (the Logical Device's rows, OSC's rows) and gives the undo.
    #[cfg(test)]
    pub fn add_change_guard(&mut self, guard: impl Fn() -> ChangeUndo + Send + 'static) {
        self.change_guards.push(Box::new(guard));
    }

    /// An all-or-nothing change. If `change` fails (an error, or a panic), the library, the
    /// profile's inputs and their starts, the modes, the open box drafts and the device list are
    /// put back as they were, then the failure goes on. What the change guards cover (Logical
    /// Device and OSC rows) is put back by them. Settings, scripts and the Startup Mode are not.
    ///
    /// A box changed in place (an edit that keeps the box) is not put back; one that was deleted,
    /// or replaced by another box under the same id, is.
    pub fn change<T>(&mut self, change: impl FnOnce(&mut Self) -> Result<T>) -> Result<T> {
        self.note_edit();
        let library: Vec<(Element, u64)> = self
            .doc
            .library
            .iter()
            .map(|a| {
                let gen = self.object_of(a.attribute("id").unwrap_or_default());
                (a.clone(), gen)
            })
            .collect();
        let drafts = self.box_drafts.clone();
        let groups = self.groups.clone();
        let modes = self.doc.modes.clone();
        let devices = self.doc.devices.clone();
        let undo: Vec<ChangeUndo> = self.change_guards.iter().map(|g| g()).collect();
        let outcome = catch_unwind(AssertUnwindSafe(|| change(self)));
        let failure = match outcome {
            Ok(Ok(value)) => return Ok(value),
            Ok(Err(error)) => Ok(error),
            Err(panic) => Err(panic),
        };
        // The old list, with the same objects: a box edited in place keeps its edit; one
        // deleted or replaced by another object comes back as it was.
        let current = std::mem::take(&mut self.doc.library);
        for (element, gen) in library {
            let id = element.attribute("id").unwrap_or_default().to_owned();
            let kept = current
                .iter()
                .find(|c| c.attribute("id") == Some(id.as_str()))
                .filter(|_| self.object_of(&id) == gen);
            match kept {
                Some(c) => self.doc.library.push(c.clone()),
                None => {
                    self.obj_gen.insert(id, gen);
                    self.doc.library.push(element);
                }
            }
        }
        self.put_box_drafts(drafts);
        self.groups = groups;
        self.doc.modes = modes;
        self.doc.devices = devices;
        for undo in undo {
            undo();
        }
        self.sync();
        self.note_edit();
        match failure {
            Ok(error) => Err(error),
            Err(panic) => resume_unwind(panic),
        }
    }

    // ---- what a save leaves out ----------------------------------------------------

    /// What a save writes (05 S65): what the file holds ([`FlowGraph::held`], the one "still
    /// covered" rule): every box a binding start or a box with a `<lane>` reaches, the laned boxes
    /// included. A box nothing reaches and no lane holds (kept for Undo only) is not written, as
    /// `profile_xml::write_filtered` leaves it out.
    fn save_scope(&self) -> HashSet<String> {
        FlowGraph::of(&self.doc).held().into_iter().collect()
    }

    /// What a save would leave out (04 S11; 05 S66), "<action>: <first error>" for each
    /// unfinished box the file would get, in the library's order, so the person can be asked
    /// first.
    pub fn unfinished_actions(&self) -> Vec<String> {
        let Some(rules) = &self.rules else {
            return Vec::new();
        };
        self.unfinished_in_scope()
            .into_iter()
            .filter_map(|a| rules.unfinished_text(a))
            .collect()
    }

    /// The same boxes as [`Self::unfinished_actions`], in the same order, for the control API
    /// (13 S61; 04 S11): "<box name> in <control> (<mode>): <first error>", naming every
    /// binding that reaches the box; a box only its lane holds is named by the binding it came
    /// from, else by its lane's mode alone ("<box name> (<mode>): ...").
    pub fn unfinished_boxes(&self) -> Vec<String> {
        let Some(rules) = &self.rules else {
            return Vec::new();
        };
        let graph = FlowGraph::of(&self.doc);
        let control = |start: &crate::flow::StartRef| {
            missing_control_name(
                &start.device,
                &start.input_type,
                &start.input_id,
                &start.mode,
            )
        };
        self.unfinished_in_scope()
            .into_iter()
            .filter_map(|action| {
                let errors = rules.errors(action);
                let first = errors.first()?;
                let id = action.attribute("id").unwrap_or_default();
                let mut controls: Vec<String> =
                    graph.starts_reaching(id).iter().map(control).collect();
                let lane = graph.lane(id);
                if controls.is_empty() {
                    let came_from = lane.and_then(|l| l.binding.as_deref()).and_then(|b| {
                        graph
                            .starts()
                            .iter()
                            .find(|s| s.start.eq_ignore_ascii_case(b))
                    });
                    controls.extend(came_from.map(control));
                }
                // The one box name, as the window's list says it (the rules' name when no registry
                // is installed).
                let name = super::box_name_or(action, |tag| {
                    rules
                        .name_of(tag)
                        .map_or_else(|| tag.to_owned(), str::to_owned)
                });
                Some(match (controls.is_empty(), lane) {
                    (false, _) => format!("{name} in {}: {first}", controls.join(", ")),
                    (true, Some(lane)) => format!("{name} ({}): {first}", lane.mode),
                    (true, None) => format!("{name}: {first}"),
                })
            })
            .collect()
    }

    /// The unfinished boxes the file would get (04 S11; 05 S66), in the library's order: the one
    /// list a save's question, the control API and the save's pruning read.
    fn unfinished_in_scope(&self) -> Vec<&Element> {
        let Some(rules) = &self.rules else {
            return Vec::new();
        };
        let scope = self.save_scope();
        self.doc
            .library
            .iter()
            .filter(|a| a.attribute("id").is_some_and(|id| scope.contains(id)))
            .filter(|a| !rules.is_valid(a))
            .collect()
    }

    /// An explicit save (04 S11): the unfinished boxes the file would get leave the open profile
    /// with their connections; a box reached only through one stays, with its `<lane>` (16 S9).
    /// A box an open settings dialog edits stays in the open profile (its draft is left untouched,
    /// 05 S34) and is left out of the file only. Checking for unsaved work must not call this
    /// (04 S12).
    pub fn prune_for_save(&mut self) {
        self.note_edit();
        let current = self.drafts_current();
        self.drop_unfinished();
        self.keep_drafts_current(&current);
    }

    /// Deletes the unfinished boxes a save writes, through the one delete (`delete_boxes`: their
    /// connections go, the boxes after them stay). While the profile is running nothing is
    /// deleted (the edit lock, 04 S49); the file still leaves them out.
    fn drop_unfinished(&mut self) {
        let held = self.draft_held();
        let doomed: Vec<String> = self
            .unfinished_in_scope()
            .into_iter()
            .filter_map(|a| a.attribute("id"))
            .filter(|id| !held.contains(*id))
            .map(str::to_owned)
            .collect();
        if doomed.is_empty() {
            return;
        }
        let boxes: Vec<&str> = doomed.iter().map(String::as_str).collect();
        if let Err(refusal) = self.delete_boxes(&boxes, &[]) {
            log::info!(target: "system", "Unfinished boxes kept in the open profile: {refusal}");
        }
    }

    // ---- vJoy outputs --------------------------------------------------------------

    /// The vJoy outputs inputs already send to in this mode: every input of the profile (sticks
    /// not plugged in, the Logical Device), through every box its starts' connections reach,
    /// and inside Macros (08 S98, Q7, GL-189): a Map to vJoy box and each vJoy step of a Macro
    /// box, by the one rule of what a box sends to a vJoy (`library_copy::vjoy_sends`). A box
    /// only a lane holds runs for no press and doesn't count; a start with no connection sends
    /// to none (GL-190); a box or step with no vJoy, type or control number names no output. The
    /// one "used" rule for Auto Mapping Tool and a new Map to vJoy (05 S115).
    pub fn vjoy_outputs_used(&self, mode: &str) -> Vec<VjoyInput> {
        let graph = FlowGraph::of(&self.doc);
        let mut used = Vec::new();
        for input in self.inputs().filter(|i| i.mode == mode) {
            // Each box once per input, as two of its starts may reach one.
            let starts: Vec<&str> = input.bindings.iter().map(|b| b.id.as_str()).collect();
            for id in graph.reach(&starts) {
                let Some(action) = self.doc.action(&id) else {
                    continue;
                };
                for (vjoy_id, kind, input_id) in crate::library_copy::vjoy_sends(action) {
                    if vjoy_id <= 0 || input_id <= 0 || kind.trim().is_empty() {
                        continue;
                    }
                    if let Ok(input_type) = InputType::from_name(&kind) {
                        used.push(VjoyInput {
                            vjoy_id,
                            input_type,
                            input_id,
                        });
                    }
                }
            }
        }
        used
    }
}
