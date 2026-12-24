// SPDX-License-Identifier: GPL-3.0-only

//! What an insert's **Create** makes outside the profile (16 S197, S198; 09 S200; contract D-OWNERS 1.4): the Logical
//! Device inputs, OSC inputs and OSC targets the Before box selected. They are made in memory only, so the title shows
//! `*` and the next File › Save Profile writes their files (D-Q10 a). They ride along as the page part of the insert's
//! one Undo step (place `StepPlace::FlowEditor`, D-Q2 a): Undo takes them out, Redo puts them back.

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

/// The state's keys (one shape for both sides of the page part, so the restore needs no direction).
pub(crate) const MADE: &str = "made";
pub(crate) const LOGICAL: &str = "logical";
pub(crate) const OSC_INPUTS: &str = "oscInputs";
pub(crate) const OSC_TARGETS: &str = "oscTargets";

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

    /// The insert step's page part (place `StepPlace::FlowEditor`): `before` is the state with "made": false (what
    /// Undo hands the restore), `after` the same with "made": true (Redo). No device, no modes (the modes an insert
    /// made are the model part's). None when nothing was made: the step is then a plain `record_step`.
    pub fn page_part(&self) -> Option<PagePart> {
        if self.is_empty() {
            return None;
        }
        Some(PagePart {
            device: None,
            modes: Vec::new(),
            before: self.state(false),
            after: self.state(true),
        })
    }

    /// The page part's state: these lists, and whether they are made (true) or taken out (false).
    pub(crate) fn state(&self, made: bool) -> Value {
        let mut state = Map::new();
        state.insert(MADE.into(), json!(made));
        state.insert(LOGICAL.into(), json!(self.logical));
        state.insert(OSC_INPUTS.into(), json!(self.osc_inputs));
        state.insert(OSC_TARGETS.into(), json!(self.osc_targets));
        Value::Object(state)
    }
}

impl MadeOutside {
    /// A page part's state read back: whether it is the made side, and the lists.
    fn from_state(state: &Value) -> (bool, MadeOutside) {
        let list = |key: &str| {
            state
                .get(key)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let made = MadeOutside {
            logical: list(LOGICAL),
            osc_inputs: list(OSC_INPUTS),
            osc_targets: list(OSC_TARGETS)
                .into_iter()
                .filter_map(|t| t.as_object().cloned())
                .collect(),
        };
        (state.get(MADE).and_then(Value::as_bool) == Some(true), made)
    }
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
            self.apply(&made, false);
            self.tell(&made);
            return Err(why);
        }
        self.tell(&made);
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
        self.apply(made, false);
        self.tell(made);
    }

    /// The FlowEditor page restore's body: "made": false takes out (targets, OSC inputs, Logical Device inputs),
    /// "made": true puts back (the other way round), with the same uids and ids. Never refuses: a failure is one log
    /// line. It runs while the profile is held, so it calls no model and takes no profile lock; it writes the owners
    /// under their own locks (as B1's OSC restore does) and says their notices on the next main-thread turn.
    pub fn restore(&self, state: &Value) {
        let (present, made) = MadeOutside::from_state(state);
        self.apply(&made, present);
        let owners = self.clone();
        self.turns.to_main(Box::new(move || owners.tell(&made)));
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

    /// Takes `made` out (`present` false) or puts it back (true), in memory.
    fn apply(&self, made: &MadeOutside, present: bool) {
        let uid = |row: &Value| row.get("uid").map(value_str).unwrap_or_default();
        if !present {
            for target in &made.osc_targets {
                self.osc
                    .take_out_target_unsaved(&plan_lines::row_text(target, "id"));
            }
            for row in &made.osc_inputs {
                self.osc.take_out_input_unsaved(&uid(row));
            }
            for row in &made.logical {
                self.logical.take_out_unsaved(&uid(row));
            }
            return;
        }
        let mut notes: Vec<String> = Vec::new();
        for row in &made.logical {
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
                    "Redo: the Logical Device input {} couldn't be put back: {}",
                    uid(row),
                    error.value()
                ),
            }
        }
        for row in &made.osc_inputs {
            let Some(doc) = row.as_object() else {
                continue;
            };
            if self.osc.by_uid(&uid(row)).is_some() {
                continue;
            }
            if let Err(error) = self.osc.create_from_row(doc) {
                log::error!(
                    target: "system",
                    "Redo: the OSC input {} couldn't be put back: {}",
                    uid(row),
                    error.value
                );
            }
        }
        for target in &made.osc_targets {
            if let Err(error) = self.osc.add_target_unsaved(target) {
                log::error!(
                    target: "system",
                    "Redo: the OSC target {} couldn't be put back: {error}",
                    plan_lines::row_text(target, "id")
                );
            }
        }
        if !notes.is_empty() {
            let note = notes.join(" ");
            log::info!(target: "system", "{note}");
            *lock(&self.note) = Some(note);
        }
    }

    /// OSC's page and the readers of its targets are told (the Logical page hears the rows' own notice).
    fn tell(&self, made: &MadeOutside) {
        if !made.osc_inputs.is_empty() {
            self.osc.emit_modified();
        }
        if !made.osc_targets.is_empty() {
            self.osc.say(Topic::OscServerSettingsChanged);
        }
    }
}
