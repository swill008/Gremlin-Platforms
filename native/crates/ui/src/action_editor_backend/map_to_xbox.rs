// SPDX-License-Identifier: GPL-3.0-only

//! Map to Xbox's own backend calls (`action_plugins/map_to_xbox/model.py`), typed: the
//! target ([`MapToXboxCalls::target`], `set_target`, `target_kind`, `target_choices`) and
//! what the output layer knows of the pads (`pad_choices`, `cant_send_text`, `pad_label`,
//! from [`XboxWorld`]).
//! The pad number, button inversion and trigger range are table fields (`fields.rs`).
//!
//! The notices the editor follows (Xbox output modules added or removed, the pad count
//! changed; Python's `init`) are the Qt model's own connections, not backend calls.

use std::sync::Arc;

use gremlin_core::action_write::{first_property, raw_value, read_string_or};
use gremlin_core::event::InputType;
use gremlin_core::profile_xml::Element;
use gremlin_core::pyfloat::PyInt;

use crate::editor_error::EditorError;

use super::fields::set_property;
use super::rest_world::action_of;
use super::{CallCx, RustEditorBackend};

/// What Map to Xbox reads from the output layer.
pub trait XboxWorld: Send + Sync {
    /// `output.xbox_pads_on()`: the pads that are on (Xbox Setup's count).
    fn pads_on(&self) -> Vec<i64>;
    /// `output.xbox_pad_label(pad)`.
    fn pad_label(&self, pad: i64) -> String;
    /// `output.xbox_cant_send_text(pad) or ""`.
    fn cant_send_text(&self, pad: i64) -> String;
}

/// The Xbox controls (`XboxTarget`): stored value, label, kind.
const TARGETS: [(&str, &str, &str); 22] = [
    ("left_stick_x", "Left Stick X", "stick"),
    ("left_stick_y", "Left Stick Y", "stick"),
    ("right_stick_x", "Right Stick X", "stick"),
    ("right_stick_y", "Right Stick Y", "stick"),
    ("left_trigger", "Left Trigger", "trigger"),
    ("right_trigger", "Right Trigger", "trigger"),
    ("a", "A", "button"),
    ("b", "B", "button"),
    ("x", "X", "button"),
    ("y", "Y", "button"),
    ("left_shoulder", "LB", "button"),
    ("right_shoulder", "RB", "button"),
    ("left_thumb", "LS", "button"),
    ("right_thumb", "RS", "button"),
    ("start", "Start", "button"),
    ("back", "Back", "button"),
    ("guide", "Guide", "button"),
    ("dpad_up", "DPad Up", "button"),
    ("dpad_down", "DPad Down", "button"),
    ("dpad_left", "DPad Left", "button"),
    ("dpad_right", "DPad Right", "button"),
    ("dpad", "DPad", "hat"),
];

/// `_default_target(behavior)`.
fn default_target(behavior: InputType) -> &'static str {
    match behavior {
        InputType::JoystickAxis => "left_stick_x",
        InputType::JoystickHat => "dpad",
        _ => "a",
    }
}

/// `_KINDS_FOR_INPUT` (None: every kind).
fn kinds_for(behavior: InputType) -> Option<&'static [&'static str]> {
    match behavior {
        InputType::JoystickAxis => Some(&["stick", "trigger"]),
        InputType::JoystickButton | InputType::Keyboard => Some(&["button", "trigger"]),
        InputType::JoystickHat => Some(&["hat", "button", "stick"]),
        _ => None,
    }
}

fn info(value: &str) -> Option<&'static (&'static str, &'static str, &'static str)> {
    TARGETS.iter().find(|t| t.0 == value)
}

/// `XboxTarget.from_string`.
fn from_string(text: &str) -> Result<&'static str, EditorError> {
    let key = text.trim().to_lowercase().replace('-', "_");
    info(&key)
        .map(|t| t.0)
        .ok_or_else(|| EditorError::Xbox(format!("Unknown Xbox target '{text}'")))
}

/// The target the data holds (`_from_xml`: an unreadable one is the default).
fn target_of(action: &Element, behavior: InputType) -> &'static str {
    let default = default_target(behavior);
    read_string_or(action, "xbox-target", default)
        .and_then(|t| from_string(&t).ok())
        .unwrap_or(default)
}

