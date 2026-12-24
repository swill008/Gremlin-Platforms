// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page's rules (D-09-OSC-PAGE, 05 S131, 09 S122, S134, S141, S145-S164): one parent per
//! OSC input, groups, order and your names kept in
//! OSC's rows, the settings line under each title, the live value and last seen, address
//! patterns, and Feedback rows with their form's editor (09 S198). The shared rows and the
//! page's side of the profile's one Undo list (09 S131) are
//! [`ControlLayout`](super::control_layout::ControlLayout); this page is a
//! [`Page`](super::control_layout::Page) over an [`OscBackend`].
//!
//! No Qt. OSC's rows, its module file (feedback rows, targets), the live state and the
//! settings edits come through [`OscBackend`]; `backends/osc_layout.rs` implements it over the
//! core owners (`osc_rows`, `osc_files`, `osc_device`). The feedback editor's choices are not
//! built here: the model asks the feedback rules in `osc_feedback_window.rs` for them.

mod backend;
mod layout_editor;
mod layout_events;
mod layout_feedback;
mod layout_slots;
mod page;
mod page_trait;
mod store;
mod text;

pub use backend::{
    extra_defaults, OscBackend, OscEvent, OscInput, OscNotice, ACTION_MISSING, FEEDBACK_GROUP,
    FEEDBACK_GROUP_TITLE, FEEDBACK_PREFIX, FEEDBACK_WHO, KEY_PREFIX, LIVE_ROLES, SHOW_UNDER_NONE,
    TYPE_ORDER,
};
pub use page::{Editor, OscPage};
pub use store::OscStore;
pub use text::{
    action_missing, feedback_id, feedback_key, feedback_title, feedback_what, filtering,
    follows_press, is_axis_input, last_seen_text, live_fields, live_line, pattern_line, placement,
    set_field, settings_line,
};

#[cfg(test)]
mod tests;
