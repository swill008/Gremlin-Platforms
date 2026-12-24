// SPDX-License-Identifier: GPL-3.0-only

//! The items of the Binding Flow Editor's chart that are not boxes, and their ids (16 S72, S74,
//! S96; D-16-MOVE-ANY): a binding's Mode and Claim gates and a mode lane's inherited chip. Each
//! can be selected and moved like a box, and its place is saved: a gate's on its binding start
//! (`<place gate="mode" x y>`, measured from the start's own place, so the gates follow their
//! control box), the chip's with its lane (`<modes><place mode x y>`, a point on the chart's
//! world plane, D-16-WORLD-CANVAS). The one owner of their ids: every reader and writer of a selection, a move or a place
//! goes through [`item_of`].
//!
//! A box's and a start's id is a uuid, so it never holds a `/`: a gate is `<start>/mode` or
//! `<start>/claim`, the chip `inherited/<mode>`, a free control box (16 S63, D-16-FREE-CONTROL)
//! `free/<device>/<input type>/<input id>/<mode>`. The Pause gate drawn while the profile is
//! paused (16 S75) is part of the last gate and moves with it.

use super::{FreeControl, Place};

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

/// The id of a mode lane's inherited chip.
pub fn chip_id(mode: &str) -> String {
    format!("{CHIP}{mode}")
}

/// What `id` names, by its shape alone.
pub fn item_of(id: &str) -> Item<'_> {
    if let Some(mode) = id.strip_prefix(CHIP) {
        return Item::Chip { mode };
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

/// True for a gate or a chip: an item that can be selected and moved but not deleted,
/// duplicated, edited or given connections (16 S72). A free control box is not: it can be
/// deleted, and its first connection makes it a binding.
pub fn is_drawn_only(id: &str) -> bool {
    matches!(item_of(id), Item::Gate { .. } | Item::Chip { .. })
}
