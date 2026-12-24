// SPDX-License-Identifier: GPL-3.0-only

// The bridge and Rust impl of the hand-written
// editor models of group B (H24 part b step 6.2): Map to Keyboard, Send OSC
// and the two Axis Pair editors. The bridges are kept by hand (kind
// `custom`); the rules are in `crate::action_editors::{map_to_keyboard, send_osc,
// axis_pair}`. Each call reads the data through the backend's typed calls, runs the rule
// with no borrow across a backend call, writes the changes back before anything is
// replayed, then replays the rule's effects in their order (see `action_editor_host`).

use super::qobject as shims;
use super::*;

#[path = "../action_editor_group_b_bridge.rs"]
mod bridge;

pub use self::bridge::qobject;

use crate::action_editor_backend::map_to_keyboard::{code_of, KeyCode};
use crate::action_editor_backend::send_osc::OscChanges;
use crate::action_editors::axis_pair::{AxisId, AxisPairEditor};
use crate::action_editors::map_to_keyboard::MapToKeyboardEditor;
use crate::action_editors::send_osc::{SendOscEditor, Target, ValueRow, REPLY};

// ---- Map to Keyboard ----------------------------------------------------------------------

/// Rust state behind `MapToKeyboardModel`.
#[derive(Default)]
pub struct MapToKeyboardModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for MapToKeyboardModelRust {}

action_base!(MapToKeyboardModel);

impl qobject::MapToKeyboardModel {
    fn key_combination_get(&self) -> QString {
        let names = editor_call(self.handle(), "keyCombination", |cx| {
            cx.backend.keyboard()?.keys(cx)
        });
        let editor = MapToKeyboardEditor::new(names.unwrap_or_default());
        QString::from(editor.key_combination().as_str())
    }

    fn update_inputs(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let handle = self.handle();
        let events = match json_list(data) {
            Value::Array(events) => events,
            _ => Vec::new(),
        };
        // Esc held: the listener sends no inputs; the rule keeps the current keys.
        if events.is_empty() {
            let mut editor = MapToKeyboardEditor::new(Vec::new());
            host::finish(
                handle,
                "updateInputs",
                editor.update_inputs(&[]),
                &mut self.sink(),
            );
            return;
        }
        // The recorded codes (`event.identifier`) and the keys the key table makes of them
        // (a raise there happens before any change).
        let found = editor_try(handle, |cx| {
            let codes = events
                .iter()
                .map(|e| code_of(e.get("identifier").unwrap_or(&Value::Null)))
                .collect::<Result<Vec<KeyCode>, EditorError>>()?;
            let (current, resolved) = cx.backend.keyboard()?.resolve(cx, &codes)?;
            Ok((codes, current, resolved))
        });
        // An editor whose binding is gone reads no keys.
        let (codes, current, resolved) = match found {
            Ok(found) => found.unwrap_or_default(),
            Err(e) => {
                log::error!("updateInputs raised: {e}");
                return;
            }
        };
        let mut editor = MapToKeyboardEditor::new(current);
        let outcome = editor.update_inputs(&resolved);
        // `data.keys = ...` goes in before the signals (an assignment counts the edit when
        // the keys differ).
        let ordered: Vec<KeyCode> = editor
            .keys()
            .iter()
            .filter_map(|name| {
                resolved
                    .iter()
                    .position(|k| &k.name == name)
                    .map(|i| codes[i])
            })
            .collect();
        editor_call(handle, "updateInputs", |cx| {
            cx.backend.keyboard()?.write(cx, &ordered)
        });
        host::finish(handle, "updateInputs", outcome, &mut self.sink());
    }
}

// ---- Send OSC -----------------------------------------------------------------------------

/// Rust state behind `SendOscModel`.
#[derive(Default)]
pub struct SendOscModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for SendOscModelRust {}

action_base!(SendOscModel);

/// When a step reads the targets file.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Targets {
    Always,
    Never,
    UnlessReply,
}

/// What the editor holds of the action, to tell what a rule changed.
#[derive(Clone, PartialEq)]
struct OscFields {
    target: String,
    target_name: String,
    address: String,
    values: Vec<ValueRow>,
    input_min: f64,
    input_max: f64,
}

