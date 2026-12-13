// SPDX-License-Identifier: GPL-3.0-only

//! The Logical Device's controls for a script's `LogicalDeviceVariable` (Python
//! `LogicalDevice()`): `value` and `is_missing` look the control up by its permanent id or the
//! number last known, and the constructor starts from the first control of the variable's
//! types (a new one when there is none). Over the program's one `LogicalDeviceRows`.

use std::sync::Arc;

use gremlin_core::event::{HatDirection, InputType, InputValue};
use gremlin_core::logical_device::LogicalDeviceRows;
use gremlin_core::logical_rows::{Ident, LogicalRow, LogicalRows, Ref};
use gremlin_scripting::{LogicalInput, LogicalInputs, LogicalState};

/// Where the rows are read and edited (the owner's `read` and `edit`).
pub trait RowsAccess: Send + Sync {
    fn read<R>(&self, f: impl FnOnce(&LogicalRows) -> R) -> R;
    fn edit<R>(&self, f: impl FnOnce(&mut LogicalRows) -> R) -> R;
}

impl RowsAccess for LogicalDeviceRows {
    fn read<R>(&self, f: impl FnOnce(&LogicalRows) -> R) -> R {
        LogicalDeviceRows::read(self, f)
    }
    fn edit<R>(&self, f: impl FnOnce(&mut LogicalRows) -> R) -> R {
        LogicalDeviceRows::edit(self, f)
    }
}

/// The Logical Device's controls as the scripts see them.
pub struct AppLogicalInputs<S: RowsAccess>(pub Arc<S>);

/// The `InputType` member name a script sees.
fn member(input_type: InputType) -> &'static str {
    match input_type {
        InputType::JoystickAxis => "JoystickAxis",
        InputType::JoystickButton => "JoystickButton",
        InputType::JoystickHat => "JoystickHat",
        InputType::Keyboard => "Keyboard",
        InputType::Mouse => "Mouse",
        InputType::VirtualButton => "VirtualButton",
        InputType::Invalid => "Invalid",
    }
}

fn type_of(member_name: &str) -> Option<InputType> {
    [
        InputType::JoystickAxis,
        InputType::JoystickButton,
        InputType::JoystickHat,
    ]
    .into_iter()
    .find(|kind| member(*kind) == member_name)
}

/// One control as the script sees it, with its value now.
fn shown(rows: &LogicalRows, row: &LogicalRow) -> LogicalInput {
    let state = match rows.value(Ref::Ident(row.ident())) {
        Ok(InputValue::Axis(value)) => LogicalState::Axis(value),
        Ok(InputValue::Button(pressed)) => LogicalState::Button(pressed),
        Ok(InputValue::Hat(direction)) => {
            let (x, y) = direction.xy();
            LogicalState::Hat(x, y)
        }
        Err(_) => match row.kind {
            InputType::JoystickAxis => LogicalState::Axis(0.0),
            InputType::JoystickButton => LogicalState::Button(false),
            _ => {
                let (x, y) = HatDirection::Center.xy();
                LogicalState::Hat(x, y)
            }
        },
    };
    LogicalInput {
        uid: row.uid.clone(),
        input_type: member(row.kind).to_owned(),
        input_id: row.id,
        label: row.label.clone(),
        user_label: row.user_label.clone(),
        group: row.group.clone(),
        hide_system: row.hide_system,
        state,
    }
}

impl<S: RowsAccess> LogicalInputs for AppLogicalInputs<S> {
    fn by_uid(&self, uid: &str) -> Option<LogicalInput> {
        self.0
            .read(|rows| rows.by_uid(uid).map(|row| shown(rows, row)))
    }

    fn by_identifier(&self, input_type: &str, input_id: i64) -> Option<LogicalInput> {
        let kind = type_of(input_type)?;
        self.0.read(|rows| {
            rows.get(Ref::Ident(Ident::new(kind, input_id)))
                .ok()
                .map(|row| shown(rows, row))
        })
    }

    fn first_or_create(&self, types: &[String]) -> Option<LogicalInput> {
        let kinds: Vec<InputType> = types.iter().filter_map(|name| type_of(name)).collect();
        if kinds.is_empty() {
            return None;
        }
        let first = self.0.read(|rows| {
            rows.inputs_of_type(&kinds)
                .first()
                .map(|row| shown(rows, row))
        });
        if first.is_some() {
            return first;
        }
        let kind = kinds[0];
        // `LogicalDevice().create(valid_types[0])`: a refusal leaves the variable without one.
        self.0.edit(|rows| {
            rows.create(kind, None, None, "", "", None)
                .ok()
                .map(|row| shown(rows, &row))
        })
    }
}

#[cfg(test)]
mod tests;
