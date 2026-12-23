// SPDX-License-Identifier: GPL-3.0-only

//! The one action list (13 S118-S123).

use super::*;

#[cfg(test)]
mod tests;

impl BackendRules {
    /// The control API's answer while Main.qml hasn't handed over the action list yet.
    fn actions_not_ready() -> MainError {
        MainError::call("The window actions aren't ready yet.", "not_ready")
    }

    /// `action_bridge`: both functions handed over and callable.
    pub fn action_bridge(&self, js: &mut dyn ActionJs) -> bool {
        if !self.action_list_set.get() || !self.action_run_set.get() {
            return false;
        }
        js.callable("action_list") && js.callable("action_run")
    }

    /// A text argument, trimmed ("" when absent); `bad_args` when it is there but not text.
    fn text_of(args: Option<&Value>, key: &str, call: &str) -> Result<String, MainError> {
        match args.and_then(|a| a.get(key)) {
            None | Some(Value::Null) => Ok(String::new()),
            Some(Value::String(s)) => Ok(s.trim().to_owned()),
            Some(_) => Err(MainError::call(
                &format!("{call}: '{key}' must be text."),
                "bad_args",
            )),
        }
    }

    /// The bridge function called with the request, once the bridge is handed over. Both
    /// calls are the control API's, not the user's (`action.list` opens a closed window by
    /// running its command): no USER line while they run (01 S227).
    pub(super) fn call_js(
        &self,
        js: &mut dyn ActionJs,
        which: &str,
        request: &Value,
    ) -> Result<JsResult, MainError> {
        if !self.action_bridge(js) {
            return Err(Self::actions_not_ready());
        }
        let _api = gremlin_core::trace_user::api_scope();
        Ok(js.call(which, &request.to_string()))
    }

    /// One bridge call: the JSON answer, or the `{error, code}` it gave as a call error.
    fn action_call(
        &self,
        host: &mut dyn BackendHost,
        js: &mut dyn ActionJs,
        which: &str,
        request: &Value,
    ) -> Result<Value, MainError> {
        host.assert_main(if which == "action_list" {
            "Backend.api_action_list"
        } else {
            "Backend.api_action_run"
        });
        let result = self.call_js(js, which, request)?;
        if result.is_error {
            let text = result.text.trim().trim_end_matches('.').to_owned();
            return Err(MainError::call(
                &format!("The window actions failed: {text}."),
                "failed",
            ));
        }
        let text = match &result.variant {
            Some(Value::String(s)) => s.clone(),
            _ => result.text.clone(),
        };
        let answer: Value = serde_json::from_str(&text).map_err(|_| {
            MainError::call(
                "The window actions gave an answer that isn't JSON.",
                "failed",
            )
        })?;
        if let Some(error) = answer.get("error").filter(|e| !e.is_null()) {
            let code = answer
                .get("code")
                .and_then(Value::as_str)
                .filter(|c| !c.is_empty())
                .unwrap_or("failed");
            return Err(MainError::call(&value_str(error), code));
        }
        if !answer.is_object() {
            return Err(MainError::call(
                "The window actions gave an answer that isn't an object.",
                "failed",
            ));
        }
        Ok(answer)
    }

    /// The control API call `action.list` {window, page?} (S118, S119, S121): the window's
    /// actions as records; a closed window is opened first by the QML side.
    pub fn api_action_list(
        &self,
        host: &mut dyn BackendHost,
        js: &mut dyn ActionJs,
        args: Option<&Value>,
    ) -> Result<Value, MainError> {
        let window = Self::text_of(args, "window", "action.list")?;
        if window.is_empty() {
            return Err(MainError::call("action.list needs window.", "bad_args"));
        }
        let page = Self::text_of(args, "page", "action.list")?;
        let request = serde_json::json!({ "window": window, "page": page });
        self.action_call(host, js, "action_list", &request)
    }

    /// The control API call `action.run` {window, action, args?, confirm?} (S118, S121-S123):
    /// `{ran: true, result?, asked?, answered?}` or `{ran: false, reason}`; an unknown id is
    /// `not_found`, wrong arguments `bad_args` (checked against the record by the QML side).
    pub fn api_action_run(
        &self,
        host: &mut dyn BackendHost,
        js: &mut dyn ActionJs,
        args: Option<&Value>,
    ) -> Result<Value, MainError> {
        let window = Self::text_of(args, "window", "action.run")?;
        let action = Self::text_of(args, "action", "action.run")?;
        if window.is_empty() || action.is_empty() {
            return Err(MainError::call(
                "action.run needs window and action.",
                "bad_args",
            ));
        }
        let given = match args.and_then(|a| a.get("args")) {
            None | Some(Value::Null) => Value::Object(serde_json::Map::new()),
            Some(v @ Value::Object(_)) => v.clone(),
            Some(_) => {
                return Err(MainError::call(
                    "action.run: 'args' must be an object, e.g. {\"row\": \"Button 5\"}.",
                    "bad_args",
                ))
            }
        };
        let confirm = match args.and_then(|a| a.get("confirm")) {
            None | Some(Value::Null) => false,
            Some(Value::Bool(b)) => *b,
            Some(_) => {
                return Err(MainError::call(
                    "action.run: 'confirm' must be true or false.",
                    "bad_args",
                ))
            }
        };
        let request = serde_json::json!({
            "window": window, "action": action, "args": given, "confirm": confirm,
        });
        let answer = self.action_call(host, js, "action_run", &request)?;
        if !answer.get("ran").is_some_and(Value::is_boolean) {
            return Err(MainError::call(
                &format!("The action '{action}' gave no answer."),
                "failed",
            ));
        }
        Ok(answer)
    }
}
