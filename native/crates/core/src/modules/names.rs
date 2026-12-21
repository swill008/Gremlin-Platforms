// SPDX-License-Identifier: GPL-3.0-only

//! Reading input and output names: slugs, vJoy and Xbox pad numbers, direction.

use std::fs;
use std::path::Path;

use serde_json::{Map, Value};

use super::files::folder_name_for;
use super::MODULE_FILE;

// ---- Module files --------------------------------------------------------------------------

/// The words that mark a file as an output module (`registry._OUTPUT_WORDS`).
pub(super) const OUTPUT_WORDS: [&str; 3] = ["dest", "target", "output"];

/// A plain slug of a name: lower case, runs of other characters as one "_".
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

/// The key of the Xbox output switch in pad 1's Xbox output module (the same key as OSC
/// output's, 03 S147).
pub const XBOX_OUTPUT_KEY: &str = "output_enabled";

/// Xbox Setup's Xbox output switch (03 S147): pad 1's module file read as it is, quietly
/// (the module read logs a damaged file). On when the file or the key is missing, or the
/// file can't be read; off only for `false`.
pub fn xbox_output_enabled(modules_dir: &Path) -> bool {
    let file = modules_dir
        .join(folder_name_for(&xbox_pad_name(1)))
        .join(MODULE_FILE);
    fs::read_to_string(file)
        .ok()
        .and_then(|text| crate::pyjson::parse(text.trim_start_matches('\u{feff}')).ok())
        .and_then(|doc| doc.get(XBOX_OUTPUT_KEY).and_then(Value::as_bool))
        .unwrap_or(true)
}

/// Keyboard, OSC and the Logical Device by folder name
/// ([`crate::device_class::DeviceKind::input_by_name`]).
pub fn is_internal_input_name(name: &str) -> bool {
    crate::device_class::DeviceKind::input_by_name(name).is_some()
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
