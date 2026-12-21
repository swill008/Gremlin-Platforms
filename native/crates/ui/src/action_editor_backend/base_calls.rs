// SPDX-License-Identifier: GPL-3.0-only

//! The calls every editor shares (Python `_BASE_CALLS`), typed: the base rules' state
//! ([`RustEditorBackend::base_state`]), the base properties QML reads ([`BaseProp`],
//! [`RustEditorBackend::base_get`]), the label and activation writes, the shared-with and
//! compatible-action facts, a new child action (`library_create`), a drop's `can_move`, the
//! child editors' objects, and the program's notices an editor's flow sends.
//!
//! Each call takes the editor's handle. A detached editor (the Sensitivity window's private
//! Response Curve, [`super::detached`]) answers from its private data; an editor whose
//! binding is gone answers nothing (None), without an error; an unknown handle is an error.

use std::sync::Arc;

use serde_json::{json, Map, Value};

use gremlin_core::action_tree::{self, Insertion};
use gremlin_core::event::{InputType, UUID_LOGICAL_DEVICE};
use gremlin_core::notices::{Notice, Topic};

use super::{
    display_name, fields, gremlin_err, icon, input_type_value, is_unknown, key_error, qml_file,
    slot_err, tag_of_name, Record, RustEditorBackend, ACTIVATIONS, START_NEW,
};
use crate::action_editor_host::Handle;
use crate::action_editors::base::Created;
use crate::editor_error::EditorError;

/// What the base editor rules read of an editor (Python `_base_state`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BaseState {
    /// The activation's `ActionActivationMode` name ("Both", "Press", ...).
    pub activation: &'static str,
    pub label: String,
    /// The action is its binding's root.
    pub is_root: bool,
    /// The input's enumeration index.
    pub enumeration_index: i64,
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
    SequenceIndex,
    RootActionId,
    LastInContainer,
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
            BaseProp::SequenceIndex => "sequenceIndex",
            BaseProp::RootActionId => "rootActionId",
            BaseProp::LastInContainer => "lastInContainer",
            BaseProp::ActionBehavior => "actionBehavior",
        }
    }
}

/// A new child action (`library_create`): the input's behavior and the action made (None:
/// no action of that name could be made).
#[derive(Clone, Debug)]
pub struct LibraryCreated {
    pub behavior: &'static str,
    pub created: Option<Created>,
}

/// What a table-driven editor reads (Python `_simple_state`): the wanted fields by name, the
/// profile's first mode and the input's enumeration index.
#[derive(Clone, Debug, PartialEq)]
pub struct SimpleState {
    pub fields: Map<String, Value>,
    pub first_mode: String,
    pub enumeration_index: i64,
}

/// Another input that shares the editor's action: device, control and mode as shown.
pub type SharedUser = (String, String, String);

impl RustEditorBackend {
    /// The record of `handle` for a base call: an error for an unknown handle, None when its
    /// binding is gone.
    fn base_record(&self, handle: Handle) -> Result<Option<Record>, EditorError> {
        let Some(record) = self.record(handle) else {
            return Err(key_error(&handle.to_string()));
        };
        if self.outlived_binding(&record) {
            return Ok(None);
        }
        Ok(Some(record))
    }