impl OscFields {
    fn of(editor: &SendOscEditor) -> Self {
        OscFields {
            target: editor.target().to_owned(),
            target_name: editor.target_name().to_owned(),
            address: editor.address().to_owned(),
            values: editor.values().to_vec(),
            input_min: editor.input_min(),
            input_max: editor.input_max(),
        }
    }
}

/// The editor on the action's data as it is now (`osc_state`). An editor whose binding is
/// gone reads as an empty action (limits 0 to 1).
fn osc_editor(handle: Handle, what: &str) -> Option<SendOscEditor> {
    let state = match editor_try(handle, |cx| cx.backend.osc()?.state(cx)) {
        Ok(state) => state,
        Err(e) => {
            log::error!("{what} raised: {e}");
            return None;
        }
    };
    Some(match state {
        Some(s) => SendOscEditor::new(
            s.target,
            s.target_name,
            s.address,
            s.values,
            s.input_min,
            s.input_max,
        ),
        None => SendOscEditor::new(
            String::new(),
            String::new(),
            String::new(),
            Vec::new(),
            0.0,
            1.0,
        ),
    })
}

/// The targets of the OSC device file (`_targets()`), read now.
fn osc_targets(handle: Handle, what: &str) -> Option<Vec<Target>> {
    let found = match editor_try(handle, |cx| Ok(cx.backend.osc()?.targets())) {
        Ok(found) => found.unwrap_or_default(),
        Err(e) => {
            log::error!("{what} raised: {e}");
            return None;
        }
    };
    Some(
        found
            .into_iter()
            .map(|t| Target {
                id: t.id,
                name: t.name,
                host: t.host,
                port: t.port,
            })
            .collect(),
    )
}

/// What a rule changed, back into the action's data (before the effects are replayed): by
/// assignment, which counts the edit; a target through the data's own
/// setter, which clears and refreshes the saved name.
fn osc_write(handle: Handle, what: &str, before: &OscFields, editor: &SendOscEditor) {
    let after = OscFields::of(editor);
    if &after == before {
        return;
    }
    let mut changed = OscChanges::default();
    if after.target != before.target {
        changed.target = Some(after.target);
    } else if after.target_name != before.target_name {
        changed.target_name = Some(after.target_name);
    }
    if after.address != before.address {
        changed.address = Some(after.address);
    }
    if after.values != before.values {
        changed.values = Some(after.values);
    }
    if after.input_min != before.input_min {
        changed.input_min = Some(after.input_min);
    }
    if after.input_max != before.input_max {
        changed.input_max = Some(after.input_max);
    }
    editor_call(handle, what, |cx| cx.backend.osc()?.write(cx, &changed));
}

impl qobject::SendOscModel {
    /// One rule on the data as it is now: read, run, write back, replay.
    fn osc_step<T>(
        &self,
        slot: &str,
        reads: Targets,
        f: impl FnOnce(&mut SendOscEditor, &[Target]) -> Outcome<T>,
    ) -> Option<T> {
        let handle = self.handle();
        let mut targets = Vec::new();
        if reads == Targets::Always {
            targets = osc_targets(handle, slot)?;
        }
        let mut editor = osc_editor(handle, slot)?;
        // `refresh_target_name` reads the file unless the target is "reply".
        if reads == Targets::UnlessReply && editor.target() != REPLY {
            targets = osc_targets(handle, slot)?;
        }
        let before = OscFields::of(&editor);
        let outcome = f(&mut editor, &targets);
        osc_write(handle, slot, &before, &editor);
        host::finish(handle, slot, outcome, &mut self.sink())
    }

    fn osc_read<T>(&self, slot: &str, f: impl FnOnce(&SendOscEditor) -> T) -> Option<T> {
        osc_editor(self.handle(), slot).map(|e| f(&e))
    }

    fn target_choices_get(&self) -> QList<QVariant> {
        let found = self.osc_step("targetChoices", Targets::Always, |e, targets| {
            e.target_choices(targets)
        });
        let mut list = QList::<QVariant>::default();
        for choice in found.into_iter().flatten() {
            list.append(variant_of(&choice));
        }
        list
    }

    fn cant_send_text_get(&self) -> QString {
        let text = editor_call(self.handle(), "cantSendText", |cx| {
            cx.backend.osc()?.cant_send_text(cx)
        });
        QString::from(text.unwrap_or_default().as_str())
    }

