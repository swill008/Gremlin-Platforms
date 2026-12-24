// SPDX-License-Identifier: GPL-3.0-only

//! The calls every editor shares, typed: the base rules' state
//! ([`RustEditorBackend::base_state`]), the base properties QML reads ([`BaseProp`],
//! [`RustEditorBackend::base_get`]), the label and activation writes, the shared-with facts, the
//! table-driven editors' fields, and the program's notices an editor's flow sends.
//!
//! Each call takes the editor's handle. A detached editor (the Sensitivity window's private
//! Response Curve, [`super::detached`]) answers from its private data; an editor whose
//! box draft is gone answers nothing (None), without an error; an unknown handle is an error.
//! The reads and writes go through the box's draft (16 S127): nothing reaches the box until OK.

use std::sync::Arc;

use serde_json::{json, Map, Value};

use gremlin_core::event::UUID_LOGICAL_DEVICE;
use gremlin_core::notices::{Notice, Topic};

use super::{
    display_name, fields, form_file, icon, input_type_value, is_unknown, key_error, CallCx, Record,
    RustEditorBackend, ACTIVATIONS,
};
use crate::action_editor_host::Handle;
use crate::editor_error::EditorError;

/// What the base editor rules read of an editor.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseState {
    /// The activation's `ActionActivationMode` name ("Both", "Press", ...).
    pub activation: &'static str,
    pub label: String,
    /// Reading the binding's root action fails (a detached editor): the error's text.
    pub root_error: Option<String>,
    /// The editor is detached (the Sensitivity window's Response Curve).
    pub detached: bool,
}

/// A base property QML reads (`ActionModel`'s properties).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BaseProp {
    InputType,
    Name,
    QmlPath,
    Icon,
    /// Only an action of an unknown type has one (`UnknownActionModel.note`).
    Note,
    UserFeedback,
    IsValid,
    Id,
    ActionBehavior,
}

impl BaseProp {
    /// The property's QML name (the `<what>` of a logged failure).
    pub fn qml_name(self) -> &'static str {
        match self {
            BaseProp::InputType => "inputType",
            BaseProp::Name => "name",
            BaseProp::QmlPath => "qmlPath",
            BaseProp::Icon => "icon",
            BaseProp::Note => "note",
            BaseProp::UserFeedback => "userFeedback",
            BaseProp::IsValid => "isValid",
            BaseProp::Id => "id",
            BaseProp::ActionBehavior => "actionBehavior",
        }
    }
}

/// What a table-driven editor reads: the wanted fields by name and the profile's first mode.
#[derive(Clone, Debug, PartialEq)]
pub struct SimpleState {
    pub fields: Map<String, Value>,
    pub first_mode: String,
}

/// Another input that shares the editor's action: device, control and mode as shown.
pub type SharedUser = (String, String, String);

impl RustEditorBackend {
    /// The record of `handle` for a base call: an error for an unknown handle, None when its
    /// draft or box is gone.
    fn base_record(&self, handle: Handle) -> Result<Option<Record>, EditorError> {
        let Some(record) = self.record(handle) else {
            return Err(key_error(&handle.to_string()));
        };
        if self.outlived_draft(&record) {
            return Ok(None);
        }
        Ok(Some(record))
    }

