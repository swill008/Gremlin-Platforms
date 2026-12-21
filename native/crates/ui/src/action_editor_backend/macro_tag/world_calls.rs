// SPDX-License-Identifier: GPL-3.0-only

//! Macro: the rules' lines that reach the world (config, notification, listener, OSC
//! recorder, identifier fields).

use super::*;

impl MacroTag {
    /// The rules' `config.set` line, `name=value`: a list of type names for
    /// "record-event-types" (`['axis', 'button']`), else `True` / `False`.
    pub fn config_set(&self, text: &str) -> Result<(), PyError> {
        let (name, value) = text.split_once('=').ok_or_else(|| {
            py_error(
                "ValueError",
                "not enough values to unpack (expected 2, got 1)",
            )
        })?;
        let value = if name == "record-event-types" {
            json!(literal_list(value)?)
        } else {
            json!(value == "True")
        };
        self.world.config_set(name, value);
        Ok(())
    }

    /// The rules' `showNotification` line, `title|text`.
    pub fn show_notification(&self, cx: &CallCx<'_>, text: &str) -> Result<(), PyError> {
        let (title, message) = text.split_once('|').ok_or_else(|| {
            py_error(
                "ValueError",
                "not enough values to unpack (expected 2, got 1)",
            )
        })?;
        cx.port()
            .send(gremlin_core::notices::Notice::ShowNotification {
                title: title.to_owned(),
                text: message.to_owned(),
            });
        Ok(())
    }

    /// The rules' `listener.connect` / `listener.disconnect` lines: the editor's listener
    /// to the input events of `kind`.
    pub fn listener(&self, cx: &CallCx<'_>, connect: bool, kind: &str) -> Result<(), PyError> {
        if !LISTENER_KINDS.contains(&kind) {
            return Err(py_error(
                "AttributeError",
                format!("'EventListener' object has no attribute '{kind}_event'"),
            ));
        }
        self.world.listener(connect, kind, cx.record.handle);
        Ok(())
    }

    /// `ident_fields`: the (type, id) of the Logical Device `InputIdentifier` at `address`
    /// (none for no object).
    pub fn ident_fields(&self, address: u64) -> Option<(String, i64)> {
        if address == 0 {
            return None;
        }
        self.world.identifier_fields(address)
    }

    /// The rules' `osc.add_recorder` / `osc.remove_recorder` lines.
    pub fn osc_recorder(&self, cx: &CallCx<'_>, add: bool) {
        self.world.osc_recorder(add, cx.record.handle);
    }
}

/// Python `ast.literal_eval` of a list of strings (`['axis', 'button']`).
pub(super) fn literal_list(text: &str) -> Result<Vec<String>, PyError> {
    let bad = || py_error("ValueError", "malformed node or string");
    let inner = text
        .trim()
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        .ok_or_else(bad)?;
    let mut out = Vec::new();
    for item in inner.split(',') {
        let item = item.trim();
        if item.is_empty() {
            continue;
        }
        let quoted = ['\'', '"']
            .iter()
            .find_map(|q| item.strip_prefix(*q).and_then(|t| t.strip_suffix(*q)))
            .ok_or_else(bad)?;
        out.push(quoted.to_owned());
    }
    Ok(out)
}
