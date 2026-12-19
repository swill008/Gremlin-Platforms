// SPDX-License-Identifier: GPL-3.0-only

//! Each method's reply, and the four C exports once. Each test builds its own `Plugin`;
//! only `exports_round_trip` uses the shared one behind the exports.

use serde_json::{json, Value};

use super::*;

/// Sends `{id, method, args}` and parses the reply.
fn send(plugin: &mut Plugin, method: &str, args: Value) -> Value {
    let request = json!({ "id": 17, "method": method, "args": args }).to_string();
    serde_json::from_str(&plugin.handle(&request)).expect("the reply is JSON")
}

fn started(test_mode: bool) -> Plugin {
    let mut plugin = Plugin::new();
    let reply = send(
        &mut plugin,
        "start",
        json!({ "interface": 1, "dataFolder": "C:\\data\\example", "testMode": test_mode, "programVersion": "2.0.2" }),
    );
    assert_eq!(reply["ok"], true);
    plugin
}

fn control() -> Value {
    json!({ "device": "{GUID}", "kind": "button", "id": 5 })
}

#[test]
fn start_keeps_what_gremlin_says_and_answers_with_the_id() {
    let mut plugin = Plugin::new();
    let reply = send(
        &mut plugin,
        "start",
        json!({ "interface": 1, "dataFolder": "C:\\data\\example", "testMode": false, "programVersion": "2.0.2" }),
    );
    assert_eq!(reply["id"], 17);
    assert_eq!(reply["ok"], true);
    assert_eq!(reply["result"]["name"], "Example plugin");
    assert_eq!(plugin.data_folder(), "C:\\data\\example");
}

#[test]
fn start_refuses_another_interface_version() {
    let mut plugin = Plugin::new();
    let reply = send(&mut plugin, "start", json!({ "interface": 2 }));
    assert_eq!(reply["ok"], false);
    assert_eq!(reply["error"]["code"], "interface");
    let after = send(&mut plugin, "echo", json!({}));
    assert_eq!(after["error"]["code"], "not_started");
}

#[test]
fn nothing_but_start_works_before_start() {
    let mut plugin = Plugin::new();
    for method in ["stop", "echo", "list_commands", "make_binding", "sleep"] {
        let reply = send(&mut plugin, method, json!({}));
        assert_eq!(reply["error"]["code"], "not_started", "{method}");
    }
}

#[test]
fn stop_answers_and_the_plugin_is_stopped() {
    let mut plugin = started(false);
    let reply = send(&mut plugin, "stop", json!({}));
    assert_eq!(reply["ok"], true);
    assert_eq!(
        send(&mut plugin, "echo", json!({}))["error"]["code"],
        "not_started"
    );
}

#[test]
fn echo_gives_the_arguments_back() {
    let mut plugin = started(false);
    let reply = send(&mut plugin, "echo", json!({ "text": "héllo", "n": [1, 2] }));
    assert_eq!(reply["ok"], true);
    assert_eq!(
        reply["result"]["echo"],
        json!({ "text": "héllo", "n": [1, 2] })
    );
}

#[test]
fn list_commands_has_the_three_fixed_commands() {
    let mut plugin = started(false);
    let reply = send(&mut plugin, "list_commands", json!({}));
    let commands = reply["result"]["groups"][0]["commands"]
        .as_array()
        .expect("commands");
    let ids: Vec<&str> = commands
        .iter()
        .map(|c| c["id"].as_str().expect("id"))
        .collect();
    assert_eq!(ids, ["SelectAll", "Copy", "Paste"]);
    assert!(commands.iter().all(|c| c["offer"] == "keyboard"));
}

