// SPDX-License-Identifier: GPL-3.0-only

// Included into action_editor_models.rs (so the bridge sees the methods): hand-written
// editor models of group B (H24 part b step 6.2): Map to Keyboard, Send OSC
// and the two Axis Pair editors. The bridges are written by `gen_bridge.py` (kind
// `custom`); the rules are in `crate::action_editors::{map_to_keyboard, send_osc,
// axis_pair}`. Each call reads the data from Python, runs the rule with no borrow across
// a Python call, writes the changes back before anything is replayed, then replays the
// rule's effects in Python's order (see `action_editor_host`).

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