    /// The base rules' state of the editor.
    pub fn base_state(&self, handle: Handle) -> Result<Option<BaseState>, EditorError> {
        if let Some(state) = self.detached_base_state(handle) {
            return Ok(Some(state));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let (activation, label) = self.with_profile(|m| {
            let a = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
            Ok((fields::activation_name(a), fields::label(a)))
        })?;
        Ok(Some(BaseState {
            activation,
            label,
            is_root: r.action == r.at.root,
            enumeration_index: r.enumeration_index,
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
            BaseProp::InputType => {
                let behavior = self.with_profile(|m| {
                    Ok(r.at
                        .binding(m)
                        .and_then(|b| InputType::from_name(&b.behavior).ok()))
                })?;
                behavior.map_or(Value::Null, |t| json!(input_type_value(t)))
            }
            BaseProp::Name => json!(display_name(&r.tag)),
            BaseProp::QmlPath => {
                if r.tag == "root" {
                    json!("")
                } else {
                    let path = match qml_file(&r.tag) {
                        Some(file) => self.world.plugin_file(file),
                        // An action of a type this program doesn't have: its editor is
                        // `qml/UnknownAction.qml` (`UnknownActionModel._qml_path_impl`).
                        None if is_unknown(&r.tag) => self.world.qml_file("UnknownAction.qml"),
                        None => return Err(key_error(&r.tag)),
                    };
                    json!(format!("file:///{path}"))
                }
            }
            BaseProp::Icon => json!(icon(&r.tag)),
            BaseProp::Note if is_unknown(&r.tag) => {
                json!(gremlin_actions::action_feedback::unknown_note(&r.tag))
            }
            BaseProp::Note => return Err(key_error("note")),
            BaseProp::UserFeedback => {
                let world = Arc::clone(&self.world);
                let found = self.with_profile(|m| {
                    let a = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
                    Ok(world.action_feedback(m, a))
                })?;
                Value::Array(found)
            }
            BaseProp::IsValid => {
                let valid = self.with_profile(|m| {
                    let a = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
                    Ok(m.rules().is_none_or(|rules| rules.is_valid(a)))
                })?;
                json!(valid)
            }
            BaseProp::Id => json!(r.action),
            BaseProp::SequenceIndex => json!(r.node),
            BaseProp::RootActionId => json!(r.at.root),
            BaseProp::LastInContainer => json!(self
                .tree(&r.at)
                .is_last_in_container(r.node)
                .map_err(slot_err)?),
            BaseProp::ActionBehavior => json!(self.behavior_of(&r)?),
        }))
    }

    /// `actionLabel = value`: the data's label.
    pub fn set_label(&self, handle: Handle, value: &str) -> Result<Option<()>, EditorError> {
        if self.detached_set_label(handle, value) {
            return Ok(Some(()));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        self.with_profile(|m| {
            m.edit_action(&r.action, |a| fields::set_label(a, value));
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
        self.with_profile(|m| {
            m.edit_action(&r.action, |a| fields::set_activation(a, stored));
            Ok(Some(()))
        })
    }

    /// The other inputs that use the editor's action.
    pub fn shared_with(&self, handle: Handle) -> Result<Option<Vec<SharedUser>>, EditorError> {
        if self.is_detached(handle) {
            return Err(super::detached::no_attribute("input_item_binding"));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let users = self.with_profile(|m| Ok(m.shared_with(&r.action, Some(&r.at.item))))?;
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

    /// What `compatibleActions` reads: the "action-priorities" setting and the actions of the
    /// editor's input type as (name, tag).
    #[allow(clippy::type_complexity)]
    pub fn compatible_inputs(
        &self,
        handle: Handle,
    ) -> Result<Option<(Value, Vec<(String, String)>)>, EditorError> {
        let kind = if self.is_detached(handle) {
            InputType::JoystickAxis
        } else {
            let Some(r) = self.base_record(handle)? else {
                return Ok(None);
            };
            let behavior = self.behavior_of(&r)?;
            InputType::from_name(&behavior).map_err(|e| gremlin_err(&e))?
        };
        Ok(Some((
            self.world.action_priorities(),
            self.world.actions_for(kind),
        )))
    }

    /// A new action of the shown name `name` for the editor's children (Python
    /// `library.create`); the editor keeps it for the `data.insert_action` that follows.
    pub fn library_create(
        &self,
        handle: Handle,
        name: &str,
    ) -> Result<Option<LibraryCreated>, EditorError> {
        if self.is_detached(handle) {
            return Err(key_error("library_create"));
        }
        let Some(mut r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let behavior = self.behavior_of(&r)?;
        let kind = InputType::from_name(&behavior).map_err(|e| gremlin_err(&e))?;
        let tag = tag_of_name(name).ok_or_else(|| key_error(name))?;
        let env = self.world.create_env_for(tag, kind);
        let made =
            self.with_profile(|m| Ok(m.create_action(tag, kind, Some(&r.at.item), true, &env)))?;
        r.pending = made.clone();
        self.update_record(&r);
        Ok(Some(LibraryCreated {
            behavior: kind.name(),
            created: made.map(|id| Created {
                id,
                start_new: START_NEW.contains(&tag),
            }),
        }))
    }

    /// Whether the action at `source` may move to `target` (`container`: the target's
    /// container, None to append).
    pub fn can_move(
        &self,
        handle: Handle,
        source: i64,
        target: i64,
        container: Option<&str>,
    ) -> Result<Option<bool>, EditorError> {
        if self.is_detached(handle) {
            return Err(key_error("can_move"));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let tree = self.tree(&r.at);
        Ok(Some(tree.can_move(&*self.port, source, target, container)))
    }

    /// The editor objects' addresses of the editor's children under `selector`.
    pub fn get_actions(
        &self,
        handle: Handle,
        selector: &str,
    ) -> Result<Option<Vec<u64>>, EditorError> {
        if self.is_detached(handle) {
            return Err(key_error("get_actions"));
        }
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let nodes = self.tree(&r.at).child_actions(r.node, selector);
        Ok(Some(self.world.editor_objects(&r.at, &nodes)))
    }

    /// A table-driven editor's fields `wanted` as the action holds them.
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
        self.with_profile(|m| {
            let a = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
            let fields = fields::read(m, &r.tag, a, &hidden, wanted)?;
            Ok(Some(SimpleState {
                fields,
                first_mode: m.first_mode(),
                enumeration_index: r.enumeration_index,
            }))
        })
    }

    /// A table-driven editor's changed fields into the action (Python `_simple_write`); the
    /// ids a list field let go are kept for the `library.release` that follows. Merge Axis
    /// writes its operation by the stored name ([`super::merge_axis::simple_write`]).
    pub fn simple_write(
        &self,
        handle: Handle,
        values: &Map<String, Value>,
    ) -> Result<Option<()>, EditorError> {
        if self.is_detached(handle) {
            return Err(key_error("simple_write"));
        }
        let Some(mut r) = self.base_record(handle)? else {
            return Ok(None);
        };
        if r.tag == "merge-axis" {
            let cx = super::CallCx {
                backend: self,
                record: r,
            };
            return super::merge_axis::simple_write(&cx, values).map(Some);
        }
        let hidden = self.hidden_of(&r.action);
        let (kept, released, error) = self.with_profile(|m| {
            let action = m.action(&r.action).ok_or_else(|| key_error(&r.action))?;
            let first_mode = m.first_mode();
            let ids: std::collections::HashSet<String> = m
                .library()
                .iter()
                .filter_map(|a| a.attribute("id").map(str::to_owned))
                .collect();
            let has = |id: &str| ids.contains(id);
            let cx = fields::WriteCx {
                first_mode: &first_mode,
                has_action: &has,
            };
            let (new, kept, released, error) =
                fields::write(m.rules(), &r.tag, action, &hidden, values, &cx);
            m.edit_action(&r.action, |a| *a = new);
            Ok((kept, released, error))
        })?;
        self.set_hidden(&r.action, kept);
        r.released = released;
        self.update_record(&r);
        match error {
            Some(e) => Err(e),
            None => Ok(Some(())),
        }
    }

    // ---- the base rules' lines (`Effect::Backend`) ---------------------------------------

    /// `action.start_new`: the action `library_create` made gets its own start (Map to
    /// vJoy, the axis pairs; 05 S115).
    pub fn start_new_action(&self, handle: Handle) -> Result<Option<()>, EditorError> {
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let Some(id) = r.pending.clone() else {
            return Ok(Some(()));
        };
        let world = Arc::clone(&self.world);
        let item = r.at.item.clone();
        self.with_profile(|m| {
            let tag = m
                .action(&id)
                .and_then(|a| a.attribute("type").map(str::to_owned))
                .unwrap_or_default();
            world.start_new(m, &tag, &id, &item);
            Ok(Some(()))
        })
    }

    /// `data.insert_action`: the action `library_create` made goes under the editor's action
    /// at `selector`.
    pub fn insert_pending(
        &self,
        handle: Handle,
        selector: &str,
    ) -> Result<Option<()>, EditorError> {
        let Some(mut r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let child = r.pending.take().ok_or_else(|| {
            EditorError::Internal("no new action is waiting to be inserted".into())
        })?;
        self.update_record(&r);
        self.with_profile(|m| {
            action_tree::insert_action(m, &r.action, &child, selector, Insertion::Append, None)
                .map_err(|e| gremlin_err(&e))
        })?;
        Ok(Some(()))
    }

    /// `binding.sync_data`: the binding's tree read again from the profile, and its editors
    /// made again.
    pub fn sync_binding(&self, handle: Handle) -> Result<Option<()>, EditorError> {
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let mut tree = self.tree(&r.at);
        tree.sync_data(&*self.port);
        self.put_tree(tree);
        self.redraw(&r.at);
        Ok(Some(()))
    }

    /// `library.release`: the ids a table write let go of are released.
    pub fn release_dropped(&self, handle: Handle) -> Result<Option<()>, EditorError> {
        let Some(mut r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let removed = std::mem::take(&mut r.released);
        self.update_record(&r);
        self.with_profile(|m| {
            m.release(&removed);
            Ok(Some(()))
        })
    }

    /// `binding.move_action`: the action at `source` moved to `target` (`container`: the
    /// target's container, None to append); the editors are made again when it moved.
    pub fn move_action(
        &self,
        handle: Handle,
        source: i64,
        target: i64,
        container: Option<&str>,
    ) -> Result<Option<()>, EditorError> {
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let mut tree = self.tree(&r.at);
        let outs = tree.move_action(&*self.port, source, target, container);
        self.put_tree(tree);
        if !outs.map_err(slot_err)?.is_empty() {
            self.redraw(&r.at);
        }
        Ok(Some(()))
    }

    /// `binding.remove_action`: the action at `index` taken out of the binding; the editors
    /// are made again when it went.
    pub fn remove_action(&self, handle: Handle, index: i64) -> Result<Option<()>, EditorError> {
        let Some(r) = self.base_record(handle)? else {
            return Ok(None);
        };
        let mut tree = self.tree(&r.at);
        let outs = tree.remove_action(&*self.port, index);
        self.put_tree(tree);
        if !outs.map_err(slot_err)?.is_empty() {
            self.redraw(&r.at);
        }
        Ok(Some(()))
    }

    /// `binding.rootActionChanged`, the last line of a Merge Axis, Dual Axis Deadzone or
    /// Reference switch: the binding is drawn again. When the switch's own
    /// `binding.remove_action` has redrawn the binding already, which closed this record and
    /// sent the signal itself (`action_tree_editors::redrawn`), there is nothing left to send
    /// (GC-ACTIONS-3-2: "+" and a pick logged `KeyError: '<handle>'`).
    pub fn root_action_changed(&self, handle: Handle) {
        if let Some(r) = self.record(handle) {
            if !self.outlived_binding(&r) {
                self.redraw(&r.at);
            }
        }
    }

    // ---- the program's notices an editor's flow sends ----------------------------------

    /// Whether the editor's notices go out: not from a record whose binding is gone. A closed
    /// or detached editor's still do, as a notice reads no record: the editor's own slot may
    /// have closed it, as a flow that changes the tree (`binding.sync_data`, move, remove)
    /// redraws the binding, which makes its editors again (`action_tree_editors::remake`)
    /// before the slot's last effect, `Later("inputItemChanged")`, is replayed. The input's
    /// row still redraws, as Python's `QTimer.singleShot` did (FC-ACTIONS F5: this logged
    /// `inputItemChanged raised: KeyError: '<handle>'` on every pane OK).
    fn notices_reach(&self, handle: Handle) -> bool {
        self.record(handle)
            .is_none_or(|record| !self.outlived_binding(&record))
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

    /// The program's `inputItemChanged(index)`.
    pub fn item_changed(&self, handle: Handle, index: i64) {
        if self.notices_reach(handle) {
            self.port
                .send(Notice::InputItemChanged(i32::try_from(index).unwrap_or(0)));
        }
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
