// SPDX-License-Identifier: GPL-3.0-only

//! What each action type says about itself in the editor: a list of (severity, text) the
//! action editors show above the action. The errors (severity 3, which make `is_valid` false) are the
//! action types' validity rules ([`crate::validity`], read through the model's
//! [`ActionRules`](gremlin_core::profile_model::ActionRules)); this module adds the
//! warnings (severity 2), which never make an action invalid, so a save keeps the action.
//! No action type has both an error and a warning at once, so a warning is only looked for
//! when the rules found no error.
//!
//! What lies outside the profile (a file exists, ViGEm is present, Windows speech is
//! present, the keyboard layout a Macro's key steps are read on) comes through
//! [`FeedbackFacts`]. The types with warnings:
//!
//! | type | warnings |
//! |---|---|
//! | Change Mode | a target mode that no longer exists; a Switch, Temporary or Cycle with none |
//! | Load Profile, Play Sound | the file is not there (or not readable) |
//! | Macro | each step that can't be read (its problem text); no steps at all |
//! | Map to Xbox | ViGEmBus or ViGEmClient.dll not available |
//! | Text to Speech | Windows speech not available |
//! | Chain, Double Tap, Smart Toggle, Split Axis, Tempo | no connection leaves any of its points |
//! | a type the program doesn't have | the "no such action" note (a kind the registry doesn't declare, 16 S5) |
//!
//! The 27 kinds' own errors are the rules' (`validity.rs`); the other kinds have no
//! feedback (an empty list).

use gremlin_core::action_registry;
use gremlin_core::flow::xml::connections_of;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::Element;
use gremlin_core::wiring::KeyService;
use serde_json::{json, Value};

use crate::change_mode;
use crate::macro_action;
use crate::validity::text;

#[cfg(test)]
mod tests;

/// The severity of an entry: the numbers are what the editors' QML compares.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Severity {
    Info = 1,
    Warning = 2,
    Error = 3,
}

/// One feedback entry.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feedback {
    pub severity: Severity,
    pub text: String,
}

impl Feedback {
    fn warning(text: impl Into<String>) -> Self {
        Self {
            severity: Severity::Warning,
            text: text.into(),
        }
    }

    /// The entry as the editors get it: `{"type": <1|2|3>, "message": <text>}`
    /// ("userFeedback" in the action editors).
    pub fn to_json(&self) -> Value {
        json!({"type": self.severity as u8, "message": self.text})
    }
}

/// What the warnings ask of the program around the profile.
pub trait FeedbackFacts {
    /// `util.file_exists_and_is_accessible(path)`: the file exists and can be read.
    fn file_readable(&self, path: &str) -> bool;
    /// `output.xbox_available()`: ViGEmBus and ViGEmClient.dll are there.
    fn xbox_available(&self) -> bool;
    /// `tts.TTSManager().speech_available()`: Windows speech can be used.
    fn speech_available(&self) -> bool;
    /// The keyboard layout a Macro's key steps are looked up on.
    fn keys(&self) -> &KeyService;
}

/// The note an unknown action's editor shows.
pub fn unknown_note(tag: &str) -> String {
    format!(
        "This program has no '{tag}' action. It is kept as it is and saved with the \
         profile, but does nothing."
    )
}

/// A box that passes on to others and has no connection out of any point would do nothing.
/// The connections are the profile box's with the element's id: a settings dialog's draft holds
/// only the settings, the connections stay the box's (05 S21). An element that is no box of the
/// profile is judged by its own.
fn empty_feedback(model: &ProfileModel, action: &Element) -> Vec<Feedback> {
    let id = action.attribute("id").unwrap_or_default();
    let boxed = model.action(id).unwrap_or(action);
    if connections_of(boxed).is_empty() {
        vec![Feedback::warning(
            "There's nothing inside yet. Add an action, or this does nothing.",
        )]
    } else {
        Vec::new()
    }
}

/// "a, b and c" (the program's list form; core's own copies are private to their modules).
fn and_list(parts: &[String]) -> String {
    match parts.split_last() {
        None => String::new(),
        Some((last, [])) => last.clone(),
        Some((last, first)) => format!("{} and {last}", first.join(", ")),
    }
}

