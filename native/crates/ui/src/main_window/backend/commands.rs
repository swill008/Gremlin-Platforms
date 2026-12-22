// SPDX-License-Identifier: GPL-3.0-only

//! The main window's menu commands (13 S17, S25, S27).

use super::*;

impl BackendRules {
    /// `_commands_not_ready`: the control API's answer while Main.qml hasn't handed over its
    /// menu commands yet.
    fn commands_not_ready() -> MainError {
        MainError::call("The menu commands aren't ready yet.", "not_ready")
    }

    /// `_command_bridge`: both functions handed over and callable.
    pub fn command_bridge(&self, host: &mut dyn BackendHost) -> bool {
        if !self.command_list_set.get() || !self.command_run_set.get() {
            return false;
        }
        host.js_callable("list") && host.js_callable("run")
    }

    /// `command_list()`: [{id, text, group, window}] in menu order.
    pub fn command_list(&self, host: &mut dyn BackendHost) -> Result<Vec<CommandRow>, MainError> {
        host.assert_main("Backend.command_list");
        if !self.command_bridge(host) {
            return Err(Self::commands_not_ready());
        }
        let value = host.js_call_list();
        let rows = if value.is_error { None } else { value.variant };
        let Some(Value::Array(rows)) = rows else {
            return Ok(Vec::new());
        };
        let mut out = Vec::new();
        for row in rows {
            let Value::Object(row) = row else { continue };
            if !row.get("id").is_some_and(py_truthy) {
                continue;
            }
            let text = |key: &str| value_str(row.get(key).unwrap_or(&Value::String(String::new())));
            out.push(CommandRow {
                id: text("id"),
                text: text("text"),
                group: text("group"),
                window: row.get("window").is_some_and(py_truthy),
            });
        }
        Ok(out)
    }

    /// `run_command_id(command_id)`: runs a menu command by its id; false when it can't be
    /// used now.
    pub fn run_command_id(
        &self,
        host: &mut dyn BackendHost,
        command_id: &str,
    ) -> Result<bool, MainError> {
        host.assert_main("Backend.run_command_id");
        if !self.command_bridge(host) {
            return Err(Self::commands_not_ready());
        }
        // Only the control API reaches here (the menus and shortcuts call the command list
        // in QML): it is not the user, so no USER line (01 S227).
        let _api = gremlin_core::trace_user::api_scope();
        let value = host.js_call_run(command_id);
        if value.is_error {
            let text = value.text.trim().trim_end_matches('.').to_owned();
            return Err(MainError::call(
                &format!("The command '{command_id}' failed: {text}."),
                "failed",
            ));
        }
        Ok(value.bool_value)
    }

    /// What `register_api_calls` registers: (call, summary).
    #[cfg(test)]
    pub fn api_calls() -> [(&'static str, &'static str); 2] {
        [
            (
                "commands",
                "The main window's menu commands: id, text and group.",
            ),
            (
                "command.run",
                "Runs a main window menu command by its id, as the menus do.",
            ),
        ]
    }

    /// The control API call `command.run` {id}: an id that isn't a main window command is an
    /// error; a known one that can't be used now answers ran false.
    pub fn api_command_run(
        &self,
        host: &mut dyn BackendHost,
        args: Option<&Value>,
    ) -> Result<bool, MainError> {
        let id = args
            .and_then(|a| a.get("id"))
            .filter(|v| py_truthy(v))
            .map(value_str)
            .unwrap_or_default();
        let command_id = id.trim().to_owned();
        if command_id.is_empty() {
            return Err(MainError::call("command.run needs id.", "bad_args"));
        }
        let known: Vec<String> = self.command_list(host)?.into_iter().map(|r| r.id).collect();
        if !known.contains(&command_id) {
            return Err(MainError::call(
                &format!("No command called '{command_id}'."),
                "not_found",
            ));
        }
        self.run_command_id(host, &command_id)
    }
}
