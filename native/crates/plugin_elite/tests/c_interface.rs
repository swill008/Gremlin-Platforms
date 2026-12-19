// SPDX-License-Identifier: GPL-3.0-only
//! The four exported C functions (CONTRACT section 2), called the way Gremlin calls them.
#![allow(
    unsafe_code,
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test code"
)]

use serde_json::{json, Value};
use std::ffi::{CStr, CString};

fn c_call(request: &Value) -> Value {
    let text = CString::new(request.to_string()).unwrap();
    // SAFETY: `text` is a valid NUL-terminated string for the whole call.
    let reply = unsafe { elite_dangerous::ffi::gremlin_plugin_call(text.as_ptr()) };
    assert!(!reply.is_null());
    // SAFETY: the plugin returned a valid NUL-terminated string, valid until it is freed below.
    let parsed = serde_json::from_str(unsafe { CStr::from_ptr(reply) }.to_str().unwrap()).unwrap();
    // SAFETY: `reply` came from `gremlin_plugin_call` and is freed once.
    unsafe { elite_dangerous::ffi::gremlin_plugin_free(reply) };
    parsed
}

#[test]
fn version_call_free_and_shutdown() {
    assert_eq!(elite_dangerous::ffi::gremlin_plugin_interface_version(), 1);
    let reply = c_call(&json!({"id": 5, "method": "nope", "args": {}}));
    assert_eq!(reply["id"], json!(5));
    assert_eq!(reply["ok"], json!(false));
    assert_eq!(reply["error"]["code"], json!("unknown_method"));
    // SAFETY: null is allowed for both.
    unsafe {
        assert!(elite_dangerous::ffi::gremlin_plugin_call(std::ptr::null()).is_null());
        elite_dangerous::ffi::gremlin_plugin_free(std::ptr::null());
    }
    let reply = c_call(&json!({"id": 6, "method": "stop", "args": {}}));
    assert_eq!(reply["ok"], json!(true));
    elite_dangerous::ffi::gremlin_plugin_shutdown();
    // After shutdown the plugin is not started again by itself.
    let reply = c_call(&json!({"id": 7, "method": "areas", "args": {}}));
    assert_eq!(reply["error"]["code"], json!("not_started"));
}
