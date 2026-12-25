// SPDX-License-Identifier: GPL-3.0-only

//! The sizes the person gives the chart's items by dragging their handles (LG3 answers 30 b,
//! 31 a, 33 a; the gates contract 2.3): every box, start, gate, free control box and central
//! box can be made wider or taller, each side its own, and put back to its normal size (Reset
//! Size, Arrange › Reset All Sizes). A size is layout only, like a place (16 S93, S96): it rides
//! on the item's saved place, is not compared (S97) and works while the profile runs (04 S49);
//! each call is one Move step of whoever records it. A mode's inherited chip and frames are not
//! sized here (the chip is no box; frames have their own size).

use crate::flow::{self, Gate, Item, Place, SavedSize, MIN_SIZE};
use crate::flow_layout::{self, joined, FAR};
use crate::profile_xml::Binding;

use super::{ProfileModel, Refusal};

impl ProfileModel {
    /// The size the person gave chart item `id` (a box, start, gate `<start>/mode|claim`, free
    /// control box or central box `central/<id>`): both sides None when it has its normal
    /// size. None for an id that names no sizable item of the profile.
    pub fn saved_size(&self, id: &str) -> Option<SavedSize> {
        match flow::item_of(id) {
            Item::Box(id) => match self.binding_of(id) {
                Some(binding) => Some(binding.size),
                None => self
                    .box_index(id)
                    .map(|index| flow::xml::size_of(&self.doc.library[index])),
            },
            Item::Gate { start, gate } => self
                .binding_of(start)
                .map(|binding| flow_layout::gate_size_of(binding, gate)),
            Item::Free { .. } => self
                .doc
                .free_controls
                .iter()
                .find(|free| flow::free_id(free) == id)
                .map(|free| free.size),
            Item::Central { id } => joined::joined_of(&self.doc)
                .into_iter()
                .find(|j| j.id == id)
                .map(|j| j.size),
            Item::Chip { .. } => None,
        }
    }

    /// `flowEditor.box.resize`: item `id` given the size the person dragged it to, at `at` (its
    /// saved place, as [`move_boxes`](Self::move_boxes) takes it: a gate's from its start's, so
    /// a drag of its left or top side moves it too). A side `size` leaves None stays as it was
    /// saved; a given side is kept within [`MIN_SIZE`] and [`FAR`]. The place is saved with the
    /// size (no size without a place, the gates contract 2.2).
    pub fn resize_item(&mut self, id: &str, at: Place, size: SavedSize) -> Result<(), Refusal> {
        let before = self.saved_size(id).ok_or_else(|| not_sizable(id))?;
        let side = |given: Option<i32>, least: i32| given.map(|v| v.clamp(least, FAR));
        let size = SavedSize {
            w: side(size.w, MIN_SIZE.w).or(before.w),
            h: side(size.h, MIN_SIZE.h).or(before.h),
        };
        let changed = if matches!(flow::item_of(id), Item::Gate { .. }) {
            // A sized gate keeps its place even at home (`move_boxes`): its size rides on it.
            let changed = self.put_size(id, size);
            self.move_boxes(&[(id, at)])?;
            changed
        } else {
            // A box's size is written on the `<place>` the move makes.
            self.move_boxes(&[(id, at)])?;
            self.put_size(id, size)
        };
        if changed {
            self.edited();
        }
        Ok(())
    }

    /// `flowEditor.box.resetSize` (Reset Size): items `ids` back to their normal size, both
    /// sides; their places stay. Answers how many had a size (Ok(0) changes nothing). Refused,
    /// changing nothing, when an id names no sizable item.
    pub fn reset_sizes(&mut self, ids: &[&str]) -> Result<usize, Refusal> {
        let mut sized: Vec<&str> = Vec::new();
        for id in ids {
            let size = self.saved_size(id).ok_or_else(|| not_sizable(id))?;
            if !size.is_auto() && !sized.contains(id) {
                sized.push(id);
            }
        }
        for id in &sized {
            self.put_size(id, SavedSize::default());
        }
        if !sized.is_empty() {
            self.edited();
        }
        Ok(sized.len())
    }

    /// Arrange › Reset All Sizes (`flowEditor.size.resetAll`): every item of the profile the
    /// person sized back to its normal size; places stay. Answers how many.
    pub fn reset_all_sizes(&mut self) -> usize {
        let mut ids: Vec<String> = flow_layout::sizes_of(&self.doc).into_keys().collect();
        ids.sort();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        self.reset_sizes(&ids).unwrap_or(0)
    }

    /// Writes `size` on item `id`; true when it changed.
    fn put_size(&mut self, id: &str, size: SavedSize) -> bool {
        match flow::item_of(id) {
            Item::Box(id) => {
                if let Some(binding) = self.binding_of_mut(id) {
                    let changed = binding.size != size;
                    binding.size = size;
                    changed
                } else if let Some(index) = self.box_index(id) {
                    let element = &mut self.doc.library[index];
                    let changed = flow::xml::size_of(element) != size;
                    flow::xml::set_size(element, size);
                    changed
                } else {
                    false
                }
            }
            Item::Gate { start, gate } => self.binding_of_mut(start).is_some_and(|binding| {
                let changed = flow_layout::gate_size_of(binding, gate) != size;
                match gate {
                    Gate::Mode => binding.gate_sizes.mode = size,
                    Gate::Claim => binding.gate_sizes.claim = size,
                }
                changed
            }),
            Item::Free { .. } => self
                .doc
                .free_controls
                .iter_mut()
                .find(|free| flow::free_id(free) == id)
                .is_some_and(|free| {
                    let changed = free.size != size;
                    free.size = size;
                    changed
                }),
            Item::Central { id } => joined::set_joined_size(&mut self.doc, id, size),
            Item::Chip { .. } => false,
        }
    }

    fn binding_of(&self, start: &str) -> Option<&Binding> {
        self.groups
            .iter()
            .flat_map(|(_, inputs)| inputs)
            .flat_map(|input| &input.bindings)
            .find(|binding| binding.id == start)
    }

    fn binding_of_mut(&mut self, start: &str) -> Option<&mut Binding> {
        self.groups
            .iter_mut()
            .flat_map(|(_, inputs)| inputs.iter_mut())
            .flat_map(|input| input.bindings.iter_mut())
            .find(|binding| binding.id == start)
    }
}

fn not_sizable(id: &str) -> Refusal {
    Refusal(format!("No box is named {id}."))
}

#[cfg(test)]
#[path = "tests_size_edit.rs"]
mod tests;
