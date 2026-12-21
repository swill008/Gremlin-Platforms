// SPDX-License-Identifier: GPL-3.0-only

//! A detached Response Curve editor's record: the Sensitivity window's private copy of a
//! curve and deadzone, which is in no profile (05 S155). Python made it with
//! `ResponseCurveModel.detached(data, parent)`: the same editor over a stand-in binding that
//! holds no root action, so the shared calls that read the binding answer as the stand-in
//! did and the curve's own calls (`rc_state`, `rc_write`, `rc_connect_feed`) work on the
//! window's data. Here the data is held by the backend (`open_detached`), the window's
//! backend reads it back (`detached_data`), the curve's typed calls
//! (`RustEditorBackend::curve_editor_state`, ...) answer from it, and `EditorBackend::call`
//! answers the editor's shared calls from it. Held to `testdata/detached.json`, written by
//! `test/golden_files/make_editor_backend_detached_expected.py` from today's Python.

use serde_json::{json, Value};

use gremlin_core::event::InputType;

use super::response_curve::{curve_state, fill, RcState};
use super::{key_error, lock, py_error, RustEditorBackend, NOTICE_CALLS};
use crate::action_editor_host::{Handle, PyError};
use crate::action_editors::curve::{Curve, Kind};
use crate::action_editors::curve_json::rc_num;

/// `ActionActivationMode`'s names.
const ACTIVATION_NAMES: [&str; 5] = ["Both", "Press", "Release", "Deactivated", "Disallowed"];

/// What the stand-in binding (`_DetachedBinding`) lacks, as Python's `AttributeError`s said.
fn no_attribute(name: &str) -> PyError {
    py_error(
        "AttributeError",
        format!("'_DetachedBinding' object has no attribute '{name}'"),
    )
}

/// What the editor last read (`rec.extra["snap"]`).
#[derive(Clone, PartialEq)]
struct Snap {
    /// Which curve object (a new one for each `replace`).
    generation: u64,
    curve: Value,
    deadzone: [f64; 4],
}

/// One detached editor's data.
pub struct Detached {
    id: String,
    curve: Curve,
    deadzone: [f64; 4],
    label: String,
    activation: &'static str,
    generation: u64,
    snap: Option<Snap>,
}

impl Detached {
    fn snapshot(&self) -> Snap {
        Snap {
            generation: self.generation,
            curve: curve_state(&self.curve, false),
            deadzone: self.deadzone,
        }
    }

    /// `_rc_state`: the data for the editor, null when it is as the editor last saw it.
    fn rc_state(&mut self) -> Option<RcState> {
        let now = self.snapshot();
        if self.snap.as_ref() == Some(&now) {
            return None;
        }
        let new_object = self
            .snap
            .as_ref()
            .is_none_or(|seen| seen.generation != now.generation);
        self.snap = Some(now);
        Some(RcState {
            curve: curve_state(&self.curve, true),
            deadzone: self.deadzone,
            new_object,
            detached: true,
        })
    }

    /// `_rc_write`: the editor's changes into the data: the deadzone, then a new curve
    /// object (`replace`) or the same object changed; an error from the fit leaves what was
    /// set (and the editor's last read as it was).
    fn rc_write(&mut self, state: &Value, replace: bool) -> Result<(), PyError> {
        let zone = state.get("deadzone").ok_or_else(|| key_error("deadzone"))?;
        if let Some(list) = zone.as_array() {
            if list.len() > 4 {
                return Err(py_error("IndexError", "list assignment index out of range"));
            }
            for (slot, v) in self.deadzone.iter_mut().zip(list) {
                let value = rc_num(v).v;
                if *slot != value {
                    *slot = value;
                }
            }
        }
        let wanted = state.get("curve").ok_or_else(|| key_error("curve"))?;
        let kind = if replace {
            let name = wanted
                .get("kind")
                .and_then(Value::as_str)
                .unwrap_or_default();
            Kind::from_name(name).ok_or_else(|| key_error(name))?
        } else {
            // `_fill` reads the points its own curve class keeps: a state of another curve
            // type has none (Python's `KeyError` after the Symmetric flag was set).
            let key = if self.curve.kind == Kind::CubicBezierSpline {
                "knots"
            } else {
                "points"
            };
            if wanted.get(key).is_none() {
                let symmetric = wanted
                    .get("symmetric")
                    .is_some_and(|v| !matches!(v, Value::Null | Value::Bool(false)));
                self.curve.set_symmetric_flag(symmetric);
                return Err(key_error(key));
            }
            self.curve.kind
        };
        let filled = fill(kind, wanted);
        if let Some(error) = filled.error {
            // A raise in `fit` leaves the points as given in the curve that is in place; a
            // new curve object is not put in.
            if !replace {
                self.curve = filled.curve;
            }
            return Err(error);
        }
        self.curve = filled.curve;
        if replace {
            self.generation += 1;
        }
        self.snap = Some(self.snapshot());
        Ok(())
    }
}

