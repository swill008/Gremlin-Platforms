// SPDX-License-Identifier: GPL-3.0-only

//! The example program plugin for Gremlin-Platforms.
//!
//! This is what other makers copy. A plugin is a DLL with four C functions (see
//! `native/plugin_abi/gremlin_plugin.h`). Gremlin sends one JSON request to
//! `gremlin_plugin_call` and gets one JSON reply back; everything the plugin does sits
//! behind the method names in [`Plugin::handle`].
//!
//! Methods here:
//! - `start` / `stop`: the first and the last call Gremlin makes.
//! - `echo`: gives its arguments back (a way to see the round trip work).
//! - `list_commands`: three fixed commands, each a keyboard shortcut.
//! - `make_binding`: turns one command and one pressed control into a binding request
//!   (a Map to Keyboard with a note and a link). Gremlin makes the binding; the plugin
//!   never sees or changes the profile.
//! - `sleep {ms}`: only when Gremlin started the plugin in test mode (it is how the
//!   timeout test makes a call that is too slow).
//!
//! Gremlin calls a plugin from one thread, one call at a time, never from the window
//! thread, so the plugin needs no locking of its own beyond what Rust asks for.

use std::ffi::{c_char, CStr, CString};
use std::sync::Mutex;

use serde_json::{json, Value};

/// The interface version this plugin was made for (`gremlin_plugin_interface_version`).
pub const INTERFACE_VERSION: u32 = 1;
/// The plugin's id: the folder name under `plugins`, and the `plugin` of every link.
pub const PLUGIN_ID: &str = "example";
/// The plugin's own version, the same as in plugin.json.
pub const PLUGIN_VERSION: &str = "1.0.0";
/// Longest `sleep` the test method accepts, in milliseconds.
const MAX_SLEEP_MS: u64 = 10_000;

/// One command of the example: its id, shown name and keys, modifier first
/// (scan codes of the US layout: Left Control 29, A 30, C 46, V 47).
struct Command {
    id: &'static str,
    name: &'static str,
    keys: &'static [u32],
}

const COMMANDS: [Command; 3] = [
    Command {
        id: "SelectAll",
        name: "Select All",
        keys: &[29, 30],
    },
    Command {
        id: "Copy",
        name: "Copy",
        keys: &[29, 46],
    },
    Command {
        id: "Paste",
        name: "Paste",
        keys: &[29, 47],
    },
];

/// What the plugin knows between calls.
#[derive(Debug, Default)]
pub struct Plugin {
    started: bool,
    test_mode: bool,
    data_folder: String,
}

/// A reply that worked.
fn ok(id: &Value, result: Value) -> String {
    json!({ "id": id, "ok": true, "result": result }).to_string()
}

/// A reply that did not: `code` is for programs, `text` is a plain sentence the user sees.
fn error(id: &Value, code: &str, text: &str) -> String {
    json!({ "id": id, "ok": false, "error": { "code": code, "text": text } }).to_string()
}

impl Plugin {
    /// A plugin that has not been started.
    pub fn new() -> Self {
        Self::default()
    }

    /// The data folder Gremlin gave `start`: where this plugin keeps its own files.
    pub fn data_folder(&self) -> &str {
        &self.data_folder
    }

    /// Handles one request (a JSON text) and returns the reply (a JSON text). Never
    /// panics on bad input: a request that cannot be read gets an error reply.
    pub fn handle(&mut self, request: &str) -> String {
        let Ok(request) = serde_json::from_str::<Value>(request) else {
            return error(
                &Value::Null,
                "bad_request",
                "The request was not valid JSON.",
            );
        };
        let id = request.get("id").cloned().unwrap_or(Value::Null);
        let Some(method) = request.get("method").and_then(Value::as_str) else {
            return error(&id, "bad_request", "The request has no method.");
        };
        let args = request.get("args").cloned().unwrap_or_else(|| json!({}));

        if method == "start" {
            return self.start(&id, &args);
        }
        if !self.started {
            return error(&id, "not_started", "The plugin was not started.");
        }
        match method {
            "stop" => {
                self.started = false;
                ok(&id, json!({}))
            }
            "echo" => ok(&id, json!({ "echo": args })),
            "list_commands" => ok(&id, list_commands()),
            "make_binding" => make_binding(&id, &args),
            "sleep" => self.sleep(&id, &args),
            _ => error(
                &id,
                "unknown_method",
                "The plugin has no method of that name.",
            ),
        }
    }

    /// `start`: Gremlin's first call. Checks the interface and keeps what Gremlin says.
    fn start(&mut self, id: &Value, args: &Value) -> String {
        if args.get("interface").and_then(Value::as_u64) != Some(u64::from(INTERFACE_VERSION)) {
            return error(
                id,
                "interface",
                "The plugin was made for another interface version.",
            );
        }
        self.started = true;
        self.test_mode = args
            .get("testMode")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        self.data_folder = args
            .get("dataFolder")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_owned();
        ok(
            id,
            json!({ "name": "Example plugin", "version": PLUGIN_VERSION }),
        )
    }

