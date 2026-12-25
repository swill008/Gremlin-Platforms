// SPDX-License-Identifier: GPL-3.0-only

//! The model's edits of a binding as boxes and connections (16 S1, S2): its starts (a binding is
//! a start, the control's box), its boxes and the connections between them, and the one removal
//! rule (16 S8, S9; 04 S14, S71; 13 S188). Every edit but a move of boxes refuses while the
//! profile is running with [`Refusal::running`] (04 S49). A refused edit changes nothing, and its
//! sentence is the one the Binding Flow Editor's status bar and the control API show (16 S80).
//!
//! The one removal rule: a box leaves the library only when it is deleted
//! ([`delete_boxes`](ProfileModel::delete_boxes)), when [`remove_start`](ProfileModel::remove_start)
//! takes the boxes only that start reaches, or with its mode (04 S46). A box that loses its last
//! connection gets its `<lane>` (the mode and the start that reached it) and stays.

use std::collections::{HashMap, HashSet};

use super::actions::{forget_mode_in_box, forget_target_mode, rename_mode_in_box};
use super::refusal::Refusal;
use super::{CreateEnv, InputKey, ProfileModel};
use crate::action_registry;
use crate::event::InputType;
use crate::flow::{
    self, BoxConnection, BoxId, ConnectionId, FlowGraph, FreeControl, Holder, Item, Lane,
    LeaderLook, Place, SavedSize, OUT,
};
use crate::flow_layout;
use crate::profile_xml::{Binding, Element, Input, Profile};

const TO_ITSELF: &str = "Not connected: a box can't connect to itself.";
const LOOP_WITHOUT_WAIT: &str = "Not connected: that would make a loop without a Wait box.";
const NO_VJOY_OUTPUT: &str = "No vJoy device is set up as an output.";
const MAP_TO_VJOY: &str = "map-to-vjoy";

/// Where a start is kept: its device's group, its input in that group, its place among the
/// input's starts.
#[derive(Clone, Copy)]
struct StartAt {
    group: usize,
    input: usize,
    index: usize,
}

impl ProfileModel {
    // ---- starts (a binding is a start, 16 S70, S85) ------------------------------------

    /// A new binding of the input, last among its starts, working as `behavior` (Treat as),
    /// with the virtual button an axis or hat treated as a button needs (04 S69). It is not
    /// saved until something connects from it (04 S68). The control's free control box in that
    /// mode, if it had one, goes: the binding takes its part (16 S63, D-16-FREE-CONTROL).
    pub fn add_start(&mut self, key: &InputKey, behavior: InputType) -> Result<BoxId, Refusal> {
        self.refuse_running()?;
        self.doc.free_controls.retain(|free| !free_is(free, key));
        self.get_or_create_input(key);
        let id = (self.new_id)();
        let virtual_button = if super::needs_virtual_button(key.input_type, behavior) {
            super::default_virtual_button(key.input_type)
        } else {
            None
        };
        let Some(input) = self.input_mut(key) else {
            return Err(no_such(&key.descriptor()));
        };
        input.bindings.push(Binding {
            id: id.clone(),
            behavior: behavior.name().to_owned(),
            virtual_button,
            note: String::new(),
            plugin_command: None,
            place: None,
            gate_places: crate::flow::GatePlaces::default(),
            size: crate::flow::SavedSize::default(),
            gate_sizes: crate::flow::GateSizes::default(),
            gate_leaders: crate::flow::GateLeaders::default(),
            connections: Vec::new(),
        });
        self.edited();
        Ok(id)
    }

    /// Removes a binding: the start, its connections and the boxes only it reaches, the boxes
    /// whose lane names it among them (13 S72; 05 S48, S126). A box another binding reaches
    /// stays.
    pub fn remove_start(&mut self, start: &str) -> Result<(), Refusal> {
        self.refuse_running()?;
        let at = self.start_at(start).ok_or_else(|| no_such(start))?;
        let graph = self.flow_graph();
        let gone = HashSet::from([start.to_owned()]);
        let boxes = self.owned_boxes(&graph, &gone, None);
        self.input_at_mut(at).bindings.remove(at.index);
        self.remove_boxes(&boxes);
        // Leaders (to-do 272): a loose leader leaving the start goes with it.
        self.doc.leaders.retain(|l| !l.touches(start));
        self.edited();
        Ok(())
    }

    /// Moves a binding to place `to` among its input's starts, from 1 (13 S72; 04 S76): the
    /// order they run in. A place past the end is the last.
    pub fn move_start(&mut self, start: &str, to: u32) -> Result<(), Refusal> {
        self.refuse_running()?;
        let at = self.start_at(start).ok_or_else(|| no_such(start))?;
        let bindings = &mut self.input_at_mut(at).bindings;
        let target = (to.max(1) as usize).min(bindings.len()) - 1;
        if target == at.index {
            return Ok(());
        }
        let binding = bindings.remove(at.index);
        bindings.insert(target, binding);
        self.edited();
        Ok(())
    }

    /// Replaces a binding's virtual button (the control box's settings, 04 S108).
    pub fn set_virtual_button(
        &mut self,
        start: &str,
        virtual_button: Option<Element>,
    ) -> Result<(), Refusal> {
        self.refuse_running()?;
        let at = self.start_at(start).ok_or_else(|| no_such(start))?;
        let binding = self.start_mut(at);
        if binding.virtual_button == virtual_button {
            return Ok(());
        }
        binding.virtual_button = virtual_button;
        self.edited();
        Ok(())
    }

    /// Changes Treat as (04 S70, S108; 05 S46: the UI asks first): a new virtual button when one
    /// is needed, and the start's connections removed. The boxes they led to stay, each that
    /// nothing reaches any more with its lane.
    pub fn set_behavior(&mut self, start: &str, behavior: InputType) -> Result<(), Refusal> {
        self.refuse_running()?;
        let at = self.start_at(start).ok_or_else(|| no_such(start))?;
        let input = self.input_at(at);
        let input_type = InputType::from_name(&input.input_type).unwrap_or(InputType::Invalid);
        if InputType::from_name(&input.bindings[at.index].behavior).ok() == Some(behavior) {
            return Ok(());
        }
        let before = self.flow_graph();
        let binding = self.start_mut(at);
        binding.behavior = behavior.name().to_owned();
        binding.virtual_button = if super::needs_virtual_button(input_type, behavior) {
            super::default_virtual_button(input_type)
        } else {
            None
        };
        let cut: Vec<String> = binding.connections.drain(..).map(|c| c.to).collect();
        self.sync();
        self.lane_unreached(&before, &cut);
        self.edited();
        Ok(())
    }

