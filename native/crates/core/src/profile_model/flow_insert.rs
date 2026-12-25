// SPDX-License-Identifier: GPL-3.0-only

//! The model's insert of a copied flow (16 S190-S193, S196, S198, S199; contract D 3.4): the
//! boxes in the lane of the drop's mode, their places, the connection from the control, and
//! the modes the insert makes, which only the insert's own Undo step takes back (the Stage 1
//! question after 3.4, answered a: `Capture` keeps no modes).

use std::collections::{BTreeMap, HashMap};
use std::sync::atomic::Ordering;

use super::refusal::Refusal;
use super::undo_list::{StepKind, StepPlace};
use super::{InputKey, ProfileModel};
use crate::action_library::flow::{is_stick, stick_id};
use crate::action_library::{FlowLevel, SavedFlow};
use crate::action_registry;
use crate::action_write::first_property;
use crate::event::InputType;
use crate::flow::{self, BoxId, Lane, Place, OUT};
use crate::flow_insert::copy::copy_flow;
use crate::flow_insert::{CopiedFlow, InsertAt, InsertChoices, InsertedFlow, MADE_MODES_GO_UNDER};
use crate::flow_layout::{self, LayoutInput, Shown};
use crate::profile_xml::Mode;

impl ProfileModel {
    /// 16 S191-S193: adds the copied boxes in `at`'s lane, places them, and for
    /// [`InsertAt::Control`] connects open end 1 from the control's first binding (made when
    /// there is none, S146), numbered last on that point (S192); the other open ends stay open,
    /// and their boxes keep the lane, so they are held and saved (S193). `Chart` and `Lane`
    /// connect nothing. Replaces and removes nothing (S191). One step "Insert <name>" (S198): it
    /// runs as a `record_step`, which inside the caller's own step (the one that also calls
    /// [`make_modes_for_insert`](Self::make_modes_for_insert)) makes no step of its own.
    ///
    /// Refused, with nothing changed and no step: while the profile is running (S199,
    /// [`Refusal::running`]); a flow that doesn't fit what the control passes (S190, A's
    /// [`SavedFlow::fits`]), with the connection check's own refusal for the open end's box (the
    /// S190 words are the editor's, the lead's D-2); a connection the check refuses.
    ///
    /// Places: `Chart` keeps the saved places' shape with its top left at `place`; `Control` and
    /// `Lane` put the box open end 1 leads into where the layout puts a new box after that
    /// control (in that lane), and the others at their saved distances from it (D-Q6 a). Boxes
    /// with no saved place get none and are laid out when drawn (16 S99).
    pub fn insert_flow(
        &mut self,
        copied: CopiedFlow,
        at: &InsertAt,
    ) -> Result<InsertedFlow, Refusal> {
        if let Some(refusal) = self.lock_refusal(false) {
            return Err(refusal);
        }
        let label = format!("Insert {}", copied.name);
        self.record_step(StepPlace::FlowEditor, StepKind::Wiring, &label, |m| {
            m.insert_copied(copied, at)
        })
    }

    /// 16 S191, contract D 3.2: [`copy_flow`] with the model's one id source (random UUIDs;
    /// tests: [`set_id_source`](Self::set_id_source)), so a library item's local ids never reach
    /// the profile. `osc_target_moves` is the plan's (`FlowPlan::osc_target_moves`, 09 S200).
    /// `at` is where it will be inserted: dropped on a control ([`InsertAt::Control`]), a box
    /// that tests open end 1's stick tests that control's stick (the user's Q3 a, 08 S120).
    pub fn copy_for_insert(
        &mut self,
        flow: &SavedFlow,
        choices: &InsertChoices,
        osc_target_moves: &BTreeMap<String, String>,
        at: &InsertAt,
    ) -> CopiedFlow {
        let drop_stick = self.drop_stick(at);
        copy_flow(
            flow,
            &mut *self.new_id,
            choices,
            osc_target_moves,
            drop_stick,
        )
    }

    /// True when the profile has a mode of these letters: its own mode check (`name_taken`,
    /// capitals and spacing ignored, 04 S40), as the lead asked for the insert (review s2
    /// finding 4). The plan's tested modes, the red marks and the modes an insert makes ask here.
    pub(crate) fn has_mode_like(&self, name: &str) -> bool {
        self.name_taken(name, "")
    }