    /// `sleep {ms}`: a slow call for tests. Refused unless Gremlin started the plugin in
    /// test mode, so a real user's Gremlin can never be made to wait by it.
    // A plugin is outside the program's Clock rule: it has only std to wait with.
    #[allow(clippy::disallowed_methods)]
    fn sleep(&self, id: &Value, args: &Value) -> String {
        if !self.test_mode {
            return error(id, "refused", "This method works only in test mode.");
        }
        let ms = args
            .get("ms")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            .min(MAX_SLEEP_MS);
        std::thread::sleep(std::time::Duration::from_millis(ms));
        ok(id, json!({ "sleptMs": ms }))
    }
}

/// `list_commands`: the commands in groups, the same shape the Elite plugin uses.
/// `offer` says what Gremlin can make for the command: "keyboard", "vjoy" or "none".
fn list_commands() -> Value {
    let commands: Vec<Value> = COMMANDS
        .iter()
        .map(|c| json!({ "id": c.id, "name": c.name, "bound": [], "offer": "keyboard", "reason": "" }))
        .collect();
    json!({ "groups": [{ "name": "Editing", "commands": commands }] })
}

/// `make_binding {command, input}`: a binding request (a Map to Keyboard) for the control
/// the user pressed. `input` is the control as Gremlin sent it to the window and is handed
/// back unchanged. The note is the command's name; the link says which plugin and command
/// this binding came from, so Gremlin can tell later.
fn make_binding(id: &Value, args: &Value) -> String {
    let Some(command) = args.get("command").and_then(Value::as_str) else {
        return error(id, "bad_args", "Say which command to bind.");
    };
    let Some(input) = args.get("input").filter(|v| v.is_object()) else {
        return error(id, "bad_args", "Press a control first.");
    };
    let Some(found) = COMMANDS.iter().find(|c| c.id == command) else {
        return error(
            id,
            "not_found",
            "The example plugin has no command of that name.",
        );
    };
    let keys: Vec<Value> = found
        .keys
        .iter()
        .map(|code| json!({ "scanCode": code, "extended": false }))
        .collect();
    ok(
        id,
        json!({
            "input": input,
            "replace": false,
            "note": found.name,
            "link": { "plugin": PLUGIN_ID, "command": found.id },
            "actions": [{ "type": "map-to-keyboard", "keys": keys }],
        }),
    )
}

static PLUGIN: Mutex<Plugin> = Mutex::new(Plugin {
    started: false,
    test_mode: false,
    data_folder: String::new(),
});

/// Runs one request through the plugin kept between calls. A panic inside becomes an
/// error reply: unwinding out of an `extern "C"` function would end the whole program.
fn dispatch(request: &str) -> String {
    let run = std::panic::catch_unwind(|| {
        let mut plugin = PLUGIN
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        plugin.handle(request)
    });
    run.unwrap_or_else(|_| error(&Value::Null, "panic", "The plugin failed inside a call."))
}

/// The four C functions of the interface (CONTRACT section 2). All the unsafe code of the
/// plugin is here: the strings cross the boundary as raw pointers.
#[allow(unsafe_code)]
pub mod exports {
    use super::{c_char, dispatch, CStr, CString, INTERFACE_VERSION};

    /// Gremlin reads this first; a number other than the one it knows is "Needs update".
    #[no_mangle]
    pub extern "C" fn gremlin_plugin_interface_version() -> u32 {
        INTERFACE_VERSION
    }

    /// One request in, one reply out. The reply belongs to the plugin until Gremlin hands
    /// it back to `gremlin_plugin_free`. Null in, null out.
    ///
    /// # Safety
    /// `request_json` is null or points to a NUL-terminated string that stays valid for
    /// the call.
    #[no_mangle]
    pub unsafe extern "C" fn gremlin_plugin_call(request_json: *const c_char) -> *const c_char {
        if request_json.is_null() {
            return std::ptr::null();
        }
        // SAFETY: not null (checked above); the caller promises a NUL-terminated string
        // that lives for this call, and it is copied out before returning.
        let request = unsafe { CStr::from_ptr(request_json) }
            .to_string_lossy()
            .into_owned();
        // A reply holds no NUL (JSON escapes it), so this cannot fail; null if it did.
        match CString::new(dispatch(&request)) {
            Ok(reply) => reply.into_raw(),
            Err(_) => std::ptr::null(),
        }
    }

    /// Frees a reply `gremlin_plugin_call` returned. Null is allowed and does nothing.
    ///
    /// # Safety
    /// `reply` is null or a pointer `gremlin_plugin_call` returned that was not freed yet.
    #[no_mangle]
    pub unsafe extern "C" fn gremlin_plugin_free(reply: *const c_char) {
        if !reply.is_null() {
            // SAFETY: the pointer came from `CString::into_raw` in `gremlin_plugin_call`
            // and Gremlin frees each reply once (the interface says so).
            drop(unsafe { CString::from_raw(reply.cast_mut()) });
        }
    }

    /// The last call, after `stop`, just before the DLL is unloaded. Nothing to release here.
    #[no_mangle]
    pub extern "C" fn gremlin_plugin_shutdown() {}
}

#[cfg(test)]
mod tests;
