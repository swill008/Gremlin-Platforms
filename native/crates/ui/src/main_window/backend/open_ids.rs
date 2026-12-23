// SPDX-License-Identifier: GPL-3.0-only

//! The page and editor open ids (13 S143): their own two calls, apart from the menu commands,
//! over the two functions Main.qml hands to `setOpenIdBridge` (`qml/open_ids.js`). The menu
//! command list never carries them, so `command.run` on an open id is `not_found`.

use super::*;
use serde_json::{json, Map};

#[cfg(test)]
mod tests;

/// The kinds an open id has.
const KINDS: [&str; 2] = ["page", "editor"];

impl BackendRules {
    /// The control API's answer while Main.qml hasn't handed over the open ids yet.
    fn open_ids_not_ready() -> MainError {
        MainError::call("The pages and editors aren't ready yet.", "not_ready")
    }

    /// `open_id_bridge`: both functions handed over and callable.
    pub fn open_id_bridge(&self, js: &mut dyn ActionJs) -> bool {
        if !self.open_id_list_set.get() || !self.open_id_run_set.get() {
            return false;
        }
        js.callable("open_id_list") && js.callable("run_open_id")
    }

    /// One bridge call with the request as JSON text. Only the control API calls here: opening
    /// a page is not the user, so no USER line (01 S227). A function that threw is `failed`.
    fn open_id_call(
        &self,
        js: &mut dyn ActionJs,
        which: &str,
        request: &Value,
    ) -> Result<JsResult, MainError> {
        if !self.open_id_bridge(js) {
            return Err(Self::open_ids_not_ready());
        }
        let _api = gremlin_core::trace_user::api_scope();
        let result = js.call(which, &request.to_string());
        if result.is_error {
            let text = result.text.trim().trim_end_matches('.').to_owned();
            return Err(MainError::call(
                &format!("The pages and editors failed: {text}."),
                "failed",
            ));
        }
        Ok(result)
    }

    /// `open_id_list()`: the open ids in the list's order; a row with no id, or a kind that is
    /// not "page" or "editor", is left out.
    pub fn open_id_list(&self, js: &mut dyn ActionJs) -> Result<Vec<OpenIdRow>, MainError> {
        let result = self.open_id_call(js, "open_id_list", &json!({}))?;
        let Some(Value::Array(rows)) = result.variant else {
            return Ok(Vec::new());
        };
        Ok(rows
            .iter()
            .filter_map(|row| {
                let id = row
                    .get("id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())?;
                let kind = row
                    .get("kind")
                    .and_then(Value::as_str)
                    .filter(|k| KINDS.contains(k))?;
                let args = row
                    .get("args")
                    .and_then(Value::as_array)
                    .map(|a| {
                        a.iter()
                            .filter_map(Value::as_str)
                            .map(str::to_owned)
                            .collect()
                    })
                    .unwrap_or_default();
                Some(OpenIdRow {
                    id: id.to_owned(),
                    kind: kind.to_owned(),
                    args,
                })
            })
            .collect())
    }

    /// `run_open_id(id, args)`: opens the page or editor with its arguments; true once it
    /// shows, false when it can't be shown now. `window.open` checks the id and the arguments
    /// against the list first.
    pub fn run_open_id(
        &self,
        js: &mut dyn ActionJs,
        id: &str,
        args: &Map<String, Value>,
    ) -> Result<bool, MainError> {
        let request = json!({ "id": id, "args": args });
        Ok(self.open_id_call(js, "run_open_id", &request)?.bool_value)
    }
}