    /// The stick an insert at `at` moves open end 1's stick to (the user's Q3 a): an
    /// [`InsertAt::Control`]'s device when it is a stick ([`flow::is_stick`], with this
    /// profile's `<device>` name for it); None on the chart or a lane, and on a Keyboard,
    /// Logical Device, OSC or vJoy control, which leave the stick ids alone (the lead, review s2
    /// finding 1). The copy and the plan (`plan_flow`) ask here.
    ///
    /// [`flow::is_stick`]: crate::action_library::flow::is_stick
    pub(crate) fn drop_stick<'a>(&self, at: &'a InsertAt) -> Option<&'a str> {
        let InsertAt::Control { key } = at else {
            return None;
        };
        let device = key.device_id.as_str();
        let id = stick_id(device);
        let name = self
            .doc
            .devices
            .iter()
            .find(|d| stick_id(&d.device_id) == id)
            .map_or("", |d| d.device_name.as_str());
        is_stick(device, name).then_some(device)
    }

    /// 16 S196: each of `modes` the profile lacks made at the top (`add_mode`), then put under
    /// the mode called Default (`set_parent`) when there is one, else left at the top (detail
    /// 3.10 e). Call it inside the insert's step, before [`insert_flow`](Self::insert_flow):
    /// the step records the modes it made (`ModelChange`'s made modes), so its Undo takes them
    /// back after the boxes and its Redo puts them back first (S198). Called outside a step it
    /// makes the modes and records nothing. Answers the modes it made; refused while the profile
    /// is running.
    pub fn make_modes_for_insert(&mut self, modes: &[String]) -> Result<Vec<String>, Refusal> {
        if let Some(refusal) = self.lock_refusal(false) {
            return Err(refusal);
        }
        let mut made = Vec::new();
        for name in modes {
            // The profile's own mode check, capitals and spacing ignored (review s2 finding 4): a
            // mode here in other capitals, or one made just now, is not made again, so
            // `add_mode`'s refusal never reaches an insert.
            if self.has_mode_like(name) {
                continue;
            }
            self.add_mode(name).map_err(|e| Refusal(e.to_string()))?;
            let parent = (name != MADE_MODES_GO_UNDER && self.mode_exists(MADE_MODES_GO_UNDER))
                .then_some(MADE_MODES_GO_UNDER);
            self.note_made_mode(name, parent);
            if let Some(parent) = parent {
                self.set_parent(name, Some(parent))
                    .map_err(|e| Refusal(e.to_string()))?;
            }
            made.push(name.clone());
        }
        Ok(made)
    }

    /// The step's record of a mode it made (16 S196, S198), the one owner of that record: inside
    /// a step (a capture) the mode and the parent it is put under go into the step's made modes,
    /// so the step's Undo takes the mode back after the boxes and its Redo puts it back first;
    /// outside a step nothing is recorded. The insert's modes and a box's New Mode... are
    /// recorded here.
    pub(super) fn note_made_mode(&mut self, name: &str, parent: Option<&str>) {
        if self.binding_undo.capturing.load(Ordering::SeqCst) {
            self.insert_made_modes.push(Mode {
                name: name.to_owned(),
                parent: parent.map(str::to_owned),
            });
        }
    }

    /// The insert inside its step.
    fn insert_copied(
        &mut self,
        copied: CopiedFlow,
        at: &InsertAt,
    ) -> Result<InsertedFlow, Refusal> {
        let CopiedFlow {
            name,
            boxes,
            open_ends,
        } = copied;
        let first = open_ends.first().map(|end| end.to.clone());
        // The control's first binding, made when there is none (S192, S146), and what it passes.
        let start = match (at, &first) {
            (InsertAt::Control { key }, Some(_)) => Some(match self.starts_of(key).first() {
                Some(start) => start.clone(),
                None => self.add_start(key, key.input_type)?,
            }),
            _ => None,
        };
        let lane = match at {
            InsertAt::Chart { lane, .. } | InsertAt::Lane { lane } => lane.clone(),
            InsertAt::Control { key } => Lane {
                mode: key.mode.clone(),
                binding: start.clone(),
            },
        };
        // The boxes, in the drop's lane, with no place yet.
        let mut saved: Vec<(BoxId, Option<Place>)> = Vec::new();
        for mut b in boxes.iter().cloned() {
            let id = b.attribute("id").unwrap_or_default().to_owned();
            saved.push((id, flow::place_of(&b)));
            flow::set_place(&mut b, None);
            flow::set_lane(&mut b, Some(lane.clone()));
            self.add_action(b);
        }
        self.sync();
        // S190: the flow fits what the control passes (A's rule over every open end).
        if let (InsertAt::Control { key }, Some(start)) = (at, &start) {
            let passes = self.input_type_of(start).unwrap_or(key.input_type);
            let flow = SavedFlow {
                name: name.clone(),
                description: String::new(),
                level: FlowLevel::Advanced,
                boxes: boxes.clone(),
                open_ends: open_ends.clone(),
                osc_targets: Vec::new(),
                osc_inputs: Vec::new(),
                stick: None,
                texts: None,
            };
            if !flow.fits(passes) {
                return Err(self.doesnt_fit(&flow, key, start, passes));
            }
        }
        if let (Some(start), Some(to)) = (&start, &first) {
            self.connect(start, OUT, to)?;
        }
        self.place_inserted(at, &saved, first.as_deref());
        for (id, _) in &saved {
            if let Some(input) = self.input_type_of(id) {
                self.made_types.insert(id.clone(), input);
            }
        }
        self.sync();
        Ok(InsertedFlow {
            boxes: saved.into_iter().map(|(id, _)| id).collect(),
            connected_from: start,
            made_modes: self
                .insert_made_modes
                .iter()
                .map(|m| m.name.clone())
                .collect(),
        })
    }

    /// The refusal of a flow that doesn't fit (S190): the connection check's own words for the
    /// first open end whose box doesn't take what `start` passes (no new words in core, D-2).
    fn doesnt_fit(
        &self,
        flow: &SavedFlow,
        key: &InputKey,
        start: &str,
        passes: InputType,
    ) -> Refusal {
        let kind_of = |id: &str| {
            flow.boxes
                .iter()
                .find(|b| b.attribute("id") == Some(id))
                .and_then(|b| b.attribute("type"))
                .unwrap_or_default()
        };
        flow.open_ends
            .iter()
            .filter(|end| !action_registry::accepts(kind_of(&end.to), passes))
            .find_map(|end| self.check_connection(start, OUT, &end.to).err())
            .unwrap_or_else(|| {
                // Not reached: the check refuses a box that doesn't take what the start passes.
                // The approved S190 shape (words table D16), the control named by its key.
                let takes = match flow.fits_inputs().first() {
                    Some(InputType::JoystickAxis) => "an axis",
                    Some(InputType::JoystickHat) => "a hat",
                    _ => "a button",
                };
                Refusal(format!(
                    "{} doesn't fit {}: it takes {takes}.",
                    flow.name,
                    key.descriptor()
                ))
            })
    }

    /// The inserted boxes' places (S191; D-Q6 a). `saved`: each box with its saved place in the
    /// flow; `first`: the box open end 1 leads into.
    fn place_inserted(
        &mut self,
        at: &InsertAt,
        saved: &[(BoxId, Option<Place>)],
        first: Option<&str>,
    ) {
        let placed: Vec<(&BoxId, Place)> = saved
            .iter()
            .filter_map(|(id, p)| Some((id, (*p)?)))
            .collect();
        if placed.is_empty() {
            return;
        }
        let corner = Place {
            x: placed.iter().map(|(_, p)| p.x).min().unwrap_or(0),
            y: placed.iter().map(|(_, p)| p.y).min().unwrap_or(0),
        };
        let (anchor_id, anchor, from) = match at {
            // The top left of the saved shape at the drop.
            InsertAt::Chart { place, .. } => (None, *place, corner),
            // Where the layout puts the first box, the others at their distances from it.
            InsertAt::Control { .. } | InsertAt::Lane { .. } => {
                let Some(id) = first.or_else(|| placed.first().map(|(id, _)| id.as_str())) else {
                    return;
                };
                let Some(laid) = self.laid_place(id) else {
                    return;
                };
                let own = saved.iter().find(|(b, _)| b == id).and_then(|(_, p)| *p);
                (Some(id.to_owned()), laid, own.unwrap_or(corner))
            }
        };
        let mut places: Vec<(&str, Place)> = placed
            .iter()
            .map(|(id, p)| {
                let place = Place {
                    x: anchor.x + (p.x - from.x),
                    y: anchor.y + (p.y - from.y),
                };
                (id.as_str(), place)
            })
            .collect();
        if let Some(id) = &anchor_id {
            if !places.iter().any(|(b, _)| b == id) {
                places.push((id.as_str(), anchor));
            }
        }
        for (id, place) in places {
            if let Some(b) = self
                .doc
                .library
                .iter_mut()
                .find(|b| b.attribute("id") == Some(id))
            {
                flow::set_place(b, Some(place));
            }
        }
        // Leaders (to-do 272): the spines inside the flow move with its boxes.
        let (dx, dy) = (anchor.x - from.x, anchor.y - from.y);
        for b in self.doc.library.iter_mut().filter(|b| {
            b.attribute("id")
                .is_some_and(|id| saved.iter().any(|(s, _)| s == id))
        }) {
            flow::shift_spines(b, dx, dy);
        }
    }

    /// The saved place the layout gives box `id` as the profile is now (its unplaced boxes laid
    /// out, 16 S99): on the view of everything, a point on the world plane.
    fn laid_place(&mut self, id: &str) -> Option<Place> {
        self.sync();
        let graph = self.flow_graph();
        let placed: HashMap<BoxId, Place> = flow_layout::places_of(&self.doc);
        let lanes = flow_layout::lanes_of(&self.doc);
        let modes = self.mode_list().to_vec();
        let laid = flow_layout::lay_out(&LayoutInput {
            graph: &graph,
            modes: &modes,
            shown: Shown::Everything,
            placed: &placed,
            lanes: &lanes,
            heights: &Default::default(),
            sizes: &Default::default(),
            central: &flow_layout::central::joined_rects(&graph, &self.doc),
            grid: self.new_item_grid(),
            preset: crate::flow_layout::Preset::LeftToRight,
            unbound: false,
        });
        let drawn = *laid.places.get(id)?;
        laid.saved_place(id, drawn)
    }

    /// A Redo of an insert's step: each mode it made comes back first, at the top, then under
    /// the parent it was put under when that mode is there (16 S198). One the profile has again
    /// (by any name of the same letters) is left as it is.
    pub(super) fn put_made_modes_back(&mut self, made: &[Mode]) {
        for mode in made {
            if self.name_taken(&mode.name, "") {
                continue;
            }
            self.doc.modes.push(Mode {
                name: mode.name.clone(),
                parent: None,
            });
            let parent = mode.parent.as_deref().filter(|p| self.mode_exists(p));
            if let Some(parent) = parent {
                if let Err(e) = self.set_parent(&mode.name, Some(parent)) {
                    log::warn!(target: "system", "Redo: the mode {} stays at the top: {e}", mode.name);
                }
            }
        }
    }

    /// An Undo (or the rollback of a refused step) of an insert's step: after its boxes went,
    /// each mode it made goes when nothing names it then (16 S196, S198): no input of the mode,
    /// no box in its lane or whose settings name it (a Condition's mode test, a Change Mode
    /// target), no mode under it, not the Startup Mode and no script's mode setting. The last
    /// mode of a profile stays.
    pub(super) fn take_made_modes_out(&mut self, made: &[Mode]) {
        for mode in made.iter().rev() {
            if !self.mode_exists(&mode.name) || self.names_mode(&mode.name) {
                continue;
            }
            if self.doc.modes.len() <= 1 {
                continue;
            }
            self.doc.modes.retain(|m| m.name != mode.name);
        }
    }

    /// Something in the profile names the mode `name`.
    fn names_mode(&self, name: &str) -> bool {
        let input = self.inputs().any(|i| i.mode == name);
        let boxes = self.doc.library.iter().any(|b| {
            flow::lane_of(b).is_some_and(|lane| lane.mode == name)
                || action_registry::modes_named(b).iter().any(|m| m == name)
        });
        let child = self
            .doc
            .modes
            .iter()
            .any(|m| m.parent.as_deref() == Some(name));
        let scripts = self.doc.scripts.elements().any(|script| {
            script.elements().any(|v| {
                v.tag == "variable"
                    && v.attribute("type") == Some("mode")
                    && first_property(v, "value")
                        .and_then(|p| p.child("value"))
                        .and_then(|value| value.text())
                        .as_deref()
                        == Some(name)
            })
        });
        input || boxes || child || scripts || self.settings.startup_mode == name
    }
}