    fn target_get(&self) -> QString {
        self.osc_read("target", |e| QString::from(e.target()))
            .unwrap_or_default()
    }

    fn target_set(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        // The data's own setter reads the targets file (once, and only when the target
        // changes and is not "reply").
        self.osc_step("target", Targets::Never, |e, targets| {
            e.set_target(&value, targets)
        });
    }

    fn address_get(&self) -> QString {
        self.osc_read("address", |e| QString::from(e.address()))
            .unwrap_or_default()
    }

    fn address_set(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        self.osc_step("address", Targets::Never, |e, _| e.set_address(&value));
    }

    fn address_error_get(&self) -> QString {
        self.osc_read("addressError", |e| {
            QString::from(e.address_error().as_str())
        })
        .unwrap_or_default()
    }

    fn values_get(&self) -> QList<QVariant> {
        let mut list = QList::<QVariant>::default();
        for row in self
            .osc_read("values", |e| e.values().to_vec())
            .unwrap_or_default()
        {
            list.append(variant_of(&row.json()));
        }
        list
    }

    fn input_min_get(&self) -> f64 {
        self.osc_read("inputMin", SendOscEditor::input_min)
            .unwrap_or_default()
    }

    fn input_min_set(self: Pin<&mut Self>, value: f64) {
        self.osc_step("inputMin", Targets::Never, |e, _| e.set_input_min(value));
    }

    fn input_max_get(&self) -> f64 {
        self.osc_read("inputMax", SendOscEditor::input_max)
            .unwrap_or_default()
    }

    fn input_max_set(self: Pin<&mut Self>, value: f64) {
        self.osc_step("inputMax", Targets::Never, |e, _| e.set_input_max(value));
    }

    fn add_value(self: Pin<&mut Self>) {
        self.osc_step("addValue", Targets::Never, |e, _| e.add_value());
    }

    fn remove_value(self: Pin<&mut Self>, a0: i32) {
        self.osc_step("removeValue", Targets::Never, |e, _| {
            e.remove_value(i64::from(a0))
        });
    }

    fn set_value_field(self: Pin<&mut Self>, a0: i32, a1: &QString, a2: &QString) {
        let (field, text) = (a1.to_string(), a2.to_string());
        self.osc_step("setValueField", Targets::Never, |e, _| {
            e.set_value_field(i64::from(a0), &field, &text)
        });
    }

    /// `_targets_changed`: a target was renamed in OSC Setup (the backend connects
    /// `oscServerSettingsChanged` to it).
    fn _targets_changed(self: Pin<&mut Self>) {
        self.osc_step("_targets_changed", Targets::UnlessReply, |e, targets| {
            e.targets_changed(targets)
        });
    }
}

// ---- Axis Pair (Merge Axis and Dual Axis Deadzone) ------------------------------------------

/// An axis index (1 or 2) as the backend takes it.
fn ap_index(idx: usize) -> i64 {
    i64::try_from(idx).unwrap_or_default()
}

/// Replays an axis flow: the model's own signals (the view's own `changed` went out when its
/// fields were set, see `ap_view_write`).
struct AxisSink {
    address: usize,
}

impl Sink for AxisSink {
    fn signal(&mut self, name: &'static str) {
        if name == "axis1View.changed" || name == "axis2View.changed" {
            return;
        }
        emit(self.address, name);
    }

    fn item_signal(&mut self, name: &'static str, index: usize) {
        log::error!("no signal {name}[{index}]");
    }
}

/// The axes and their views as they are now (an editor whose binding is gone has none).
fn ap_editor(handle: Handle, slot: &str) -> Option<AxisPairEditor> {
    let state = editor_try(handle, |cx| cx.backend.axis_pair()?.of(cx)?.state(cx));
    match state {
        Ok(state) => {
            let state = state.unwrap_or_default();
            Some(AxisPairEditor::with_views(state.axes, state.views))
        }
        Err(e) => {
            log::error!("{slot} raised: {e}");
            None
        }
    }
}

