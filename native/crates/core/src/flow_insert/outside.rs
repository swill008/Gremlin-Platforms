// SPDX-License-Identifier: GPL-3.0-only

//! What an insert's **Create** makes outside the profile (16 S197, S198; 09 S200; contract D-OWNERS 1.4): the Logical
//! Device inputs, OSC inputs and OSC targets the Before box selected. They are made in memory only, so the title shows
//! `*` and the next File › Save Profile writes their files (D-Q10 a). They ride along as the page part of the insert's
//! one Undo step (place `StepPlace::FlowEditor`, D-Q2 a): Undo takes them out, Redo puts them back.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use crate::burst::Turns;
use crate::device_pack::plan_lines;
use crate::event::InputType;
use crate::logical_device::LogicalDeviceRows;
use crate::notices::Topic;
use crate::osc_device::OscDevice;
use crate::owners::Doc;
use crate::profile_model::{PagePart, PageRestore};
use crate::py_repr::value_str;
use crate::sync::lock;

use super::plan::{logical_name, FlowPlan};
use super::plan_facts::PlanFacts;

/// The state's keys.
const LOGICAL: &str = "logical";
const OSC_INPUTS: &str = "oscInputs";
const OSC_TARGETS: &str = "oscTargets";

/// One side of a FlowEditor page part (the lead's general shape, shared with an in-place edit of a shared item):
/// each item as it should be, or `None` when it shouldn't be there, by its key. The restore sets each item to its
/// value, so one restore serves every FlowEditor step. As JSON: `{"logical": {uid: row|null}, "oscInputs":
/// {uid: row|null}, "oscTargets": {id: target|null}}`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct OutsideState {
    /// Logical Device inputs by uid: `LogicalRow::to_json()`, or None.
    pub logical: BTreeMap<String, Option<Value>>,
    /// OSC inputs by uid: `OscRow::to_json()`, or None.
    pub osc_inputs: BTreeMap<String, Option<Value>>,
    /// Send OSC targets by id: {id, name, host, port}, or None.
    pub osc_targets: BTreeMap<String, Option<Doc>>,
}

impl OutsideState {
    pub fn to_json(&self) -> Value {
        fn side<T: serde::Serialize>(items: &BTreeMap<String, Option<T>>) -> Value {
            Value::Object(
                items
                    .iter()
                    .map(|(key, item)| (key.clone(), json!(item)))
                    .collect(),
            )
        }
        let mut state = Map::new();
        state.insert(LOGICAL.into(), side(&self.logical));
        state.insert(OSC_INPUTS.into(), side(&self.osc_inputs));
        state.insert(OSC_TARGETS.into(), side(&self.osc_targets));
        Value::Object(state)
    }

    /// A page part's side read back (a key that isn't an object reads as nothing).
    pub fn from_json(state: &Value) -> Self {
        let side = |key: &str| -> BTreeMap<String, Option<Value>> {
            state
                .get(key)
                .and_then(Value::as_object)
                .map(|items| {
                    items
                        .iter()
                        .map(|(k, item)| (k.clone(), (!item.is_null()).then(|| item.clone())))
                        .collect()
                })
                .unwrap_or_default()
        };
        Self {
            logical: side(LOGICAL),
            osc_inputs: side(OSC_INPUTS),
            osc_targets: side(OSC_TARGETS)
                .into_iter()
                .map(|(k, item)| (k, item.and_then(|t| t.as_object().cloned())))
                .collect(),
        }
    }
}

/// What an insert's Create made outside the profile, as its owners hold it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct MadeOutside {
    /// `LogicalRow::to_json()` of each Logical Device input made.
    pub logical: Vec<Value>,
    /// `OscRow::to_json()` of each OSC input made.
    pub osc_inputs: Vec<Value>,
    /// Each OSC target made: {id, name, host, port}.
    pub osc_targets: Vec<Doc>,
}

impl MadeOutside {
    /// Nothing was made.
    pub fn is_empty(&self) -> bool {
        self.logical.is_empty() && self.osc_inputs.is_empty() && self.osc_targets.is_empty()
    }

    /// The insert step's page part (place `StepPlace::FlowEditor`): `before` names every made item as not there
    /// (what Undo hands the restore), `after` names each as it was made (Redo). No device, no modes (the modes an
    /// insert made are the model part's). None when nothing was made: the step is then a plain `record_step`.
    pub fn page_part(&self) -> Option<PagePart> {
        if self.is_empty() {
            return None;
        }
        Some(PagePart {
            device: None,
            modes: Vec::new(),
            before: self.state(false).to_json(),
            after: self.state(true).to_json(),
        })
    }

