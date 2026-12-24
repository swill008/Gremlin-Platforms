// SPDX-License-Identifier: GPL-3.0-only

//! What Merge Axis and Dual Axis Deadzone's editors share, built once and typed: the two
//! axes as the
//! action keeps them and the QML views of them ([`AxisPairCalls::state`], `view_write`,
//! `view_address`, `axis_of`, `axis_write`). Each new Merge Axis or Dual Axis Deadzone is its
//! own box (16 S16): there is no instance pick list, no "+" and no switching. The box's
//! settings are the draft's ([`CallCx::settings`], [`CallCx::write_settings`]). The models
//! reach the calls of their editor's action type through [`AxisPairFamily::of`]. Merge Axis adds its operation list and the label
//! and operation table (`merge_axis.rs`); Dual Axis Deadzone's label and limits are table
//! fields.
//!
//! An axis is the box's `axisN-guid` and `axisN-axis` properties. An axis not chosen is
//! stored as empty properties (not as null values; the invalid action is left out of the
//! saved file); it reads back as `[null, null, null]`. An input number that is not a whole
//! number below 2^60 (a UUID of a Logical Device input) crosses to the editor as a number
//! this module hands out (`_token`): the editor only compares them.

use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use gremlin_core::action_write::{first_property, py_uuid, raw_value};
use gremlin_core::event::InputType;
use gremlin_core::profile_xml::Element;
use gremlin_core::pyfloat::PyInt;

use crate::action_editor_host::Handle;
use crate::action_editors::axis_pair::AxisId;
use crate::editor_error::EditorError;

use super::fields::set_property;
use super::rest_world::{from_py_enum_name, py_enum_name, IdFields, Identifiers, SelectionLists};
use super::{CallCx, RustEditorBackend};

const TOKEN_BASE: i64 = 1 << 60;

/// The numbers handed out for input ids that are not small whole numbers (`_tokens`),
/// shared by every axis pair editor.
#[derive(Default)]
pub struct Tokens(Mutex<Vec<Value>>);

impl Tokens {
    /// `_token`.
    fn token(&self, id: &Value) -> Option<i64> {
        if id.is_null() {
            return None;
        }
        if let Some(n) = id.as_i64().filter(|n| (0..TOKEN_BASE).contains(n)) {
            return Some(n);
        }
        let mut tokens = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let index = tokens.iter().position(|t| t == id).unwrap_or_else(|| {
            tokens.push(id.clone());
            tokens.len() - 1
        });
        Some(TOKEN_BASE + i64::try_from(index).unwrap_or(0))
    }

    /// `_untoken`.
    fn untoken(&self, number: Option<i64>) -> Result<Value, EditorError> {
        match number {
            Some(n) if n >= TOKEN_BASE => {
                let tokens = self.0.lock().unwrap_or_else(|e| e.into_inner());
                usize::try_from(n - TOKEN_BASE)
                    .ok()
                    .and_then(|i| tokens.get(i).cloned())
                    .ok_or_else(|| EditorError::OutOfRange("index out of range".into()))
            }
            Some(n) => Ok(json!(n)),
            None => Ok(Value::Null),
        }
    }
}

/// The calls of one axis pair action type.
pub struct AxisPairCalls {
    ids: Arc<dyn Identifiers>,
    tokens: Arc<Tokens>,
}

/// The axes and the views of one axis pair editor (`ap_state`).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AxisPairState {
    pub axes: [AxisId; 2],
    pub views: [AxisId; 2],
}

/// The axis pair action types' calls, held by the backend.
pub struct AxisPairFamily {
    dual: Arc<DualAxisDeadzoneCalls>,
    merge: Arc<super::merge_axis::MergeAxisCalls>,
}

impl AxisPairFamily {
    /// The calls of the editor's action type.
    pub fn of(&self, cx: &CallCx<'_>) -> Result<&AxisPairCalls, EditorError> {
        match cx.record.tag.as_str() {
            "dual-axis-deadzone" => Ok(&self.dual.0),
            "merge-axis" => Ok(self.merge.pair()),
            other => Err(EditorError::Internal(format!(
                "{other} is not an axis pair action"
            ))),
        }
    }

