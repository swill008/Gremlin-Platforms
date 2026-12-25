// SPDX-License-Identifier: GPL-3.0-only

//! The items of the Binding Flow Editor's chart that are not boxes, and their ids (16 S72, S74,
//! S96; D-16-MOVE-ANY): a binding's Mode and Claim gates, a mode lane's inherited chip and a
//! central box the person made (16 S70, S72; question 37 a). Each can be selected and moved like
//! a box, and its place is saved: a gate's on its binding start (`<place gate="mode" x y>`,
//! measured from the start's own place, so the gates follow their control box), the chip's with
//! its lane (`<modes><place mode x y>`), a central box's in `<flow-layout>` (`<central-box x y>`),
//! each a point on the chart's world plane (D-16-WORLD-CANVAS). The one owner of their ids: every
//! reader and writer of a selection, a move or a place goes through [`item_of`].
//!
//! A box's and a start's id is a uuid, so it never holds a `/`: a gate is `<start>/mode` or
//! `<start>/claim`, the chip `inherited/<mode>`, a central box `central/<central-box id>`, a free
//! control box (16 S63, D-16-FREE-CONTROL) `free/<device>/<input type>/<input id>/<mode>`. The
//! Pause gate drawn while the profile is paused (16 S75) is part of the last gate and moves with
//! it; a Pause central box follows its Claim box and is no item.

use super::{FreeControl, Place, SavedSize};

/// A binding's gates (16 S70, S71).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Gate {
    Mode,
    Claim,
}

impl Gate {
    pub const ALL: [Gate; 2] = [Gate::Mode, Gate::Claim];

    /// Its name in an id and in the file's `<place gate>`.
    pub fn name(self) -> &'static str {
        match self {
            Gate::Mode => "mode",
            Gate::Claim => "claim",
        }
    }

    pub fn named(name: &str) -> Option<Gate> {
        Gate::ALL.into_iter().find(|g| g.name() == name)
    }

    /// Its column after the start's: the Mode gate first, then the Claim gate (16 S70).
    pub fn column(self) -> i32 {
        match self {
            Gate::Mode => 1,
            Gate::Claim => 2,
        }
    }
}

/// The saved places of a start's gates (16 S96), each measured from the start's drawn place;
/// None: not moved, drawn in its column after the start (16 S99).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct GatePlaces {
    pub mode: Option<Place>,
    pub claim: Option<Place>,
}

impl GatePlaces {
    pub fn get(&self, gate: Gate) -> Option<Place> {
        match gate {
            Gate::Mode => self.mode,
            Gate::Claim => self.claim,
        }
    }

    pub fn set(&mut self, gate: Gate, place: Option<Place>) {
        match gate {
            Gate::Mode => self.mode = place,
            Gate::Claim => self.claim = place,
        }
    }
}

/// The sizes the person gave a start's gates (gates pass 31 a), each on its `<place gate>`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
pub struct GateSizes {
    pub mode: SavedSize,
    pub claim: SavedSize,
}

impl GateSizes {
    pub fn get(&self, gate: Gate) -> SavedSize {
        match gate {
            Gate::Mode => self.mode,
            Gate::Claim => self.claim,
        }
    }

    pub fn set(&mut self, gate: Gate, size: SavedSize) {
        match gate {
            Gate::Mode => self.mode = size,
            Gate::Claim => self.claim = size,
        }
    }
}

/// What a chart item's id names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item<'a> {
    /// A box or a start (its own id).
    Box(&'a str),
    Gate {
        start: &'a str,
        gate: Gate,
    },
    /// A mode lane's inherited chip (16 S74).
    Chip {
        mode: &'a str,
    },
    /// A Mode or Claim central box the person made (16 S70, S72): its `<central-box>` id.
    Central {
        id: &'a str,
    },
    /// A control box with no binding yet (16 S63): its control as the file spells it, its mode.
    Free {
        device: &'a str,
        input_type: &'a str,
        input_id: &'a str,
        mode: &'a str,
    },
}

const CHIP: &str = "inherited/";
const FREE: &str = "free/";
const CENTRAL: &str = "central/";
/// A gate leader's id after its start's: `<start>/into-mode`, `<start>/into-claim`.
const INTO: &str = "into-";

/// The id of a free control box.
pub fn free_id(free: &FreeControl) -> String {
    format!(
        "{FREE}{}/{}/{}/{}",
        free.device_id.trim(),
        free.input_type.trim(),
        free.input_id.trim(),
        free.mode
    )
}

/// The id of a start's gate.
pub fn gate_id(start: &str, gate: Gate) -> String {
    format!("{start}/{}", gate.name())
}