    /// Sets a binding's Note (the control box's settings, 04 S108; 05 S43).
    pub fn set_note(&mut self, start: &str, note: &str) -> Result<(), Refusal> {
        self.refuse_running()?;
        let at = self.start_at(start).ok_or_else(|| no_such(start))?;
        let binding = self.start_mut(at);
        if binding.note == note {
            return Ok(());
        }
        note.clone_into(&mut binding.note);
        self.edited();
        Ok(())
    }

    /// Sets or clears the link of a binding made from a plugin: `<plugin id>:<command id>`, kept
    /// as plain data (15 S10). Checked as [`set_note`](Self::set_note).
    pub fn set_plugin_command(&mut self, start: &str, link: Option<&str>) -> Result<(), Refusal> {
        self.refuse_running()?;
        let at = self.start_at(start).ok_or_else(|| no_such(start))?;
        let binding = self.start_mut(at);
        if binding.plugin_command.as_deref() == link {
            return Ok(());
        }
        binding.plugin_command = link.map(str::to_owned);
        self.edited();
        Ok(())
    }

    /// The input's starts, in order: a start's index + 1 is its `BindingId.n`.
    pub fn starts_of(&self, key: &InputKey) -> Vec<BoxId> {
        self.input(key)
            .map(|input| input.bindings.iter().map(|b| b.id.clone()).collect())
            .unwrap_or_default()
    }

    // ---- free control boxes (16 S63, D-16-FREE-CONTROL) ------------------------------------

    /// A control put on the chart with no binding: its free control box in `key`'s mode, at
    /// `place` on the world plane (a box already there moves). Refused while the profile is
    /// running and for a control that has a binding in that mode (the editor shows that one).
    pub fn place_free_control(&mut self, key: &InputKey, place: Place) -> Result<(), Refusal> {
        self.refuse_running()?;
        if !self.starts_of(key).is_empty() {
            return Err(Refusal(format!(
                "{} has a binding in Mode {} already.",
                key.descriptor(),
                key.mode
            )));
        }
        if !self.mode_exists(&key.mode) {
            return Err(Refusal::mode_not_in_profile(&key.mode));
        }
        match self.doc.free_controls.iter_mut().find(|f| free_is(f, key)) {
            Some(free) => free.place = place,
            None => self.doc.free_controls.push(FreeControl {
                device_id: key.device_id.clone(),
                input_type: key.input_type.name().to_owned(),
                input_id: key.input_id.to_string(),
                mode: key.mode.clone(),
                place,
                size: crate::flow::SavedSize::default(),
            }),
        }
        self.edited();
        Ok(())
    }

    /// The free control box with this id ([`flow::free_id`]).
    pub fn free_control(&self, id: &str) -> Option<&FreeControl> {
        self.doc
            .free_controls
            .iter()
            .find(|f| flow::free_id(f) == id)
    }

    /// The free control box of `key`, if it has one.
    pub fn free_control_of(&self, key: &InputKey) -> Option<&FreeControl> {
        self.doc.free_controls.iter().find(|f| free_is(f, key))
    }

    /// Deletes free control boxes by id (Delete on a selection). False when none was there.
    pub fn remove_free_controls(&mut self, ids: &[&str]) -> Result<bool, Refusal> {
        self.refuse_running()?;
        let count = self.doc.free_controls.len();
        self.doc
            .free_controls
            .retain(|f| !ids.contains(&flow::free_id(f).as_str()));
        let changed = self.doc.free_controls.len() != count;
        if changed {
            self.edited();
        }
        Ok(changed)
    }

    /// A Device Pack's or a Device Library configuration's free control boxes (16 S63, S97):
    /// the device's free boxes in `modes` go, and `free`'s come on the device (each of a mode the
    /// profile has, for a control with no binding there).
    pub fn replace_free_controls_of(
        &mut self,
        device: &str,
        modes: &[String],
        free: &[FreeControl],
    ) {
        let device = super::normalize_uuid(device);
        let before = self.doc.free_controls.clone();
        self.doc
            .free_controls
            .retain(|f| super::normalize_uuid(&f.device_id) != device || !modes.contains(&f.mode));
        for entry in free {
            let Ok(input_type) = InputType::from_name(entry.input_type.trim()) else {
                continue;
            };
            let Ok(number) = entry.input_id.trim().parse::<i64>() else {
                continue;
            };
            let key = InputKey::new(&device, input_type, number, &entry.mode);
            if !self.mode_exists(&key.mode)
                || !self.starts_of(&key).is_empty()
                || self.free_control_of(&key).is_some()
            {
                continue;
            }
            self.doc.free_controls.push(FreeControl {
                device_id: device.clone(),
                ..entry.clone()
            });
        }
        if self.doc.free_controls != before {
            self.edited();
        }
    }

    /// Puts the free control boxes back as they were (an import taken back, 08 S79).
    pub fn set_free_controls(&mut self, free: Vec<FreeControl>) {
        if self.doc.free_controls != free {
            self.doc.free_controls = free;
            self.edited();
        }
    }

    // ---- boxes ------------------------------------------------------------------------

    /// A new box of `kind` in `lane`, nothing connected to it, its settings from the kind's
    /// template for `input` (05 S164); `place` None lays it out automatically (16 S96).
    pub fn add_box(
        &mut self,
        kind: &str,
        input: InputType,
        lane: Lane,
        place: Option<Place>,
        env: &CreateEnv,
    ) -> Result<BoxId, Refusal> {
        self.refuse_running()?;
        let id = self.make_box(kind, input, env)?;
        if let Some(index) = self.box_index(&id) {
            let element = &mut self.doc.library[index];
            flow::set_place(element, place);
            flow::set_lane(element, Some(lane));
        }
        Ok(id)
    }