    /// Merge Axis' operation list (`ap_operation_list`): its address.
    pub fn operation_list(&self, cx: &CallCx<'_>) -> u64 {
        self.merge.operation_list(cx)
    }
}

impl RustEditorBackend {
    /// Merge Axis' and Dual Axis Deadzone's calls ([`register`]).
    pub fn axis_pair(&self) -> Result<Arc<AxisPairFamily>, EditorError> {
        self.family()
    }
}

/// Registers Merge Axis' and Dual Axis Deadzone's calls with the backend.
pub fn register(
    backend: &RustEditorBackend,
    ids: Arc<dyn Identifiers>,
    lists: Arc<dyn SelectionLists>,
) {
    let tokens = Arc::new(Tokens::default());
    let make = || AxisPairCalls::new(Arc::clone(&ids), Arc::clone(&tokens));
    let dual = Arc::new(DualAxisDeadzoneCalls(make()));
    let merge = Arc::new(super::merge_axis::MergeAxisCalls::new(
        make(),
        Arc::clone(&lists),
    ));
    backend.set_family(Arc::new(AxisPairFamily { dual, merge }));
}

/// Dual Axis Deadzone's calls: the shared ones.
struct DualAxisDeadzoneCalls(AxisPairCalls);

fn axis_property(n: usize, what: &str) -> String {
    format!("axis{n}-{what}")
}

/// The axis `n` (1 or 2) as the action keeps it: device, type and input number.
fn axis_of(action: &Element, n: usize) -> IdFields {
    let guid = first_property(action, &axis_property(n, "guid"))
        .and_then(|p| raw_value(Some(p), &["uuid"]))
        .flatten()
        .and_then(|t| py_uuid(&t));
    let number = first_property(action, &axis_property(n, "axis")).and_then(|p| {
        let text = raw_value(Some(p), &["int", "uuid"])??;
        if p.attribute("type") == Some("int") {
            Some(json!(PyInt::parse(&text)?.as_i64()?))
        } else {
            Some(json!(py_uuid(&text)?))
        }
    });
    if guid.is_none() && number.is_none() {
        return IdFields {
            guid: None,
            kind: None,
            id: Value::Null,
        };
    }
    IdFields {
        guid,
        kind: Some(InputType::JoystickAxis),
        id: number.unwrap_or(Value::Null),
    }
}

impl AxisPairCalls {
    pub fn new(ids: Arc<dyn Identifiers>, tokens: Arc<Tokens>) -> Self {
        Self { ids, tokens }
    }

    /// `_wire`: the axis as the editor holds it.
    fn wire(&self, fields: &IdFields) -> AxisId {
        AxisId {
            device_guid: fields.guid.clone(),
            input_type: fields.kind.map(|k| py_enum_name(k).to_owned()),
            input_id: self.tokens.token(&fields.id),
        }
    }

    /// `_ref`: the axis a wire stands for.
    fn axis_of_wire(&self, wire: &AxisId) -> Result<IdFields, EditorError> {
        let guid = wire
            .device_guid
            .as_deref()
            .map(|g| py_uuid(g).unwrap_or_else(|| g.to_owned()));
        let kind = match wire.input_type.as_deref() {
            None => None,
            Some(name) => Some(
                from_py_enum_name(name)
                    .ok_or_else(|| EditorError::NotFound(gremlin_core::py_repr::str_repr(name)))?,
            ),
        };
        let id = self.tokens.untoken(wire.input_id)?;
        Ok(IdFields { guid, kind, id })
    }

    /// The editor's views as they are now (made when first asked).
    fn view_wire(&self, handle: Handle, idx: i64) -> AxisId {
        let address = self.ids.view(handle, idx);
        self.ids
            .fields(address)
            .map_or_else(AxisId::default, |f| self.wire(&f))
    }