    /// Every made item, each as made (`there`) or as not there.
    fn state(&self, there: bool) -> OutsideState {
        let row = |item: &Value| there.then(|| item.clone());
        OutsideState {
            logical: self.logical.iter().map(|r| (uid_of(r), row(r))).collect(),
            osc_inputs: self
                .osc_inputs
                .iter()
                .map(|r| (uid_of(r), row(r)))
                .collect(),
            osc_targets: self
                .osc_targets
                .iter()
                .map(|t| (plan_lines::row_text(t, "id"), there.then(|| t.clone())))
                .collect(),
        }
    }
}

/// A row's uid, as text ("" when it has none).
fn uid_of(row: &Value) -> String {
    row.get("uid").map(value_str).unwrap_or_default()
}

/// Which owners a set changed, so only those are told.
#[derive(Clone, Copy, Default)]
struct Told {
    osc_inputs: bool,
    osc_targets: bool,
}

/// The program's owners an insert creates in: its one Logical Device rows, its OSC rows (with OSC's file, the
/// targets), and the main thread's turns (the restore's notices wait for one).
#[derive(Clone)]
pub struct OutsideOwners {
    pub logical: Arc<LogicalDeviceRows>,
    pub osc: Arc<OscDevice>,
    pub turns: Arc<dyn Turns>,
    /// What the last Redo had to change, for the status bar (the lead's Q4 d); taken once.
    note: Arc<Mutex<Option<String>>>,
}

impl OutsideOwners {
    pub fn new(
        logical: Arc<LogicalDeviceRows>,
        osc: Arc<OscDevice>,
        turns: Arc<dyn Turns>,
    ) -> Self {
        Self {
            logical,
            osc,
            turns,
            note: Arc::default(),
        }
    }

    /// 16 S197, 09 S200, D-Q10 a: makes in memory what `plan.choices` selects of the plan's missing Logical Device
    /// inputs (by the name the box lists, "Button 3"), OSC inputs (by [`PlanFacts::osc_input_name`]) and OSC targets
    /// (by id); nothing is saved, so the title shows `*` and the next File › Save Profile writes them. All or
    /// nothing: when one can't be made, those made are taken out again and the owner's own refusal is answered.
    /// Then the Logical page (the rows' own notice), OSC's page and OSC's target readers are told, each only when
    /// its part changed. Call it before the profile's lock (R7). What it makes keeps the uid or id the flow's boxes
    /// name, so the copy needs no move for it.
    pub fn make(&self, plan: &FlowPlan) -> Result<MadeOutside, String> {
        let mut made = MadeOutside::default();
        if let Err(why) = self.make_into(plan, &mut made) {
            self.take_back(&made);
            return Err(why);
        }
        self.tell(Told {
            osc_inputs: !made.osc_inputs.is_empty(),
            osc_targets: !made.osc_targets.is_empty(),
        });
        Ok(made)
    }

    fn make_into(&self, plan: &FlowPlan, made: &mut MadeOutside) -> Result<(), String> {
        let choices = &plan.choices;
        for (kind, number, uid) in &plan.missing_logical {
            if !choices.make_logical.contains(&logical_name(kind, *number)) {
                continue;
            }
            let kind = InputType::from_name(kind).map_err(|error| error.to_string())?;
            let row = self
                .logical
                .add_unsaved(kind, *number, uid)
                .map_err(|error| error.value().to_owned())?;
            made.logical.push(row.to_json());
        }
        for row in &plan.osc_inputs {
            if !choices
                .make_osc_inputs
                .contains(&PlanFacts::osc_input_name(row))
            {
                continue;
            }
            let input = self.osc.create_from_row(row).map_err(|error| error.value)?;
            made.osc_inputs.push(input.to_json());
        }
        for row in &plan.osc_targets {
            if !choices
                .make_osc_targets
                .contains(&plan_lines::row_text(row, "id"))
            {
                continue;
            }
            if self.osc.add_target_unsaved(row)? {
                made.osc_targets.push(row.clone());
            }
        }
        Ok(())
    }

    /// The insert's step was refused after [`make`](Self::make) (running, doesn't fit, a connection refused):
    /// takes `made` out again, at once.
    pub fn take_back(&self, made: &MadeOutside) {
        let told = self.set(&made.state(false));
        self.tell(told);
    }