/// The id of the leader into a start's gate (gates pass 35 a): from the control into its Mode
/// gate (`<start>/into-mode`), or from the Mode gate into its Claim gate (`<start>/into-claim`).
pub fn gate_leader_id(start: &str, gate: Gate) -> String {
    format!("{start}/{INTO}{}", gate.name())
}

/// The start and gate a gate leader's id names; None for any other id, a chip's, a central
/// box's or a free control box's among them (a start's id never holds a `/`).
pub fn gate_leader_of(id: &str) -> Option<(&str, Gate)> {
    if !matches!(item_of(id), Item::Box(_)) {
        return None;
    }
    let (start, name) = id.rsplit_once('/')?;
    let gate = Gate::named(name.strip_prefix(INTO)?)?;
    (!start.is_empty() && !start.contains('/')).then_some((start, gate))
}

/// The id of a mode lane's inherited chip.
pub fn chip_id(mode: &str) -> String {
    format!("{CHIP}{mode}")
}

/// The id of a central box, by its `<central-box>` id (`Joined::id`).
pub fn central_id(joined: &str) -> String {
    format!("{CENTRAL}{joined}")
}

/// What `id` names, by its shape alone.
pub fn item_of(id: &str) -> Item<'_> {
    if let Some(mode) = id.strip_prefix(CHIP) {
        return Item::Chip { mode };
    }
    if let Some(joined) = id.strip_prefix(CENTRAL).filter(|j| !j.is_empty()) {
        return Item::Central { id: joined };
    }
    if let Some(rest) = id.strip_prefix(FREE) {
        let mut parts = rest.splitn(4, '/');
        if let (Some(device), Some(input_type), Some(input_id), Some(mode)) =
            (parts.next(), parts.next(), parts.next(), parts.next())
        {
            return Item::Free {
                device,
                input_type,
                input_id,
                mode,
            };
        }
    }
    if let Some((start, name)) = id.rsplit_once('/') {
        if let Some(gate) = Gate::named(name) {
            if !start.is_empty() {
                return Item::Gate { start, gate };
            }
        }
    }
    Item::Box(id)
}

/// True for a gate or a chip: an item that can be selected and moved but can't be deleted,
/// duplicated or edited (16 S72); a gate's leaders are its own (gates pass 35 a). A free control
/// box is not: it can be
/// deleted, and its first connection makes it a binding. Nor is a central box: Delete splits it
/// back into gates, as Split into Gates does (question 37 a).
pub fn is_drawn_only(id: &str) -> bool {
    matches!(item_of(id), Item::Gate { .. } | Item::Chip { .. })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 16 S72 (question 37 a): `central/<id>` names a central box, even when its id is a gate's
    /// name, and Delete acts on it. Fails on a7e14ab94: there is no `Item::Central`, so
    /// `central/jm` was a box's id and `central/mode` the Mode gate of a start "central".
    #[test]
    fn a_central_id_names_a_central_box_that_delete_acts_on() {
        assert_eq!(central_id("jm"), "central/jm");
        assert_eq!(item_of("central/jm"), Item::Central { id: "jm" });
        assert_eq!(item_of("central/mode"), Item::Central { id: "mode" });
        assert!(!is_drawn_only("central/jm"));
        assert_eq!(item_of("central/"), Item::Box("central/"));
        assert!(is_drawn_only("s1/mode"));
    }

    /// 16 S367, S368 (gates pass 35 a): a gate leader's id names its start and gate both ways,
    /// and no other item's id is one; a gate leader is no chart item of its own. Fails on
    /// a9e14cddf: there is no `gate_leader_id` or `gate_leader_of`.
    #[test]
    fn a_gate_leader_id_names_its_start_and_gate() {
        assert_eq!(gate_leader_id("s1", Gate::Mode), "s1/into-mode");
        assert_eq!(gate_leader_id("s1", Gate::Claim), "s1/into-claim");
        for gate in Gate::ALL {
            assert_eq!(
                gate_leader_of(&gate_leader_id("s1", gate)),
                Some(("s1", gate))
            );
        }
        for other in [
            "s1",
            "s1/mode",
            "s1/into-pause",
            "/into-mode",
            "central/into-mode",
            "free/d/button/1/into-mode",
            "inherited/into-mode",
        ] {
            assert_eq!(gate_leader_of(other), None, "{other}");
        }
        assert_eq!(item_of("s1/into-mode"), Item::Box("s1/into-mode"));
        assert!(!is_drawn_only("s1/into-claim"));
    }
}
