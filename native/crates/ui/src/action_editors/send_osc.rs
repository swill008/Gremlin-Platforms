// SPDX-License-Identifier: GPL-3.0-only

//! `SendOscModel` (`action_plugins/send_osc/model.py`): the target, address, values and the
//! input range of one Send OSC action. The OSC address check is core's
//! ([`gremlin_core::osc::check`]); the targets (the device file's list) are passed in.

use gremlin_core::osc;
use gremlin_core::py_repr::float_repr;
use serde_json::{json, Value};

use super::{Effect, Outcome, SlotError};

/// `osc_output.REPLY`.
pub const REPLY: &str = "reply";
const VALUE_TYPES: [&str; 5] = ["auto", "int", "float", "bool", "text"];
const FIXED: &str = "fixed";
const INPUT: &str = "input";

/// One OSC output target of the device file.
#[derive(Clone, Debug, PartialEq)]
pub struct Target {
    pub id: String,
    pub name: String,
    pub host: String,
    pub port: String,
}

/// One value row: `{source, value, type}`, all text.
#[derive(Clone, Debug, PartialEq)]
pub struct ValueRow {
    pub source: String,
    pub value: String,
    pub kind: String,
}

impl ValueRow {
    /// The row as the dict Python hands QML.
    pub fn json(&self) -> Value {
        json!({"source": self.source, "value": self.value, "type": self.kind})
    }
}

/// `clean_values` of one row's fields (all text here): the source is `input` or `fixed`,
/// the type one of the known types or `auto`.
fn clean(source: &str, value: &str, kind: &str) -> ValueRow {
    let kind = if kind.is_empty() { "auto" } else { kind };
    ValueRow {
        source: if source == INPUT { INPUT } else { FIXED }.to_owned(),
        value: value.to_owned(),
        kind: if VALUE_TYPES.contains(&kind) {
            kind.to_owned()
        } else {
            "auto".to_owned()
        },
    }
}

/// The editor of one Send OSC action.
pub struct SendOscEditor {
    target: String,
    target_name: String,
    address: String,
    values: Vec<ValueRow>,
    input_min: f64,
    input_max: f64,
    out: Vec<Effect>,
}

impl SendOscEditor {
    pub fn new(
        target: String,
        target_name: String,
        address: String,
        values: Vec<ValueRow>,
        input_min: f64,
        input_max: f64,
    ) -> Self {
        SendOscEditor {
            target,
            target_name,
            address,
            values,
            input_min,
            input_max,
            out: Vec::new(),
        }
    }

    pub fn target(&self) -> &str {
        &self.target
    }

    pub fn target_name(&self) -> &str {
        &self.target_name
    }

    pub fn address(&self) -> &str {
        &self.address
    }

    pub fn values(&self) -> &[ValueRow] {
        &self.values
    }

    pub fn input_min(&self) -> f64 {
        self.input_min
    }

    pub fn input_max(&self) -> f64 {
        self.input_max
    }

    /// `addressError`: why the address can't be sent to; "" when it can.
    pub fn address_error(&self) -> String {
        osc::check(self.address.trim(), false)
    }

    fn run<T>(&mut self, f: impl FnOnce(&mut Self) -> Result<T, SlotError>) -> Outcome<T> {
        self.out.clear();
        let result = f(self);
        Outcome {
            effects: std::mem::take(&mut self.out),
            result,
        }
    }

    /// A signal that notifies a property: the program's notice, then the listeners.
    fn emit(&mut self, name: &'static str) {
        self.out.push(Effect::ActionsChanged);
        self.out.push(Effect::Signal(name));
    }

    /// `refresh_target_name(targets)`: takes the target's current name when its id is still
    /// a target; a missing target keeps its saved name.
    fn refresh_target_name(&mut self, targets: &[Target]) {
        if self.target == REPLY {
            return;
        }
        if let Some(t) = targets.iter().find(|t| t.id == self.target) {
            if t.name != self.target_name {
                self.target_name = t.name.clone();
                self.out.push(Effect::EditNoted);
            }
        }
    }

    /// `_targets_changed()`: the target list changed.
    pub fn targets_changed(&mut self, targets: &[Target]) -> Outcome {
        self.run(|s| {
            s.refresh_target_name(targets);
            s.emit("targetChanged");
            Ok(())
        })
    }

    /// `targetChoices`: [{id, name}] of every target, then "Reply to sender"; a missing
    /// target last by its saved name. Reading refreshes the saved name (a counted edit when
    /// the name changes, so the outcome carries it).
    pub fn target_choices(&mut self, targets: &[Target]) -> Outcome<Vec<Value>> {
        self.run(|s| Ok(s.choices(targets)))
    }

