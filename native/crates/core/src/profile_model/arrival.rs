// SPDX-License-Identifier: GPL-3.0-only

//! Items that come from another profile (16 S97; 08 S148; D-16-WORLD-CANVAS, D-16-NO-BANDS): the
//! places they bring are points on that profile's world plane, so before they are added they
//! move as one block onto this profile's world ([`flow_layout::arrival_shift`], the one owner of
//! where); their leaders' spines move with them (to-do 272).

use super::*;
use crate::flow::{self, FreeControl, Place};
use crate::flow_layout::{self, Arriving, LayoutInput, Shown};

/// What a moved item is in the texts being added.
enum Slot {
    /// A binding start: the input and the child of it.
    Start(usize, usize),
    Box(usize),
    Free(usize),
    /// A start's moved gate: measured from its start, so it moves with it and is never written.
    Gate,
}

impl ProfileModel {
    /// `inputs` (`<input>` texts) and `actions` (`<action>` texts) as they are added with
    /// [`add_inputs`](Self::add_inputs), and `free` (a Device Pack's or a Device Library
    /// configuration's free control boxes), with every place moved: all the incoming items keep
    /// their shape and move as one block onto the first free rows below everything here, its
    /// left on the left edge (on the grid while Snap to Grid is on, [`Self::new_item_grid`]),
    /// below the boxes as tall as the chart last drew them ([`Self::drawn_heights`]). An item with no place stays without one; a text
    /// that moves nothing comes back as it was. Call it where items come from another profile,
    /// never for a restore, a whole-profile import or a move inside this profile.
    pub fn place_arrivals(
        &self,
        inputs: &[String],
        actions: &[String],
        free: &mut [FreeControl],
    ) -> Result<(Vec<String>, Vec<String>)> {
        let mut input_els: Vec<Element> = inputs
            .iter()
            .map(|text| parse_element(text))
            .collect::<Result<_>>()?;
        let mut action_els: Vec<Element> = actions
            .iter()
            .map(|text| parse_element(text))
            .collect::<Result<_>>()?;
        let mut arriving: Vec<(Slot, Arriving)> = Vec::new();
        for (n, input) in input_els.iter().enumerate() {
            for (at, child) in input.children.iter().enumerate() {
                let Node::Element(binding) = child else {
                    continue;
                };
                let Some(place) = flow::place_of(binding).filter(|_| binding.tag == "binding")
                else {
                    continue;
                };
                arriving.push((Slot::Start(n, at), Arriving { place }));
                let gates = flow::gate_places_of(binding);
                for gate in flow::Gate::ALL {
                    if let Some(by) = gates.get(gate) {
                        let place = Place {
                            x: place.x.saturating_add(by.x),
                            y: place.y.saturating_add(by.y),
                        };
                        arriving.push((Slot::Gate, Arriving { place }));
                    }
                }
            }
        }
        for (n, action) in action_els.iter().enumerate() {
            if let Some(place) = flow::place_of(action) {
                arriving.push((Slot::Box(n), Arriving { place }));
            }
        }
        for (n, entry) in free.iter().enumerate() {
            arriving.push((Slot::Free(n), Arriving { place: entry.place }));
        }
        let graph = self.flow_graph();
        let mut placed = flow_layout::places_of(self.document());
        for (id, place) in self.first_places() {
            placed.entry(id.clone()).or_insert(*place);
        }
        let lanes = flow_layout::lanes_of(self.document());
        let central = flow_layout::central::joined_rects(&graph, self.document());
        let sizes = flow_layout::sizes_of(self.document());
        let target = LayoutInput {
            graph: &graph,
            modes: self.mode_list(),
            shown: Shown::Everything,
            placed: &placed,
            lanes: &lanes,
            heights: self.drawn_heights(),
            sizes: &sizes,
            central: &central,
            grid: self.new_item_grid(),
            preset: crate::flow_layout::Preset::LeftToRight,
            unbound: false,
        };
        let items: Vec<Arriving> = arriving.iter().map(|(_, a)| a.clone()).collect();
        let by = flow_layout::arrival_shift(&target, &items, self.new_item_grid());
        let mut changed_inputs: HashSet<usize> = HashSet::new();
        let mut changed_actions: HashSet<usize> = HashSet::new();
        let moves = by != (Place { x: 0, y: 0 });
        for (slot, item) in arriving.iter().filter(|_| moves) {
            let moved = Place {
                x: item.place.x.saturating_add(by.x),
                y: item.place.y.saturating_add(by.y),
            };
            match slot {
                Slot::Start(n, at) => {
                    if let Node::Element(binding) = &mut input_els[*n].children[*at] {
                        flow::set_place(binding, Some(moved));
                    }
                    changed_inputs.insert(*n);
                }
                Slot::Box(n) => {
                    flow::set_place(&mut action_els[*n], Some(moved));
                    changed_actions.insert(*n);
                }
                Slot::Free(n) => free[*n].place = moved,
                Slot::Gate => {}
            }
        }
        // Leaders (to-do 272): their spines move with the block, as the boxes they join do.
        if moves {
            for (els, changed) in [
                (&mut input_els, &mut changed_inputs),
                (&mut action_els, &mut changed_actions),
            ] {
                for (n, element) in els.iter_mut().enumerate() {
                    let before = element.clone();
                    flow::shift_spines(element, by.x, by.y);
                    if *element != before {
                        changed.insert(n);
                    }
                }
            }
        }
        let texts = |texts: &[String], els: &[Element], changed: &HashSet<usize>| {
            texts
                .iter()
                .enumerate()
                .map(|(n, text)| {
                    if changed.contains(&n) {
                        super::actions::et_tostring(&els[n])
                    } else {
                        text.clone()
                    }
                })
                .collect::<Vec<String>>()
        };
        Ok((
            texts(inputs, &input_els, &changed_inputs),
            texts(actions, &action_els, &changed_actions),
        ))
    }
}
