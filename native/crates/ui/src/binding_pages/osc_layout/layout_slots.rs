// SPDX-License-Identifier: GPL-3.0-only

//! The OSC page's slots on [`ControlLayout`]: live line, Patterns, Send Test and Edit Settings.

use gremlin_core::event::InputType;
use gremlin_core::pytext;
use serde_json::{json, Map, Value};

use super::backend::OscBackend;
use super::page::OscPage;
use super::text::{arg_text, feedback_id, is_axis_input, live_line, obj};
use crate::binding_pages::control_layout::{parent_key, ControlLayout, Link, Page, Res};
use crate::osc_feedback_window as fw;
use crate::osc_feedback_window::Arg;

impl<B: OscBackend> ControlLayout<OscPage<B>> {
    // --- Slots.

    /// `liveLine(uid)`: the live value and last seen at the right end of the input's row
    /// (S141); "" for a uid OSC doesn't have.
    pub fn live_line(&self, uid: &str) -> String {
        let b = &self.page.b;
        b.inputs()
            .iter()
            .find(|r| r.uid == uid)
            .map_or_else(String::new, |row| {
                live_line(row, b.live(uid).as_ref(), b.now())
            })
    }

    pub fn key_of_uid(&self, uid: &str) -> String {
        self.page
            .b
            .inputs()
            .iter()
            .find(|r| r.uid == uid)
            .map_or_else(String::new, |r| parent_key(r.input_type, r.input_id))
    }

    pub fn address_of(&self, key: &str) -> String {
        self.row_of_key(key).map_or_else(String::new, |r| r.label)
    }

    pub fn kind_of(&self, key: &str) -> String {
        let page = &self.page;
        match crate::binding_pages::control_layout::parse_parent_with(key, || {
            page.event(&crate::binding_pages::control_layout::invalid_type_log());
        }) {
            None => String::new(),
            Some((kind, _)) => if kind == InputType::JoystickAxis {
                "axis"
            } else {
                "button"
            }
            .to_owned(),
        }
    }

    /// `sendTest`: Send Test Press / Send Test Value (S145). A press is let go after the
    /// input's delay.
    pub fn send_test(&mut self, key: &str, kind: &str, value: f64) -> bool {
        let Some(row) = self.row_of_key(key) else {
            return false;
        };
        if kind == "value" {
            let sent = self.page.b.send_test(&row.uid, "value", Some(value));
            // The runtime's `liveChanged` ran its handler inside the call.
            self.drain_notices();
            return sent;
        }
        if kind != "press" && kind != "release" {
            return false;
        }
        let fired = self.page.b.send_test(&row.uid, kind, None);
        self.drain_notices();
        if kind == "press" {
            let b = &self.page.b;
            let delay = row.delay_ms.unwrap_or_else(|| b.release_delay_ms());
            b.schedule_release(&row.uid, delay.max(1));
        }
        fired
    }

    /// `changeAddress`: "" or the error to show.
    pub fn change_address(&mut self, key: &str, address: &str) -> Res<String> {
        let Some(row) = self.row_of_key(key) else {
            return Ok("That input isn't there anymore.".to_owned());
        };
        let (uid, old) = (row.uid.clone(), row.label.clone());
        let mut error: Option<String> = None;
        let done = self.apply_engine(&format!("Change Address of {old}"), |e| {
            error = Some(
                e.page
                    .b
                    .update_settings(&uid, &json!({ "address": address })),
            );
            e.drain_notices();
            Ok(Vec::new())
        })?;
        if !done {
            return Ok("The profile is running, so this can't change. Stop it first.".to_owned());
        }
        Ok(error.unwrap_or_default())
    }

    /// `editSettingsFor`: the shared values; a setting that differs is "" and named in "mixed".
    pub fn edit_settings_for(&self, keys: &[String]) -> Value {
        let rows = self.rows_for(keys);
        let b = &self.page.b;
        let mut out = Map::new();
        out.insert("count".into(), json!(rows.len()));
        out.insert(
            "keys".into(),
            json!(rows
                .iter()
                .map(|r| parent_key(r.input_type, r.input_id))
                .collect::<Vec<_>>()),
        );
        out.insert(
            "address".into(),
            json!(if rows.len() == 1 {
                rows[0].label.clone()
            } else {
                String::new()
            }),
        );
        out.insert(
            "locked".into(),
            json!(rows.iter().any(|r| b.has_actions(&r.uid))),
        );
        let mut mixed: Vec<Value> = Vec::new();
        let settings: Vec<Value> = rows.iter().map(|r| b.settings_of(&r.uid)).collect();
        let shaping =
            !rows.is_empty() && rows.iter().all(|r| is_axis_input(&r.mode, &r.enc_output));
        out.insert("shaping".into(), json!(shaping));
        let mut names = b.setting_keys();
        if shaping {
            names.extend(b.shaping_keys());
        }
        for name in names {
            let values: Vec<Value> = settings
                .iter()
                .map(|s| s.get(&name).cloned().unwrap_or(Value::Null))
                .collect();
            if !values.is_empty()
                && values
                    .iter()
                    .all(|v| gremlin_core::json_value::py_eq(v, &values[0]))
            {
                out.insert(name, values[0].clone());
            } else {
                out.insert(name.clone(), json!(""));
                if !values.is_empty() {
                    mixed.push(json!(name));
                }
            }
        }
        out.insert("mixed".into(), Value::Array(mixed));
        Value::Object(out)
    }

