// SPDX-License-Identifier: GPL-3.0-only

//! The control calls whose argument values may be written down (13 S138, S8; settings 10 a
//! and 32 a): the declared safe list, and a call's arguments as the API row and the system
//! log's API line show them. Every other value is left out and only its name is written,
//! because arguments can hold typed text, paths, profile values and names the user gave.

use serde_json::{Map, Value};

/// Each call whose argument values are written, with the arguments whose values are shown,
/// sorted by call name. A call is here only if none of its arguments can hold typed text, a
/// path, a profile value or a name the user gave (a device, mode, window title, file or kept
/// set): `window.type`, `profile.load` and `support.bundle {name}` are not. An argument not
/// listed (one added later, or one the call doesn't take) is written by name only. Calls that
/// take no arguments need no entry.
pub const SAFE: &[(&str, &[&str])] = &[
    ("actions.types", &["details", "input"]),
    ("bindings.stats", &["read", "start", "stop"]),
    ("command.run", &["id", "wait"]),
    ("crash.list", &["limit"]),
    ("devices.rescan", &["settle"]),
    ("doctor.run", &["area"]),
    ("drivers.status", &["devices"]),
    ("env.changes", &["a", "b"]),
    ("env.events", &["limit", "since"]),
    ("events.tail", &["after", "kinds", "limit"]),
    ("facts.read", &["section"]),
    ("health.list", &["check", "limit"]),
    ("help.get", &["html", "topic"]),
    ("hidhide.state", &["devices"]),
    ("history.diff", &["a", "b"]),
    ("history.list", &["area", "limit", "offset", "since"]),
    ("log", &["lines", "which"]),
    ("option.get", &["key"]),
    ("options.changed", &["include_hidden", "section"]),
    ("osc.recent", &["after", "direction", "limit"]),
    ("outputs.recent", &["after", "clear", "kinds", "limit"]),
    ("outputs.release_all", &["confirm"]),
    ("perf.cpu", &["seconds"]),
    ("perf.memory", &["breakdown", "release", "windows"]),
    ("perf.response", &["after", "limit"]),
    ("plugins.dismiss", &["id"]),
    ("profile.get", &["keep_unfinished", "part"]),
    ("profile.save", &["confirm", "wait"]),
    ("program.dump", &["confirm"]),
    ("program.exit", &["discard", "save"]),
    ("program.ping", &["timeout_s"]),
    (
        "qml.debug.start",
        &["confirm", "discard", "now", "save", "services", "transport"],
    ),
    ("qml.objects", &["mark", "since", "top"]),
    ("qml.objects.now", &["top"]),
    ("qt.log", &["after"]),
    ("redo", &["scope"]),
    ("scripts.list", &["wait_started"]),
    ("session.record", &["start", "stop"]),
    ("ssm.test", &["action", "seconds", "tick"]),
    ("test.animations", &["off"]),
    ("test.clock.set", &["epoch_ms", "iso", "real"]),
    (
        "test.display",
        &["change", "height", "scale", "screen", "width"],
    ),
    ("test.log_flood", &["lines", "seconds"]),
    ("test.osc_loopback", &["on"]),
    ("test.power_event", &["event"]),
    ("test.set_driver", &["driver", "state"]),
    ("test.stall", &["ms", "thread"]),
    ("test.step_clock", &["ms"]),
    ("trace.off", &["category"]),
    ("trace.on", &["category"]),
    ("tray.set", &["confirm", "state"]),
    ("vjoy.read", &["vjoy"]),
    ("wait.idle", &["timeout_s"]),
    ("whatsnew.get", &["html", "version"]),
    ("whatsnew.list", &["limit", "offset"]),
    ("window.open", &["id", "wait"]),
];

/// The arguments of `call` whose values are shown; none when the call isn't on the list.
fn safe_args(call: &str) -> Option<&'static [&'static str]> {
    let at = SAFE.binary_search_by(|(name, _)| name.cmp(&call)).ok()?;
    Some(SAFE[at].1)
}

/// Whether `call` is on the safe list (its listed arguments' values are written).
pub fn values_shown(call: &str) -> bool {
    safe_args(call).is_some()
}

/// `args` as they are written down: each name kept, the value only for an argument the safe
/// list names for `call`, else `null`. Arguments that aren't an object give `null` (nothing
/// is written).
pub fn shown_args(call: &str, args: &Value) -> Value {
    let Value::Object(map) = args else {
        return Value::Null;
    };
    let safe = safe_args(call).unwrap_or(&[]);
    let shown: Map<String, Value> = map
        .iter()
        .map(|(name, value)| {
            let value = if safe.contains(&name.as_str()) {
                value.clone()
            } else {
                Value::Null
            };
            (name.clone(), value)
        })
        .collect();
    Value::Object(shown)
}

#[cfg(test)]
mod tests;
