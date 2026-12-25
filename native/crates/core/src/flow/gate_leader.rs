// SPDX-License-Identifier: GPL-3.0-only

//! Gate leaders (16 S68, S70; gates pass 35 a, 41 a): the leader from a control into its Mode
//! gate and the one from its Mode gate into its Claim gate. Each is a leader like any other: it
//! can be detached (its free end lands where it is dropped), rejoined, deleted and given a look.
//! A binding whose gate leader is not whole is cut: the Run follows nothing from it until it is
//! whole again. The gates themselves stay drawn from the profile and have no `<connect>`.
//!
//! The one owner of their XML: one `<gate-leader>` child of `<binding>` per gate leader that is
//! cut or has a look, after the start's `<place gate>` elements:
//! `<gate-leader into="claim" cut="input" in-x="610" in-y="350"><look/></gate-leader>`. `cut` is
//! `output`, `input`, `both` or `gone` (absent: whole); a free end writes `out-x`/`out-y` or
//! `in-x`/`in-y` as `<leader>` does; `<look>` is [`super::leader::look_element`]'s. A whole
//! leader with the default look writes nothing, so every binding is whole until someone cuts
//! it. Only `cut` is compared ([`super::strip_places`], 16 S97): a free end, a look or a spine
//! is layout.

use super::leader::{look_of, put_look};
use super::{End, Gate, LeaderLook, Place};
use crate::profile_xml::{Element, Node};

/// A gate leader's element, a child of `<binding>`.
pub const GATE_LEADER: &str = "gate-leader";
/// The attribute naming how a gate leader is cut; absent: whole.
pub const CUT: &str = "cut";
/// The attributes of a gate leader's free ends: layout, never compared.
pub const FREE_ENDS: [&str; 4] = ["out-x", "out-y", "in-x", "in-y"];
const INTO: &str = "into";

/// How a gate leader is cut: an end left free where it was dropped, both ends free, or the
/// leader deleted (the path stays broken until it is drawn again, 35 a).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum GateCut {
    Output(Place),
    Input(Place),
    Both { out: Place, into: Place },
    Gone,
}

impl GateCut {
    /// Its name in the file's `cut`.
    pub fn name(self) -> &'static str {
        match self {
            GateCut::Output(_) => "output",
            GateCut::Input(_) => "input",
            GateCut::Both { .. } => "both",
            GateCut::Gone => "gone",
        }
    }

    /// Where `end` lies free; None when it is on its point, or the leader is gone.
    pub fn free_end(self, end: End) -> Option<Place> {
        match (self, end) {
            (GateCut::Output(at), End::Output) | (GateCut::Input(at), End::Input) => Some(at),
            (GateCut::Both { out, .. }, End::Output) => Some(out),
            (GateCut::Both { into, .. }, End::Input) => Some(into),
            _ => None,
        }
    }
}

/// The cut of a leader whose output end is free at `out` and input end at `into` (None: on its
/// point); None when both are on their points (whole).
pub fn cut_of_ends(out: Option<Place>, into: Option<Place>) -> Option<GateCut> {
    match (out, into) {
        (None, None) => None,
        (Some(out), None) => Some(GateCut::Output(out)),
        (None, Some(into)) => Some(GateCut::Input(into)),
        (Some(out), Some(into)) => Some(GateCut::Both { out, into }),
    }
}

/// One gate leader: whole by default, with the default look.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct GateLeader {
    pub cut: Option<GateCut>,
    pub look: LeaderLook,
}

impl GateLeader {
    /// Both ends on their points: the Run follows it.
    pub fn is_whole(&self) -> bool {
        self.cut.is_none()
    }

    /// Whole with the default look: nothing is written for it.
    fn is_plain(&self) -> bool {
        self.is_whole() && self.look == LeaderLook::default()
    }