    /// `applySettings`: only the given settings, to each input, as one Undo step; "" or a line
    /// per refused input.
    pub fn apply_settings(&mut self, keys: &[String], changed: &Value) -> Res<String> {
        let rows = self.rows_for(keys);
        if rows.is_empty() {
            return Ok("Those inputs aren't there anymore.".to_owned());
        }
        let mut src = obj(changed);
        if rows.len() > 1 {
            src.remove("address");
        }
        let src = Value::Object(src);
        let targets: Vec<(String, String)> = rows
            .iter()
            .map(|r| (r.uid.clone(), r.label.clone()))
            .collect();
        let mut refused: Vec<String> = Vec::new();
        let label = if targets.len() == 1 {
            format!("Edit Settings of {}", targets[0].1)
        } else {
            format!("Edit Settings of {} inputs", targets.len())
        };
        let done = self.apply_engine(&label, |e| {
            for (uid, address) in &targets {
                let why = e.page.b.update_settings(uid, &src);
                e.drain_notices();
                if !why.is_empty() {
                    refused.push(format!("{address}: {why}"));
                }
            }
            Ok(Vec::new())
        })?;
        if !done {
            return Ok("The profile is running, so this can't change. Stop it first.".to_owned());
        }
        Ok(refused.join("\n"))
    }

    /// `setInverted`: the parent row's Invert check box (S161), one Undo step.
    pub fn set_inverted(&mut self, key: &str, on: bool) -> Res<bool> {
        let Some(row) = self.row_of_key(key) else {
            return Ok(false);
        };
        if !is_axis_input(&row.mode, &row.enc_output) {
            return Ok(false);
        }
        if row.invert == on {
            return Ok(true);
        }
        let (uid, address) = (row.uid.clone(), row.label.clone());
        let mut error = String::new();
        let state = if on { "On" } else { "Off" };
        let done = self.apply_engine(&format!("Turn Invert {state} \u{b7} {address}"), |e| {
            error = e.page.b.update_settings(&uid, &json!({ "invert": on }));
            e.drain_notices();
            Ok(Vec::new())
        })?;
        Ok(done && error.is_empty())
    }

    /// `copyForCompanion`: the text, also put on the clipboard.
    pub fn copy_for_companion(&mut self, key: &str) -> String {
        let Some(row) = self.row_of_key(key) else {
            return String::new();
        };
        let text = self.page.b.companion_text(&row.uid);
        self.page.b.copy_text(&text);
        text
    }

    /// `clearAll`: every input and its actions, one Undo step.
    pub fn clear_all(&mut self) -> Res<()> {
        let items = self.page.ordered();
        if items.is_empty() {
            return Ok(());
        }
        let mode = self.mode().to_owned();
        self.apply("Clear all inputs", |page| {
            let mut links: Vec<Link> = Vec::new();
            for item in &items {
                if page.exists(&item.identifier) {
                    links.extend(page.delete_parent(item, &mode)?);
                }
            }
            Ok(links)
        })?;
        Ok(())
    }

    /// `setPatternsOnly`: Find's "Patterns" tick.
    pub fn set_patterns_only(&mut self, on: bool) {
        self.page.patterns_only = on;
        self.rebuild();
    }

    /// `matchesSeen`.
    pub fn matches_seen(&self, address: &str) -> i64 {
        self.page.b.seen_matching(address, None).len() as i64
    }

    /// `addressError`: why an input address is refused ("" when it's fine).
    pub fn address_error(&self, address: &Arg) -> String {
        let text = arg_text(address);
        self.page.b.address_error(pytext::strip(&text))
    }

    pub fn is_feedback_key(&self, key: &str) -> bool {
        !feedback_id(key).is_empty()
    }
}
