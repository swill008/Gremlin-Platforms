// SPDX-License-Identifier: GPL-3.0-only

//! The action types' write hooks (RUST-GMAP-DIFFS): each action writes itself as Python's
//! `to_xml()` does, for the `.gmap` wires (`gremlin_core::device_zip::normal_action`).
//! One file per type, one owner each; the shared readers and writers are
//! `gremlin_core::action_write`. Golden cases: `testdata/gmap_in/<tag>.xml`, the text
//! Python wrote: `testdata/gmap_out/<tag>.json` (`test/golden_files/make_gmap_actions_expected.py`),
//! compared by `tests/gmap_write.rs`.

use gremlin_core::profile_model::ActionRules;

mod axis_delta;
mod axis_sensitivity;
mod chain;
mod change_mode;
mod condition;
mod description;
mod double_tap;
mod dual_axis_deadzone;
mod hat_buttons;
mod load_profile;
mod macro_action;
mod map_to_keyboard;
mod map_to_logical_device;
mod map_to_mouse;
mod map_to_vjoy;
mod map_to_xbox;
mod merge_axis;
mod pause_resume;
mod play_sound;
pub mod py_sort;
mod reference;
mod response_curve;
mod root;
mod run_command;
mod send_osc;
mod smart_toggle;
mod split_axis;
mod tempo;
mod text_to_speech;

/// Registers the hook of every type whose port is done.
pub fn register(rules: &mut ActionRules) {
    if axis_delta::DONE {
        rules.register_writer("axis-delta", axis_delta::write);
    }
    if axis_sensitivity::DONE {
        rules.register_writer("axis-sensitivity", axis_sensitivity::write);
    }
    if chain::DONE {
        rules.register_writer("chain", chain::write);
    }
    if change_mode::DONE {
        rules.register_writer("change-mode", change_mode::write);
    }
    if condition::DONE {
        rules.register_writer("condition", condition::write);
    }
    if description::DONE {
        rules.register_writer("description", description::write);
    }
    if double_tap::DONE {
        rules.register_writer("double-tap", double_tap::write);
    }
    if dual_axis_deadzone::DONE {
        rules.register_writer("dual-axis-deadzone", dual_axis_deadzone::write);
    }
    if hat_buttons::DONE {
        rules.register_writer("hat-buttons", hat_buttons::write);
    }
    if load_profile::DONE {
        rules.register_writer("load-profile", load_profile::write);
    }
    if macro_action::DONE {
        rules.register_writer("macro", macro_action::write);
    }
    if map_to_keyboard::DONE {
        rules.register_writer("map-to-keyboard", map_to_keyboard::write);
    }
    if map_to_logical_device::DONE {
        rules.register_writer("map-to-logical-device", map_to_logical_device::write);
    }
    if map_to_mouse::DONE {
        rules.register_writer("map-to-mouse", map_to_mouse::write);
    }
    if map_to_vjoy::DONE {
        rules.register_writer("map-to-vjoy", map_to_vjoy::write);
    }
    if map_to_xbox::DONE {
        rules.register_writer("map-to-xbox", map_to_xbox::write);
    }
    if merge_axis::DONE {
        rules.register_writer("merge-axis", merge_axis::write);
    }
    if pause_resume::DONE {
        rules.register_writer("pause-resume", pause_resume::write);
    }
    if play_sound::DONE {
        rules.register_writer("play-sound", play_sound::write);
    }
    if reference::DONE {
        rules.register_writer("reference", reference::write);
    }
    if response_curve::DONE {
        rules.register_writer("response-curve", response_curve::write);
    }
    if root::DONE {
        rules.register_writer("root", root::write);
    }
    if run_command::DONE {
        rules.register_writer("run-command", run_command::write);
    }
    if send_osc::DONE {
        rules.register_writer("send-osc", send_osc::write);
    }
    if smart_toggle::DONE {
        rules.register_writer("smart-toggle", smart_toggle::write);
    }
    if split_axis::DONE {
        rules.register_writer("split-axis", split_axis::write);
    }
    if tempo::DONE {
        rules.register_writer("tempo", tempo::write);
    }
    if text_to_speech::DONE {
        rules.register_writer("text-to-speech", text_to_speech::write);
    }
}

/// Every action tag, for the guard test.
pub const TAGS: [&str; 28] = [
    "axis-delta",
    "axis-sensitivity",
    "chain",
    "change-mode",
    "condition",
    "description",
    "double-tap",
    "dual-axis-deadzone",
    "hat-buttons",
    "load-profile",
    "macro",
    "map-to-keyboard",
    "map-to-logical-device",
    "map-to-mouse",
    "map-to-vjoy",
    "map-to-xbox",
    "merge-axis",
    "pause-resume",
    "play-sound",
    "reference",
    "response-curve",
    "root",
    "run-command",
    "send-osc",
    "smart-toggle",
    "split-axis",
    "tempo",
    "text-to-speech",
];
