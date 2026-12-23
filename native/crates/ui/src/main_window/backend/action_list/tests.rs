// SPDX-License-Identifier: GPL-3.0-only

//! A run through the control API is not the user (01 S227).

use super::*;
use gremlin_core::trace::{global, Row};
use gremlin_core::trace_user::{used, UserKind};

/// An action list that reports a control use while it runs, as a click handler would.
struct Reporting;

impl ActionJs for Reporting {
    fn callable(&mut self, _which: &str) -> bool {
        true
    }
    fn call(&mut self, which: &str, _request: &str) -> JsResult {
        used("Main", UserKind::Button, "api.probe", which);
        JsResult::default()
    }
}

/// USER lines naming the probe: the control column is the window, the detail
/// `button api.probe "<text>"`.
fn probe_lines() -> usize {
    global()
        .lines()
        .iter()
        .filter(|l| l.point == "USER" && l.control == "Main" && l.detail.contains(" api.probe "))
        .count()
}

/// `action.run` and `action.list` (which opens a closed window by its command) write no USER
/// line; a use outside them does. Old code: no `trace_user` and no `call_js`.
#[test]
fn an_action_run_through_the_api_writes_no_user_line() {
    global().set_enabled(true);
    global().set_row(Row::UserActions, true);
    let rules = BackendRules::new();
    rules.set_action_bridge(true, true);
    let request = serde_json::json!({});
    let before = probe_lines();
    rules
        .call_js(&mut Reporting, "action_run", &request)
        .unwrap();
    assert_eq!(probe_lines(), before, "the API run is not the user");
    rules
        .call_js(&mut Reporting, "action_list", &request)
        .unwrap();
    assert_eq!(probe_lines(), before, "the list call opens windows");
    used("Main", UserKind::Button, "api.probe", "after");
    assert_eq!(
        probe_lines(),
        before + 1,
        "a use outside the API is written"
    );
    global().set_row(Row::UserActions, false);
    global().set_enabled(false);
}
