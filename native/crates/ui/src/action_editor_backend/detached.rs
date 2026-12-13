// SPDX-License-Identifier: GPL-3.0-only

//! A detached Response Curve editor's record: the Sensitivity window's private copy of a
//! curve and deadzone, which is in no profile (05 S155). Python made it with
//! `ResponseCurveModel.detached(data, parent)`: the same editor over a stand-in binding that
//! holds no root action, so the shared calls that read the binding answer as the stand-in
//! did and the curve's own calls (`rc_state`, `rc_write`, `rc_connect_feed`) work on the
//! window's data. Here the data is held by the backend (`open_detached`), the window's
//! backend reads it back (`detached_data`), and `EditorBackend::call` answers the editor's
//! calls from it. Held to `testdata/detached.json`, written by
//! `test/golden_files/make_editor_backend_detached_expected.py` from today's Python.

use serde_json::{json, Value};

use gremlin_core::event::InputType;

use super::{key_error, lock, py_error, RustEditorBackend, NOTICE_CALLS};
use crate::action_editor_host::{Handle, PyError};
use crate::action_editors::curve::{default_curve, Curve, Kind};
use crate::action_editors::curve_json::{rc_curve_json, rc_curve_of, rc_deadzone_of};
use crate::action_editors::SlotError;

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

/// A curve as `rc_state` sends it: `rc_curve_json` without its `fits`, with a Bezier
/// curve's lookup when asked.
fn curve_state(curve: &Curve, with_lookup: bool) -> Value {
    let mut state = rc_curve_json(curve);
    if let Some(map) = state.as_object_mut() {
        map.remove("fits");
        if with_lookup && curve.kind == Kind::CubicBezierSpline {
            let lookup: Vec<Value> = curve
                .lookup()
                .unwrap_or_default()
                .iter()
                .map(|segment| Value::Array(segment.iter().map(|p| json!([p.0, p.1])).collect()))
                .collect();
            map.insert("lookup".into(), Value::Array(lookup));
        }
    }
    state
}

/// A Python exception from the curve rules; a `GremlinError` logs its message when made.
fn slot_error(e: SlotError) -> PyError {
    if let Some(message) = &e.logged {
        log::error!(target: "system", "{message}");
    }
    PyError::from(e)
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
    fn rc_state(&mut self) -> Value {
        let now = self.snapshot();
        if self.snap.as_ref() == Some(&now) {
            return Value::Null;
        }
        let new_object = self
            .snap
            .as_ref()
            .is_none_or(|seen| seen.generation != now.generation);
        self.snap = Some(now);
        json!({
            "curve": curve_state(&self.curve, true),
            "deadzone": self.deadzone,
            "new_object": new_object,
            "detached": true,
        })
    }

    /// `_rc_write`: the editor's changes into the data: the deadzone, then a new curve
    /// object (`replace`) or the same object changed; an error from the fit leaves what was
    /// set (and the editor's last read as it was).
    fn rc_write(&mut self, state: &Value, replace: bool) -> Result<(), PyError> {
        let given = state.get("deadzone").ok_or_else(|| key_error("deadzone"))?;
        let zone = rc_deadzone_of(given);
        for (i, value) in zone.iter().enumerate() {
            if self.deadzone[i] != *value {
                self.deadzone[i] = *value;
            }
        }
        let curve = state.get("curve").ok_or_else(|| key_error("curve"))?;
        let parsed = rc_curve_of(curve).ok_or_else(|| key_error("kind"))?;
        let fits = curve.get("fits").and_then(Value::as_bool).unwrap_or(true);
        if replace {
            let mut fresh = default_curve(parsed.kind).map_err(slot_error)?;
            fresh
                .fill(parsed.is_symmetric(), parsed.points, parsed.knots, fits)
                .map_err(slot_error)?;
            self.curve = fresh;
            self.generation += 1;
        } else {
            // `_fill` reads the points its own curve class keeps: a state of another curve
            // type has none (Python's `KeyError` after the Symmetric flag was set).
            let wanted = if self.curve.kind == Kind::CubicBezierSpline {
                "knots"
            } else {
                "points"
            };
            if curve.get(wanted).is_none() {
                self.curve.set_symmetric_flag(parsed.is_symmetric());
                return Err(key_error(wanted));
            }
            self.curve
                .fill(parsed.is_symmetric(), parsed.points, parsed.knots, fits)
                .map_err(slot_error)?;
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

    /// The editor's call when `handle` is a detached one (None: it is not).
    pub(super) fn detached_call(
        &self,
        handle: Handle,
        name: &str,
        args: &[Value],
    ) -> Option<Result<Value, PyError>> {
        if !lock(&self.detached).contains_key(&handle) {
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
            "rc_state" => Ok(data.rc_state()),
            "rc_write" => match args.first() {
                Some(state) => data
                    .rc_write(state, args.get(1).and_then(Value::as_bool).unwrap_or(false))
                    .map(|()| Value::Null),
                None => Err(py_error("TypeError", "argument 0 must be a state")),
            },
            // The live dot's feed is the attached editor's: a detached one has none.
            "rc_connect_feed" => Ok(Value::Null),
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
