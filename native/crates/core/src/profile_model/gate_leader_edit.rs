// SPDX-License-Identifier: GPL-3.0-only

//! The model's edits of gate leaders (16 S68, S70, S77, S93; gates pass 35 a, 36 a): the leader
//! from a control into its Mode gate and the one from the Mode gate into its Claim gate.
//! Detaching an end, putting it back, deleting the leader and drawing it again change whether
//! the binding is cut (the Run follows nothing from a cut binding), so they are wiring and
//! refuse while the profile is running (04 S49, 16 S92); moving a free end and the look are
//! layout and work then, as a place does. Each answers the leader's id, `<start>/into-mode` or
//! `<start>/into-claim` ([`flow::gate_leader_id`]), in its refusal when there is none.

use super::leader_edit::no_leader;
use super::refusal::Refusal;
use super::ProfileModel;
use crate::flow::{self, End, Gate, GateCut, GateLeader, GateLeaders, LeaderLook, Place};

/// "That gate already has its leader." (drawing one that isn't deleted).
pub const HAS_LEADER: &str = "That gate already has its leader.";
/// Moving or putting back an end that is on its point.
pub const NOT_DETACHED: &str = "That end of the leader is not detached.";

impl ProfileModel {
    /// The gate leaders of start `start`; None when there is no such binding.
    pub fn gate_leaders(&self, start: &str) -> Option<&GateLeaders> {
        self.groups
            .iter()
            .flat_map(|(_, items)| items)
            .flat_map(|input| &input.bindings)
            .find(|binding| binding.id == start)
            .map(|binding| &binding.gate_leaders)
    }

    /// Detaches `end` of the leader into `gate` at `at` (35 a): a whole leader is cut there; with
    /// its other end already free both are; an end already free is moved there.
    pub fn detach_gate_end(
        &mut self,
        start: &str,
        gate: Gate,
        end: End,
        at: Place,
    ) -> Result<(), Refusal> {
        let leader = self.gate_leader(start, gate)?;
        let cut = leader
            .with_free_end(end, Some(at))
            .ok_or_else(|| no_leader(&flow::gate_leader_id(start, gate)))?;
        self.put_gate_cut(start, gate, cut)
    }

    /// Moves the free `end` of the leader into `gate` to `at` (layout: not compared, works while
    /// running).
    pub fn move_gate_end(
        &mut self,
        start: &str,
        gate: Gate,
        end: End,
        at: Place,
    ) -> Result<(), Refusal> {
        let leader = self.gate_leader(start, gate)?;
        if leader.cut.and_then(|cut| cut.free_end(end)).is_none() {
            return Err(Refusal(NOT_DETACHED.to_owned()));
        }
        let cut = leader.with_free_end(end, Some(at)).flatten();
        self.put_gate_cut(start, gate, cut)
    }

    /// Puts the free `end` of the leader into `gate` back on its own point: with the other end
    /// on its point too the leader is whole again and the binding runs.
    pub fn rejoin_gate_end(&mut self, start: &str, gate: Gate, end: End) -> Result<(), Refusal> {
        let leader = self.gate_leader(start, gate)?;
        if leader.cut.and_then(|cut| cut.free_end(end)).is_none() {
            return Err(Refusal(NOT_DETACHED.to_owned()));
        }
        let cut = leader.with_free_end(end, None).flatten();
        self.put_gate_cut(start, gate, cut)
    }

    /// Deletes the leader into `gate` (35 a): the path stays broken until it is drawn again.
    pub fn delete_gate_leader(&mut self, start: &str, gate: Gate) -> Result<(), Refusal> {
        let leader = self.gate_leader(start, gate)?;
        if leader.cut == Some(GateCut::Gone) {
            return Err(no_leader(&flow::gate_leader_id(start, gate)));
        }
        self.refuse_running()?;
        self.put_gate_leader(
            start,
            gate,
            GateLeader {
                cut: Some(GateCut::Gone),
                look: LeaderLook::default(),
            },
        );
        Ok(())
    }

    /// Draws the deleted leader into `gate` again, whole, with the default look.
    pub fn draw_gate_leader(&mut self, start: &str, gate: Gate) -> Result<(), Refusal> {
        let leader = self.gate_leader(start, gate)?;
        if leader.cut != Some(GateCut::Gone) {
            return Err(Refusal(HAS_LEADER.to_owned()));
        }
        self.refuse_running()?;
        self.put_gate_leader(start, gate, GateLeader::default());
        Ok(())
    }

    /// Gives the leader into `gate` the look `look`, whole (layout: works while running).
    pub fn set_gate_look(
        &mut self,
        start: &str,
        gate: Gate,
        look: LeaderLook,
    ) -> Result<(), Refusal> {
        let leader = self.gate_leader(start, gate)?;
        if leader.cut == Some(GateCut::Gone) {
            return Err(no_leader(&flow::gate_leader_id(start, gate)));
        }
        if leader.look != look {
            self.put_gate_leader(start, gate, GateLeader { look, ..leader });
        }
        Ok(())
    }

    // ---- helpers ----------------------------------------------------------------------

    /// A copy of the leader into `gate` of start `start`.
    fn gate_leader(&self, start: &str, gate: Gate) -> Result<GateLeader, Refusal> {
        self.gate_leaders(start)
            .map(|leaders| leaders.get(gate).clone())
            .ok_or_else(|| no_leader(&flow::gate_leader_id(start, gate)))
    }

    /// Gives the leader into `gate` the cut `cut`, its look kept; a change of the kind of cut
    /// (whole, one end, both, gone) is wiring and refuses while running.
    fn put_gate_cut(
        &mut self,
        start: &str,
        gate: Gate,
        cut: Option<GateCut>,
    ) -> Result<(), Refusal> {
        let leader = self.gate_leader(start, gate)?;
        if leader.cut == cut {
            return Ok(());
        }
        if leader.cut.map(GateCut::name) != cut.map(GateCut::name) {
            self.refuse_running()?;
        }
        self.put_gate_leader(start, gate, GateLeader { cut, ..leader });
        Ok(())
    }

    fn put_gate_leader(&mut self, start: &str, gate: Gate, leader: GateLeader) {
        let binding = self
            .groups
            .iter_mut()
            .flat_map(|(_, items)| items.iter_mut())
            .flat_map(|input| input.bindings.iter_mut())
            .find(|binding| binding.id == start);
        if let Some(binding) = binding {
            *binding.gate_leaders.get_mut(gate) = leader;
            self.edited();
        }
    }
}
