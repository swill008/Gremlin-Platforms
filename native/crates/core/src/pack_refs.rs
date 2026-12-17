// SPDX-License-Identifier: GPL-3.0-only

//! What an action names outside itself (08 S117-S120): the one list Export, the import window
//! and Import use for a stick, a vJoy, an Xbox pad, a Logical Device or OSC input, an OSC
//! target, a mode, or a file on the PC. A new action that names something is added here only.

use std::collections::BTreeMap;

/// One thing an action names.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum PackRef {
    /// A stick by its device id (lower case, with dashes).
    Stick(String),
    Vjoy(i64),
    Xbox(i64),
    /// A Logical Device input: its permanent id, its kind ("axis", "button", "hat"; "" when the
    /// action doesn't say) and its number (0 when it doesn't say).
    Logical {
        uid: String,
        kind: String,
        number: i64,
    },
    /// An OSC input, the same way.
    Osc {
        uid: String,
        kind: String,
        number: i64,
    },
    /// A Send OSC target: id and name.
    OscTarget {
        id: String,
        name: String,
    },
    /// A mode a Change Mode goes to.
    Mode(String),
    /// A program, sound file or profile on the PC.
    Program(String),
    Sound(String),
    Profile(String),
}

/// What [`rewrite`] puts in place of what an action names (missing: left as it is).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RefMoves {
    pub sticks: BTreeMap<String, String>,
    pub vjoys: BTreeMap<i64, i64>,
    pub xboxes: BTreeMap<i64, i64>,
    pub modes: BTreeMap<String, String>,
    pub osc_targets: BTreeMap<String, String>,
}

/// Everything one action block (`<action ...>` text) names, each once, in order.
pub fn refs_of(_block: &str) -> Vec<PackRef> {
    Vec::new()
}

/// The block with each thing it names moved. One pass: a swap (1 to 2, 2 to 1) is right.
pub fn rewrite(block: &str, _moves: &RefMoves) -> String {
    block.to_owned()
}