/// `firstAxis` / `secondAxis` read: the one view object, brought up to the axis.
fn ap_show(handle: Handle, address: usize, idx: usize, slot: &str) -> QVariant {
    let Some(mut editor) = ap_editor(handle, slot) else {
        return QVariant::default();
    };
    let outcome = editor.show(idx);
    if !outcome.effects.is_empty() {
        editor_call(handle, slot, |cx| {
            cx.backend
                .axis_pair()?
                .of(cx)?
                .view_write(cx, ap_index(idx), editor.view(idx))
        });
    }
    let mut sink = AxisSink { address };
    host::finish(handle, slot, outcome, &mut sink);
    let found = editor_call(handle, slot, |cx| {
        Ok(cx
            .backend
            .axis_pair()?
            .of(cx)?
            .view_address(cx, ap_index(idx)))
    });
    shims::editor_object_variant(usize::try_from(found.unwrap_or(0)).unwrap_or(0))
}

/// `firstAxis = value` / `secondAxis = value`: a copy of the page's input.
fn ap_set(handle: Handle, address: usize, idx: usize, value: &QVariant, slot: &str) {
    let object = shims::editor_variant_object(value);
    let object = u64::try_from(object).unwrap_or(0);
    let axis = match editor_try(handle, |cx| {
        Ok(cx.backend.axis_pair()?.of(cx)?.axis_of(object))
    }) {
        Ok(axis) => axis.unwrap_or_default(),
        Err(e) => {
            log::error!("{slot} raised: {e}");
            return;
        }
    };
    ap_apply(handle, address, idx, axis, slot);
}

/// The first axis the press-to-pick listener recorded (`deviceGuid`, `eventType`,
/// `identifier`): None when it recorded none (16 S16, 05 S120).
fn axis_of_inputs(data: &QList<QVariant>) -> Option<AxisId> {
    data.iter().find_map(|v| {
        let v = json_of(v);
        if !v.get("eventType")?.as_str()?.eq_ignore_ascii_case("axis") {
            return None;
        }
        Some(AxisId {
            device_guid: Some(v.get("deviceGuid")?.as_str()?.to_owned()),
            input_type: Some("JoystickAxis".to_owned()),
            // The listener sends `[number]`; the control API's ids send the bare number.
            input_id: match v.get("identifier")? {
                Value::Array(parts) => parts.first()?.as_i64(),
                other => other.as_i64(),
            },
        })
    })
}

/// `setAxisFromInputs(which, inputs)`: the axis the listener recorded becomes axis `idx`.
fn ap_set_from_inputs(
    handle: Handle,
    address: usize,
    idx: i32,
    data: &QList<QVariant>,
    slot: &str,
) {
    let Some(axis) = axis_of_inputs(data) else {
        return;
    };
    match idx {
        1 | 2 => ap_apply(handle, address, usize::from(idx == 2) + 1, axis, slot),
        other => log::error!("{slot} raised: no axis {other}"),
    }
}

/// Puts `axis` into the box as axis `idx` when it differs, then replays the rule's effects.
fn ap_apply(handle: Handle, address: usize, idx: usize, axis: AxisId, slot: &str) {
    let Some(mut editor) = ap_editor(handle, slot) else {
        return;
    };
    let outcome = editor.set_axis(idx, axis.clone());
    if !outcome.effects.is_empty() {
        editor_call(handle, slot, |cx| {
            cx.backend
                .axis_pair()?
                .of(cx)?
                .axis_write(cx, ap_index(idx), &axis)
        });
    }
    let mut sink = AxisSink { address };
    host::finish(handle, slot, outcome, &mut sink);
}

