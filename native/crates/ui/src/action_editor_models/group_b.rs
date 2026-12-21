// SPDX-License-Identifier: GPL-3.0-only

// Included into action_editor_models.rs (so the bridge sees the methods): hand-written
// editor models of group B (H24 part b step 6.2): Map to Keyboard, Send OSC
// and the two Axis Pair editors. The bridges are kept by hand (kind
// `custom`); the rules are in `crate::action_editors::{map_to_keyboard, send_osc,
// axis_pair}`. Each call reads the data from Python, runs the rule with no borrow across
// a Python call, writes the changes back before anything is replayed, then replays the
// rule's effects in Python's order (see `action_editor_host`).

use crate::action_editors::axis_pair::{AxisId, AxisPairEditor};
use crate::action_editors::map_to_keyboard::{MapToKeyboardEditor, ResolvedKey};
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

/// The key names the action holds now (read live from its data).
fn kb_names(handle: Handle, what: &str) -> Vec<String> {
    host::call(handle, what, "kb_keys", Vec::new())
        .as_array()
        .map(|list| {
            list.iter()
                .map(|n| n.as_str().unwrap_or_default().to_owned())
                .collect()
        })
        .unwrap_or_default()
}

/// A recorded input's `[scan code, extended]` (`event.identifier`).
fn kb_code(event: &Value) -> Value {
    let ident = event.get("identifier").cloned().unwrap_or(Value::Null);
    json!([
        ident.get(0).cloned().unwrap_or(Value::Null),
        ident.get(1).cloned().unwrap_or(Value::Null)
    ])
}

impl qobject::MapToKeyboardModel {
    fn key_combination_get(&self) -> QString {
        let names = kb_names(self.handle(), "keyCombination");
        QString::from(MapToKeyboardEditor::new(names).key_combination().as_str())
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
        let codes: Vec<Value> = events.iter().map(kb_code).collect();
        // The keys the key table makes of the codes (a raise there happens before any change).
        let found = match host::try_call(handle, "kb_resolve", vec![Value::Array(codes.clone())]) {
            Ok(found) => found,
            Err(e) => {
                log::error!("updateInputs raised: {e}");
                return;
            }
        };
        let current: Vec<String> = found
            .get("keys")
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .map(|n| n.as_str().unwrap_or_default().to_owned())
                    .collect()
            })
            .unwrap_or_default();
        let resolved: Vec<ResolvedKey> = found
            .get("resolved")
            .and_then(Value::as_array)
            .map(|l| {
                l.iter()
                    .map(|k| ResolvedKey {
                        name: k
                            .get(0)
                            .and_then(Value::as_str)
                            .unwrap_or_default()
                            .to_owned(),
                        modifier: k.get(1).and_then(Value::as_bool).unwrap_or(false),
                    })
                    .collect()
            })
            .unwrap_or_default();
        let mut editor = MapToKeyboardEditor::new(current);
        let outcome = editor.update_inputs(&resolved);
        // `data.keys = ...` goes in before the signals (an assignment counts the edit when
        // the keys differ, as Python's own did).
        let ordered: Vec<Value> = editor
            .keys()
            .iter()
            .filter_map(|name| {
                resolved
                    .iter()
                    .position(|k| &k.name == name)
                    .map(|i| codes[i].clone())
            })
            .collect();
        host::call(
            handle,
            "updateInputs",
            "kb_write",
            vec![Value::Array(ordered)],
        );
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