#[test]
fn make_binding_is_a_keyboard_request_with_note_and_link() {
    let mut plugin = started(false);
    let reply = send(
        &mut plugin,
        "make_binding",
        json!({ "command": "Copy", "input": control() }),
    );
    assert_eq!(reply["ok"], true);
    let binding = &reply["result"];
    assert_eq!(binding["input"], control());
    assert_eq!(binding["replace"], false);
    assert_eq!(binding["note"], "Copy");
    assert_eq!(
        binding["link"],
        json!({ "plugin": "example", "command": "Copy" })
    );
    // Modifier first: Left Control (29), then C (46).
    assert_eq!(
        binding["actions"],
        json!([{ "type": "map-to-keyboard", "keys": [
            { "scanCode": 29, "extended": false },
            { "scanCode": 46, "extended": false },
        ] }])
    );
}

#[test]
fn make_binding_says_what_is_wrong() {
    let mut plugin = started(false);
    let unknown = send(
        &mut plugin,
        "make_binding",
        json!({ "command": "Nope", "input": control() }),
    );
    assert_eq!(unknown["error"]["code"], "not_found");
    let no_input = send(&mut plugin, "make_binding", json!({ "command": "Copy" }));
    assert_eq!(no_input["error"]["code"], "bad_args");
    let no_command = send(&mut plugin, "make_binding", json!({ "input": control() }));
    assert_eq!(no_command["error"]["code"], "bad_args");
    for reply in [unknown, no_input, no_command] {
        assert!(reply["error"]["text"]
            .as_str()
            .is_some_and(|t| t.ends_with('.')));
    }
}

#[test]
fn sleep_works_only_in_test_mode() {
    let mut real = started(false);
    let refused = send(&mut real, "sleep", json!({ "ms": 1 }));
    assert_eq!(refused["ok"], false);
    assert_eq!(refused["error"]["code"], "refused");
    let mut test = started(true);
    let done = send(&mut test, "sleep", json!({ "ms": 1 }));
    assert_eq!(done["ok"], true);
    assert_eq!(done["result"]["sleptMs"], 1);
}

#[test]
fn bad_requests_get_an_error_reply_not_a_panic() {
    let mut plugin = started(false);
    let not_json: Value = serde_json::from_str(&plugin.handle("{nope")).expect("JSON");
    assert_eq!(not_json["error"]["code"], "bad_request");
    assert_eq!(not_json["id"], Value::Null);
    let no_method: Value = serde_json::from_str(&plugin.handle(r#"{"id": 3}"#)).expect("JSON");
    assert_eq!(no_method["error"]["code"], "bad_request");
    assert_eq!(no_method["id"], 3);
    let unknown = send(&mut plugin, "dance", json!({}));
    assert_eq!(unknown["error"]["code"], "unknown_method");
}

#[test]
#[allow(unsafe_code)]
fn exports_round_trip() {
    use std::ffi::{CStr, CString};

    assert_eq!(exports::gremlin_plugin_interface_version(), 1);
    let call = |text: &str| -> Value {
        let request = CString::new(text).expect("no NUL");
        // SAFETY: a NUL-terminated string that lives for the call; the reply is copied and
        // freed once, as the interface says.
        unsafe {
            let reply = exports::gremlin_plugin_call(request.as_ptr());
            assert!(!reply.is_null());
            let value =
                serde_json::from_str(&CStr::from_ptr(reply).to_string_lossy()).expect("JSON");
            exports::gremlin_plugin_free(reply);
            value
        }
    };
    let start =
        call(r#"{"id": 1, "method": "start", "args": {"interface": 1, "testMode": false}}"#);
    assert_eq!(start["ok"], true);
    let echo = call(r#"{"id": 2, "method": "echo", "args": {"a": 1}}"#);
    assert_eq!(echo["result"]["echo"], json!({ "a": 1 }));
    assert_eq!(call(r#"{"id": 3, "method": "stop"}"#)["ok"], true);
    // SAFETY: null is allowed for both.
    unsafe {
        assert!(exports::gremlin_plugin_call(std::ptr::null()).is_null());
        exports::gremlin_plugin_free(std::ptr::null());
    }
    exports::gremlin_plugin_shutdown();
}
