// SPDX-License-Identifier: GPL-3.0-only

//! The warnings of a binding's whole action sequence (Python `gremlin/action_analysis.py`,
//! `action_sequence_feedback`), over the open profile ([`ProfileModel`]): a Map to Mouse or
//! Map to vJoy action followed by a Response Curve or Dual Axis Deadzone on an axis (the
//! later action does not change what was already sent), and a Response Curve together with a
//! Dual Axis Deadzone.
//!
//! Every path from the binding's root through the actions' containers is listed
//! ([`extract_sequences`], Python `_extract_sequences`: an action's containers in selector
//! order, the actions after a container continuing each of its paths), then three analyses
//! run over the paths' action types. Only an axis binding is looked at. A warning that two
//! paths share is shown once (Python compared warnings by their message).
//!
//! Differences from Python, on purpose (page 14 ACTANALYSIS-DIFFERENCES): no 0.25 s cache
//! (the answer is always current); the warnings come in the order the analyses and paths
//! found them (Python's came from a `set`, so their order changed from run to run).

use crate::action_tree::{container_ids, selectors};
use crate::event::InputType;
use crate::profile_model::ProfileModel;

#[cfg(test)]
mod tests;

const TAG_DUAL_AXIS_DEADZONE: &str = "dual-axis-deadzone";
const TAG_MAP_TO_MOUSE: &str = "map-to-mouse";
const TAG_RESPONSE_CURVE: &str = "response-curve";
const TAG_VJOY: &str = "map-to-vjoy";

/// Python `UserFeedback.FeedbackType` (the numbers are what the QML reads as severity).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeedbackKind {
    Info = 1,
    Warning = 2,
    Error = 3,
}

impl FeedbackKind {
    /// Python's `.value`.
    pub fn value(self) -> i64 {
        self as i64
    }
}

/// Python `UserFeedback`: two are the same when their messages are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Feedback {
    pub kind: FeedbackKind,
    pub message: String,
}

/// Python `action_sequence_feedback(binding)` for the binding with root action `root` and
/// `behavior` (the binding's `<behavior>` text: what it treats the input as; text that is
/// no input type, or none, is no axis).
pub fn sequence_feedback(model: &ProfileModel, root: &str, behavior: &str) -> Vec<Feedback> {
    if InputType::from_name(behavior).ok() != Some(InputType::JoystickAxis) {
        return Vec::new();
    }
    let paths: Vec<Vec<String>> = extract_sequences(model, root)
        .iter()
        .map(|path| tags_of(model, path))
        .collect();
    let mut found = Vec::new();
    found.extend(dual_axis_response_curve(&paths));
    found.extend(after_warning(
        &paths,
        TAG_MAP_TO_MOUSE,
        "Actions are executed sequentially, the Map to Mouse action \
         will not be affected by actions after it.",
    ));
    found.extend(after_warning(
        &paths,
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

fn tags_of(model: &ProfileModel, path: &[String]) -> Vec<String> {
    path.iter()
        .map(|id| {
            model
                .action(id)
                .and_then(|a| a.attribute("type"))
                .unwrap_or_default()
                .to_owned()
        })
        .collect()
}

/// `_map_to_mouse_analysis` / `_vjoy_analysis`: the first `tag` of a path with a Response
/// Curve or Dual Axis Deadzone from it on.
fn after_warning(paths: &[Vec<String>], tag: &str, message: &str) -> Vec<Feedback> {
    let mut out = Vec::new();
    for path in paths {
        let Some(at) = path.iter().position(|t| t == tag) else {
            continue;
        };
        let after = &path[at..];
        if after.iter().any(|t| t == TAG_RESPONSE_CURVE)
            || after.iter().any(|t| t == TAG_DUAL_AXIS_DEADZONE)
        {
            out.push(Feedback {
                kind: FeedbackKind::Warning,
                message: message.to_owned(),
            });
        }
    }
    out
}

/// `_dual_axis_response_curve_analysis`.
fn dual_axis_response_curve(paths: &[Vec<String>]) -> Vec<Feedback> {
    paths
        .iter()
        .filter(|p| {
            p.iter().any(|t| t == TAG_RESPONSE_CURVE)
                && p.iter().any(|t| t == TAG_DUAL_AXIS_DEADZONE)
        })
        .map(|_| Feedback {
            kind: FeedbackKind::Info,
            message: "Applying deadzones both in \"Response Curve\" and \
                      \"Dual Axis Deadzone\" actions may lead to unexpected results."
                .to_owned(),
        })
        .collect()
}

/// One step of the walk: an action, the path so far and the actions still to run after it.
struct Step {
    action: String,
    path: Vec<String>,
    siblings: Vec<String>,
}

/// Python `_extract_sequences(root)`: every path of action ids from the root to the end of
/// a container or of the actions after it, in Python's order. (A profile never holds an
/// action inside itself: the loader leaves such actions out and the editors refuse the
/// move, so the walk ends.)
pub fn extract_sequences(model: &ProfileModel, root: &str) -> Vec<Vec<String>> {
    let mut complete = Vec::new();
    if model.action(root).is_none() {
        return complete;
    }
    let mut stack = vec![Step {
        action: root.to_owned(),
        path: Vec::new(),
        siblings: Vec::new(),
    }];
    while let Some(Step {
        action,
        mut path,
        siblings,
    }) = stack.pop()
    {
        path.push(action.clone());
        let element = model.action(&action);
        let sels = element.map(selectors).unwrap_or_default();
        let Some(element) = element.filter(|_| !sels.is_empty()) else {
            match siblings.split_first() {
                Some((next, rest)) => stack.push(Step {
                    action: next.clone(),
                    path,
                    siblings: rest.to_vec(),
                }),
                None => complete.push(path),
            }
            continue;
        };
        for sel in &sels {
            let container = container_ids(model, element, sel).unwrap_or_default();
            let branch = path.clone();
            match container.split_first() {
                None => match siblings.split_first() {
                    None => complete.push(branch),
                    Some((next, rest)) => stack.push(Step {
                        action: next.clone(),
                        path: branch,
                        siblings: rest.to_vec(),
                    }),
                },
                Some((first, rest)) => {
                    let mut after = rest.to_vec();
                    after.extend(siblings.iter().cloned());
                    stack.push(Step {
                        action: first.clone(),
                        path: branch,
                        siblings: after,
                    });
                }
            }
        }
    }
    complete
}
