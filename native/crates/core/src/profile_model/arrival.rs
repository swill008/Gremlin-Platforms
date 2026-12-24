// SPDX-License-Identifier: GPL-3.0-only

//! Items that come from another profile (16 S97; 08 S148; D-16-WORLD-CANVAS): the places they
//! bring are points on that profile's world plane, so before they are added their blocks move
//! onto this profile's world ([`flow_layout::arrival_shifts`], the one owner of where).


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
    /// configuration's free control boxes), with every place moved: the incoming items of one
    /// mode keep their shape and move as one block onto the first free row of the mode's band
    /// here, below the items already there. An item with no place stays without one; a text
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
        let box_modes = box_modes(&input_els, &action_els);
        let mut arriving: Vec<(Slot, Arriving)> = Vec::new();
        for (n, input) in input_els.iter().enumerate() {
            let mode = mode_of(input.child("mode").and_then(Element::text).as_deref());
            for (at, child) in input.children.iter().enumerate() {
                let Node::Element(binding) = child else {
                    continue;
                };
                let Some(place) = flow::place_of(binding).filter(|_| binding.tag == "binding")
                else {
                    continue;
                };
                arriving.push((
                    Slot::Start(n, at),
                    Arriving {
                        mode: mode.clone(),
                        place,
                        start: true,
                    },
                ));
                let gates = flow::gate_places_of(binding);
                for gate in flow::Gate::ALL {
                    if let Some(by) = gates.get(gate) {
                        arriving.push((
                            Slot::Gate,
                            Arriving {
                                mode: mode.clone(),
                                place: Place {
                                    x: place.x.saturating_add(by.x),
                                    y: place.y.saturating_add(by.y),
                                },
                                start: false,
                            },
                        ));
                    }
                }
            }
        }
        for (n, action) in action_els.iter().enumerate() {
            let (Some(place), Some(mode)) = (
                flow::place_of(action),
                action
                    .attribute("id")
                    .and_then(|id| box_modes.get(&id.to_ascii_lowercase())),
            ) else {
                continue;
            };
            arriving.push((
                Slot::Box(n),
                Arriving {
                    mode: mode.clone(),
                    place,
                    start: false,
                },
            ));
        }
        for (n, entry) in free.iter().enumerate() {
            arriving.push((
                Slot::Free(n),
                Arriving {
                    mode: mode_of(Some(&entry.mode)),
                    place: entry.place,
                    start: false,
                },
            ));
        }
        let graph = self.flow_graph();
        let mut placed = flow_layout::places_of(self.document());
        for (id, place) in self.first_places() {
            placed.entry(id.clone()).or_insert(*place);
        }
        let lanes = flow_layout::lanes_of(self.document());
        let target = LayoutInput {
            graph: &graph,
            modes: self.mode_list(),
            shown: Shown::Everything,
            placed: &placed,
            lanes: &lanes,
            heights: &Default::default(),
        };
        let items: Vec<Arriving> = arriving.iter().map(|(_, a)| a.clone()).collect();
        let shifts = flow_layout::arrival_shifts(&target, &items);
        let mut changed_inputs: HashSet<usize> = HashSet::new();
        let mut changed_actions: HashSet<usize> = HashSet::new();
        for (slot, item) in &arriving {
            let Some(&dy) = shifts.get(&item.mode).filter(|dy| **dy != 0) else {
                continue;
            };
            let moved = Place {
                x: item.place.x,
                y: item.place.y.saturating_add(dy),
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

/// The mode an incoming text names ("" is Default).
fn mode_of(mode: Option<&str>) -> String {
    match mode.map(str::trim) {
        Some(mode) if !mode.is_empty() => mode.to_owned(),
        _ => "Default".to_owned(),
    }
}

/// The mode every incoming box is drawn in (lower-case id to mode): its `<lane>`'s, else the
/// mode of the first incoming start whose connections reach it (16 S99).
fn box_modes(inputs: &[Element], actions: &[Element]) -> HashMap<String, String> {
    let mut modes: HashMap<String, String> = HashMap::new();
    for action in actions {
        let lane = flow::lane_of(action).filter(|lane| !lane.mode.trim().is_empty());
        if let (Some(id), Some(lane)) = (action.attribute("id"), lane) {
            modes.insert(id.to_ascii_lowercase(), lane.mode);
        }
    }
    let by_id: HashMap<String, &Element> = actions
        .iter()
        .filter_map(|a| Some((a.attribute("id")?.to_ascii_lowercase(), a)))
        .collect();
    let mut seen: HashSet<String> = HashSet::new();
    for input in inputs {
        let mode = mode_of(input.child("mode").and_then(Element::text).as_deref());
        let mut open: Vec<String> = input
            .elements()
            .filter(|e| e.tag == "binding")
            .flat_map(flow::connections_of)
            .map(|c| c.to.to_ascii_lowercase())
            .collect();
        while let Some(id) = open.pop() {
            let Some(action) = by_id.get(&id) else {
                continue;
            };
            if !seen.insert(id.clone()) {
                continue;
            }
            modes.entry(id).or_insert_with(|| mode.clone());
            open.extend(
                flow::connections_of(action)
                    .into_iter()
                    .map(|c| c.to.to_ascii_lowercase()),
            );
        }
    }
    modes
}