    fn write_axis(action: &mut Element, n: usize, axis: &IdFields) {
        set_property(
            action,
            &axis_property(n, "guid"),
            "uuid",
            axis.guid.as_deref().unwrap_or_default(),
        );
        match &axis.id {
            Value::Number(num) => {
                set_property(action, &axis_property(n, "axis"), "int", &num.to_string());
            }
            Value::String(text) => set_property(action, &axis_property(n, "axis"), "uuid", text),
            _ => set_property(action, &axis_property(n, "axis"), "int", ""),
        }
    }

    /// `ap_state`: the action's two axes and the editor's two views.
    pub fn state(&self, cx: &CallCx<'_>) -> Result<AxisPairState, EditorError> {
        let handle = cx.record.handle;
        let settings = cx.settings()?;
        let axes = [axis_of(&settings, 1), axis_of(&settings, 2)];
        Ok(AxisPairState {
            axes: [self.wire(&axes[0]), self.wire(&axes[1])],
            views: [self.view_wire(handle, 1), self.view_wire(handle, 2)],
        })
    }

    /// `ap_view_write`: the view `idx` shows `axis`.
    pub fn view_write(&self, cx: &CallCx<'_>, idx: i64, axis: &AxisId) -> Result<(), EditorError> {
        let fields = self.axis_of_wire(axis)?;
        let handle = cx.record.handle;
        self.ids.set_fields(self.ids.view(handle, idx), fields);
        Ok(())
    }

    /// `ap_view_address`: the address of the view `idx` (made when first asked).
    pub fn view_address(&self, cx: &CallCx<'_>, idx: i64) -> u64 {
        self.ids.view(cx.record.handle, idx)
    }

    /// `ap_axis_of`: the axis the identifier at `address` holds (none when there is no
    /// such object).
    pub fn axis_of(&self, address: u64) -> AxisId {
        self.ids
            .fields(address)
            .map_or_else(AxisId::default, |f| self.wire(&f))
    }

    /// `ap_axis_write`: the action's axis `idx` (1 or 2) is `axis`.
    pub fn axis_write(&self, cx: &CallCx<'_>, idx: i64, axis: &AxisId) -> Result<(), EditorError> {
        let idx = usize::try_from(idx)
            .ok()
            .filter(|i| (1..=2).contains(i))
            .ok_or_else(|| EditorError::OutOfRange("tuple index out of range".into()))?;
        let axis = self.axis_of_wire(axis)?;
        cx.write_settings(|_, a| {
            Self::write_axis(a, idx, &axis);
            Ok(())
        })
    }
}

