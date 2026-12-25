// SPDX-License-Identifier: GPL-3.0-only

//! The gates of a path (16 S70-S75): the one owner of their texts, for the Binding Flow
//! Editor's chart and the rows' hover picture. The gates are drawn, never saved (16 S72):
//! they come from the profile's modes, the claims in Module Setup and the state of the profile.
//!
//! A gate's `text` is its line under the gate's title (the chart writes the titles: "Mode:
//! <mode>" from the path's mode, and "Claim"); `state` is how it is drawn.

use crate::action_registry::{self, Heading};
use crate::event::InputType;
use crate::flow::{FlowGraph, StartRef};
use crate::health::Facts;
use crate::modules::Kind;
use crate::profile_model::normalize_uuid;
use crate::profile_xml::{Element, Profile};
use crate::usages::actions::{prop_int, prop_type, tag_of};

/// A gate is open on this path.
const ACTIVE: &str = "active";
/// A gate is closed on this path.
const NOT_ACTIVE: &str = "not active";
/// The Mode gate of a parent's path the current mode inherits (16 S73).
const INHERITED: &str = "inherited";

/// The Pause gate of a path while the profile is paused (16 S75; draft words).
const PAUSED: &str = "paused";
/// The Pause gate of a path that reaches a box running while paused (draft words).
const RUNS_WHILE_PAUSED: &str = "runs while paused";

/// The Map to vJoy kind: its output module's claim decides what it may send (03 S158).
const VJOY: &str = "map-to-vjoy";

/// One gate's line and how it is drawn.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct GateText {
    pub text: String,
    /// "active", "not active" or "inherited" (the Mode gate only).
    pub state: String,
}

impl GateText {
    fn new(text: impl Into<String>, state: &str) -> Self {
        Self {
            text: text.into(),
            state: state.to_owned(),
        }
    }
}

/// The gates of one path, Mode first, then Claim, then Pause (16 S70, S71, S75).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct Gates {
    pub mode: GateText,
    /// None: every output on the path is an Xbox output, and no Claim gate is drawn (16 S71).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub claim: Option<GateText>,
    /// Some while the profile is paused (16 S75): "paused" (state "not active"), or "runs while
    /// paused" (state "active") when the path reaches a box whose declaration runs while paused.
    /// A Pause gate is drawn after Claim. Was `pause: bool`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pause: Option<GateText>,
}

/// The gates of the path of `start` while `active_mode` is the profile's current mode.
pub fn gates(
    profile: &Profile,
    start: &StartRef,
    facts: &dyn Facts,
    active_mode: &str,
    paused: bool,
) -> Gates {
    gates_in(
        &FlowGraph::of(profile),
        profile,
        start,
        facts,
        active_mode,
        paused,
    )
}

/// [`gates`] with the profile's graph made once (a chart of many paths).
pub fn gates_in(
    graph: &FlowGraph,
    profile: &Profile,
    start: &StartRef,
    facts: &dyn Facts,
    active_mode: &str,
    paused: bool,
) -> Gates {
    Gates {
        mode: mode_gate(profile, start, active_mode),
        claim: claim_gate(graph, profile, start, facts),
        pause: pause_gate(graph, start, paused),
    }
}

/// 16 S75: None while the profile runs; while it is paused, "runs while paused" (active) on a
/// path that reaches a box whose declaration runs while paused, else "paused" (not active).
fn pause_gate(graph: &FlowGraph, start: &StartRef, paused: bool) -> Option<GateText> {
    if !paused {
        return None;
    }
    let runs = graph
        .reach(&[start.start.as_str()])
        .iter()
        .filter_map(|id| graph.kind(id).and_then(action_registry::get))
        .any(|declaration| declaration.runs_while_paused);
    Some(if runs {
        GateText::new(RUNS_WHILE_PAUSED, ACTIVE)
    } else {
        GateText::new(PAUSED, NOT_ACTIVE)
    })
}

/// 16 S70, S73: "active" in the path's own mode; "active (inherited by <child>)" when the
/// current mode inherits the path's mode and no mode between them has its own bindings for
/// the control; else "not active".
fn mode_gate(profile: &Profile, start: &StartRef, active_mode: &str) -> GateText {
    if start.mode == active_mode {
        return GateText::new(ACTIVE, ACTIVE);
    }
    let chain = profile.mode_chain(active_mode);
    let Some(at) = chain.iter().position(|mode| *mode == start.mode) else {
        return GateText::new(NOT_ACTIVE, NOT_ACTIVE);
    };
    // A nearer mode's own bindings for the control replace the parent's.
    if chain[..at]
        .iter()
        .any(|mode| has_bindings(profile, start, mode))
    {
        return GateText::new(NOT_ACTIVE, NOT_ACTIVE);
    }
    GateText::new(format!("active (inherited by {active_mode})"), INHERITED)
}

/// The control of `start` has a binding of its own in `mode`.
fn has_bindings(profile: &Profile, start: &StartRef, mode: &str) -> bool {
    profile.inputs.iter().any(|input| {
        input.mode == mode
            && !input.bindings.is_empty()
            && input.input_type == start.input_type
            && input.input_id.trim() == start.input_id.trim()
            && normalize_uuid(&input.device_id) == normalize_uuid(&start.device)
    })
}

/// 16 S71 (question 14 a): no gate on a path whose outputs are all Xbox outputs; "not claimed"
/// when a vJoy output on the path sends to a control its output module doesn't claim; else
/// "claimed: <device>", the control's device.
fn claim_gate(
    graph: &FlowGraph,
    profile: &Profile,
    start: &StartRef,
    facts: &dyn Facts,
) -> Option<GateText> {
    // The Claim gate's words walk the path as the file holds it (`covered_by`), so a path cut
    // at a gate still shows its claim (16 S71; the Xbox-only rule is `has_claim_gate`'s).
    if !graph.has_claim_gate(&start.start) {
        return None;
    }
    let outputs: Vec<&Element> = graph
        .covered_by(&[start.start.as_str()])
        .iter()
        .filter_map(|id| profile.action(id))
        .filter(|action| {
            action_registry::get(tag_of(action)).is_some_and(|d| d.heading == Heading::MapTo)
        })
        .collect();
    let unclaimed = outputs
        .iter()
        .filter(|action| tag_of(action) == VJOY)
        .any(|action| !vjoy_claimed(action, facts));
    if unclaimed {
        return Some(GateText::new("not claimed", NOT_ACTIVE));
    }
    let held = profile
        .devices
        .iter()
        .find(|d| normalize_uuid(&d.device_id) == normalize_uuid(&start.device))
        .map(|d| d.device_name.as_str())
        .unwrap_or_default();
    let device = facts.device_name(&start.device, held);
    Some(GateText::new(format!("claimed: {device}"), ACTIVE))
}

/// The output module of the Map to vJoy's vJoy claims the control it sends to (a key is a
/// button, as Map to vJoy treats it). A target that can't be read claims nothing.
fn vjoy_claimed(action: &Element, facts: &dyn Facts) -> bool {
    let target = (
        prop_int(action, "vjoy-device-id").and_then(|n| u32::try_from(n).ok()),
        prop_type(action, "vjoy-input-type"),
        prop_int(action, "vjoy-input-id").and_then(|n| u32::try_from(n).ok()),
    );
    let (Some(vjoy), Some(input_type), Some(control)) = target else {
        return false;
    };
    let kind = match input_type {
        InputType::JoystickAxis => Kind::Axis,
        InputType::JoystickHat => Kind::Hat,
        _ => Kind::Button,
    };
    facts.vjoy_claim(vjoy).allows(kind, control)
}
