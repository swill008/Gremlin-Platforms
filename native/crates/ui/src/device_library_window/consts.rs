// SPDX-License-Identifier: GPL-3.0-only

//! The window's fixed texts, filter names and limits.

/// The parts' labels (`PART_LABELS`), in `PARTS` order.
pub const PART_LABELS: [(&str, &str); 5] = [
    ("setup", "Setup"),
    ("device_map", "Device Map"),
    ("appearance", "Appearance"),
    ("calibration", "Calibration"),
    ("bindings", "Bindings"),
];
/// The state filters: `FILTERS`.
pub const FILTERS: [&str; 3] = ["connected", "not_connected", "deleted"];
/// A built-in input with no module file and no saved setup (10 S6, item 61).
pub const NOTHING_SAVED: &str =
    "Nothing saved yet. Set it up on its page, then Save Configuration \
to Library\u{2026}, or bring one in with File \u{203a} Import Device\u{2026}";
/// The text of a change that is refused while another runs (`_BUSY_TEXT`).
pub const BUSY_TEXT: &str =
    "Another change is still running. Wait for it to finish, then try again.";
/// A saved setup's file: a ".gmap" device file, nothing else.
pub const SETUP_SUFFIX: &str = ".gmap";
/// The list's share of the divider (S3): its default and its limits.
pub const SPLIT_DEFAULT: f64 = 0.54;
pub const SPLIT_MIN: f64 = 0.15;
pub const SPLIT_MAX: f64 = 0.85;
/// A replan waits this long for the ticks to settle (section 6).
pub const PLAN_SETTLE_MS: u64 = 150;
/// How long a Remove from Library's History group waits for its end.
pub const GROUP_LIMIT_MS: u64 = 60_000;
/// Changes that are not steps for Undo (S53): Undo and Redo themselves.
pub const NOT_STEPS: [&str; 2] = ["undo", "redo"];
