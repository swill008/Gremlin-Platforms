// SPDX-License-Identifier: GPL-3.0-only

//! A model step of the one Undo list (16 S88, S89, S96; 06 S83): the inputs and boxes the
//! person's edit changed, each as it was before and after with its place in its list, worked out
//! by comparing the profile before and after the edit. Playing a side puts back exactly those and
//! removes nothing by a rule (13 S188), so a change made outside the list stays; a step whose
//! inputs or boxes were changed since (the control API, a plugin, Search's fix: 16 S90), or that
//! would put an input or box back in a mode that is gone (04 S48), can't be played.

use std::collections::HashMap;
use std::hash::Hash;

use crate::flow::xml::lane_of;
use crate::profile_xml::{input_element, Element, Input};

use super::refusal::Refusal;
use super::undo_list::{Change, Step, StepKind, StepPlace};
use super::{InputKey, ProfileModel, EDIT_REFUSED_TEXT};

/// An input or box as a step keeps it, with its place in its list (its device's inputs, the
/// library).
#[derive(Debug)]
struct Held<T> {
    at: usize,
    item: T,
}

/// One input or box a step changed (None: not in the profile).
#[derive(Debug)]
struct Changed<K, T> {
    key: K,
    before: Option<Held<T>>,
    after: Option<Held<T>>,
}

impl<K, T> Changed<K, T> {
    /// `before` when `back` (what Undo puts back), else `after`.
    fn side(&self, back: bool) -> Option<&Held<T>> {
        let side = if back { &self.before } else { &self.after };
        side.as_ref()
    }

    fn sides_mut(&mut self) -> impl Iterator<Item = &mut Held<T>> {
        self.before.iter_mut().chain(self.after.iter_mut())
    }
}

/// What a model step changed.
#[derive(Debug)]
pub(super) struct ModelChange {
    inputs: Vec<Changed<InputKey, Input>>,
    boxes: Vec<Changed<String, Element>>,
}

/// The inputs and boxes before an edit.
struct Capture {
    groups: Vec<(String, Vec<Input>)>,
    library: Vec<Element>,
}

impl Capture {
    fn of(model: &ProfileModel) -> Self {
        Self {
            groups: model.groups.clone(),
            library: model.doc.library.clone(),
        }
    }
}

fn listed_inputs(groups: &[(String, Vec<Input>)]) -> Vec<(InputKey, usize, &Input)> {
    groups
        .iter()
        .flat_map(|(_, items)| {
            items
                .iter()
                .enumerate()
                .map(|(at, i)| (InputKey::of(i), at, i))
        })
        .collect()
}

fn listed_boxes(library: &[Element]) -> Vec<(String, usize, &Element)> {
    library
        .iter()
        .enumerate()
        .filter_map(|(at, b)| b.attribute("id").map(|id| (id.to_owned(), at, b)))
        .collect()
}

/// The items that differ between two lists, in the first list's order, then the ones added.
fn changes<K: Clone + Eq + Hash, T: Clone + PartialEq>(
    before: Vec<(K, usize, &T)>,
    after: Vec<(K, usize, &T)>,
) -> Vec<Changed<K, T>> {
    let held = |(at, item): (usize, &T)| Held {
        at,
        item: item.clone(),
    };
    let mut later: HashMap<K, (usize, &T)> = after
        .iter()
        .map(|(key, at, item)| (key.clone(), (*at, *item)))
        .collect();
    let mut out = Vec::new();
    for (key, at, item) in before {
        let now = later.remove(&key);
        if now.is_some_and(|(_, other)| other == item) {
            continue;
        }
        out.push(Changed {
            key,
            before: Some(held((at, item))),
            after: now.map(held),
        });
    }
    for (key, at, item) in after {
        if later.remove(&key).is_some() {
            out.push(Changed {
                key,
                before: None,
                after: Some(held((at, item))),
            });
        }
    }
    out
}

impl ModelChange {
    fn between(before: &Capture, model: &ProfileModel) -> Self {
        Self {
            inputs: changes(listed_inputs(&before.groups), listed_inputs(&model.groups)),
            boxes: changes(
                listed_boxes(&before.library),
                listed_boxes(&model.doc.library),
            ),
        }
    }

    fn is_empty(&self) -> bool {
        self.inputs.is_empty() && self.boxes.is_empty()
    }

    /// Only places changed (04 S49): nothing came or went, and each item reads the same without
    /// its `<place>`s.
    fn places_only(&self) -> bool {
        let same =
            |a: &Element, b: &Element| crate::flow::strip_places(a) == crate::flow::strip_places(b);
        let inputs = self.inputs.iter().all(|c| match (&c.before, &c.after) {
            (Some(a), Some(b)) => same(&input_element(&a.item), &input_element(&b.item)),
            _ => false,
        });
        inputs
            && self.boxes.iter().all(|c| match (&c.before, &c.after) {
                (Some(a), Some(b)) => same(&a.item, &b.item),
                _ => false,
            })
    }

