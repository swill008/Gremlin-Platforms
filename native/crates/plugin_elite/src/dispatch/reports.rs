// SPDX-License-Identifier: GPL-3.0-only
//! The reading reports over a set: `compare`, `recommend` and `in_use`.

use super::{area_index, err, text_arg, Cache, Plugin, PluginError, Res};
use crate::binds::Command;
use crate::commands::AREAS;
use crate::hardware;
use crate::offer;
use crate::{compare, in_use, recommend};
use serde_json::Value;

impl Plugin {
    /// `compare {left, right, area, onlyDifferent}` -> the Library Diff shape.
    pub(super) fn compare(&self, args: &Value) -> Res {
        let idx = area_index(text_arg(args, "area").unwrap_or(""))?;
        let order = self.order()?;
        let side = |key: &str| -> Result<Vec<compare::Row>, PluginError> {
            let set = self.set_named(text_arg(args, key).unwrap_or(""))?;
            let mut cache = Cache::new();
            let (_, items) = self.area_commands(&set, idx, &mut cache)?;
            Ok(items
                .iter()
                .map(|(_, info, cmd)| {
                    let text: Vec<String> = cmd
                        .bound_slots()
                        .iter()
                        .map(|(_, s)| hardware::their_slot_text(s, &order))
                        .collect();
                    (info.clone(), text.join(", "))
                })
                .collect())
        };
        let left = side("left")?;
        let right = side("right")?;
        let only = args
            .get("onlyDifferent")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Ok(compare::compare(AREAS[idx].0, &left, &right, only))
    }

    /// `recommend {command, stick, facts, keybinds?, taken?}` -> `{items:[...]}`.
    pub(super) fn recommend(&self, args: &Value) -> Res {
        let Some(command) = text_arg(args, "command") else {
            return Err(err("bad_request", "recommend needs a command."));
        };
        let stick = recommend::Stick::from_json(args.get("stick").unwrap_or(&Value::Null));
        let list = |k: &str| {
            args.get(k)
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
        };
        let (facts, taken) = (list("facts"), list("taken"));
        let order = self.order()?;
        let sends = self
            .set_of(args)
            .ok()
            .and_then(|set| {
                self.all_commands(&set)
                    .into_iter()
                    .find(|(i, _)| i.id == command)
            })
            .and_then(|(_, cmd)| offer::plan_command(&cmd, &order).ok())
            .map(|plan| recommend::sends_of_actions(&plan.actions()))
            .unwrap_or_default();
        Ok(recommend::recommend(
            command, &stick, &facts, &sends, &taken,
        ))
    }

    /// `in_use {control, area, command, keybinds}` -> `{used:[{command, name, area, control}]}`.
    pub(super) fn in_use(&self, args: &Value) -> Res {
        let control = args.get("control").cloned().unwrap_or(Value::Null);
        let area = text_arg(args, "area").unwrap_or("");
        if !area.is_empty() {
            area_index(area)?;
        }
        let except = text_arg(args, "command").unwrap_or("");
        let order = self.order()?;
        let set = self.set_of(args)?;
        let all = self.all_commands(&set);
        let commands: Vec<&Command> = all.iter().map(|(_, c)| c).collect();
        let mappings = hardware::read_mappings(&self.schemes_dirs());
        Ok(in_use::in_use(
            &control, area, except, &commands, &order, &mappings,
        ))
    }
}