/// A list the editor hands QML (a selection model owned by the editor): `list` gives its
/// address.
fn ap_list(
    handle: Handle,
    slot: &str,
    list: impl FnOnce(&CallCx<'_>) -> Result<u64, EditorError>,
) -> QVariant {
    let found = editor_call(handle, slot, list).unwrap_or(0);
    shims::editor_object_variant(usize::try_from(found).unwrap_or(0))
}

/// Rust state behind `MergeAxisModel`.
#[derive(Default)]
pub struct MergeAxisModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for MergeAxisModelRust {}

action_base!(MergeAxisModel);

impl qobject::MergeAxisModel {
    fn operation_list_get(&self) -> QVariant {
        ap_list(self.handle(), "operationList", |cx| {
            Ok(cx.backend.axis_pair()?.operation_list(cx))
        })
    }

    fn label_get(&self) -> QString {
        val_qstring(simple_get(self.handle(), "merge_axis", "label"))
    }

    fn label_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "merge_axis",
            "label",
            Val::S(value.to_string()),
        );
    }

    fn first_axis_get(&self) -> QVariant {
        ap_show(self.handle(), self.rust().address, 1, "firstAxis")
    }

    fn first_axis_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = self.rust().address;
        ap_set(self.handle(), address, 1, value, "firstAxis");
    }

    fn second_axis_get(&self) -> QVariant {
        ap_show(self.handle(), self.rust().address, 2, "secondAxis")
    }

    fn second_axis_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = self.rust().address;
        ap_set(self.handle(), address, 2, value, "secondAxis");
    }

    fn operation_get(&self) -> QString {
        val_qstring(simple_get(self.handle(), "merge_axis", "operation"))
    }

    fn operation_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "merge_axis",
            "operation",
            Val::S(value.to_string()),
        );
    }

    fn set_axis_from_inputs(self: Pin<&mut Self>, which: i32, data: &QList<QVariant>) {
        let address = self.rust().address;
        ap_set_from_inputs(self.handle(), address, which, data, "setAxisFromInputs");
    }

    fn set_first_axis_from_input(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let address = self.rust().address;
        ap_set_from_inputs(self.handle(), address, 1, data, "setFirstAxisFromInput");
    }

    fn set_second_axis_from_input(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let address = self.rust().address;
        ap_set_from_inputs(self.handle(), address, 2, data, "setSecondAxisFromInput");
    }
}

/// Rust state behind `DualAxisDeadzoneModel`.
#[derive(Default)]
pub struct DualAxisDeadzoneModelRust {
    handle: Handle,
    address: usize,
}

impl Behavior for DualAxisDeadzoneModelRust {}

action_base!(DualAxisDeadzoneModel);

impl qobject::DualAxisDeadzoneModel {
    fn set_axis_from_inputs(self: Pin<&mut Self>, which: i32, data: &QList<QVariant>) {
        let address = self.rust().address;
        ap_set_from_inputs(self.handle(), address, which, data, "setAxisFromInputs");
    }

    fn set_first_axis_from_input(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let address = self.rust().address;
        ap_set_from_inputs(self.handle(), address, 1, data, "setFirstAxisFromInput");
    }

    fn set_second_axis_from_input(self: Pin<&mut Self>, data: &QList<QVariant>) {
        let address = self.rust().address;
        ap_set_from_inputs(self.handle(), address, 2, data, "setSecondAxisFromInput");
    }

    fn inner_deadzone_get(&self) -> f64 {
        val_f64(simple_get(
            self.handle(),
            "dual_axis_deadzone",
            "innerDeadzone",
        ))
    }

    fn inner_deadzone_set(self: Pin<&mut Self>, value: f64) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "dual_axis_deadzone",
            "innerDeadzone",
            Val::F(value),
        );
    }

    fn label_get(&self) -> QString {
        val_qstring(simple_get(self.handle(), "dual_axis_deadzone", "label"))
    }

    fn label_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "dual_axis_deadzone",
            "label",
            Val::S(value.to_string()),
        );
    }

    fn outer_deadzone_get(&self) -> f64 {
        val_f64(simple_get(
            self.handle(),
            "dual_axis_deadzone",
            "outerDeadzone",
        ))
    }

    fn outer_deadzone_set(self: Pin<&mut Self>, value: f64) {
        let address = self.rust().address;
        simple_set(
            self.handle(),
            address,
            "dual_axis_deadzone",
            "outerDeadzone",
            Val::F(value),
        );
    }

    fn axis1_get(&self) -> QVariant {
        ap_show(self.handle(), self.rust().address, 1, "axis1")
    }

    fn axis1_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = self.rust().address;
        ap_set(self.handle(), address, 1, value, "axis1");
    }

    fn axis2_get(&self) -> QVariant {
        ap_show(self.handle(), self.rust().address, 2, "axis2")
    }

    fn axis2_set(self: Pin<&mut Self>, value: &QVariant) {
        let address = self.rust().address;
        ap_set(self.handle(), address, 2, value, "axis2");
    }
}