    /// Insert, and a dropped Plain action (16 S134): a new box of `kind` for what `point` of
    /// `from` passes, connected from there after that point's other connections. A box the
    /// connection refuses is not kept.
    pub fn add_box_after(
        &mut self,
        from: &str,
        point: &str,
        kind: &str,
        env: &CreateEnv,
    ) -> Result<(BoxId, ConnectionId), Refusal> {
        self.refuse_running()?;
        if self.start_at(from).is_none() && self.box_index(from).is_none() {
            return Err(missing(from));
        }
        self.point_problem(from, point).map_or(Ok(()), Err)?;
        // A new box gets nothing yet and sends nothing on, so what it takes is the only check
        // that can refuse it: made before the box, so a refused Insert leaves nothing behind.
        let arriving = self.sent_from(from);
        if let Some(arriving) = arriving.filter(|t| !action_registry::accepts(kind, *t)) {
            return Err(takes(kind, &self.sender_name(from, point), arriving));
        }
        let input = arriving
            .or_else(|| action_registry::get(kind).and_then(|d| d.inputs.first().copied()))
            .unwrap_or(InputType::JoystickButton);
        let id = self.make_box(kind, input, env)?;
        match self.connect(from, point, &id) {
            Ok(connection) => Ok((id, connection)),
            Err(refusal) => {
                self.doc
                    .library
                    .retain(|a| a.attribute("id") != Some(id.as_str()));
                self.made_types.remove(&id);
                Err(refusal)
            }
        }
    }

    /// A box's settings (the settings dialog's OK, `bindings.set`, the plugin Applier): through
    /// [`flow::with_settings`], so its place, connections and lane stay. When the new settings
    /// have fewer points (the Chain's steps, Hat as Buttons' 4-way), the connections of the
    /// points that went are removed with them (16 S23; the form asks first).
    pub fn set_box_settings(&mut self, id: &str, settings: &Element) -> Result<(), Refusal> {
        self.refuse_running()?;
        let index = self.box_index(id).ok_or_else(|| no_such(id))?;
        let mut changed = flow::with_settings(&self.doc.library[index], settings);
        if changed == self.doc.library[index] {
            return Ok(());
        }
        let before = self.flow_graph();
        let kind = changed.attribute("type").unwrap_or_default().to_owned();
        let mut cut = Vec::new();
        if action_registry::get(&kind).is_some() {
            let points = action_registry::point_names(&kind, &changed);
            for connection in flow::connections_of(&changed) {
                if !points.contains(&connection.point) {
                    flow::remove_connection(&mut changed, &connection.id);
                    cut.push(connection.to);
                }
            }
        }
        self.doc.library[index] = changed;
        self.lane_unreached(&before, &cut);
        self.edited();
        Ok(())
    }

    /// Deletes these boxes with every connection to and from them, and these connections (a
    /// selection, 16 S9; 04 S71; 05 S47). The boxes after them stay, each that nothing reaches
    /// any more with its lane. A start is removed by [`remove_start`](Self::remove_start) only.
    pub fn delete_boxes(&mut self, boxes: &[&str], connections: &[&str]) -> Result<(), Refusal> {
        self.refuse_running()?;
        let before = self.flow_graph();
        let doomed: HashSet<String> = boxes
            .iter()
            .filter(|id| self.box_index(id).is_some())
            .map(|id| (*id).to_owned())
            .collect();
        let mut cut: Vec<String> = connections
            .iter()
            .filter_map(|id| self.take_connection(id))
            .collect();
        let changed = !doomed.is_empty() || !cut.is_empty();
        for id in &doomed {
            cut.extend(before.outs(id).into_iter().map(|c| c.to.clone()));
        }
        self.remove_boxes(&doomed);
        cut.retain(|to| !doomed.contains(to));
        self.lane_unreached(&before, &cut);
        if changed {
            self.edited();
        }
        Ok(())
    }

    /// An independent copy of the box and its settings, with no connections (16 S15), in the
    /// lane of the box it copies.
    pub fn duplicate_box(&mut self, id: &str) -> Result<BoxId, Refusal> {
        self.refuse_running()?;
        let index = self.box_index(id).ok_or_else(|| no_such(id))?;
        let graph = self.flow_graph();
        let lane = self.owner_lane(&graph, id);
        let new_id = (self.new_id)();
        let mut copy = flow::settings_of(&self.doc.library[index]);
        copy.set_attribute("id", &new_id);
        flow::set_lane(&mut copy, Some(lane));
        let input = self.input_type_of(id);
        self.add_action(copy);
        if let Some(input) = input {
            self.made_types.insert(new_id.clone(), input);
        }
        self.sync();
        Ok(new_id)
    }

    /// The Binding Flow Editor's Paste Here (LG17 78 a): an independent copy of each copied
    /// box, as Duplicate makes one (16 S15), at its place with its size, in `lane`, nothing
    /// connected; their new ids in order.
    pub fn paste_boxes(
        &mut self,
        copies: &[PastedBox],
        lane: &Lane,
    ) -> Result<Vec<BoxId>, Refusal> {
        self.refuse_running()?;
        let mut made = Vec::with_capacity(copies.len());
        for pasted in copies {
            let new_id = (self.new_id)();
            let mut copy = flow::settings_of(&pasted.settings);
            copy.set_attribute("id", &new_id);
            flow::set_place(&mut copy, Some(pasted.place));
            flow::set_size(&mut copy, pasted.size);
            flow::set_lane(&mut copy, Some(lane.clone()));
            self.add_action(copy);
            if let Some(input) = pasted.input {
                self.made_types.insert(new_id.clone(), input);
            }
            made.push(new_id);
        }
        self.sync();
        Ok(made)
    }

    /// The Binding Flow Editor's Paste Settings (LG17 79 a): for each box of `to` of the same
    /// kind as `source` (a box as Copy Settings held it; not that box itself), the settings it
    /// takes, `source`'s with its own label kept; only the boxes they would change. Each is
    /// written by [`set_box_settings`](Self::set_box_settings), so its place, connections and
    /// lane stay.
    pub fn pasted_settings(&self, source: &Element, to: &[&str]) -> Vec<(String, Element)> {
        let kind = source.attribute("type").unwrap_or_default();
        let from = source.attribute("id").unwrap_or_default();
        let settings = flow::settings_of(source);
        to.iter()
            .filter(|id| **id != from)
            .filter_map(|id| self.action(id).map(|target| (*id, target)))
            .filter(|(_, target)| target.attribute("type") == Some(kind))
            .map(|(id, target)| (id, target, with_label_of(&settings, target)))
            .filter(|(_, target, new)| flow::with_settings(target, new) != **target)
            .map(|(id, _, new)| (id.to_owned(), new))
            .collect()
    }

