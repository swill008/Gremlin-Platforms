// SPDX-License-Identifier: GPL-3.0-only

//! The person's central boxes in the open profile (16 S70; the user, 2026-12-24: "make a
//! central box only when I choose it"): Make a Central Box, Split into Gates and a box's move,
//! each one change of the profile's `<flow-layout>` ([`crate::flow_layout::joined`]), so each
//! is one Undo step of whoever records it. Nothing else changes, so all three are layout only:
//! like a move, they run while the profile runs (04 S49).

use crate::flow::Place;
use crate::flow_layout::joined::{self, Joined};
use crate::flow_layout::GateKind;

use super::{ProfileModel, Refusal};

impl ProfileModel {
    /// The gates the person joined, in the file's order.
    pub fn joined_gates(&self) -> Vec<Joined> {
        joined::joined_of(&self.doc)
    }

    /// Make a Central Box: `mode`'s `kind` gate (Mode, or a device's Claim) drawn once at
    /// `place` (a world point). Answers its new id. Refused when the mode isn't in the profile,
    /// when the gate is no Mode or Claim gate, a Claim gate has no device, or that gate is
    /// already joined.
    pub fn join_gate(
        &mut self,
        mode: &str,
        kind: GateKind,
        device: Option<&str>,
        place: Place,
    ) -> Result<String, Refusal> {
        if !self.mode_exists(mode) {
            return Err(Refusal::mode_not_in_profile(mode));
        }
        let device = match (kind, device) {
            (GateKind::Mode, _) => None,
            (GateKind::Claim, Some(device)) if !device.trim().is_empty() => {
                Some(super::normalize_uuid(device))
            }
            (GateKind::Claim, _) => {
                return Err(Refusal("A Claim gate is joined for one device.".to_owned()))
            }
            (GateKind::Pause, _) => {
                return Err(Refusal(
                    "Only a Mode or Claim gate makes a central box.".to_owned(),
                ))
            }
        };
        let taken = self
            .joined_gates()
            .iter()
            .any(|j| j.mode == mode && j.kind == kind && j.device == device);
        if taken {
            return Err(Refusal(
                "These paths already pass one central box.".to_owned(),
            ));
        }
        let id = (self.new_id)();
        joined::add_joined(
            &mut self.doc,
            &Joined {
                id: id.clone(),
                mode: mode.to_owned(),
                kind,
                device,
                place: Some(place),
                size: crate::flow::SavedSize::default(),
            },
        );
        self.note_edit();
        Ok(id)
    }

    /// Split into Gates: the central box `id` goes, and its paths draw their own gates again.
    pub fn split_gate(&mut self, id: &str) -> Result<(), Refusal> {
        if !joined::remove_joined(&mut self.doc, id) {
            return Err(no_box(id));
        }
        self.note_edit();
        Ok(())
    }

    /// The central box `id` moved to `place` (a world point).
    pub fn move_joined(&mut self, id: &str, place: Place) -> Result<(), Refusal> {
        if !self.joined_gates().iter().any(|j| j.id == id) {
            return Err(no_box(id));
        }
        if joined::set_joined_place(&mut self.doc, id, place) {
            self.note_edit();
        }
        Ok(())
    }
}

fn no_box(id: &str) -> Refusal {
    Refusal(format!("No central box is named {id}."))
}