    fn choices(&mut self, targets: &[Target]) -> Vec<Value> {
        self.refresh_target_name(targets);
        let mut choices = Vec::new();
        for t in targets {
            let name = if t.name.is_empty() { "Target" } else { &t.name };
            choices.push(json!({"id": t.id, "name": format!("{name} ({}:{})", t.host, t.port)}));
        }
        choices.push(json!({"id": REPLY, "name": "Reply to sender"}));
        if !choices.iter().any(|c| c["id"] == self.target.as_str()) {
            let name = if self.target_name.is_empty() {
                "Missing target"
            } else {
                &self.target_name
            };
            choices.push(json!({"id": self.target, "name": name}));
        }
        choices
    }

    /// `target = value` (the data's setter clears the saved name and takes the current
    /// one from `targets`).
    pub fn set_target(&mut self, value: &str, targets: &[Target]) -> Outcome {
        self.run(|s| {
            if value != s.target {
                // `_target` and the saved name are `EditNoted` attributes: the id changes,
                // the name is cleared (a change only when there was one).
                s.target = value.to_owned();
                s.out.push(Effect::EditNoted);
                if !s.target_name.is_empty() {
                    s.out.push(Effect::EditNoted);
                }
                s.target_name.clear();
                s.refresh_target_name(targets);
                s.emit("targetChanged");
                // The red warning only refreshes what the editor shows: no program notice.
                s.out.push(Effect::Signal("cantSendTextChanged"));
            }
            Ok(())
        })
    }

    /// `address = value`.
    pub fn set_address(&mut self, value: &str) -> Outcome {
        self.run(|s| {
            if value != s.address {
                s.address = value.to_owned();
                s.out.push(Effect::EditNoted);
                s.emit("addressChanged");
            }
            Ok(())
        })
    }

    fn put_values(&mut self, values: Vec<ValueRow>) {
        if values != self.values {
            self.values = values;
            self.out.push(Effect::EditNoted);
            self.emit("valuesChanged");
        }
    }

    /// `addValue()`.
    pub fn add_value(&mut self) -> Outcome {
        self.run(|s| {
            let mut values = s.values.clone();
            values.push(clean(FIXED, "1", "auto"));
            s.put_values(values);
            Ok(())
        })
    }

    /// `removeValue(index)`.
    pub fn remove_value(&mut self, index: i64) -> Outcome {
        self.run(|s| {
            if 0 <= index && (index as usize) < s.values.len() {
                let mut values = s.values.clone();
                values.remove(index as usize);
                s.put_values(values);
            }
            Ok(())
        })
    }

    /// `setValueField(index, field, text)`.
    pub fn set_value_field(&mut self, index: i64, field: &str, text: &str) -> Outcome {
        self.run(|s| {
            if 0 <= index && (index as usize) < s.values.len() {
                let mut values = s.values.clone();
                let row = &mut values[index as usize];
                let (mut source, mut value, mut kind) =
                    (row.source.clone(), row.value.clone(), row.kind.clone());
                match field {
                    "source" => source = text.to_owned(),
                    "value" => value = text.to_owned(),
                    "type" => kind = text.to_owned(),
                    _ => return Ok(()),
                }
                // Every row goes through `clean_values` again.
                let cleaned: Vec<ValueRow> = values
                    .iter()
                    .enumerate()
                    .map(|(i, r)| {
                        if i == index as usize {
                            clean(&source, &value, &kind)
                        } else {
                            clean(&r.source, &r.value, &r.kind)
                        }
                    })
                    .collect();
                s.put_values(cleaned);
            }
            Ok(())
        })
    }

    /// `inputMin = value`.
    pub fn set_input_min(&mut self, value: f64) -> Outcome {
        self.run(|s| {
            if value != s.input_min {
                s.input_min = value;
                s.out.push(Effect::EditNoted);
                s.emit("inputMinChanged");
            }
            Ok(())
        })
    }

    /// `inputMax = value`.
    pub fn set_input_max(&mut self, value: f64) -> Outcome {
        self.run(|s| {
            if value != s.input_max {
                s.input_max = value;
                s.out.push(Effect::EditNoted);
                s.emit("inputMaxChanged");
            }
            Ok(())
        })
    }

    /// The state in the golden files' text form.
    pub fn state(&self) -> Value {
        json!({
            "target": self.target,
            "target_name": self.target_name,
            "address": self.address,
            "addressError": self.address_error(),
            "values": self.values.iter().map(ValueRow::json).collect::<Vec<_>>(),
            "inputMin": float_repr(self.input_min),
            "inputMax": float_repr(self.input_max),
        })
    }
}

#[cfg(test)]
mod tests;
