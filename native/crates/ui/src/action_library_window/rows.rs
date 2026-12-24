// SPDX-License-Identifier: GPL-3.0-only

//! The Action Library's rows (16 S154, S156, S157), for the window and the docked panel.

use gremlin_core::event::InputType;
use serde_json::Value;

use crate::action_editor_backend;
use crate::action_editors::offered::{offered_kinds, OfferedKinds};

/// The kinds offered for `input` (None: every kind), in the person's order (16 S135): the one
/// owner of "the offered kinds", used by the editor's Insert, the panel and the window.
pub fn offered(input: Option<InputType>) -> OfferedKinds {
    match action_editor_backend::installed() {
        Some(backend) => backend.offered(input),
        None => offered_kinds(input, false, &Value::Null),
    }
}