fn osc_text(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// The editor on the action's data as it is now (`osc_state`).
fn osc_editor(handle: Handle, what: &str) -> Option<SendOscEditor> {
    let state = match host::try_call(handle, "osc_state", Vec::new()) {
        Ok(state) => state,
        Err(e) => {
            log::error!("{what} raised: {e}");
            return None;
        }
    };
    let values = state
        .get("values")
        .and_then(Value::as_array)
        .map(|rows| {
            rows.iter()
                .map(|r| ValueRow {
                    source: osc_text(r, "source"),
                    value: osc_text(r, "value"),
                    kind: osc_text(r, "type"),
                })
                .collect()
        })
        .unwrap_or_default();
    Some(SendOscEditor::new(
        osc_text(&state, "target"),
        osc_text(&state, "target_name"),
        osc_text(&state, "address"),
        values,
        state
            .get("input_min")
            .and_then(Value::as_f64)
            .unwrap_or(0.0),
        state
            .get("input_max")
            .and_then(Value::as_f64)
            .unwrap_or(1.0),
    ))
}

/// The targets of the OSC device file (`_targets()`), read now.
fn osc_targets(handle: Handle, what: &str) -> Option<Vec<Target>> {
    let found = match host::try_call(handle, "osc_targets", Vec::new()) {
        Ok(found) => found,
        Err(e) => {
            log::error!("{what} raised: {e}");
            return None;
        }
    };
    Some(
        found
            .as_array()
            .map(|list| {
                list.iter()
                    .map(|t| Target {
                        id: osc_text(t, "id"),
                        name: osc_text(t, "name"),
                        host: osc_text(t, "host"),
                        port: osc_text(t, "port"),
                    })
                    .collect()
            })
            .unwrap_or_default(),
    )
}

/// What a rule changed, back into the action's data (before the effects are replayed): by
/// assignment, which counts the edit as Python's own did; a target through the data's own
/// setter, which clears and refreshes the saved name.
fn osc_write(handle: Handle, what: &str, before: &OscFields, editor: &SendOscEditor) {
    let after = OscFields::of(editor);
    if &after == before {
        return;
    }
    let mut changed = Map::new();
    if after.target != before.target {
        changed.insert("target".to_owned(), json!(after.target));
    } else if after.target_name != before.target_name {
        changed.insert("target_name".to_owned(), json!(after.target_name));
    }
    if after.address != before.address {
        changed.insert("address".to_owned(), json!(after.address));
    }
    if after.values != before.values {
        changed.insert(
            "values".to_owned(),
            Value::Array(after.values.iter().map(ValueRow::json).collect()),
        );
    }
    if after.input_min != before.input_min {
        changed.insert("input_min".to_owned(), json!(after.input_min));
    }
    if after.input_max != before.input_max {
        changed.insert("input_max".to_owned(), json!(after.input_max));
    }
    host::call(handle, what, "osc_write", vec![Value::Object(changed)]);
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
        // Python's `refresh_target_name` reads the file unless the target is "reply".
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
        text_of(&host::call(
            self.handle(),
            "cantSendText",
            "osc_cant_send",
            Vec::new(),
        ))
    }

    fn target_get(&self) -> QString {
        self.osc_read("target", |e| QString::from(e.target()))
            .unwrap_or_default()
    }

    fn target_set(self: Pin<&mut Self>, value: &QString) {
        let value = value.to_string();
        // The data's own setter reads the targets file (once, and only when the target
        // changes and is not "reply"), as Python's did.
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

/// An axis as the backend sends it: `[device guid or null, input type name or null, input
/// number or null]` (an input id that is not a number goes by a number the backend gives it).
fn ap_axis_of(v: &Value) -> AxisId {
    AxisId {
        device_guid: v.get(0).and_then(Value::as_str).map(str::to_owned),
        input_type: v.get(1).and_then(Value::as_str).map(str::to_owned),
        input_id: v.get(2).and_then(Value::as_i64),
    }
}

fn ap_axis_json(a: &AxisId) -> Value {
    json!([a.device_guid, a.input_type, a.input_id])
}

/// Replays an axis flow. A raise in one of its backend lines (`library.get_action` ...)
/// stops the rest, as Python's exception did; it is logged as `<slot> raised: ...`.
struct AxisSink {
    address: usize,
    slot: String,
    failed: bool,
}

impl Sink for AxisSink {
    fn signal(&mut self, name: &'static str) {
        // The view's own `changed` went out when its fields were set (see `ap_view_write`).
        if self.failed || name == "axis1View.changed" || name == "axis2View.changed" {
            return;
        }
        emit(self.address, name);
    }

    fn item_signal(&mut self, name: &'static str, index: usize) {
        log::error!("no signal {name}[{index}]");
    }

    fn backend_effect(&mut self, handle: Handle, name: &'static str, arg: &str) {
        if self.failed {
            return;
        }
        if let Err(e) = host::try_call(handle, name, vec![json!(arg)]) {
            log::error!("{} raised: {e}", self.slot);
            self.failed = true;
        }
    }
}

/// The axes and their views as they are now.
fn ap_editor(handle: Handle, slot: &str) -> Option<AxisPairEditor> {
    let state = match host::try_call(handle, "ap_state", Vec::new()) {
        Ok(state) => state,
        Err(e) => {
            log::error!("{slot} raised: {e}");
            return None;
        }
    };
    let pair = |key: &str| {
        let list = state.get(key).cloned().unwrap_or(Value::Null);
        [ap_axis_of(&list[0]), ap_axis_of(&list[1])]
    };
    Some(AxisPairEditor::with_views(pair("axes"), pair("views")))
}

/// `firstAxis` / `secondAxis` read: the one view object, brought up to the axis.
fn ap_show(handle: Handle, address: usize, idx: usize, slot: &str) -> QVariant {
    let Some(mut editor) = ap_editor(handle, slot) else {
        return QVariant::default();
    };
    let outcome = editor.show(idx);
    if !outcome.effects.is_empty() {
        host::call(
            handle,
            slot,
            "ap_view_write",
            vec![json!(idx), ap_axis_json(editor.view(idx))],
        );
    }
    let mut sink = AxisSink {
        address,
        slot: slot.to_owned(),
        failed: false,
    };
    host::finish(handle, slot, outcome, &mut sink);
    let found = host::call(handle, slot, "ap_view_address", vec![json!(idx)]);
    qobject::editor_object_variant(usize::try_from(found.as_u64().unwrap_or(0)).unwrap_or(0))
}

/// `firstAxis = value` / `secondAxis = value`: a copy of the page's input.
fn ap_set(handle: Handle, address: usize, idx: usize, value: &QVariant, slot: &str) {
    let object = qobject::editor_variant_object(value);
    let fields = match host::try_call(handle, "ap_axis_of", vec![json!(object)]) {
        Ok(fields) => fields,
        Err(e) => {
            log::error!("{slot} raised: {e}");
            return;
        }
    };
    let Some(mut editor) = ap_editor(handle, slot) else {
        return;
    };
    let outcome = editor.set_axis(idx, ap_axis_of(&fields));
    if !outcome.effects.is_empty() {
        host::call(
            handle,
            slot,
            "ap_axis_write",
            vec![json!(idx), fields.clone()],
        );
    }
    let mut sink = AxisSink {
        address,
        slot: slot.to_owned(),
        failed: false,
    };
    host::finish(handle, slot, outcome, &mut sink);
}

/// Shows the instance `uuid` in this editor's place (`switch_instance`).
fn ap_switch(handle: Handle, address: usize, uuid: &str, slot: &str) {
    let facts = match host::try_call(handle, "ap_switch_facts", vec![json!(uuid)]) {
        Ok(facts) => facts,
        Err(e) => {
            log::error!("{slot} raised: {e}");
            return;
        }
    };
    let same = facts.get("same").and_then(Value::as_bool).unwrap_or(false);
    let used = facts.get("used").and_then(Value::as_bool).unwrap_or(false);
    let here = facts.get("here").map(ap_axis_of).unwrap_or_default();
    let seq = facts.get("seq").and_then(Value::as_i64).unwrap_or(0);
    let Some(mut editor) = ap_editor(handle, slot) else {
        return;
    };
    let before = [editor.axis(1).clone(), editor.axis(2).clone()];
    let outcome = editor.switch_instance(uuid, same, used, &here, seq);
    // This input comes off the instance left behind before the picked one is looked up.
    for idx in 1..=2 {
        if editor.axis(idx) != &before[idx - 1] {
            host::call(
                handle,
                slot,
                "ap_axis_write",
                vec![json!(idx), ap_axis_json(editor.axis(idx))],
            );
        }
    }
    let mut sink = AxisSink {
        address,
        slot: slot.to_owned(),
        failed: false,
    };
    host::finish(handle, slot, outcome, &mut sink);
}

/// "+": always a new instance, then shown as when picked from the list.
fn ap_new(handle: Handle, address: usize, slot: &str) {
    match host::try_call(handle, "ap_new_instance", Vec::new()) {
        Ok(Value::String(id)) => ap_switch(handle, address, &id, slot),
        Ok(_) => {}
        Err(e) => log::error!("{slot} raised: {e}"),
    }
}

/// A list the editor hands QML (a Python selection model owned by the editor).
fn ap_list(handle: Handle, name: &str, slot: &str) -> QVariant {
    let found = host::call(handle, slot, name, Vec::new());
    qobject::editor_object_variant(usize::try_from(found.as_u64().unwrap_or(0)).unwrap_or(0))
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
        ap_list(self.handle(), "ap_operation_list", "operationList")
    }

    fn merge_action_list_get(&self) -> QVariant {
        ap_list(self.handle(), "ap_pick_list", "mergeActionList")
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

    fn merge_action_get(&self) -> QString {
        text_of(&host::base_get(self.handle(), BaseProp::Id))
    }

    fn merge_action_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        ap_switch(self.handle(), address, &value.to_string(), "mergeAction");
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

    fn new_merge_axis(self: Pin<&mut Self>) {
        let address = self.rust().address;
        ap_new(self.handle(), address, "newMergeAxis");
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
    fn new_deadzone(self: Pin<&mut Self>) {
        let address = self.rust().address;
        ap_new(self.handle(), address, "newDeadzone");
    }

    fn deadzone_action_list_get(&self) -> QVariant {
        ap_list(self.handle(), "ap_pick_list", "deadzoneActionList")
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

    fn deadzone_get(&self) -> QString {
        text_of(&host::base_get(self.handle(), BaseProp::Id))
    }

    fn deadzone_set(self: Pin<&mut Self>, value: &QString) {
        let address = self.rust().address;
        ap_switch(self.handle(), address, &value.to_string(), "deadzone");
    }
}
