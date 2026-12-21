// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page's rules (D-09-OSC-PAGE, 05 S131, 09 S122, S134, S141, S145-S164; moved from
//! `gremlin/ui/osc_layout.py`): one parent per OSC input, groups, order and your names kept in
//! OSC's rows, the settings line under each title, the live value and last seen, address
//! patterns, and Feedback rows with the pane's editor. The shared rows, Undo and pane are
//! [`ControlLayout`](super::control_layout::ControlLayout); this page is a
//! [`Page`](super::control_layout::Page) over an [`OscBackend`].
//!
//! No Qt. OSC's rows, its module file (feedback rows, targets), the live state and the
//! settings edits come through [`OscBackend`] (their owners stay Python:
//! `gremlin.osc_rows`, `gremlin.osc_device_file`, `gremlin.osc`, `gremlin.ui.osc_device_model`).
//! The feedback editor's choices (`OscFeedbackModel`) are not built here: the model asks the
//! Rust feedback rules (`osc_feedback_window.rs`) for them.

use gremlin_core::event::InputType;
use gremlin_core::py_repr::value_str;
use gremlin_core::pytext;
use gremlin_core::search_tags;
use serde_json::{json, Map, Value};

use super::control_layout::{
    default_filtering, group_key, input_type_value, parent_key, Event, Filter, Item, Link, Page,
    ProfileAccess, Raise, Res, Row, RowChange,
};
use super::hardware_layout::{normalize, smap_get, smap_set};
use super::keyboard_layout::{natural_cmp, squash, KeyLayout};
use crate::osc_feedback_window::{self as fw, Arg};
use crate::py_value::{float_value, Raise as PyRaise};

include!("osc_layout/backend.rs");

include!("osc_layout/text.rs");

include!("osc_layout/store.rs");

include!("osc_layout/page.rs");

include!("osc_layout/page_trait.rs");

include!("osc_layout/layout_events.rs");

include!("osc_layout/layout_slots.rs");

include!("osc_layout/layout_feedback.rs");

include!("osc_layout/layout_editor.rs");


#[cfg(test)]
mod tests;
