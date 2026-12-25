// SPDX-License-Identifier: GPL-3.0-only

//! The status bar's words (16 S57, S63, S66, S106, S112; 3.14): left to right the zoom ("View
//! 100%"), what is shown ("Showing: T.16000M (4 controls)", "Showing: everything (3 devices, 2
//! modes, 80 bindings)", "Showing: Overview (2 devices, 1 mode, 31 bindings)" when parts are
//! unchecked, "Showing: nothing selected"), the mode ("Mode Default"), then the last change ("Last
//! change: <name>") or, while the profile is running, the last event; "Editing: <action> (OK is
//! one Undo step)" while a settings dialog is open; and the menu bar's **Running** /
//! **Stopped**.

use std::collections::HashSet;

use gremlin_core::flow::FlowGraph;
use gremlin_core::profile_model::refusal::PROFILE_RUNNING;
use gremlin_core::profile_model::{normalize_uuid, ProfileModel, StepPlace};
use serde_json::{json, Value};

use super::chart::start_control;
use super::View;

fn count(n: usize, one: &str, many: &str) -> String {
    if n == 1 {
        format!("1 {one}")
    } else {
        format!("{n} {many}")
    }
}

/// "View 100%".
pub fn view_text(zoom_percent: i32) -> String {
    format!("View {zoom_percent}%")
}

/// What is shown (16 S63). One control reads "Showing: <device> · <control>" (the contract's
/// reading: the spec's example names a device with its controls).
pub fn shown_text(
    model: &ProfileModel,
    view: &View,
    device_name: &str,
    label: &str,
    mode_focus: &str,
) -> String {
    let text = shown_of(model, view, device_name, label);
    if mode_focus.is_empty() {
        text
    } else {
        // The user, 39 a: Show Only a Mode adds its clause to the usual text.
        format!("{text} · {mode_focus} only, other modes dimmed")
    }
}

fn shown_of(model: &ProfileModel, view: &View, device_name: &str, label: &str) -> String {
    let graph = FlowGraph::of(model.document());
    match view {
        View::Overview { hidden } if !view.is_everything() => {
            let (devices, modes, bindings) = super::views::shown_counts(model, hidden);
            // Nothing at all is drawn: no binding with Unbound cleared, no mode, or no device (16 S66).
            if devices.is_empty() || (bindings == 0 && (hidden.unbound || modes == 0)) {
                return "Showing: nothing selected".to_owned();
            }
            format!(
                "Showing: Overview ({}, {}, {})",
                count(devices.len(), "device", "devices"),
                count(modes, "mode", "modes"),
                count(bindings, "binding", "bindings"),
            )
        }
        View::Overview { .. } => {
            let devices: HashSet<String> = graph
                .starts()
                .iter()
                .map(|s| normalize_uuid(&s.device))
                .collect();
            format!(
                "Showing: everything ({}, {}, {})",
                count(devices.len(), "device", "devices"),
                count(model.mode_list().len(), "mode", "modes"),
                count(graph.starts().len(), "binding", "bindings"),
            )
        }
        View::Control { device, control } if control.is_empty() => {
            let controls: HashSet<String> = graph
                .starts()
                .iter()
                .filter(|s| normalize_uuid(&s.device) == *device)
                .map(start_control)
                .collect();
            format!(
                "Showing: {device_name} ({})",
                count(controls.len(), "control", "controls")
            )
        }
        View::Control { .. } => format!("Showing: {device_name} · {label}"),
    }
}

/// The parts of the status bar `status_json` is made of.
pub struct StatusParts<'a> {
    pub zoom_percent: i32,
    pub shown: String,
    pub mode: &'a str,
    pub running: bool,
    /// The last event's line while the profile runs (16 S112).
    pub last_event: Option<&'a str>,
    /// The open settings dialog's action.
    pub editing: Option<&'a str>,
    /// The words while a value is open in place (`values::editing_words`, C-5); they stand in
    /// for the settings dialog's.
    pub editing_value: Option<String>,
    /// The words with 2 or more boxes selected (`boxes_card::selected_words`, C-8).
    pub selected: Option<String>,
    /// With Follow Presses clear, a pressed control that isn't shown (16 S106).
    pub pressed: Option<&'a str>,
}

/// `status_json` (2.1).
pub fn status_json(model: &ProfileModel, parts: &StatusParts) -> Value {
    let last = match parts.last_event.filter(|_| parts.running) {
        Some(event) => event.to_owned(),
        None => model
            .last_change_in(StepPlace::FlowEditor)
            .unwrap_or_default(),
    };
    let mut out = json!({
        "view": view_text(parts.zoom_percent),
        "shown": parts.shown,
        "mode": format!("Mode {}", parts.mode),
        "last": last,
        "run_word": if parts.running { "Running" } else { "Stopped" },
    });
    if let Some(words) = &parts.editing_value {
        out["editing"] = json!(words);
    } else if let Some(action) = parts.editing {
        out["editing"] = json!(format!("Editing: {action} (OK is one Undo step)"));
    }
    if let Some(words) = &parts.selected {
        out["selected"] = json!(words);
    }
    if parts.running {
        out["running_note"] = json!(PROFILE_RUNNING);
    }
    if let Some(pressed) = parts.pressed {
        out["pressed"] = json!(pressed);
    }
    out
}

impl super::FlowEditor {
    /// `flowEditor.sayRefusal(sentence)` (71 a): the canvas says why a gesture's call failed,
    /// in the status bar's words (R3: the editor's last refusal). Answers "".
    pub fn say_refusal(&mut self, sentence: &str) -> String {
        self.refuse(sentence.to_owned());
        String::new()
    }
}