    /// Gives the chart's items their places (a drag let go, Tidy, Align, Distribute: 16 S96;
    /// D-16-MOVE-ANY): boxes, starts, free control boxes, a lane's inherited chip (by
    /// [`flow::chip_id`]) and a central box (by [`flow::central_id`], its `<central-box x y>`,
    /// 16 S72), each a point on the chart's world plane (D-16-WORLD-CANVAS), and a
    /// start's gates (by [`flow::gate_id`]), saved from the start's place. A gate put back at its
    /// home ([`flow_layout::gate_home_of`]) keeps no place unless the person sized it, so the file
    /// holds only the gates that were moved or sized. It works while the profile is running (04 S49): a place is not part of what
    /// runs.
    pub fn move_boxes(&mut self, places: &[(&str, Place)]) -> Result<(), Refusal> {
        let mut changed = false;
        for (id, place) in places {
            match flow::item_of(id) {
                Item::Box(id) => {
                    if let Some(at) = self.start_at(id) {
                        let binding = self.start_mut(at);
                        changed |= binding.place != Some(*place);
                        binding.place = Some(*place);
                    } else if let Some(index) = self.box_index(id) {
                        let element = &mut self.doc.library[index];
                        changed |= flow::place_of(element) != Some(*place);
                        flow::set_place(element, Some(*place));
                    }
                }
                Item::Gate { start, gate } => {
                    if let Some(at) = self.start_at(start) {
                        let binding = self.start_mut(at);
                        let home = flow_layout::gate_home_of(binding, gate);
                        // A sized gate keeps its place: its size rides on it (the gates
                        // contract 2.2).
                        let sized = !flow_layout::gate_size_of(binding, gate).is_auto();
                        let kept = Some(*place).filter(|p| sized || *p != home);
                        let places = &mut binding.gate_places;
                        changed |= places.get(gate) != kept;
                        places.set(gate, kept);
                    }
                }
                Item::Free { .. } => {
                    if let Some(free) = self
                        .doc
                        .free_controls
                        .iter_mut()
                        .find(|f| flow::free_id(f) == *id)
                    {
                        changed |= free.place != *place;
                        free.place = *place;
                    }
                }
                Item::Chip { mode } => {
                    if self.mode_exists(mode) {
                        let lanes = &mut self.doc.lane_places;
                        changed |= lanes.get(mode) != Some(place);
                        lanes.insert(mode.to_owned(), *place);
                    }
                }
                Item::Central { id } => {
                    changed |= flow_layout::joined::set_joined_place(&mut self.doc, id, *place);
                }
            }
        }
        if changed {
            self.edited();
        }
        Ok(())
    }

    // ---- connections ------------------------------------------------------------------

    /// A connection from `point` of `from` (a start or a box) to the box `to`, numbered last on
    /// its point (16 S20), after [`check_connection`](Self::check_connection). The box `to`, and
    /// each box it leads to, loses its lane when a start or another lane reaches it afterwards
    /// (04 S14; 16 S69: it is drawn in the band of the binding that reaches it); otherwise it
    /// keeps it.
    pub fn connect(&mut self, from: &str, point: &str, to: &str) -> Result<ConnectionId, Refusal> {
        self.connect_numbered(from, point, to, None)
    }

    /// [`connect`](Self::connect) as number `order` on its point, from 1 (`bindings.connect
    /// {order}`); the connections from there on move one later.
    pub fn connect_at(
        &mut self,
        from: &str,
        point: &str,
        to: &str,
        order: u32,
    ) -> Result<ConnectionId, Refusal> {
        self.connect_numbered(from, point, to, Some(order))
    }

    /// The checks every way of making a connection runs (the editor, the drag's red preview,
    /// an inserted item, `bindings.connect`, the plugin Applier: 16 S6, S7, S24, S79, S80; 05
    /// S144, S164), in this order: the same box; a kind that doesn't take what arrives; a
    /// different input type from the one the box (or a box after it) already gets; a loop with
    /// no Wait box.
    pub fn check_connection(&self, from: &str, point: &str, to: &str) -> Result<(), Refusal> {
        let from_box = self.doc.action(from);
        if from_box.is_none() && self.start_at(from).is_none() {
            return Err(missing(from));
        }
        if from == to {
            return Err(Refusal(TO_ITSELF.to_owned()));
        }
        let Some(to_box) = self.doc.action(to) else {
            return Err(missing(to));
        };
        if let Some(refusal) = self.point_problem(from, point) {
            return Err(refusal);
        }
        let graph = self.flow_graph();
        let types = Types::new(self, &self.doc, &graph);
        let sender = self.sender_name(from, point);
        if let Some(arriving) = types.sent(from, &mut HashSet::new()) {
            let kind = to_box.attribute("type").unwrap_or_default();
            if !action_registry::accepts(kind, arriving) {
                return Err(takes(kind, &sender, arriving));
            }
            let mut seen = HashSet::from([to.to_owned()]);
            let gets = graph
                .ins(to)
                .iter()
                .find_map(|c| types.sent(&c.from, &mut seen));
            if let Some(gets) = gets.filter(|g| family(*g) != family(arriving)) {
                return Err(already_gets(&box_name(to_box), gets, &sender, arriving));
            }
        }
        if let Some(refusal) = self.downstream_problem(&graph, from, point, to) {
            return Err(refusal);
        }
        if graph.would_loop_without_wait(from, to) {
            return Err(Refusal(LOOP_WITHOUT_WAIT.to_owned()));
        }
        Ok(())
    }

    /// Removes one connection; both boxes stay (16 S8; 13 S188), and the box it led to keeps
    /// its lane when nothing reaches it any more.
    pub fn disconnect(&mut self, connection: &str) -> Result<(), Refusal> {
        self.refuse_running()?;
        let before = self.flow_graph();
        let to = self
            .take_connection(connection)
            .ok_or_else(|| no_connection(connection))?;
        self.lane_unreached(&before, &[to]);
        self.edited();
        Ok(())
    }