    /// The modes the step names: those of the inputs it changed and the `<lane mode>` of the
    /// boxes it changed, each once.
    fn modes(&self) -> Vec<String> {
        let inputs = self.inputs.iter().flat_map(|c| {
            let held = [&c.before, &c.after].into_iter().flatten();
            std::iter::once(c.key.mode.clone()).chain(held.map(|h| h.item.mode.clone()))
        });
        let lanes = self.boxes.iter().flat_map(|c| {
            [&c.before, &c.after]
                .into_iter()
                .flatten()
                .filter_map(|h| lane_of(&h.item).map(|lane| lane.mode))
        });
        let mut modes: Vec<String> = Vec::new();
        for mode in inputs.chain(lanes) {
            if !modes.contains(&mode) {
                modes.push(mode);
            }
        }
        modes
    }

    /// A mode was renamed: the keys, the inputs and (through `rename_box`) the boxes follow.
    pub(super) fn rename_mode(&mut self, old: &str, new: &str, rename_box: &dyn Fn(&mut Element)) {
        for c in &mut self.inputs {
            if c.key.mode == old {
                new.clone_into(&mut c.key.mode);
            }
            for held in c.sides_mut().filter(|h| h.item.mode == old) {
                new.clone_into(&mut held.item.mode);
            }
        }
        for c in &mut self.boxes {
            for held in c.sides_mut() {
                rename_box(&mut held.item);
            }
        }
    }
}

impl ProfileModel {
    /// One named step for the person's own edit: the boxes and inputs `f` changed, before and
    /// after. No change, no step; a Refusal, no step, and what `f` changed is put back. While the
    /// profile is running only [`StepKind::Move`] runs, and only places may change (04 S49).
    /// Clears Redo (16 S91).
    pub fn record_step<R>(
        &mut self,
        place: StepPlace,
        kind: StepKind,
        label: &str,
        f: impl FnOnce(&mut ProfileModel) -> Result<R, Refusal>,
    ) -> Result<R, Refusal> {
        let moving = kind == StepKind::Move;
        if let Some(refusal) = self.lock_refusal(moving) {
            return Err(refusal);
        }
        let before = Capture::of(self);
        let result = f(self);
        let change = ModelChange::between(&before, self);
        if change.is_empty() {
            return result;
        }
        let value = match result {
            Ok(value) => value,
            Err(refusal) => {
                self.put_back_change(&change, true);
                return Err(refusal);
            }
        };
        if moving && self.edits_locked() && !change.places_only() {
            self.put_back_change(&change, true);
            log::info!(target: "system", "{EDIT_REFUSED_TEXT}");
            return Err(Refusal::running());
        }
        let modes = change.modes();
        self.binding_undo.push(Step {
            label: label.to_owned(),
            place,
            modes,
            change: Change::Model { kind, change },
        });
        Ok(value)
    }

    /// Why the step can't be played now (`back`: Undo), or `Ok`: every input and box it changed
    /// is as the step left it, and each one it puts back is in a mode the profile has.
    pub(super) fn can_put_back(&self, change: &ModelChange, back: bool) -> Result<(), String> {
        let gone = |mode: &str| format!("the mode '{mode}' isn't in the profile");
        for c in &change.inputs {
            if self.input(&c.key) != c.side(!back).map(|h| &h.item) {
                return Err(format!("{} was changed since", c.key.descriptor()));
            }
            if let Some(held) = c.side(back).filter(|h| !self.mode_exists(&h.item.mode)) {
                return Err(gone(&held.item.mode));
            }
        }
        for c in &change.boxes {
            if self.doc.action(&c.key) != c.side(!back).map(|h| &h.item) {
                return Err(format!("the box {} was changed since", c.key));
            }
            let lane = c.side(back).and_then(|h| lane_of(&h.item));
            if let Some(lane) = lane.filter(|l| !self.mode_exists(&l.mode)) {
                return Err(gone(&lane.mode));
            }
        }
        Ok(())
    }

    /// Puts one side of the step back (`back`: before): the changed inputs and boxes go, then
    /// that side's come back in their places, lowest first, so the lists read as they did.
    pub(super) fn put_back_change(&mut self, change: &ModelChange, back: bool) {
        for c in &change.inputs {
            for (_, items) in &mut self.groups {
                items.retain(|i| !c.key.matches(i));
            }
        }
        let mut inputs: Vec<(&InputKey, &Held<Input>)> = change
            .inputs
            .iter()
            .filter_map(|c| c.side(back).map(|h| (&c.key, h)))
            .collect();
        inputs.sort_by_key(|(_, h)| h.at);
        for (key, held) in inputs {
            let items = self.group_mut(&key.device_id);
            items.insert(held.at.min(items.len()), held.item.clone());
        }
        for c in &change.boxes {
            self.doc
                .library
                .retain(|b| b.attribute("id") != Some(c.key.as_str()));
        }
        let mut boxes: Vec<&Held<Element>> =
            change.boxes.iter().filter_map(|c| c.side(back)).collect();
        boxes.sort_by_key(|h| h.at);
        for held in boxes {
            let at = held.at.min(self.doc.library.len());
            self.doc.library.insert(at, held.item.clone());
        }
        self.sync();
        self.note_edit();
    }
}