    /// The ends with `end` free at `at`, the other as it is; None when the leader is gone.
    pub fn with_free_end(&self, end: End, at: Option<Place>) -> Option<Option<GateCut>> {
        let (out, into) = match self.cut {
            Some(GateCut::Gone) => return None,
            Some(cut) => (cut.free_end(End::Output), cut.free_end(End::Input)),
            None => (None, None),
        };
        Some(match end {
            End::Output => cut_of_ends(at, into),
            End::Input => cut_of_ends(out, at),
        })
    }
}

/// A start's two gate leaders.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct GateLeaders {
    pub mode: GateLeader,
    pub claim: GateLeader,
}

impl GateLeaders {
    pub fn get(&self, gate: Gate) -> &GateLeader {
        match gate {
            Gate::Mode => &self.mode,
            Gate::Claim => &self.claim,
        }
    }

    pub fn get_mut(&mut self, gate: Gate) -> &mut GateLeader {
        match gate {
            Gate::Mode => &mut self.mode,
            Gate::Claim => &mut self.claim,
        }
    }

    pub fn is_whole(&self, gate: Gate) -> bool {
        self.get(gate).is_whole()
    }
}

/// A start's gate leaders, from its `<gate-leader>` children; the first for a gate wins. A cut
/// whose free end isn't two whole numbers, or that names no cut this reader knows, reads as
/// gone: still cut, with nothing to draw, so the Run never follows a leader the file says is
/// broken.
pub fn gate_leaders_of(start: &Element) -> GateLeaders {
    let mut leaders = GateLeaders::default();
    let mut seen = [false; 2];
    for node in start.elements().filter(|e| e.tag == GATE_LEADER) {
        let Some(gate) = node.attribute(INTO).and_then(Gate::named) else {
            continue;
        };
        let index = gate.column() as usize - 1;
        if std::mem::replace(&mut seen[index], true) {
            continue;
        }
        let place = |x: &str, y: &str| {
            let number = |name: &str| node.attribute(name)?.trim().parse::<i32>().ok();
            Some(Place {
                x: number(x)?,
                y: number(y)?,
            })
        };
        let cut = node.attribute(CUT).map(|cut| {
            let read = match cut.trim() {
                "output" => place("out-x", "out-y").map(GateCut::Output),
                "input" => place("in-x", "in-y").map(GateCut::Input),
                "both" => place("out-x", "out-y")
                    .zip(place("in-x", "in-y"))
                    .map(|(out, into)| GateCut::Both { out, into }),
                _ => None,
            };
            read.unwrap_or(GateCut::Gone)
        });
        *leaders.get_mut(gate) = GateLeader {
            cut,
            look: look_of(node),
        };
    }
    leaders
}

/// Sets a start's gate leaders: after its places, before its connections, the Mode gate's
/// first; a whole leader with the default look writes nothing.
pub fn set_gate_leaders(start: &mut Element, leaders: &GateLeaders) {
    start
        .children
        .retain(|node| !matches!(node, Node::Element(e) if e.tag == GATE_LEADER));
    let mut at = start
        .children
        .iter()
        .position(|node| matches!(node, Node::Element(e) if e.tag == "connect" || e.tag == "lane"))
        .unwrap_or(start.children.len());
    for gate in Gate::ALL {
        if let Some(element) = gate_leader_element(gate, leaders.get(gate)) {
            start.children.insert(at, Node::Element(element));
            at += 1;
        }
    }
}

/// The `<gate-leader>` of one gate leader; None when it is whole with the default look.
fn gate_leader_element(gate: Gate, leader: &GateLeader) -> Option<Element> {
    if leader.is_plain() {
        return None;
    }
    let mut node = Element::new(GATE_LEADER);
    node.set_attribute(INTO, gate.name());
    if let Some(cut) = leader.cut {
        node.set_attribute(CUT, cut.name());
        let ends = [
            (End::Output, "out-x", "out-y"),
            (End::Input, "in-x", "in-y"),
        ];
        for (end, x, y) in ends {
            if let Some(p) = cut.free_end(end) {
                node.set_attribute(x, &p.x.to_string());
                node.set_attribute(y, &p.y.to_string());
            }
        }
    }
    put_look(&mut node, &leader.look);
    Some(node)
}

#[cfg(test)]
mod tests;