    /// Moves a connection one earlier or one later among the connections of its point (16 S21;
    /// 04 S76). Already first (or last), nothing changes.
    pub fn move_connection(&mut self, connection: &str, earlier: bool) -> Result<(), Refusal> {
        self.refuse_running()?;
        let mut on_start = None;
        'find: for (_, items) in &mut self.groups {
            for binding in items.iter_mut().flat_map(|i| i.bindings.iter_mut()) {
                let Some(k) = binding.connections.iter().position(|c| c.id == connection) else {
                    continue;
                };
                let other = if earlier {
                    k.checked_sub(1)
                } else {
                    Some(k + 1).filter(|&next| next < binding.connections.len())
                };
                if let Some(other) = other {
                    binding.connections.swap(k, other);
                    renumber(binding);
                }
                on_start = Some(other.is_some());
                break 'find;
            }
        }
        if let Some(moved) = on_start {
            if moved {
                self.edited();
            }
            return Ok(());
        }
        let holder = self
            .doc
            .library
            .iter_mut()
            .find(|a| flow::connections_of(a).iter().any(|c| c.id == connection));
        let Some(holder) = holder else {
            return Err(no_connection(connection));
        };
        if flow::move_connection(holder, connection, earlier) {
            self.edited();
        }
        Ok(())
    }

    // ---- reads ------------------------------------------------------------------------

    /// The input type a box works as: what reaches it (16 S6; 05 S164), through each point's
    /// type (a Tempo's points pass a button). A start works as its Treat as. A box nothing
    /// reaches works as the type it was bound or made with; None when there is none.
    pub fn input_type_of(&self, id: &str) -> Option<InputType> {
        let graph = self.flow_graph();
        Types::new(self, &self.doc, &graph).of_box(id, &mut HashSet::new())
    }

    /// Each point of a box or start with the number of connections leaving it (16 S23), in the
    /// kind's point order; a point with connections the kind doesn't name comes after them.
    pub fn points_of(&self, id: &str) -> Vec<(String, u32)> {
        if let Some(at) = self.start_at(id) {
            let count = self.input_at(at).bindings[at.index].connections.len();
            return vec![(OUT.to_owned(), u32::try_from(count).unwrap_or(u32::MAX))];
        }
        let Some(action) = self.doc.action(id) else {
            return Vec::new();
        };
        let kind = action.attribute("type").unwrap_or_default();
        let mut points: Vec<(String, u32)> = action_registry::point_names(kind, action)
            .into_iter()
            .map(|name| (name, 0))
            .collect();
        for connection in flow::connections_of(action) {
            match points
                .iter_mut()
                .find(|(name, _)| *name == connection.point)
            {
                Some((_, count)) => *count += 1,
                None => points.push((connection.point, 1)),
            }
        }
        points
    }

    // ---- modes ------------------------------------------------------------------------

    /// A mode renamed (16 S44; 04 S44; 05 S71): every **current mode is …** test that names it
    /// and every `<lane mode>` follow. The caller notes the edit.
    pub fn rename_mode_in_mode_tests(&mut self, old: &str, new: &str) {
        for action in &mut self.doc.library {
            rename_mode_in_box(action, old, new);
        }
    }

    /// A mode deleted (16 S44; 04 S46): it leaves every **current mode is …** test and every
    /// Change Mode box's targets (a box whose kind's declared modes name it), and the boxes in
    /// its lane go with it, with the boxes only they reach. Returns the Conditions left with a
    /// test that names no mode (unfinished, 05 S45).
    pub fn forget_mode_in_mode_tests(&mut self, mode: &str) -> Vec<BoxId> {
        let graph = self.flow_graph();
        let boxes = self.owned_boxes(&graph, &HashSet::new(), Some(mode));
        self.remove_boxes(&boxes);
        let mut emptied = Vec::new();
        for action in &mut self.doc.library {
            if forget_mode_in_box(action, mode) {
                emptied.push(action.attribute("id").unwrap_or_default().to_owned());
            }
            if action_registry::modes_named(action)
                .iter()
                .any(|m| m == mode)
            {
                forget_target_mode(action, mode);
            }
        }
        emptied
    }

    // ---- the one removal rule ---------------------------------------------------------

    /// The boxes of these starts and of the lane `mode` (04 S46), which go with them: what they
    /// hold, the boxes whose lane names one of them or lies in `mode` included, less what the
    /// other holders hold, every other start and every other lane box (05 S48; 13 S72): the one
    /// "still covered" rule, [`FlowGraph::held_by`].
    pub(super) fn owned_boxes(
        &self,
        graph: &FlowGraph,
        starts: &HashSet<String>,
        mode: Option<&str>,
    ) -> HashSet<String> {
        let ours: &dyn Fn(Holder<'_>) -> bool = &|holder| match holder {
            Holder::Start(start) => starts.contains(&start.start),
            Holder::Laned(_, lane) => {
                lane.binding.as_ref().is_some_and(|b| starts.contains(b))
                    || mode.is_some_and(|m| lane.mode == m)
            }
        };
        let kept: HashSet<String> = graph.held_by(&|h| !ours(h)).into_iter().collect();
        graph
            .held_by(ours)
            .into_iter()
            .filter(|id| !kept.contains(id))
            .collect()
    }

    /// Takes these boxes out of the library with every connection into them, and every loose
    /// leader with an end on one of them (to-do 272, 16 S9).
    pub(super) fn remove_boxes(&mut self, doomed: &HashSet<String>) {
        if doomed.is_empty() {
            return;
        }
        self.doc
            .library
            .retain(|a| a.attribute("id").is_none_or(|id| !doomed.contains(id)));
        self.doc
            .leaders
            .retain(|leader| !doomed.iter().any(|id| leader.touches(id)));
        for (_, items) in &mut self.groups {
            for binding in items.iter_mut().flat_map(|i| i.bindings.iter_mut()) {
                let before = binding.connections.len();
                binding.connections.retain(|c| !doomed.contains(&c.to));
                if binding.connections.len() != before {
                    renumber(binding);
                }
            }
        }
        for action in &mut self.doc.library {
            for connection in flow::connections_of(action) {
                if doomed.contains(&connection.to) {
                    flow::remove_connection(action, &connection.id);
                }
            }
        }
        self.sync();
    }

    /// Gives each of `ids` that no start or lane reaches any more its lane (04 S14; 16 S8, S9):
    /// the one [`owner_lane`](Self::owner_lane) finds in `before`, which is the mode and start
    /// that reached it there, or, when nothing did, the lane it had there (a connection made
    /// into a parked box from what only that box reaches). A box nothing connects into is laned
    /// first, so a box after it, which it reaches, needs none.
    pub(super) fn lane_unreached(&mut self, before: &FlowGraph, ids: &[String]) {
        self.sync();
        let mut left: Vec<String> = Vec::new();
        for id in ids {
            if !left.contains(id) {
                left.push(id.clone());
            }
        }
        loop {
            let graph = self.flow_graph();
            let reached = self.reached_from_sources(&graph);
            left.retain(|id| {
                graph.kind(id).is_some()
                    && !reached.contains(id)
                    && self.doc.action(id).and_then(flow::lane_of).is_none()
            });
            if left.is_empty() {
                return;
            }
            let pick = left
                .iter()
                .position(|id| graph.ins(id).is_empty())
                .unwrap_or(0);
            let id = left.remove(pick);
            let lane = self.owner_lane(before, &id);
            if let Some(index) = self.box_index(&id) {
                flow::set_lane(&mut self.doc.library[index], Some(lane));
            }
        }
    }

    /// The lane a box belongs to in `graph` (04 S14): of the first start that reaches it, else
    /// of the first box with a lane that reaches it, else its own, else the first mode's. The
    /// lanes are read from `graph`, so a box after a deleted lane box keeps that box's lane
    /// (16 S9; 04 S14).
    fn owner_lane(&self, graph: &FlowGraph, id: &str) -> Lane {
        if let Some(start) = graph.starts_reaching(id).into_iter().next() {
            return Lane {
                mode: start.mode,
                binding: Some(start.start),
            };
        }
        for from in graph.boxes() {
            let Some(lane) = graph.lane(from) else {
                continue;
            };
            if from != id && graph.reach(&[from.as_str()]).iter().any(|b| b == id) {
                return lane.clone();
            }
        }
        graph.lane(id).cloned().unwrap_or_else(|| Lane {
            mode: self.first_mode(),
            binding: None,
        })
    }

    /// The boxes a start or a box with a lane reaches: the boxes the file writes (04 S14), the
    /// one "still covered" rule ([`FlowGraph::held`]).
    fn reached_from_sources(&self, graph: &FlowGraph) -> HashSet<String> {
        graph.held().into_iter().collect()
    }

    // ---- helpers ----------------------------------------------------------------------

    pub(super) fn refuse_running(&self) -> Result<(), Refusal> {
        self.lock_refusal(false).map_or(Ok(()), Err)
    }

    /// One edit made: noted, and the document kept in step with the inputs.
    pub(super) fn edited(&mut self) {
        self.note_edit();
        self.sync();
    }

    pub(super) fn flow_graph(&self) -> FlowGraph {
        FlowGraph::of(&self.doc)
    }

    fn start_at(&self, start: &str) -> Option<StartAt> {
        self.groups
            .iter()
            .enumerate()
            .find_map(|(group, (_, items))| {
                items.iter().enumerate().find_map(|(input, item)| {
                    let index = item.bindings.iter().position(|b| b.id == start)?;
                    Some(StartAt {
                        group,
                        input,
                        index,
                    })
                })
            })
    }

    fn input_at(&self, at: StartAt) -> &Input {
        &self.groups[at.group].1[at.input]
    }

    fn input_at_mut(&mut self, at: StartAt) -> &mut Input {
        &mut self.groups[at.group].1[at.input]
    }

    fn start_mut(&mut self, at: StartAt) -> &mut Binding {
        &mut self.input_at_mut(at).bindings[at.index]
    }

    pub(super) fn box_index(&self, id: &str) -> Option<usize> {
        self.doc
            .library
            .iter()
            .position(|a| a.attribute("id") == Some(id))
    }

    /// The kind's template for `input`, added to the library (05 S164): the template step of
    /// [`add_box`](Self::add_box).
    fn make_box(
        &mut self,
        kind: &str,
        input: InputType,
        env: &CreateEnv,
    ) -> Result<BoxId, Refusal> {
        self.create_action(kind, input, env).ok_or_else(|| {
            if kind == MAP_TO_VJOY {
                Refusal(NO_VJOY_OUTPUT.to_owned())
            } else {
                Refusal(format!(
                    "{} can't be made here.",
                    action_registry::shown_name(kind)
                ))
            }
        })
    }

    /// A point the box `from` doesn't have (a start has one, `out`; a kind this program
    /// doesn't know keeps whatever points its connections name, 16 S5).
    pub(super) fn point_problem(&self, from: &str, point: &str) -> Option<Refusal> {
        let action = self.doc.action(from)?;
        let kind = action.attribute("type").unwrap_or_default();
        let known = action_registry::get(kind).is_some();
        (known
            && !action_registry::point_names(kind, action)
                .iter()
                .any(|p| p == point))
        .then(|| {
            Refusal(format!(
                "Not connected: {} has no point {point}.",
                box_name(action)
            ))
        })
    }

    /// The input type that leaves `from` (a start's Treat as, a box's point type, else the
    /// box's own type).
    fn sent_from(&self, from: &str) -> Option<InputType> {
        let graph = self.flow_graph();
        Types::new(self, &self.doc, &graph).sent(from, &mut HashSet::new())
    }

    fn connect_numbered(
        &mut self,
        from: &str,
        point: &str,
        to: &str,
        order: Option<u32>,
    ) -> Result<ConnectionId, Refusal> {
        self.connect_leader(from, point, to, order, None, LeaderLook::default())
    }

    /// [`connect_numbered`](Self::connect_numbered) with the leader's id (a loose leader whose
    /// last free end is attached keeps its id, to-do 272; None: a new one) and its look.
    pub(super) fn connect_leader(
        &mut self,
        from: &str,
        point: &str,
        to: &str,
        order: Option<u32>,
        id: Option<ConnectionId>,
        look: LeaderLook,
    ) -> Result<ConnectionId, Refusal> {
        self.refuse_running()?;
        self.check_connection(from, point, to)?;
        let before = self.flow_graph();
        // Every box with a lane the connection makes reached: `to` and the boxes it leads to (a
        // parked Wait box behind the box `to`, 16 S24). The new connection adds nothing to what
        // `to` reaches, so `before` names them.
        let laned: Vec<String> = before
            .reach(&[to])
            .into_iter()
            .filter(|id| before.lane(id).is_some())
            .collect();
        let id = id.unwrap_or_else(|| (self.new_id)());
        let inputs = self
            .groups
            .iter_mut()
            .flat_map(|(_, items)| items.iter_mut());
        let library = &mut self.doc.library;
        insert_connection(inputs, library, &id, (from, point, to), order, look);
        if !laned.is_empty() {
            // A lane goes only when a start or another lane still reaches the box (04 S14): a
            // connection back into a parked box from what only that box reaches (a loop through
            // its Wait box, 16 S24) leaves it its lane, so neither is lost at the next save.
            for laned_id in &laned {
                if let Some(index) = self.box_index(laned_id) {
                    flow::set_lane(&mut self.doc.library[index], None);
                }
            }
            self.lane_unreached(&before, &laned);
        }
        self.edited();
        Ok(id)
    }

    /// Takes the connection `id` out of the start or box it leaves; the box it led to.
    fn take_connection(&mut self, id: &str) -> Option<String> {
        self.take_leader(id).map(|connection| connection.to)
    }

    /// Takes the connection `id` out of the start or box it leaves: the connection, its
    /// leader's look with it (to-do 272).
    pub(super) fn take_leader(&mut self, id: &str) -> Option<BoxConnection> {
        let mut from_start = None;
        'find: for (_, items) in &mut self.groups {
            for binding in items.iter_mut().flat_map(|i| i.bindings.iter_mut()) {
                if let Some(k) = binding.connections.iter().position(|c| c.id == id) {
                    from_start = Some(binding.connections.remove(k));
                    renumber(binding);
                    break 'find;
                }
            }
        }
        if from_start.is_some() {
            self.sync();
            return from_start;
        }
        for action in &mut self.doc.library {
            let found = flow::connections_of(action)
                .into_iter()
                .find(|c| c.id == id);
            if let Some(connection) = found {
                flow::remove_connection(action, id);
                return Some(connection);
            }
        }
        None
    }

    /// The sender of a connection as a refusal names it: a start by its control ("X Axis"), a
    /// box by its name with the point when it has named ones ("Tempo (short)").
    fn sender_name(&self, from: &str, point: &str) -> String {
        if let Some(at) = self.start_at(from) {
            let input = self.input_at(at);
            return crate::references::control_word(
                &input.device_id,
                &input.input_type,
                &input.input_id,
            );
        }
        let name = self
            .doc
            .action(from)
            .map_or_else(|| from.to_owned(), box_name);
        if point.is_empty() || point == OUT {
            name
        } else {
            format!("{name} ({point})")
        }
    }

    /// A box after `to` whose input type the new connection would change to one it doesn't
    /// take, or to one another of its connections doesn't bring (16 S6: a box takes the type of
    /// what reaches it).
    fn downstream_problem(
        &self,
        before: &FlowGraph,
        from: &str,
        point: &str,
        to: &str,
    ) -> Option<Refusal> {
        let mut after = self.doc.clone();
        insert_connection(
            after.inputs.iter_mut(),
            &mut after.library,
            "",
            (from, point, to),
            None,
            LeaderLook::default(),
        );
        let graph = FlowGraph::of(&after);
        let old = Types::new(self, &self.doc, before);
        let new = Types::new(self, &after, &graph);
        // Only a box something new arrives at is checked: a file read with a mixed box elsewhere
        // doesn't refuse an unrelated connection.
        for id in graph.reach(&[to]).into_iter().skip(1) {
            let something_new = graph.ins(&id).iter().any(|c| {
                let now = new.sent(&c.from, &mut HashSet::from([id.clone()]));
                let was = old.sent(&c.from, &mut HashSet::from([id.clone()]));
                now.map(family) != was.map(family)
            });
            if !something_new {
                continue;
            }
            let action = after.action(&id)?;
            let kind = action.attribute("type").unwrap_or_default();
            let mut first: Option<InputType> = None;
            for connection in graph.ins(&id) {
                let mut seen = HashSet::from([id.clone()]);
                let Some(arriving) = new.sent(&connection.from, &mut seen) else {
                    continue;
                };
                let sender = self.sender_name(&connection.from, &connection.point);
                if !action_registry::accepts(kind, arriving) {
                    return Some(takes(kind, &sender, arriving));
                }
                match first {
                    None => first = Some(arriving),
                    Some(gets) if family(gets) != family(arriving) => {
                        return Some(already_gets(&box_name(action), gets, &sender, arriving));
                    }
                    Some(_) => {}
                }
            }
        }
        None
    }
}

