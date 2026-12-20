// SPDX-License-Identifier: GPL-3.0-only

//! The JSON of the C interface (CONTRACT.md sections 2 and 3): what Gremlin sends to
//! `gremlin_plugin_call` and what comes back.
//!
//! Request `{"id": 17, "method": "list_commands", "args": {...}}`; reply
//! `{"id": 17, "ok": true, "result": {...}}` or
//! `{"id": 17, "ok": false, "error": {"code": "not_found", "text": "A sentence."}}`.

use std::path::Path;

use serde_json::{json, Map, Value};

use super::INTERFACE_VERSION;

/// A reply bigger than this is refused (a plugin must not fill the program's memory).
pub const MAX_REPLY_BYTES: usize = 8 * 1024 * 1024;
const MAX_METHOD: usize = 64;
const MAX_CODE: usize = 64;
const MAX_ERROR_TEXT: usize = 1000;
/// The methods only the program sends ([`Request::is_program_method`]).
pub const PROGRAM_METHODS: [&str; 5] = ["start", "stop", "tick", "files_changed", "event"];

/// One call into a plugin.
#[derive(Debug, Clone, PartialEq)]
pub struct Request {
    pub id: u64,
    pub method: String,
    pub args: Value,
}

impl Request {
    pub fn new(id: u64, method: &str, args: Value) -> Request {
        Request {
            id,
            method: method.to_string(),
            args,
        }
    }

    /// Gremlin's first call after loading: `start`.
    pub fn start(id: u64, data_folder: &Path, test_mode: bool, program_version: &str) -> Request {
        Request::new(
            id,
            "start",
            json!({
                "interface": INTERFACE_VERSION,
                "dataFolder": data_folder.display().to_string(),
                "testMode": test_mode,
                "programVersion": program_version,
            }),
        )
    }

    /// Gremlin's last call before `gremlin_plugin_shutdown`: `stop`, no arguments.
    pub fn stop(id: u64) -> Request {
        Request::new(id, "stop", json!({}))
    }

    /// The program's own methods (`start`, `stop`, `tick`, `files_changed`, `event`): only the
    /// program sends them; a plugin's window and `plugins.call` are refused (M5).
    pub fn is_program_method(method: &str) -> bool {
        PROGRAM_METHODS.contains(&method)
    }

    /// A method name is 1 to 64 of `a-z`, `0-9`, `_`.
    pub fn valid_method(method: &str) -> bool {
        !method.is_empty()
            && method.len() <= MAX_METHOD
            && method
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    }

    /// The JSON text to hand to the plugin. A method that isn't valid is an error (a window's
    /// mistake, not sent). Arguments that are not an object are sent as `{}`.
    pub fn to_json(&self) -> Result<String, String> {
        if !Self::valid_method(&self.method) {
            return Err(format!("\"{}\" is not a method name.", self.method));
        }
        let args = if self.args.is_object() {
            self.args.clone()
        } else {
            Value::Object(Map::new())
        };
        let value = json!({"id": self.id, "method": self.method, "args": args});
        serde_json::to_string(&value).map_err(|e| e.to_string())
    }
}

/// What a plugin says when a call fails.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PluginError {
    pub code: String,
    /// A plain sentence for the user.
    pub text: String,
}

/// A plugin's answer.
#[derive(Debug, Clone, PartialEq)]
pub struct Reply {
    pub id: u64,
    pub outcome: Result<Value, PluginError>,
}

impl Reply {
    pub fn ok(id: u64, result: Value) -> Reply {
        Reply {
            id,
            outcome: Ok(result),
        }
    }

    pub fn error(id: u64, code: &str, text: &str) -> Reply {
        Reply {
            id,
            outcome: Err(PluginError {
                code: code.to_string(),
                text: text.to_string(),
            }),
        }
    }

    /// The answer Gremlin gives the window when a call ran out of time.
    pub fn timeout(id: u64) -> Reply {
        Reply::error(id, "timeout", "The plugin did not answer in time.")
    }

    /// Reads a reply. Strict about the shape; `expected_id`, when given, must match.
    pub fn parse(text: &str, expected_id: Option<u64>) -> Result<Reply, String> {
        if text.len() > MAX_REPLY_BYTES {
            return Err("The plugin's answer is too big.".to_string());
        }
        let value: Value = serde_json::from_str(text)
            .map_err(|e| format!("The plugin's answer is not valid JSON: {e}."))?;
        let Some(obj) = value.as_object() else {
            return Err("The plugin's answer is not a JSON object.".to_string());
        };
        let id = obj
            .get("id")
            .and_then(Value::as_u64)
            .ok_or("The plugin's answer has no request id.")?;
        if let Some(want) = expected_id {
            if id != want {
                return Err(format!(
                    "The plugin answered request {id}, not request {want}."
                ));
            }
        }
        let ok = obj
            .get("ok")
            .and_then(Value::as_bool)
            .ok_or("The plugin's answer has no \"ok\".")?;
        if ok {
            let result = obj.get("result").cloned().unwrap_or(Value::Null);
            return Ok(Reply::ok(id, result));
        }
        let Some(err) = obj.get("error").and_then(Value::as_object) else {
            return Err("The plugin's failed answer has no \"error\".".to_string());
        };
        let code = err
            .get("code")
            .and_then(Value::as_str)
            .ok_or("The plugin's \"error\" has no \"code\".")?;
        if code.is_empty() || code.len() > MAX_CODE {
            return Err("The plugin's error code is not usable.".to_string());
        }
        let text = err
            .get("text")
            .and_then(Value::as_str)
            .unwrap_or("The plugin could not do this.");
        let text: String = text.chars().take(MAX_ERROR_TEXT).collect();
        Ok(Reply::error(id, code, &text))
    }

    /// The reply as the window's `answered` signal carries it (the same shape the plugin
    /// sends).
    pub fn to_json(&self) -> String {
        let value = match &self.outcome {
            Ok(result) => json!({"id": self.id, "ok": true, "result": result}),
            Err(e) => json!({
                "id": self.id, "ok": false,
                "error": {"code": e.code, "text": e.text}
            }),
        };
        serde_json::to_string(&value).unwrap_or_default()
    }

    pub fn is_ok(&self) -> bool {
        self.outcome.is_ok()
    }
}
