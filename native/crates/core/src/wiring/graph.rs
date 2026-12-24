// SPDX-License-Identifier: GPL-3.0-only

//! The Run's boxes and connections (16 S1, S2, S10): one run object per box, built once
//! from its element, however many connections lead into it, so it has one memory (06 S198). A
//! binding start runs the connections of its one point; a box passes what it does on with
//! [`ActionContext::emit`](super::ActionContext::emit) along the connections of a point, lowest
//! number first (16 S19), each with its own copy of the value (16 S17).
//!
//! [`build`] makes the box table from the profile's [`FlowGraph`] (the loops without a Wait
//! box left out, 16 S26); [`run`] is the walk of one arrival after another; [`pause`] is what a
//! press reaches while the profile is paused (16 S39, S40).

pub(super) mod build;
mod pause;
mod run;

use std::collections::HashSet;
use std::sync::Arc;

use super::actions::Action;
use super::callbacks::MonitorAction;
use super::context::{ActionProperty, Arrival, BoxIndex};
use super::runtime::LdPath;
use crate::event::{Event, Value};
use crate::flow::{BoxId, ConnectionId};

/// One connection of the Run: where it goes (None: to a box the profile doesn't have, 05 S67).
#[derive(Clone, Debug)]
pub(super) struct Link {
    pub(super) connection: ConnectionId,
    pub(super) to: Option<BoxIndex>,
    /// It leaves a Wait box and its target can reach that Wait box again: the loop's return
    /// (16 S31, S108; `FlowGraph::loop_returns`).
    pub(super) around_loop: bool,
}

/// One point of a box with its connections, lowest number first.
#[derive(Clone, Debug)]
pub(super) struct RunPoint {
    pub(super) name: String,
    pub(super) links: Arc<[Link]>,
}

/// One box of the Run.
pub(super) struct RunBox {
    pub(super) id: BoxId,
    pub(super) kind: String,
    /// Its run object; None while it runs (an arrival then waits, [`Reentry`]) and for a box
    /// left out.
    pub(super) action: Option<Box<dyn Action>>,
    /// Never runs: unfinished (05 S99), in a loop without a Wait box (16 S26), or reached by
    /// no binding (a box only past an unknown box, 16 S5, included). A connection into it
    /// brings it nothing.
    pub(super) left_out: bool,
    /// A kind this program doesn't know (16 S5): it runs nothing and passes nothing on, so no
    /// walk of the Run goes on past it.
    pub(super) unknown: bool,
    pub(super) points: Vec<RunPoint>,
    /// What the Input Monitor and the WIRING line call it.
    pub(super) monitor: MonitorAction,
    /// A Wait box in a loop: the last round its timer numbered (the next is this plus one,
    /// 16 S108); 0 again when it acts on a fresh arrival while no loop of it runs.
    pub(super) round: u32,
}

impl RunBox {
    /// The connections leaving `point`, lowest number first (none when it has none).
    pub(super) fn links(&self, point: &str) -> Option<Arc<[Link]>> {
        self.points
            .iter()
            .find(|p| p.name == point)
            .map(|p| Arc::clone(&p.links))
    }

    /// No walk of the Run goes on past it: it is left out (it gets nothing) or of a kind this
    /// program doesn't know (it passes nothing on, 16 S5).
    pub(super) fn passes_nothing_on(&self) -> bool {
        self.left_out || self.unknown
    }

    /// A connection leaving it is a loop's return (16 S108): a Wait box with a loop through it,
    /// whose sends are rounds; without one it is a plain delay (16 S31).
    pub(super) fn loops_back(&self) -> bool {
        self.points
            .iter()
            .any(|p| p.links.iter().any(|l| l.around_loop))
    }
}

/// The binding one run belongs to and what it may reach.
#[derive(Clone, Debug, Default)]
pub(super) struct Walk {
    /// The binding start's callback; None for a run no binding started.
    pub(super) start: Option<usize>,
    /// While the profile is paused: the boxes the run may reach (16 S39, S40). None: every box.
    pub(super) only: Option<Arc<HashSet<BoxIndex>>>,
    /// The box that holds what the outputs after it write, while a box sends on under
    /// DisableAutoRelease (a Smart Toggle): every control that feeds that box holds through it,
    /// so one control's release lets go (06 S191, S193, D-06-HOLDER). None: the start holds.
    pub(super) holder: Option<BoxIndex>,
}

impl Walk {
    /// The walk a Run timer set now goes on with: the same binding, every box (what is under
    /// way goes on while paused, 06 S36).
    pub(super) fn timer_walk(&self) -> Self {
        Self {
            start: self.start,
            only: None,
            holder: self.holder,
        }
    }

    pub(super) fn reaches(&self, index: BoxIndex) -> bool {
        self.only.as_ref().is_none_or(|only| only.contains(&index))
    }
}

/// An arrival at a box that was running already (a Logical Device send that came back to it):
/// the old program ran it inside itself; here it runs right after the box returns.
pub(super) struct Reentry {
    pub(super) index: BoxIndex,
    pub(super) event: Event,
    pub(super) value: Value,
    pub(super) arrival: Arrival,
    pub(super) properties: Vec<ActionProperty>,
    pub(super) walk: Walk,
    pub(super) live: bool,
    pub(super) path: LdPath,
}

/// Boxes the Run leaves out, and why (16 S26, 05 S99).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub boxes: Vec<BoxId>,
    pub why: LeftOutWhy,
    /// For [`LeftOutWhy::Unreadable`], the box's reader error; empty otherwise.
    pub detail: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LeftOutWhy {
    /// They form a loop with no Wait box in it (16 S26, 06 S199).
    LoopWithoutWait,
    /// The box is not finished (05 S99).
    Unfinished,
    /// The box is of a known kind but its settings can't be read (16 S5).
    Unreadable,
}