/// The input types that travel along connections (16 S6; 05 S164): a start sends its Treat as;
/// a box sends its kind's point type, else what reaches it. Every walk keeps a seen-set (06
/// S200).
struct Types<'a> {
    model: &'a ProfileModel,
    graph: &'a FlowGraph,
    starts: HashMap<&'a str, InputType>,
}

impl<'a> Types<'a> {
    fn new(model: &'a ProfileModel, profile: &'a Profile, graph: &'a FlowGraph) -> Self {
        let starts = profile
            .inputs
            .iter()
            .flat_map(|i| &i.bindings)
            .filter_map(|b| Some((b.id.as_str(), InputType::from_name(&b.behavior).ok()?)))
            .collect();
        Self {
            model,
            graph,
            starts,
        }
    }

    fn start(&self, id: &str) -> Option<InputType> {
        self.starts.get(id).copied()
    }

    /// What leaves `from`.
    fn sent(&self, from: &str, seen: &mut HashSet<String>) -> Option<InputType> {
        if let Some(kind) = self.start(from) {
            return Some(kind);
        }
        let kind = self.graph.kind(from)?;
        if let Some(passed) = action_registry::get(kind).and_then(|d| d.point_type) {
            return Some(passed);
        }
        self.of_box(from, seen)
    }

