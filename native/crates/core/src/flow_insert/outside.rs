// SPDX-License-Identifier: GPL-3.0-only

//! What an insert's **Create** makes outside the profile (16 S197, S198; 09 S200; contract D-OWNERS 1.4): the Logical
//! Device inputs, OSC inputs and OSC targets the Before box selected. They are made in memory only, so the title shows
//! `*` and the next File › Save Profile writes their files (D-Q10 a). They ride along as the page part of the insert's
//! one Undo step (place `StepPlace::FlowEditor`, D-Q2 a): Undo takes them out, Redo puts them back.

use serde_json::{json, Map, Value};

use crate::owners::Doc;
use crate::profile_model::PagePart;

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