    /// The FlowEditor page restore's body: sets each item `state` names to its value (None: taken out; a row: put
    /// in, or put in place of a different one), with the same uids and ids; takes out first (targets, OSC inputs,
    /// Logical Device inputs), then puts in the other way round. Never refuses: a failure is one log line. It runs
    /// while the profile is held, so it calls no model and takes no profile lock; it writes the owners under their
    /// own locks (as B1's OSC restore does) and says their notices on the next main-thread turn.
    pub fn restore(&self, state: &Value) {
        let told = self.set(&OutsideState::from_json(state));
        let owners = self.clone();
        self.turns.to_main(Box::new(move || owners.tell(told)));
    }

    /// The FlowEditor page restore (16 S198, D-Q2 a): registered on the model before the insert's step
    /// (`set_page_restore(StepPlace::FlowEditor, ..)`); holds only these owners.
    pub fn page_restore(&self) -> PageRestore {
        let owners = self.clone();
        Box::new(move |state: &Value| owners.restore(state))
    }

    /// What the last Redo had to change ("Button 3 was taken, so the input came back as Button 3 (2)."), once; the
    /// editor shows it in its status bar after a Redo (the lead's Q4 d). It is in the log too.
    pub fn take_note(&self) -> Option<String> {
        lock(&self.note).take()
    }

    /// Sets each item of `state` to its value, in memory; answers which owners changed.
    fn set(&self, state: &OutsideState) -> Told {
        let mut told = Told::default();
        for (id, target) in &state.osc_targets {
            if target.is_none() && self.osc.take_out_target_unsaved(id) {
                told.osc_targets = true;
            }
        }
        for (uid, row) in &state.osc_inputs {
            if row.is_none() && self.osc.take_out_input_unsaved(uid) {
                told.osc_inputs = true;
            }
        }
        for (uid, row) in &state.logical {
            if row.is_none() {
                self.logical.take_out_unsaved(uid);
            }
        }
        let mut notes: Vec<String> = Vec::new();
        for (uid, row) in &state.logical {
            let Some(row) = row else { continue };
            match self.logical.replace_unsaved(row) {
                // There: set where it is (an in-place edit's Undo gives the list back exactly).
                Ok(true) => continue,
                Ok(false) => {}
                Err(error) => {
                    log::error!(
                        target: "system",
                        "The Logical Device input {uid} couldn't be put back: {}",
                        error.value()
                    );
                    continue;
                }
            }
            // Not there: it comes back at the end, as the insert first made it.
            match self.logical.put_back_unsaved(row) {
                Ok(Some(label)) => {
                    let wanted = row.get("label").map(value_str).unwrap_or_default();
                    notes.push(format!(
                        "{wanted} was taken, so the input came back as {label}."
                    ));
                }
                Ok(None) => {}
                Err(error) => log::error!(
                    target: "system",
                    "The Logical Device input {uid} couldn't be put back: {}",
                    error.value()
                ),
            }
        }
        for (uid, row) in &state.osc_inputs {
            let Some(doc) = row.as_ref().and_then(Value::as_object) else {
                continue;
            };
            let put = match self.osc.replace_input_unsaved(doc) {
                Ok(true) => Ok(()),
                Ok(false) => self.osc.create_from_row(doc).map(|_| ()),
                Err(error) => Err(error),
            };
            told.osc_inputs = true;
            if let Err(error) = put {
                log::error!(
                    target: "system",
                    "The OSC input {uid} couldn't be put back: {}",
                    error.value
                );
            }
        }
        for (id, target) in &state.osc_targets {
            let Some(target) = target else { continue };
            let put = match self.osc.replace_target_unsaved(target) {
                Ok(true) => Ok(true),
                Ok(false) => self.osc.add_target_unsaved(target),
                Err(error) => Err(error),
            };
            match put {
                Ok(changed) => told.osc_targets |= changed,
                Err(error) => log::error!(
                    target: "system",
                    "The OSC target {id} couldn't be put back: {error}"
                ),
            }
        }
        if !notes.is_empty() {
            let note = notes.join(" ");
            log::info!(target: "system", "{note}");
            *lock(&self.note) = Some(note);
        }
        told
    }

    /// OSC's page and the readers of its targets are told (the Logical page hears the rows' own notice).
    fn tell(&self, told: Told) {
        if told.osc_inputs {
            self.osc.emit_modified();
        }
        if told.osc_targets {
            self.osc.say(Topic::OscServerSettingsChanged);
        }
    }
}
