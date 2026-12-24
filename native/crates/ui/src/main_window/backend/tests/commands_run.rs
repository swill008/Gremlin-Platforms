// SPDX-License-Identifier: GPL-3.0-only

//! The control API runs a menu command with arguments, and a command's own refusal comes back
//! as that error (13 S162: the Binding Flow Editor named a control that is not there). Neither
//! compiles on the old code: `run_command_id` took the id only, and `CommandRow` had no
//! `optional`.

use super::*;

fn ready_host(run_answer: Value) -> (BackendRules, Host) {
    let rules = BackendRules::new();
    let mut host = plain_host();
    host.bridge = (Some(json!({})), Some(run_answer));
    rules.set_command_bridge(true, true);
    (rules, host)
}

/// The QML side is given the id and the arguments as JSON text, "" when there are none.
#[test]
fn arguments_travel_with_the_id_as_json_text() {
    let (rules, mut host) = ready_host(json!({"bool": true}));
    assert!(rules
        .run_command_id(&mut host, "tools.options", "")
        .unwrap());
    assert!(rules
        .run_command_id(
            &mut host,
            "tools.bindingFlowEditor",
            r#"{"device":"Stick","control":"button 3"}"#
        )
        .unwrap());
    let runs: Vec<&String> = host
        .log
        .iter()
        .filter(|l| l.starts_with("js:run:"))
        .collect();
    assert_eq!(runs[0], "js:run:tools.options");
    let (id, sent) = runs[1]
        .strip_prefix("js:run:")
        .unwrap()
        .split_once(' ')
        .unwrap();
    assert_eq!(id, "tools.bindingFlowEditor");
    let sent: Value = serde_json::from_str(sent).unwrap();
    assert_eq!(sent, json!({"device": "Stick", "control": "button 3"}));
}

/// A command that answers {error, code} is an error with that text and code, so the API's
/// window.open says "not_found" and why.
#[test]
fn a_commands_own_refusal_comes_back_as_its_error() {
    let (rules, mut host) = ready_host(json!({
        "bool": true,
        "variant": {"error": "No control button 9 on Stick.", "code": "not_found"}
    }));
    let error = rules
        .run_command_id(
            &mut host,
            "tools.bindingFlowEditor",
            r#"{"control":"button 9"}"#,
        )
        .unwrap_err();
    assert_eq!(error.code(), Some("not_found"));
    assert_eq!(error.detail(), "No control button 9 on Stick.");
}

/// Arguments that are not JSON are refused before anything runs.
#[test]
fn arguments_that_are_not_json_are_refused() {
    let (rules, mut host) = ready_host(json!({"bool": true}));
    let error = rules
        .run_command_id(&mut host, "tools.bindingFlowEditor", "{nope")
        .unwrap_err();
    assert_eq!(error.code(), Some("bad_args"));
    assert!(host.log.iter().all(|l| !l.starts_with("js:run:")));
}

/// The list carries the arguments a command may be given.
#[test]
fn the_list_carries_the_optional_arguments() {
    let (rules, mut host) = ready_host(json!({}));
    host.bridge.0 = Some(json!({"variant": [
        {"id": "tools.bindingFlowEditor", "text": "Binding Flow Editor", "group": "Tools",
         "window": true, "optional": ["device", "control", "mode"]},
        {"id": "file.save", "text": "Save Profile", "group": "File"},
    ]}));
    let rows = rules.command_list(&mut host).unwrap();
    assert_eq!(rows[0].optional, ["device", "control", "mode"]);
    assert!(rows[1].optional.is_empty());
}
