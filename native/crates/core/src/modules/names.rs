// SPDX-License-Identifier: GPL-3.0-only

//! Reading input and output names: slugs, vJoy and Xbox pad numbers, direction.

use serde_json::{Map, Value};

// ---- Module files --------------------------------------------------------------------------

/// The words that mark a file as an output module (`registry._OUTPUT_WORDS`).
pub(super) const OUTPUT_WORDS: [&str; 3] = ["dest", "target", "output"];

/// Python `registry.plain_slug`: lower case, runs of other characters as one "_".
pub fn plain_slug(name: &str) -> String {
    let mut raw = name.trim().to_lowercase();
    if raw.ends_with(".json") {
        raw.truncate(raw.len() - 5);
    }
    let mut out = String::new();
    for ch in raw.chars() {
        if ch.is_alphanumeric() {
            out.push(ch);
        } else if !out.is_empty() && !out.ends_with('_') {
            out.push('_');
        }
    }
    out.trim_matches('_').to_owned()
}

/// Gremlin's own Xbox output module's name (`registry.is_gremlin_xbox_name`):
/// `^xbox(?:_360_controller|_360_[1-4]|_pad_[1-4])?$` on the plain slug.
pub fn is_gremlin_xbox_name(name: &str) -> bool {
    let slug = plain_slug(name);
    let Some(rest) = slug.strip_prefix("xbox") else {
        return false;
    };
    let pad = |tail: &str| matches!(tail, "1" | "2" | "3" | "4");
    rest.is_empty()
        || rest == "_360_controller"
        || rest.strip_prefix("_360_").is_some_and(pad)
        || rest.strip_prefix("_pad_").is_some_and(pad)
}

/// vJoy and Gremlin's Xbox modules are outputs whatever their file says
/// (`registry.is_output_name`).
pub fn is_output_name(name: &str) -> bool {
    plain_slug(name).starts_with("vjoy") || is_gremlin_xbox_name(name)
}

/// `registry.vjoy_id_from_name`: the first run of digits; 0 when none.
pub fn vjoy_id_from_name(name: &str) -> u32 {
    first_number(name).unwrap_or(0)
}

pub(super) fn first_number(text: &str) -> Option<u32> {
    let digits: String = text
        .chars()
        .skip_while(|c| !c.is_ascii_digit())
        .take_while(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// The pad of an Xbox output module (`output.xbox_pad_of`): "Xbox 360 Controller" is 1,
/// "Xbox 360 2" is 2 (the "360" is part of the name).
pub fn xbox_pad_of(name: &str) -> u32 {
    let pad = first_number(&name.replace("360", " ")).unwrap_or(1);
    if (1..=MAX_PADS).contains(&pad) {
        pad
    } else {
        1
    }
}

/// The name of pad N's Xbox output module: "Xbox 360 Controller" for pad 1, "Xbox 360 N"
/// otherwise; [`xbox_pad_of`] reads it back (`output.xbox_pad_name`).
pub fn xbox_pad_name(pad: u32) -> String {
    if pad == 1 {
        "Xbox 360 Controller".to_owned()
    } else {
        format!("Xbox 360 {pad}")
    }
}

/// Keyboard, OSC and the Logical Device by folder name (`device_class.is_internal_input`).
pub fn is_internal_input_name(name: &str) -> bool {
    let plain = name.split_whitespace().collect::<Vec<_>>().join(" ");
    matches!(
        plain.to_lowercase().as_str(),
        "keyboard" | "osc" | "logical device"
    )
}

/// Input module or output module (`registry.module_direction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Source,
    Dest,
}

/// `registry.module_direction`.
pub fn module_direction(doc: &Map<String, Value>, slug: &str, name: &str) -> Direction {
    let raw = doc
        .get("direction")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_lowercase();
    if OUTPUT_WORDS.contains(&raw.as_str()) {
        return Direction::Dest;
    }
    let named = doc
        .get("device")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .or(Some(name).filter(|s| !s.is_empty()))
        .unwrap_or(slug);
    if is_output_name(named) || is_output_name(slug) {
        Direction::Dest
    } else {
        Direction::Source
    }
}

/// Xbox pads run 1..=this.
pub(super) const MAX_PADS: u32 = 4;
