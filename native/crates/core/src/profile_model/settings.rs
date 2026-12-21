// SPDX-License-Identifier: GPL-3.0-only

//! The profile's own settings (Python `gremlin.profile.Settings`): read from and written to
//! `<settings>` as Python does, so a load and save gives Python's text.

use crate::profile_xml::{Element, Node};
use crate::py_repr::float_repr;
use crate::pyfloat::python_float;

/// Python `_FALLBACK_MACRO_DELAY`: Options > Action > Macro > Default delay when unset.
pub const FALLBACK_MACRO_DELAY: f64 = 0.05;

/// The startup mode that means "the mode last used" (D-04-LAST-ACTIVE).
pub const LAST_ACTIVE: &str = "Last Active";

/// Python `Settings`.
#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub startup_mode: String,
    /// None: the Options default is used (`macro-delay-source` = options).
    pub macro_default_delay: Option<f64>,
    /// Python's `vjoy_as_input` dict: each vJoy device set as an input or not, in the order
    /// first set (a device switched off keeps its place, so switched on again it is written
    /// where it was). Only the `true` ones are saved.
    pub vjoy_as_input: Vec<(i64, bool)>,
    /// Initial axis values by vJoy id then axis id, in first-listed order, each -1..1.
    pub vjoy_initial_values: Vec<(i64, Vec<(i64, f64)>)>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            startup_mode: LAST_ACTIVE.to_owned(),
            macro_default_delay: None,
            vjoy_as_input: Vec::new(),
            vjoy_initial_values: Vec::new(),
        }
    }
}

fn int_text(text: &str) -> Option<i64> {
    text.trim().parse().ok()
}

impl Settings {
    /// The elements Python's `Settings.from_xml` requires (`read_subelement_custom`):
    /// `startup-mode`, `macro-default-delay`, and in each `vjoy-initial-value` its
    /// `vjoy-id`, `axis-id` and `value`, in Python's order. A value that is there but can't
    /// be read is not checked (page 04 known gap: Python raises `ValueError`).
    pub fn check_element(node: &Element) -> crate::error::Result<()> {
        let missing = |parent: &Element, tag: &str| {
            if parent.child(tag).is_none() {
                Err(crate::error::GremlinError::profile(format!(
                    "Element {} has no subelement with name {tag}",
                    parent.tag
                )))
            } else {
                Ok(())
            }
        };
        missing(node, "startup-mode")?;
        missing(node, "macro-default-delay")?;
        for entry in node.elements().filter(|e| e.tag == "vjoy-initial-value") {
            for tag in ["vjoy-id", "axis-id", "value"] {
                missing(entry, tag)?;
            }
        }
        Ok(())
    }

    /// Python `Settings.from_xml`. A value that can't be read keeps its default (Python
    /// refuses the profile; the reader already accepted it, page 04 known gap).
    pub fn from_element(node: &Element) -> Self {
        let mut out = Self::default();
        let text = |tag: &str| node.child(tag).and_then(Element::text);
        if let Some(mode) = text("startup-mode") {
            out.startup_mode = mode;
        }
        // Use Heuristic is gone: it loads as Last Active (D-04-LAST-ACTIVE).
        if out.startup_mode == "Use Heuristic" {
            out.startup_mode = LAST_ACTIVE.to_owned();
        }
        let delay = text("macro-default-delay").and_then(|t| python_float(&t));
        let follows_options = text("macro-delay-source").is_some_and(|s| s.trim() == "options");
        out.macro_default_delay = if follows_options { None } else { delay };
        for entry in node.elements() {
            match entry.tag.as_str() {
                "vjoy-input-id" => {
                    if let Some(vid) = entry.text().as_deref().and_then(int_text) {
                        out.set_vjoy_as_input(vid, true);
                    }
                }
                "vjoy-initial-value" => {
                    let read = |tag: &str| entry.child(tag).and_then(Element::text);
                    let vid = read("vjoy-id").as_deref().and_then(int_text);
                    let aid = read("axis-id").as_deref().and_then(int_text);
                    let value = read("value").as_deref().and_then(python_float);
                    if let (Some(vid), Some(aid), Some(value)) = (vid, aid, value) {
                        out.put_initial(vid, aid, value);
                    }
                }
                _ => {}
            }
        }
        out
    }

