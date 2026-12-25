// SPDX-License-Identifier: GPL-3.0-only

//! The words of a gate drawn once for several paths (the Binding Flow Editor's central box,
//! 16 S70-S75, S109): its top says what most of the gate's paths have and how many have it; a
//! path that differs has its own words. The editor draws the box; it is never saved or edited
//! (16 S72). The texts of one path's gates stay in [`gates`](super::gates); this reads them.
//!
//! The words are drafts for the words round.

use super::GateText;
use crate::flow::{BoxId, Gate};
use crate::flow_layout::GateKind;
use crate::wiring::path_record::Reason;

/// The top of a gate drawn once.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CentralTop {
    /// "Mode: Default", "Claim" or "Pause".
    pub title: String,
    /// What most paths have; on a tie, the top path's.
    pub state: GateText,
    /// The number of the gate's paths that have `state`: "6 paths", "1 path".
    pub count: String,
    /// "Mode: Default · active (inherited by Combat) · 5 paths".
    pub tip: String,
}

/// One path's words on the gate.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct CentralWords {
    pub start: BoxId,
    /// The path's own gate words.
    pub state: GateText,
    /// "" when the path says what the top says, else its own words ("not active").
    pub label: String,
}

/// The top and each path's words. `rows` are the gate's paths top to bottom with their own gate
/// words (from `gates_in`); `mode` is the lane's mode, the Mode gate's title.
pub fn central_words(
    kind: GateKind,
    mode: &str,
    rows: &[(&str, &GateText)],
) -> (CentralTop, Vec<CentralWords>) {
    let title = match kind {
        GateKind::Mode => format!("Mode: {mode}"),
        GateKind::Claim => "Claim".to_owned(),
        GateKind::Pause => "Pause".to_owned(),
    };
    let (state, number) = most_common(rows);
    let count = match number {
        1 => "1 path".to_owned(),
        n => format!("{n} paths"),
    };
    let tip = format!("{title} \u{b7} {} \u{b7} {count}", state.text);
    let words = rows
        .iter()
        .map(|(start, own)| CentralWords {
            start: (*start).to_owned(),
            state: (*own).clone(),
            label: if **own == state {
                String::new()
            } else {
                own.text.clone()
            },
        })
        .collect();
    (
        CentralTop {
            title,
            state,
            count,
            tip,
        },
        words,
    )
}

/// The gate words most rows have and how many have them; of equal counts, the one that
/// appears first (a tie takes the top path's). No rows: an open gate and 0.
fn most_common(rows: &[(&str, &GateText)]) -> (GateText, usize) {
    let mut seen: Vec<(&GateText, usize)> = Vec::new();
    for (_, own) in rows {
        match seen.iter_mut().find(|(known, _)| known == own) {
            Some((_, n)) => *n += 1,
            None => seen.push((own, 1)),
        }
    }
    let mut best: Option<(&GateText, usize)> = None;
    for (own, n) in seen {
        if best.is_none_or(|(_, most)| n > most) {
            best = Some((own, n));
        }
    }
    match best {
        Some((own, n)) => (own.clone(), n),
        None => (
            GateText {
                text: "active".to_owned(),
                state: "active".to_owned(),
            },
            0,
        ),
    }
}

/// 16 S109: the gate that holds a binding's "not run" reason: Pause for `Reason::Paused`, the
/// detached leader's own gate for `Reason::GateDetached` (the leader into it), else Mode.
pub fn holding_gate(reason: &Reason) -> GateKind {
    match reason {
        Reason::Paused => GateKind::Pause,
        Reason::GateDetached { gate: Gate::Claim } => GateKind::Claim,
        _ => GateKind::Mode,
    }
}