    /// What reaches `id`: its first connection in that brings a type, else the type it was
    /// bound or made with.
    fn of_box(&self, id: &str, seen: &mut HashSet<String>) -> Option<InputType> {
        if let Some(kind) = self.start(id) {
            return Some(kind);
        }
        if !seen.insert(id.to_owned()) {
            return None;
        }
        self.graph
            .ins(id)
            .iter()
            .find_map(|c| self.sent(&c.from, seen))
            .or_else(|| self.model.behavior_of(id))
    }
}

/// Adds the connection `id` from `point` of `from` (a start or a box) to `to`, as number `at`
/// on its point (None: the last).
fn insert_connection<'a>(
    inputs: impl Iterator<Item = &'a mut Input>,
    library: &mut [Element],
    id: &str,
    (from, point, to): (&str, &str, &str),
    at: Option<u32>,
    look: LeaderLook,
) {
    for input in inputs {
        if let Some(binding) = input.bindings.iter_mut().find(|b| b.id == from) {
            let len = binding.connections.len();
            let index = at.map_or(len, |n| (n.max(1) as usize - 1).min(len));
            binding.connections.insert(
                index,
                BoxConnection {
                    id: id.to_owned(),
                    from: from.to_owned(),
                    point: OUT.to_owned(),
                    to: to.to_owned(),
                    order: 0,
                    look,
                },
            );
            renumber(binding);
            return;
        }
    }
    if let Some(action) = library.iter_mut().find(|a| a.attribute("id") == Some(from)) {
        flow::add_connection(action, id, point, to, at);
        flow::set_look(action, id, &look);
    }
}