    fn put_initial(&mut self, vid: i64, aid: i64, value: f64) {
        // Kept in -1..1 as a load does (GL-156, 04 S67).
        let value = value.clamp(-1.0, 1.0);
        let device = match self.vjoy_initial_values.iter().position(|(v, _)| *v == vid) {
            Some(i) => &mut self.vjoy_initial_values[i].1,
            None => {
                self.vjoy_initial_values.push((vid, Vec::new()));
                let last = self.vjoy_initial_values.len() - 1;
                &mut self.vjoy_initial_values[last].1
            }
        };
        match device.iter_mut().find(|(a, _)| *a == aid) {
            Some(slot) => slot.1 = value,
            None => device.push((aid, value)),
        }
    }

    /// The vJoy devices used as inputs, in the order first set.
    pub fn vjoy_inputs(&self) -> Vec<i64> {
        self.vjoy_as_input
            .iter()
            .filter(|(_, on)| *on)
            .map(|(vid, _)| *vid)
            .collect()
    }

    /// `vjoy_as_input.get(vid, False)`.
    pub fn is_vjoy_input(&self, vid: i64) -> bool {
        self.vjoy_as_input.iter().any(|(v, on)| *v == vid && *on)
    }

    /// `vjoy_as_input[vid] = on`: a device already listed keeps its place.
    pub fn set_vjoy_as_input(&mut self, vid: i64, on: bool) {
        match self.vjoy_as_input.iter_mut().find(|(v, _)| *v == vid) {
            Some(entry) => entry.1 = on,
            None => self.vjoy_as_input.push((vid, on)),
        }
    }

    /// The profile's own macro delay, or the Options default.
    pub fn effective_macro_delay(&self, options_delay: f64) -> f64 {
        self.macro_default_delay.unwrap_or(options_delay)
    }

    /// Python `get_initial_vjoy_axis_value`.
    pub fn initial_vjoy_axis_value(&self, vid: i64, aid: i64) -> f64 {
        self.vjoy_initial_values
            .iter()
            .find(|(v, _)| *v == vid)
            .and_then(|(_, axes)| axes.iter().find(|(a, _)| *a == aid))
            .map_or(0.0, |(_, value)| *value)
    }

    /// Python `set_initial_vjoy_axis_value` (clamped to -1..1).
    pub fn set_initial_vjoy_axis_value(&mut self, vid: i64, aid: i64, value: f64) {
        self.put_initial(vid, aid, value);
    }

    /// Python `Settings.to_xml`: `options_delay` is written when the delay follows Options.
    pub fn to_element(&self, options_delay: f64) -> Element {
        let mut node = Element::new("settings");
        let push = |parent: &mut Element, tag: &str, text: &str| {
            parent
                .children
                .push(Node::Element(Element::with_text(tag, text)));
        };
        push(&mut node, "startup-mode", &self.startup_mode);
        push(
            &mut node,
            "macro-default-delay",
            &float_repr(self.effective_macro_delay(options_delay)),
        );
        if self.macro_default_delay.is_none() {
            push(&mut node, "macro-delay-source", "options");
        }
        for vid in self.vjoy_inputs() {
            push(&mut node, "vjoy-input-id", &vid.to_string());
        }
        for (vid, axes) in &self.vjoy_initial_values {
            for (aid, value) in axes {
                let mut entry = Element::new("vjoy-initial-value");
                push(&mut entry, "vjoy-id", &vid.to_string());
                push(&mut entry, "axis-id", &aid.to_string());
                push(&mut entry, "value", &float_repr(*value));
                node.children.push(Node::Element(entry));
            }
        }
        node
    }
}