/// This family's typed calls as golden steps (`tests::golden_call`): the recorded name's
/// typed call with its answer in the recorded JSON shape; None for a name it doesn't answer.
#[cfg(test)]
pub(crate) fn golden(
    backend: &super::RustEditorBackend,
    handle: crate::action_editor_host::Handle,
    name: &str,
    args: &[serde_json::Value],
) -> Option<Result<serde_json::Value, crate::editor_error::EditorError>> {
    // An axis as it was recorded: `[device guid or null, input type name or null, number or
    // null]`.
    let axis = |v: &Value| AxisId {
        device_guid: v.get(0).and_then(Value::as_str).map(str::to_owned),
        input_type: v.get(1).and_then(Value::as_str).map(str::to_owned),
        input_id: v.get(2).and_then(Value::as_i64),
    };
    let wire = |a: &AxisId| json!([a.device_guid, a.input_type, a.input_id]);
    let idx = || {
        args.first()
            .and_then(Value::as_i64)
            .ok_or_else(|| EditorError::WrongType("the id must be a whole number".into()))
    };
    let second = || axis(args.get(1).unwrap_or(&Value::Null));
    let answer = |f: &dyn Fn(&CallCx<'_>, &AxisPairCalls) -> Result<Value, EditorError>| {
        backend
            .on_editor(handle, |cx| {
                let family = cx.backend.axis_pair()?;
                let pair = family.of(cx)?;
                f(cx, pair)
            })
            .map(|answer| answer.unwrap_or(Value::Null))
    };
    Some(match name {
        "ap_state" => answer(&|cx, pair| {
            let state = pair.state(cx)?;
            Ok(json!({
                "axes": [wire(&state.axes[0]), wire(&state.axes[1])],
                "views": [wire(&state.views[0]), wire(&state.views[1])],
            }))
        }),
        "ap_view_write" => answer(&|cx, pair| {
            pair.view_write(cx, idx()?, &second())?;
            Ok(Value::Null)
        }),
        "ap_view_address" => answer(&|cx, pair| Ok(json!(pair.view_address(cx, idx()?)))),
        "ap_axis_of" => answer(&|_, pair| {
            let address = args.first().and_then(Value::as_u64).unwrap_or(0);
            Ok(wire(&pair.axis_of(address)))
        }),
        "ap_axis_write" => answer(&|cx, pair| {
            pair.axis_write(cx, idx()?, &second())?;
            Ok(Value::Null)
        }),
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::action_editor_backend::tests::FakeWorld;
    use crate::profile_qml::fake::FakePort;

    /// 16 S16: each new Merge Axis or Dual Axis Deadzone is its own box: its editor has no
    /// instance pick list, no "+" and no switching, neither in the backend's calls nor in the
    /// two models' bridge.
    #[test]
    fn a_merge_axis_editor_has_no_pick_list_call() {
        let port = Arc::new(FakePort::new(None));
        let world = Arc::new(FakeWorld {
            port: Arc::clone(&port),
            facts: json!({}),
            trace_on: Mutex::new(false),
        });
        let backend = RustEditorBackend::new(port, world);
        for name in [
            "ap_pick_list",
            "ap_new_instance",
            "ap_switch_facts",
            "ap_new",
            "ap_switch",
        ] {
            assert!(
                golden(&backend, 1, name, &[]).is_none(),
                "{name} is answered"
            );
        }
        let bridge = include_str!("../action_editor_group_b_bridge.rs");
        for gone in [
            "merge_action_list",
            "merge_action",
            "deadzone_action_list",
            "new_merge_axis",
            "new_deadzone",
            "pick_list",
        ] {
            assert!(!bridge.contains(gone), "the bridge still has {gone}");
        }
        assert!(bridge.contains("setAxisFromInputs"));
    }

    /// ONE way to take an axis from the listener: `setAxisFromInputs(which, inputs)` (05 S120,
    /// what FORMS-QML's rows call); both models have it, and the separate first/second
    /// invokables are gone. Fails on 3c6f96331, which still had `setFirstAxisFromInput` and
    /// `setSecondAxisFromInput`.
    #[test]
    fn both_axis_models_take_an_axis_from_the_listener_one_way() {
        let bridge = include_str!("../action_editor_group_b_bridge.rs");
        assert_eq!(
            bridge.matches("setAxisFromInputs").count(),
            2,
            "one per model"
        );
        for gone in ["setFirstAxisFromInput", "setSecondAxisFromInput"] {
            assert!(!bridge.contains(gone), "the bridge still has {gone}");
        }
    }

    /// The Wait editor's model has the three settings its form binds (no Qt build needed:
    /// the bridge text is read). Fails on the old code: no `WaitModel`.
    #[test]
    fn the_wait_model_properties_exist() {
        let bridge = include_str!("../action_editor_simple_editors_bridge.rs");
        let from = bridge
            .find("// BEGIN EDITOR WaitModel")
            .expect("its marker");
        let end = bridge
            .find("// END EDITOR WaitModel")
            .expect("its end marker");
        let wait = &bridge[from..end];
        for name in ["waitMs", "repeatMode", "repeatCount"] {
            assert!(
                wait.contains(&format!("cxx_name = \"{name}\"")),
                "WaitModel has no {name}"
            );
        }
        assert!(wait.contains("NOTIFY = changed"));
    }
}
