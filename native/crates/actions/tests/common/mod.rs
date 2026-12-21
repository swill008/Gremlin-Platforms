// SPDX-License-Identifier: GPL-3.0-only

//! Shared by `tests/registry.rs` and the tests in `src/validity.rs` (the latter includes this
//! file with `#[path]`).

/// The action types the old Python program had, as (tag, name) (frozen 2026-12-21); every one
/// must have a Rust twin.
pub const ACTION_TAGS: &[(&str, &str)] = &[
    ("axis-delta", "Axis Delta"),
    ("axis-sensitivity", "Axis Sensitivity"),
    ("chain", "Chain"),
    ("change-mode", "Change Mode"),
    ("condition", "Condition"),
    ("description", "Description"),
    ("double-tap", "Double Tap"),
    ("dual-axis-deadzone", "Dual Axis Deadzone"),
    ("hat-buttons", "Hat as Buttons"),
    ("load-profile", "Load Profile"),
    ("macro", "Macro"),
    ("map-to-keyboard", "Map to Keyboard"),
    ("map-to-logical-device", "Map to Logical Device"),
    ("map-to-mouse", "Map to Mouse"),
    ("map-to-vjoy", "Map to vJoy"),
    ("map-to-xbox", "Map to Xbox"),
    ("merge-axis", "Merge Axis"),
    ("pause-resume", "Pause and Resume"),
    ("play-sound", "Play Sound"),
    ("reference", "Reference"),
    ("response-curve", "Response Curve"),
    ("root", "Root"),
    ("run-command", "Run Command"),
    ("send-osc", "Send OSC"),
    ("smart-toggle", "Smart Toggle"),
    ("split-axis", "Split Axis"),
    ("tempo", "Tempo"),
    ("text-to-speech", "Text to Speech"),
];
