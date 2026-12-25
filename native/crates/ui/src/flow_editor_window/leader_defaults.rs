// SPDX-License-Identifier: GPL-3.0-only

//! Options › Leader Defaults (to-do 272 L4): the look a new leader gets. Six program settings
//! (`global/internal/flow-editor-leader-*`, the settings registry), the same for every profile; a
//! change writes nothing to the profile and no History line (History leaves the `internal` group
//! out). Each new leader has them stamped into its own look, so changing a default never restyles
//! a leader already drawn.

use gremlin_core::flow::{Head, LeaderLook, Outline, Shape};
use serde_json::{json, Map, Value};

use super::leaders::{head_named, head_word, outline_named, outline_word, shape_named, shape_word};
use super::FlowEditor;
use crate::backends::flow_editor::FlowEditorEnv;

pub const SHAPE: &str = "flow-editor-leader-shape";
pub const WEIGHT: &str = "flow-editor-leader-weight";
pub const COLOR: &str = "flow-editor-leader-color";
pub const OUTLINE: &str = "flow-editor-leader-outline";
pub const HEAD_START: &str = "flow-editor-leader-head-start";
pub const HEAD_END: &str = "flow-editor-leader-head-end";
/// The six keys, in the menu's order (Shape, Weight, Color…, Outline, Arrowheads › Start/End).
pub const KEYS: [&str; 6] = [SHAPE, WEIGHT, COLOR, OUTLINE, HEAD_START, HEAD_END];

/// The Weight list, in tenths of a unit (the Device Mapping Editor's Weight list).
pub const WEIGHTS: [u8; 7] = [8, 11, 15, 20, 25, 30, 40];
pub const DEFAULT_WEIGHT: u8 = 15;

/// The defaults with nothing saved: right-angle, weight 15, the theme's line colour, solid, no
/// arrowheads.
pub fn factory() -> LeaderLook {
    LeaderLook {
        first: Shape::RightAngle,
        spines: Vec::new(),
        weight: DEFAULT_WEIGHT,
        color: String::new(),
        outline: Outline::Solid,
        head_start: Head::None,
        head_end: Head::None,
    }
}

/// A leader colour: "" (the theme's line colour) or "#rrggbb".
pub fn color_ok(color: &str) -> bool {
    color.is_empty()
        || (color.len() == 7
            && color.starts_with('#')
            && color[1..].chars().all(|c| c.is_ascii_hexdigit()))
}

/// "8, 11, 15, 20, 25, 30, 40".
pub fn weights_text() -> String {
    let all: Vec<String> = WEIGHTS.iter().map(u8::to_string).collect();
    all.join(", ")
}

/// One key's value in `look`, as `optionsJson` and the settings hold it.
fn value_of(look: &LeaderLook, key: &str) -> Value {
    match key {
        SHAPE => json!(shape_word(&look.first)),
        WEIGHT => json!(look.weight),
        COLOR => json!(look.color),
        OUTLINE => json!(outline_word(&look.outline)),
        HEAD_START => json!(head_word(&look.head_start)),
        _ => json!(head_word(&look.head_end)),
    }
}

/// Sets one key of `look` from `value`; the sentence when the value isn't one the menu offers.
fn set_in(look: &mut LeaderLook, key: &str, value: &Value) -> Result<(), String> {
    let text = value.as_str();
    let heads = || format!("{key} is one of none, solid, hollow.");
    match key {
        SHAPE => {
            look.first = text
                .and_then(shape_named)
                .ok_or_else(|| format!("{key} is one of right-angle, straight, curved."))?;
        }
        WEIGHT => {
            look.weight = value
                .as_u64()
                .and_then(|n| u8::try_from(n).ok())
                .filter(|w| WEIGHTS.contains(w))
                .ok_or_else(|| format!("{key} is one of {}.", weights_text()))?;
        }
        COLOR => {
            let color = text
                .filter(|c| color_ok(c))
                .ok_or_else(|| format!("{key} is \"\" (the theme's colour) or #rrggbb."))?;
            color.clone_into(&mut look.color);
        }
        OUTLINE => {
            look.outline = text
                .and_then(outline_named)
                .ok_or_else(|| format!("{key} is one of solid, dashed, dotted."))?;
        }
        HEAD_START => look.head_start = text.and_then(head_named).ok_or_else(heads)?,
        HEAD_END => look.head_end = text.and_then(head_named).ok_or_else(heads)?,
        _ => return Err(format!("There's no Options setting {key}.")),
    }
    Ok(())
}

/// The saved defaults: each factory value where none is saved or the saved one isn't offered.
pub(super) fn saved(env: &dyn FlowEditorEnv) -> LeaderLook {
    let mut look = factory();
    for key in KEYS {
        if let Some(value) = env.option(key) {
            // A saved value the menu doesn't offer keeps the factory value.
            let _ = set_in(&mut look, key, &value);
        }
    }
    look
}

/// One of the six keys.
pub(super) fn is_key(key: &str) -> bool {
    KEYS.contains(&key)
}

impl FlowEditor {
    /// `optionsJson`'s six leader keys.
    pub(super) fn leader_options(&self, out: &mut Map<String, Value>) {
        for key in KEYS {
            out.insert(key.into(), value_of(&self.leader_defaults, key));
        }
    }

    /// `flowEditor.option.leaderDefault {key, value}`: one default; nothing goes in the profile
    /// and no leader already drawn changes.
    pub(super) fn set_leader_default(&mut self, key: &str, value: &Value) -> String {
        let mut look = self.leader_defaults.clone();
        if let Err(sentence) = set_in(&mut look, key, value) {
            return self.refuse(sentence);
        }
        self.set_leader_defaults(look)
    }

    /// `flowEditor.option.resetLeaderDefaults`: Options › Leader Defaults › Reset Leader Defaults.
    pub fn reset_leader_defaults(&mut self) -> String {
        self.set_leader_defaults(factory())
    }

    /// The look a new leader gets now (the tests' read).
    pub fn leader_defaults(&self) -> &LeaderLook {
        &self.leader_defaults
    }

    fn set_leader_defaults(&mut self, look: LeaderLook) -> String {
        for key in KEYS {
            let now = value_of(&look, key);
            if now != value_of(&self.leader_defaults, key) {
                self.env.set_option(key, &now);
            }
        }
        self.leader_defaults = look;
        self.refusal.clear();
        String::new()
    }
}
