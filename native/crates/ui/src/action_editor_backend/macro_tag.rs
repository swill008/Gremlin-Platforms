// SPDX-License-Identifier: GPL-3.0-only

//! Macro's own calls of the action editors' backend (ED-MACRO; Python
//! `action_plugins/macro/model.py`'s `register_tag("macro", ...)`): the macro's settings, its
//! steps and the recorder's plumbing, over the macro action's XML in the open profile.
//! The editor reaches them as typed methods of [`MacroTag`] ([`RustEditorBackend::macro_tag`];
//! each method's doc names the call Python's backend had).
//!
//! What Python kept in objects is the XML here. A step is a `<macro-action>` child of the
//! action; [`step_fields`] reads it as the Python step object's attributes (`_fields`), and
//! a write turns the changed attributes back into the element. A step the editor made but
//! the user has not filled in yet (a key with no key, a joystick on no device, an OSC step
//! with no input, a Logical Device step with no control) is kept as an element with the
//! attribute `unfinished="true"` and the properties it has (Python kept it as an object and
//! left it out of the saved file, `_never_filled_in`).
//!
//! The editor's key for a step (Python `rec.extra["steps"]`), its new steps not yet in the
//! list (`pending`) and the recorder's queued events are per editor, in [`EditorState`];
//! the state is made when the editor opens ([`TagCalls::opened`]) and goes when it is
//! closed, unless it was deleted while recording ([`TagCalls::closed`]).
//!
//! Everything outside the profile is the [`MacroWorld`]: the Logical Device and OSC lists,
//! the key tables, the clocks, the record settings, the input listeners and the highlight
//! hold. Recording reads input only through the world's listeners: [`MacroTag::queue_event`]
//! and [`MacroTag::queue_osc`] are what a listener calls from any thread; the event is
//! posted to the Qt thread (`QTimer.singleShot(0)`) and handed to the editor there.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde_json::{json, Map, Value};

use gremlin_core::action_write::{first_property, py_uuid};
use gremlin_core::json_value::truthy;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::profile_xml::{py_bool, Element, Node};
use gremlin_core::py_repr::float_repr;

use super::fields::set_property;
use super::{key_error, CallCx, Record, RustEditorBackend, TagCalls};
use crate::action_editor_host::Handle;
use crate::editor_error::EditorError;

mod golden_replay;
mod helpers;
mod macro_data;
mod recorder;
mod state;
mod step_read;
mod step_write;
mod steps;
mod tables;
#[cfg(test)]
mod tests;
mod types;
mod world_calls;

use types::{EditorState, Entry, RecordDefaults};
pub use types::{
    MacroInit, MacroSettings, MacroTag, MacroWorld, NewStep, RecordSettings, StepFields,
};

use helpers::*;
use macro_data::*;
use step_read::*;
use step_write::*;
use tables::*;
use world_calls::literal_list;

#[cfg(test)]
pub(crate) use golden_replay::golden;

/// Registers Macro's calls with the backend: its typed calls, and its hooks for the
/// editor's opening and closing. The calls, for the program's recorder (`queue_event`,
/// `queue_osc`).
pub fn register(backend: &RustEditorBackend, world: Arc<dyn MacroWorld>) -> Arc<MacroTag> {
    let tag = Arc::new(MacroTag::new(world));
    backend.set_family(Arc::clone(&tag));
    backend.register_tag("macro", tag.clone());
    tag
}

impl RustEditorBackend {
    /// Macro's calls ([`register`]).
    pub fn macro_tag(&self) -> Result<Arc<MacroTag>, EditorError> {
        self.family()
    }
}

impl TagCalls for MacroTag {
    fn opened(&self, cx: &CallCx<'_>) {
        self.state_made(cx.record.handle);
    }

    fn closed(&self, record: &Record) -> bool {
        let mut states = lock(&self.states);
        if states.get(&record.handle).is_some_and(|s| s.orphan) {
            return true;
        }
        states.remove(&record.handle);
        false
    }
}