impl RustEditorBackend {
    /// A detached editor over private data (`ResponseCurveModel.detached`): its handle for
    /// the editor model. `id` is the data's id (what `base_get("id")` answers).
    pub fn open_detached(&self, id: String, curve: Curve, deadzone: [f64; 4]) -> Handle {
        let handle = self.next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        lock(&self.detached).insert(
            handle,
            Detached {
                id,
                curve,
                deadzone,
                label: String::new(),
                activation: "Disallowed",
                generation: 0,
                snap: None,
            },
        );
        handle
    }

    /// The private data now (what the editor wrote back): the curve and the deadzone.
    pub fn detached_data(&self, handle: Handle) -> Option<(Curve, [f64; 4])> {
        lock(&self.detached)
            .get(&handle)
            .map(|d| (d.curve.clone(), d.deadzone))
    }

    /// The data's id.
    pub fn detached_id(&self, handle: Handle) -> Option<String> {
        lock(&self.detached).get(&handle).map(|d| d.id.clone())
    }

    /// Whether `handle` is a detached editor's.
    pub(super) fn is_detached(&self, handle: Handle) -> bool {
        lock(&self.detached).contains_key(&handle)
    }

    /// A detached editor's `rc_state` (None: `handle` is not a detached one).
    pub(super) fn detached_rc_state(&self, handle: Handle) -> Option<Option<RcState>> {
        lock(&self.detached)
            .get_mut(&handle)
            .map(Detached::rc_state)
    }

    /// A detached editor's `rc_write` (None: `handle` is not a detached one).
    pub(super) fn detached_rc_write(
        &self,
        handle: Handle,
        state: &Value,
        replace: bool,
    ) -> Option<Result<(), PyError>> {
        lock(&self.detached)
            .get_mut(&handle)
            .map(|data| data.rc_write(state, replace))
    }

    /// The editor's shared call when `handle` is a detached one (None: it is not).
    pub(super) fn detached_call(
        &self,
        handle: Handle,
        name: &str,
        args: &[Value],
    ) -> Option<Result<Value, PyError>> {
        if !self.is_detached(handle) {
            return None;
        }
        // No lock is held across the world or the port.
        if NOTICE_CALLS.contains(&name) {
            return Some(self.notice_call(name, args));
        }
        let mut all = lock(&self.detached);
        let data = all.get_mut(&handle)?;
        Some(match name {
            "base_state" => Ok(json!([
                data.activation,
                data.label,
                false,
                0,
                no_attribute("root_action").text,
                true
            ])),
            "base_get" => {
                let property = args.first().and_then(Value::as_str).unwrap_or_default();
                let id = data.id.clone();
                drop(all);
                self.detached_get(&id, property)
            }
            "set_label" => {
                data.label = args
                    .first()
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned();
                Ok(Value::Null)
            }
            "set_activation" => {
                let wanted = args.first().and_then(Value::as_str).unwrap_or_default();
                match ACTIVATION_NAMES.iter().find(|n| **n == wanted) {
                    Some(found) => {
                        data.activation = found;
                        Ok(Value::Null)
                    }
                    None => Err(key_error(wanted)),
                }
            }
            "shared_with" => Err(no_attribute("input_item_binding")),
            "compatible_inputs" => {
                drop(all);
                let actions: Vec<Value> = self
                    .world
                    .actions_for(InputType::JoystickAxis)
                    .into_iter()
                    .map(|(name, tag)| json!([name, tag]))
                    .collect();
                Ok(json!([self.world.action_priorities(), actions]))
            }
            other => Err(key_error(other)),
        })
    }

    /// `_base_get` of a detached editor.
    fn detached_get(&self, id: &str, property: &str) -> Result<Value, PyError> {
        Ok(match property {
            "inputType" => json!(2),
            "name" => json!(super::display_name("response-curve")),
            "qmlPath" => {
                let file =
                    super::qml_file("response-curve").ok_or_else(|| key_error("response-curve"))?;
                json!(format!("file:///{}", self.world.plugin_file(file)))
            }
            "icon" => json!(super::icon("response-curve")),
            "userFeedback" => json!([]),
            "isValid" => json!(true),
            "id" => json!(id),
            "sequenceIndex" => json!(0),
            "rootActionId" => return Err(no_attribute("root_action")),
            "lastInContainer" => return Err(no_attribute("is_last_action_in_container")),
            "actionBehavior" => json!("axis"),
            other => return Err(key_error(other)),
        })
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): a detached editor's
/// curve calls (it has no record, so the handle is looked up here), their answers in the
/// recorded JSON shape; None for another handle or name (the shared calls).
#[cfg(test)]
pub(crate) fn golden(
    backend: &RustEditorBackend,
    handle: Handle,
    name: &str,
    args: &[Value],
) -> Option<Result<Value, PyError>> {
    if !backend.is_detached(handle) {
        return None;
    }
    Some(match name {
        "rc_state" => backend
            .curve_editor_state(handle)
            .map(super::response_curve::rc_state_json),
        "rc_write" => match args.first() {
            Some(state) => backend
                .curve_editor_write(
                    handle,
                    state,
                    args.get(1).and_then(Value::as_bool).unwrap_or(false),
                )
                .map(|()| Value::Null),
            None => Err(py_error("TypeError", "argument 0 must be a state")),
        },
        "rc_connect_feed" => backend
            .curve_editor_connect_feed(handle)
            .map(|()| Value::Null),
        _ => return None,
    })
}
