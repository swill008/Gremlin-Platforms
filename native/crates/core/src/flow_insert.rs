// SPDX-License-Identifier: GPL-3.0-only

//! Putting a saved flow into the profile (16 S188-S199): the copy of a flow's boxes made ready
//! for this profile, where it lands, and what the Before box chose.
//!
//! - [`InsertAt`]: where an insert lands (16 S189, S191, S192, S202, S203).
//! - [`InsertChoices`]: what the Before box chose, or what the control API passed (S195-S197).
//! - [`CopiedFlow`]: the flow's boxes with new ids, rebuilt and with the vJoy choice made
//!   (`copy`, pure; contract D 3.3).
//! - [`InsertedFlow`]: what an insert did (the editor's answer).
//!
//! The model's part (`ProfileModel::insert_flow`, `make_modes_for_insert`) is in
//! `profile_model/flow_insert.rs`: the lane, the places, the connection from the control and
//! the one Undo step (S191-S193, S196, S198). The copy holds no key back to the Action Library
//! item it came from, so neither ever follows the other (S188).

pub mod copy;
pub mod lacks;
pub mod outside;
pub mod plan;
pub mod plan_facts;
pub mod shared_edit;

#[cfg(test)]
mod tests;

use crate::action_library::OpenEnd;
use crate::flow::{BoxId, Lane, Place};
use crate::profile_model::InputKey;

/// The mode a mode the insert makes goes under, when the profile has it (16 S196, detail
/// 3.10 e): the one owner for the plan's line and the model's make.
pub(crate) const MADE_MODES_GO_UNDER: &str = "Default";

/// Where an insert lands (16 S189, S191, S192, S202, S203).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InsertAt {
    /// Dropped on empty chart, or on an in-point of another box (S192): in `lane`, with the
    /// flow's top left at `place` (a saved place in that band). Nothing is connected.
    Chart { lane: Lane, place: Place },
    /// Dropped on a control's box, Use in Flow Editor with one control shown, or a page row:
    /// open end 1 connects from that control's first binding (made when there is none),
    /// numbered last. The box open end 1 leads into goes where a new box after that control
    /// goes; the others keep their saved distances from it (D-Q6 a).
    Control { key: InputKey },
    /// Use in Flow Editor with everything shown (S189): the current mode's lane, laid out, open
    /// ends open.
    Lane { lane: Lane },
}

/// What the Before box chose (S195-S197), or what the API passed (`sendTo`, `create`; D-Q8).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InsertChoices {
    /// "vJoy 4" -> "vJoy 1" for each output the box asked about; an output sent to itself is
    /// left as it is (red, S195).
    pub outputs: std::collections::BTreeMap<String, String>,
    /// The tested modes to make (S196): each one selected at first.
    pub make_modes: Vec<String>,
    /// The Logical Device inputs ("Button 3"), OSC inputs (their uid or "<type> <n>") and OSC
    /// targets (their id) to make (S197; 09 S200).
    pub make_logical: Vec<String>,
    pub make_osc_inputs: Vec<String>,
    pub make_osc_targets: Vec<String>,
}

/// The flow's boxes made ready for this profile (pure, contract D 3.3): new ids, rebuilt boxes,
/// the box open end 1 leads into.
#[derive(Clone, Debug, PartialEq)]
pub struct CopiedFlow {
    pub name: String,
    pub boxes: Vec<crate::profile_xml::Element>,
    /// A's open ends with `to` remapped to the new ids, in number order.
    pub open_ends: Vec<OpenEnd>,
}

/// What an insert did (the editor's answer, contract D 3.6).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InsertedFlow {
    pub boxes: Vec<BoxId>,
    /// The binding open end 1 was connected from (None: nothing was connected).
    pub connected_from: Option<BoxId>,
    pub made_modes: Vec<String>,
}