/// The pad the data holds (`_from_xml`: 1 to 4, an unreadable one is 1).
fn pad_of(action: &Element) -> i64 {
    let property = first_property(action, "xbox-device-id");
    property
        .and_then(|p| raw_value(Some(p), &["int"]))
        .flatten()
        .and_then(|t| PyInt::parse(&t))
        .map_or(1, |i| i.clamp(1, 4))
}

/// Map to Xbox's calls.
pub struct MapToXboxCalls {
    world: Arc<dyn XboxWorld>,
}

/// Registers Map to Xbox's calls with the backend (Python `register_tag`).
pub fn register(backend: &RustEditorBackend, world: Arc<dyn XboxWorld>) {
    backend.set_family(Arc::new(MapToXboxCalls { world }));
}

impl RustEditorBackend {
    /// Map to Xbox's calls ([`register`]).
    pub fn xbox(&self) -> Result<Arc<MapToXboxCalls>, EditorError> {
        self.family()
    }
}

impl MapToXboxCalls {
    /// The action's target and pad (the behavior is the editor's).
    fn data(cx: &CallCx<'_>) -> Result<(&'static str, i64, InputType), EditorError> {
        let behavior = cx.behavior()?;
        let kind = InputType::from_name(&behavior).unwrap_or(InputType::Invalid);
        cx.with_action(|m, id| {
            let a = action_of(m, id)?;
            Ok((target_of(a, kind), pad_of(a), kind))
        })
    }

    /// `xboxTarget`: the target's stored value.
    pub fn target(&self, cx: &CallCx<'_>) -> Result<&'static str, EditorError> {
        Self::data(cx).map(|(t, _, _)| t)
    }

    /// `xboxTargetKind`: stick, trigger, button or hat.
    pub fn target_kind(&self, cx: &CallCx<'_>) -> Result<&'static str, EditorError> {
        Self::data(cx).map(|(t, _, _)| info(t).map_or("button", |i| i.2))
    }

    /// `targetChoices`: (value, label) of the targets the input's type may drive, and the
    /// action's own target when it is not one of them.
    pub fn target_choices(
        &self,
        cx: &CallCx<'_>,
    ) -> Result<Vec<(&'static str, &'static str)>, EditorError> {
        Self::data(cx).map(|(target, _, kind)| {
            let kinds = kinds_for(kind);
            let mut items: Vec<&str> = TARGETS
                .iter()
                .filter(|t| kinds.is_none_or(|k| k.contains(&t.2)))
                .map(|t| t.0)
                .collect();
            if !items.contains(&target) {
                items.push(target);
            }
            items
                .into_iter()
                .filter_map(info)
                .map(|t| (t.0, t.1))
                .collect()
        })
    }

    /// `xboxTarget = text`: None when the target is the same, else the input's row (its
    /// `inputItemChanged`).
    pub fn set_target(&self, cx: &CallCx<'_>, text: &str) -> Result<Option<i64>, EditorError> {
        let parsed = from_string(text)?;
        let (current, _, _) = Self::data(cx)?;
        if parsed == current {
            return Ok(None);
        }
        super::rest_world::commit(cx, "map-to-xbox", |a| {
            set_property(a, "xbox-target", "string", parsed);
        })?;
        Ok(Some(cx.record.enumeration_index))
    }

    /// `padChoices`: (pad, label) of the pads that are on, and the action's own pad.
    pub fn pad_choices(&self, cx: &CallCx<'_>) -> Result<Vec<(i64, String)>, EditorError> {
        Self::data(cx).map(|(_, current, _)| {
            let mut pads = self.world.pads_on();
            if !pads.contains(&current) {
                pads.push(current);
            }
            pads.sort_unstable();
            pads.into_iter()
                .map(|p| (p, self.world.pad_label(p)))
                .collect()
        })
    }

    /// `cantSendText`: why the action's pad can't be sent to ("" when it can).
    pub fn cant_send_text(&self, cx: &CallCx<'_>) -> Result<String, EditorError> {
        Self::data(cx).map(|(_, pad, _)| self.world.cant_send_text(pad))
    }

    /// `padLabel`: the action's pad as shown.
    pub fn pad_label(&self, cx: &CallCx<'_>) -> Result<String, EditorError> {
        Self::data(cx).map(|(_, pad, _)| self.world.pad_label(pad))
    }
}