/// A start's connections numbered from 1 in their order (16 S20), each from the start's `out`.
fn renumber(binding: &mut Binding) {
    for (connection, order) in binding.connections.iter_mut().zip(1u32..) {
        connection.order = order;
        connection.from.clone_from(&binding.id);
        OUT.clone_into(&mut connection.point);
    }
}

/// A box as a refusal or a label names it: its label, else its kind's shown name.
pub fn box_name(action: &Element) -> String {
    box_name_or(action, action_registry::shown_name)
}

/// [`box_name`] with the kind's name from `kind_name` (given the type tag), for a caller that knows a
/// name the registry may not (the rules' own registered name).
pub fn box_name_or(action: &Element, kind_name: impl FnOnce(&str) -> String) -> String {
    own_label(action).unwrap_or_else(|| kind_name(action.attribute("type").unwrap_or_default()))
}

/// A box's own label (its `action-label`), when it has one that isn't blank.
fn own_label(action: &Element) -> Option<String> {
    action
        .elements()
        .find(|p| {
            p.tag == "property"
                && p.child("name").and_then(Element::text).as_deref() == Some("action-label")
        })
        .and_then(|p| p.child("value"))
        .and_then(Element::text)
        .filter(|t| !t.trim().is_empty())
}

/// A key counts as a button for the rule of one input type per box: 16 S6 names three types,
/// button, axis and hat.
fn family(kind: InputType) -> InputType {
    match kind {
        InputType::Keyboard | InputType::VirtualButton => InputType::JoystickButton,
        other => other,
    }
}

/// "a button", "an axis", "a hat".
fn type_words(kind: InputType) -> &'static str {
    match kind {
        InputType::JoystickAxis => "an axis",
        InputType::JoystickHat => "a hat",
        InputType::Keyboard => "a key",
        InputType::JoystickButton | InputType::VirtualButton => "a button",
        InputType::Mouse => "a mouse input",
        InputType::Invalid => "an unknown input",
    }
}

/// "Not connected: Tempo takes a button, and X Axis is an axis." (16 S6, S80).
fn takes(kind: &str, sender: &str, arriving: InputType) -> Refusal {
    let mut taken: Vec<&str> = Vec::new();
    for input in action_registry::get(kind).map_or(&[][..], |d| d.inputs) {
        let words = type_words(family(*input));
        if !taken.contains(&words) {
            taken.push(words);
        }
    }
    Refusal(format!(
        "Not connected: {} takes {}, and {sender} is {}.",
        action_registry::shown_name(kind),
        taken.join(" or "),
        type_words(arriving)
    ))
}

/// "Not connected: Map to vJoy already gets a button, and X Axis is an axis." (16 S6).
fn already_gets(name: &str, gets: InputType, sender: &str, arriving: InputType) -> Refusal {
    Refusal(format!(
        "Not connected: {name} already gets {}, and {sender} is {}.",
        type_words(gets),
        type_words(arriving)
    ))
}

/// A connection to or from a box that isn't there is not made (05 S144).
fn missing(id: &str) -> Refusal {
    Refusal(format!("Not connected: there is no box {id}."))
}

/// The free control box is `key`'s: its control and mode, the device compared as a uuid.
fn free_is(free: &FreeControl, key: &InputKey) -> bool {
    free.mode == key.mode
        && super::normalize_uuid(&free.device_id) == key.device_id
        && InputType::from_name(free.input_type.trim()).is_ok_and(|t| t == key.input_type)
        && free
            .input_id
            .trim()
            .parse::<i64>()
            .is_ok_and(|n| n == key.input_id)
}

/// A box the Binding Flow Editor's Cut or Copy holds for Paste Here (LG17 78 a): its settings
/// (`flow::settings_of`), where it goes, its size and what its input was.
#[derive(Clone, Debug, PartialEq)]
pub struct PastedBox {
    pub settings: Element,
    pub place: Place,
    pub size: SavedSize,
    pub input: Option<InputType>,
}

/// `settings` with `target`'s own label in place of its own (Paste Settings keeps each box's
/// name, LG17 79 a): the `action-label` property swapped, removed when `target` has none.
fn with_label_of(settings: &Element, target: &Element) -> Element {
    let is_label = |node: &crate::profile_xml::Node| match node {
        crate::profile_xml::Node::Element(e) => {
            e.tag == "property"
                && e.child("name").and_then(Element::text).as_deref() == Some("action-label")
        }
        _ => false,
    };
    let own = target.children.iter().find(|node| is_label(node)).cloned();
    let mut out = settings.clone();
    match (out.children.iter().position(is_label), own) {
        (Some(at), Some(own)) => out.children[at] = own,
        (Some(at), None) => {
            out.children.remove(at);
        }
        (None, Some(own)) => {
            // Before the activation mode, as the kinds write them (`LABEL_AND_MODE`).
            let at = out
                .children
                .iter()
                .position(|node| matches!(node, crate::profile_xml::Node::Element(e) if crate::action_write::is_label_or_mode(e)))
                .unwrap_or(out.children.len());
            out.children.insert(at, own);
        }
        (None, None) => {}
    }
    out
}

fn no_such(id: &str) -> Refusal {
    Refusal(format!("There is no box or binding {id}."))
}

fn no_connection(id: &str) -> Refusal {
    Refusal(format!("There is no connection {id}."))
}
