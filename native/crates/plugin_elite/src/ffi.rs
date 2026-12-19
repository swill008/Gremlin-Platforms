// SPDX-License-Identifier: GPL-3.0-only
//! The C interface, version 1 (CONTRACT section 2). Four exports; all unsafe code of this crate
//! is here. The workspace denies `unsafe_code`; a DLL's exported functions need it, so this one
//! module allows it, each use with a `// SAFETY:` note.
#![allow(unsafe_code)]

use crate::dispatch::Plugin;
use crate::INTERFACE_VERSION;
use std::ffi::{c_char, CStr, CString};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;

static PLUGIN: Mutex<Option<Plugin>> = Mutex::new(None);

const FAILURE_REPLY: &str = r#"{"id":null,"ok":false,"error":{"code":"internal","text":"The plugin failed while answering."}}"#;

fn answer(request: &str) -> String {
    let mut guard = PLUGIN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    let plugin = guard.get_or_insert_with(Plugin::new);
    plugin.handle(request)
}

/// The interface version this plugin speaks.
#[no_mangle]
pub extern "C" fn gremlin_plugin_interface_version() -> u32 {
    INTERFACE_VERSION
}

/// Answers one request. The reply belongs to the plugin until `gremlin_plugin_free` is called
/// with it; null means the request was null or not UTF-8.
///
/// # Safety
/// `request_json` must be null or point to a NUL-terminated string that stays valid for the call.
#[no_mangle]
pub unsafe extern "C" fn gremlin_plugin_call(request_json: *const c_char) -> *const c_char {
    if request_json.is_null() {
        return std::ptr::null();
    }
    // SAFETY: not null (checked above); the caller promises a valid NUL-terminated string.
    let request = unsafe { CStr::from_ptr(request_json) };
    let Ok(request) = request.to_str() else {
        return std::ptr::null();
    };
    let reply = catch_unwind(AssertUnwindSafe(|| answer(request)))
        .unwrap_or_else(|_| FAILURE_REPLY.to_string());
    // A reply holds no NUL (JSON text escapes it), so this does not fail; null if it ever did.
    CString::new(reply).map_or(std::ptr::null(), |c| c.into_raw().cast_const())
}

/// Frees a reply returned by `gremlin_plugin_call`.
///
/// # Safety
/// `reply` must be null or a pointer returned by `gremlin_plugin_call` that was not freed yet.
#[no_mangle]
pub unsafe extern "C" fn gremlin_plugin_free(reply: *const c_char) {
    if reply.is_null() {
        return;
    }
    // SAFETY: the pointer came from `CString::into_raw` in `gremlin_plugin_call` and is freed once.
    drop(unsafe { CString::from_raw(reply.cast_mut()) });
}

/// Called once before the DLL is unloaded: forgets everything started.
#[no_mangle]
pub extern "C" fn gremlin_plugin_shutdown() {
    let mut guard = PLUGIN
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    *guard = None;
}
