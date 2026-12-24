// SPDX-License-Identifier: GPL-3.0-only

//! The warnings of a binding's whole action sequence, over the open profile ([`ProfileModel`]): a
//! Map to Mouse or Map to vJoy action followed by a Response Curve or Dual Axis Deadzone on an axis
//! (the later action does not change what was already sent), and a Response Curve together with a
//! Dual Axis Deadzone.
//!
//! The boxes a binding start reaches are read through [`FlowGraph`], each once whatever loops the
//! connections make (06 S200, 16 S27). A warning asks of one box what comes after it on some
//! path, which is what the boxes reachable from it are. Only an axis binding is looked at. A
//! warning that two boxes share is shown once (warnings are compared by their message).
//!
//! Differences from the old program, on purpose (page 14 ACTANALYSIS-DIFFERENCES): no 0.25 s cache
//! (the answer is always current); the warnings come in the order the analyses found them
//! (the old program's came from a `set`, so their order changed from run to run).

use crate::event::InputType;
use crate::flow::FlowGraph;
use crate::profile_model::ProfileModel;

#[cfg(test)]
mod tests;

const TAG_DUAL_AXIS_DEADZONE: &str = "dual-axis-deadzone";
const TAG_MAP_TO_MOUSE: &str = "map-to-mouse";
const TAG_RESPONSE_CURVE: &str = "response-curve";
const TAG_VJOY: &str = "map-to-vjoy";

/// The kind of warning (the numbers are what the QML reads as severity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackKind {
    Info = 1,
    Warning = 2,
    Error = 3,
}

impl FeedbackKind {
    /// The number the QML reads as severity.
    pub fn value(self) -> i64 {
        self as i64
    }
}

/// Two are the same when their messages are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feedback {
    pub kind: FeedbackKind,
    pub message: String,
}

/// The warnings for the binding start `start` and `behavior` (the binding's `<behavior>` text:
/// what it treats the input as; text that is no input type, or none, is no axis). A start that
/// is not in the profile has none.
pub fn sequence_feedback(model: &ProfileModel, start: &str, behavior: &str) -> Vec<Feedback> {
    if InputType::from_name(behavior).ok() != Some(InputType::JoystickAxis) {
        return Vec::new();
    }
    let graph = FlowGraph::of(model.document());
    let reached = graph.reach(&[start]);
    let tags: Vec<(&str, &str)> = reached
        .iter()
        .filter_map(|id| Some((id.as_str(), graph.kind(id)?)))
        .collect();
    let mut found = Vec::new();
    found.extend(dual_axis_response_curve(&graph, &tags));
    found.extend(after_warning(
        &graph,
        &tags,
        TAG_MAP_TO_MOUSE,
        "Actions are executed sequentially, the Map to Mouse action \
         will not be affected by actions after it.",
    ));
    found.extend(after_warning(
        &graph,
        &tags,
        TAG_VJOY,
        "Actions are executed sequentially, the Map to vJoy action \
         will not be affected by actions after it.",
    ));
    let mut out: Vec<Feedback> = Vec::new();
    for f in found {
        if !out.iter().any(|o| o.message == f.message) {
            out.push(f);
        }
    }
    out
}

/// The boxes after `id` on some path, with their kinds.
fn after<'a>(graph: &'a FlowGraph, id: &str) -> Vec<&'a str> {
    graph
        .reach(&[id])
        .iter()
        .skip(1)
        .filter_map(|later| graph.kind(later))
        .collect()
}

/// A box of kind `tag` with a Response Curve or Dual Axis Deadzone after it on some path.
fn after_warning(
    graph: &FlowGraph,
    tags: &[(&str, &str)],
    tag: &str,
    message: &str,
) -> Vec<Feedback> {
    let hit = tags.iter().filter(|(_, kind)| *kind == tag).any(|(id, _)| {
        after(graph, id)
            .iter()
            .any(|k| *k == TAG_RESPONSE_CURVE || *k == TAG_DUAL_AXIS_DEADZONE)
    });
    if hit {
        vec![Feedback {
            kind: FeedbackKind::Warning,
            message: message.to_owned(),
        }]
    } else {
        Vec::new()
    }
}

/// A Response Curve and a Dual Axis Deadzone on one path, in either order.
fn dual_axis_response_curve(graph: &FlowGraph, tags: &[(&str, &str)]) -> Vec<Feedback> {
    let hit = tags.iter().any(|(id, kind)| {
        let other = match *kind {
            TAG_RESPONSE_CURVE => TAG_DUAL_AXIS_DEADZONE,
            TAG_DUAL_AXIS_DEADZONE => TAG_RESPONSE_CURVE,
            _ => return false,
        };
        after(graph, id).contains(&other)
    });
    if hit {
        vec![Feedback {
            kind: FeedbackKind::Info,
            message: "Applying deadzones both in \"Response Curve\" and \
                      \"Dual Axis Deadzone\" actions may lead to unexpected results."
                .to_owned(),
        }]
    } else {
        Vec::new()
    }
}