    /// The call context of a record this backend holds.
    fn cx_of(&self, record: Record) -> CallCx<'_> {
        CallCx {
            backend: self,
            record,
        }
    }

    /// The base rules' state of the editor.
    pub fn base_state(&self, handle: Handle) -> Result<Option<BaseState>, EditorError> {
        if let Some(state) = self.detached_base_state(handle) {
            return Ok(Some(state));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let (activation, label) = self
            .cx_of(r)
            .with_settings(|_, a| Ok((fields::activation_name(a), fields::label(a))))?;
        Ok(Some(BaseState {
            activation,
            label,
            root_error: None,
            detached: false,
        }))
    }

    /// A base property as QML reads it.
    pub fn base_get(&self, handle: Handle, prop: BaseProp) -> Result<Option<Value>, EditorError> {
        if let Some(answer) = self.detached_base_get(handle, prop) {
            return answer.map(Some);
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        Ok(Some(match prop {
            BaseProp::InputType => json!(input_type_value(self.input_type_for(&r))),
            BaseProp::Name => json!(display_name(&r.tag)),
            BaseProp::QmlPath => {
                let path = match form_file(&*self.world, &r.tag) {
                    Some(path) => path,
                    // An action of a type this program doesn't have: its editor is
                    // `qml/UnknownAction.qml` (16 S5).
                    None if is_unknown(&r.tag) => self.world.qml_file("UnknownAction.qml"),
                    None => return Err(key_error(&r.tag)),
                };
                json!(format!("file:///{path}"))
            }
            BaseProp::Icon => json!(icon(&r.tag)),
            BaseProp::Note if is_unknown(&r.tag) => {
                json!(gremlin_actions::action_feedback::unknown_note(&r.tag))
            }
            BaseProp::Note => return Err(key_error("note")),
            BaseProp::UserFeedback => {
                let world = Arc::clone(&self.world);
                let found = self
                    .cx_of(r)
                    .with_settings(|m, a| Ok(world.action_feedback(m, a)))?;
                Value::Array(found)
            }
            BaseProp::IsValid => {
                let valid = self
                    .cx_of(r)
                    .with_settings(|m, a| Ok(m.rules().is_none_or(|rules| rules.is_valid(a))))?;
                json!(valid)
            }
            BaseProp::Id => json!(r.action),
            BaseProp::ActionBehavior => json!(self.behavior_of(&r)?),
        }))
    }

    /// `actionLabel = value`: the draft's label.
    pub fn set_label(&self, handle: Handle, value: &str) -> Result<Option<()>, EditorError> {
        if self.detached_set_label(handle, value) {
            return Ok(Some(()));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        self.cx_of(r).write_settings(|_, a| {
            fields::set_label(a, value);
            Ok(Some(()))
        })
    }

    /// The activation by its `ActionActivationMode` name ("Both", "Press", ...).
    pub fn set_activation(&self, handle: Handle, name: &str) -> Result<Option<()>, EditorError> {
        if let Some(answer) = self.detached_set_activation(handle, name) {
            return answer.map(Some);
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let stored = ACTIVATIONS
            .iter()
            .find(|(_, n)| *n == name)
            .map(|(s, _)| *s)
            .ok_or_else(|| key_error(name))?;
        self.cx_of(r).write_settings(|_, a| {
            fields::set_activation(a, stored);
            Ok(Some(()))
        })
    }

    /// The other inputs that use the editor's box: the inputs whose starts reach it.
    pub fn shared_with(&self, handle: Handle) -> Result<Option<Vec<SharedUser>>, EditorError> {
        if self.is_detached(handle) {
            return Err(super::detached::no_attribute("input_item_binding"));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let users = self.with_profile(|m| Ok(m.shared_with(&r.action, Some(&r.item))))?;
        Ok(Some(
            users
                .into_iter()
                .map(|k| {
                    let device = if k.device_id == UUID_LOGICAL_DEVICE {
                        "Logical Device".to_owned()
                    } else {
                        self.world.device_name(&k.device_id)
                    };
                    let control = self
                        .world
                        .input_label(k.input_type, k.input_id, &k.device_id);
                    (device, control, k.mode)
                })
                .collect(),
        ))
    }

    /// How many connections of the box leave from points that settings `after` no longer have
    /// (16 S23; 05 S49, S192), for the form that asks before it lets a change go.
    pub fn connections_lost_by(
        &self,
        handle: Handle,
        after: &gremlin_core::profile_xml::Element,
    ) -> Result<Option<u32>, EditorError> {
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        self.cx_of(r).connections_lost_by(after).map(Some)
    }

    /// Each point of the editor's box with the number of connections leaving it (16 S23), in the
    /// kind's point order (`points_of`): what a form that counts its points asks.
    pub fn points_of(&self, handle: Handle) -> Result<Option<Vec<(String, u32)>>, EditorError> {
        if self.is_detached(handle) {
            return Err(key_error("points_of"));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        self.with_profile(|m| Ok(Some(m.points_of(&r.action))))
    }

    /// A table-driven editor's fields `wanted` as the draft holds them.
    pub fn simple_state(
        &self,
        handle: Handle,
        wanted: &[String],
    ) -> Result<Option<SimpleState>, EditorError> {
        if self.is_detached(handle) {
            return Err(key_error("simple_state"));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let hidden = self.hidden_of(&r.action);
        let tag = r.tag.clone();
        self.cx_of(r).with_settings(|m, a| {
            let fields = fields::read(m, &tag, a, &hidden, wanted)?;
            Ok(Some(SimpleState {
                fields,
                first_mode: m.first_mode(),
            }))
        })
    }

    /// A table-driven editor's changed fields into the draft's settings. Merge Axis writes its
    /// operation by the stored name ([`super::merge_axis::simple_write`]).
    pub fn simple_write(
        &self,
        handle: Handle,
        values: &Map<String, Value>,
    ) -> Result<Option<()>, EditorError> {
        if self.is_detached(handle) {
            return Err(key_error("simple_write"));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        if r.tag == "merge-axis" {
            let cx = self.cx_of(r);
            return super::merge_axis::simple_write(&cx, values).map(Some);
        }
        let hidden = self.hidden_of(&r.action);
        let tag = r.tag.clone();
        let action = r.action.clone();
        // A write that stops at a bad field keeps the fields before it (as it always did), so
        // the closure answers Ok with the error beside the settings it wrote.
        let (kept, error) = self.cx_of(r).write_settings(|m, settings| {
            let first_mode = m.first_mode();
            let has = |_: &str| true;
            let cx = fields::WriteCx {
                first_mode: &first_mode,
                has_action: &has,
            };
            let (new, kept, _released, error) =
                fields::write(m.rules(), &tag, settings, &hidden, values, &cx);
            *settings = new;
            Ok((kept, error))
        })?;
        self.set_hidden(&action, kept);
        match error {
            Some(e) => Err(e),
            None => Ok(Some(())),
        }
    }

    // ---- the program's notices an editor's flow sends ----------------------------------

    /// Whether the editor's notices go out: not from a record whose draft or box is gone. A
    /// closed or detached editor's still do, as a notice reads no record.
    fn notices_reach(&self, handle: Handle) -> bool {
        self.record(handle)
            .is_none_or(|record| !self.outlived_draft(&record))
    }

    /// The program's `actionsChanged`.
    pub fn actions_changed(&self, handle: Handle) {
        if self.notices_reach(handle) {
            self.port.send(Notice::Plain(Topic::ActionsChanged));
        }
    }

    /// One edit of the open profile counted.
    pub fn note_edit(&self, handle: Handle) -> Result<(), EditorError> {
        if !self.notices_reach(handle) {
            return Ok(());
        }
        self.with_profile(|m| {
            m.note_edit();
            Ok(())
        })
    }

    /// `trace.window(control, text)`.
    pub fn trace(&self, handle: Handle, control: &str, text: &str) {
        if self.notices_reach(handle) {
            self.world.trace(control, text);
        }
    }

    /// `trace.window_on()`.
    pub fn trace_on(&self, handle: Handle) -> bool {
        self.notices_reach(handle) && self.world.trace_on()
    }

    /// The program's notice of this name (`signal.<name>.emit()`).
    pub fn program_notice(&self, handle: Handle, name: &str) -> Result<(), EditorError> {
        if !self.notices_reach(handle) {
            return Ok(());
        }
        let topic = Topic::from_name(name)
            .ok_or_else(|| EditorError::NoSuchPart(format!("'Signal' has no '{name}'")))?;
        self.port.send(Notice::Plain(topic));
        Ok(())
    }

    /// The notice `name(arg)` once the current slot has returned.
    pub fn later(&self, handle: Handle, name: &str, arg: i64) {
        if self.notices_reach(handle) {
            self.world.later(name, arg);
        }
    }
}