/// Change Mode's warnings.
fn change_mode(model: &ProfileModel, action: &Element) -> Vec<Feedback> {
    let Some((needs_target, targets)) = change_mode::feedback_data(action) else {
        return Vec::new();
    };
    let known = model.mode_names();
    let missing: Vec<String> = targets
        .iter()
        .filter(|m| !known.contains(m))
        .map(|m| format!("'{m}'"))
        .collect();
    let mut out = Vec::new();
    if !missing.is_empty() {
        let (subject, verb, object) = if missing.len() == 1 {
            ("Mode", "isn't", "it")
        } else {
            ("Modes", "aren't", "them")
        };
        out.push(Feedback::warning(format!(
            "{subject} {} {verb} in this profile. Make {object} in Manage Modes or pick another mode.",
            and_list(&missing)
        )));
    }
    if needs_target && targets.is_empty() {
        // The one owner of the words is Health's line (04 S46).
        out.push(Feedback::warning(gremlin_core::health::boxes::NO_MODE_WHY));
    }
    out
}

/// Macro's warnings.
fn macro_feedback(action: &Element, facts: &dyn FeedbackFacts) -> Vec<Feedback> {
    let (problems, steps) = macro_action::step_problems(action, facts.keys());
    if !problems.is_empty() {
        return problems.into_iter().map(Feedback::warning).collect();
    }
    if steps == 0 {
        return vec![Feedback::warning(
            "There are no steps yet. Record or add keys, or this does nothing.",
        )];
    }
    Vec::new()
}

/// The file a Load Profile or Play Sound names, when it is not there.
fn missing_file(path: &str, facts: &dyn FeedbackFacts) -> bool {
    path.is_empty() || !facts.file_readable(path)
}

/// The warnings of one action whose rules found no error.
fn warnings(model: &ProfileModel, action: &Element, facts: &dyn FeedbackFacts) -> Vec<Feedback> {
    match action.attribute("type").unwrap_or_default() {
        "change-mode" => change_mode(model, action),
        "chain" | "double-tap" | "smart-toggle" | "split-axis" | "tempo" => {
            empty_feedback(model, action)
        }
        "load-profile" => {
            let path = text(action, "load-profile");
            // 05 S184: waiting to be linked is no fault, the editor says so itself.
            if gremlin_core::file_refs::is_unlinked(&path) {
                Vec::new()
            } else if missing_file(&path, facts) {
                vec![Feedback::warning(format!(
                    "The profile file '{path}' doesn't exist, or the program can't open it. Choose another file."
                ))]
            } else {
                Vec::new()
            }
        }
        "play-sound" => {
            let path = text(action, "filename");
            if missing_file(&path, facts) {
                // A kept sound is named by its file name, not by its device's id.
                let path = gremlin_core::file_refs::shown(&path);
                vec![Feedback::warning(format!(
                    "The sound file '{path}' wasn't found, so pressing the input plays nothing. \
                     Put the file back or choose another one."
                ))]
            } else {
                Vec::new()
            }
        }
        "macro" => macro_feedback(action, facts),
        "map-to-xbox" if !facts.xbox_available() => vec![Feedback::warning(
            "ViGEmBus or ViGEmClient.dll isn't available. \
             Install ViGEmBus 1.22.0, then put ViGEmClient.dll in the vigem folder.",
        )],
        "text-to-speech" if !facts.speech_available() => vec![Feedback::warning(
            "Windows speech isn't available, so nothing is said.",
        )],
        _ => Vec::new(),
    }
}

/// The feedback of the library action `action`: its errors (the
/// model's [`ActionRules`](gremlin_core::profile_model::ActionRules)), else its warnings.
pub fn feedback(
    model: &ProfileModel,
    action: &Element,
    facts: &dyn FeedbackFacts,
) -> Vec<Feedback> {
    let tag = action.attribute("type").unwrap_or_default();
    if action_registry::get(tag).is_none() {
        return vec![Feedback::warning(unknown_note(tag))];
    }
    let errors = model.rules().map(|r| r.errors(action)).unwrap_or_default();
    if !errors.is_empty() {
        return errors
            .into_iter()
            .map(|text| Feedback {
                severity: Severity::Error,
                text,
            })
            .collect();
    }
    warnings(model, action, facts)
}

/// [`feedback`] as the editors' `userFeedback` answer.
pub fn feedback_json(
    model: &ProfileModel,
    action: &Element,
    facts: &dyn FeedbackFacts,
) -> Vec<Value> {
    feedback(model, action, facts)
        .iter()
        .map(Feedback::to_json)
        .collect()
}

#[cfg(test)]
mod parity_tests;
