// SPDX-License-Identifier: GPL-3.0-only

//! `PluginBridge`: the one object a plugin's window sees, as its context property `plugin`
//! (15 S8, S9, S16; CONTRACT section 5). Made by the program for each plugin window
//! ([`new_address`]), owned by that window. Calls go to the plugin's own thread and answer
//! through `answered` on the Qt thread; binding requests, Undo, modes, vJoy devices and the
//! linked bindings are the program's plugin host, read through [`crate::plugins_port`].
//! `pluginId` is read-only to QML: the factory sets it once, so a plugin's window can't speak
//! as another plugin. File Apply and Undo answer later through `filesDone` (M8): the file work
//! never runs on the window thread.
//! `pressControl` listens through the program's one shared input listener
//! (`input_listener::relay`) and is refused while the profile runs: the press would also do
//! what it is bound to.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_plugin_bridge.h");

        /// A new `PluginBridge` for the plugin `id`, no parent (the window takes it).
        #[cxx_name = "gremlin_ui_new_plugin_bridge"]
        fn new_plugin_bridge(id: &QString) -> *mut PluginBridge;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, plugin_id, READ, NOTIFY = plugin_id_changed)]
        #[qproperty(QString, name, READ = get_name, NOTIFY = plugin_id_changed)]
        #[qproperty(QString, version, READ = get_version, NOTIFY = plugin_id_changed)]
        #[qproperty(bool, profile_running, READ = get_profile_running, NOTIFY = profile_running_changed)]
        #[qproperty(bool, can_undo, READ = get_can_undo, NOTIFY = can_undo_changed)]
        #[qproperty(bool, busy, READ = get_busy, NOTIFY = busy_changed)]
        type PluginBridge = super::PluginBridgeRust;

        #[qsignal]
        fn plugin_id_changed(self: Pin<&mut PluginBridge>);
        #[qsignal]
        fn profile_running_changed(self: Pin<&mut PluginBridge>);
        #[qsignal]
        fn can_undo_changed(self: Pin<&mut PluginBridge>);
        #[qsignal]
        fn busy_changed(self: Pin<&mut PluginBridge>);
        /// A call's reply (CONTRACT section 2), or the timeout reply.
        #[qsignal]
        fn answered(self: Pin<&mut PluginBridge>, request_id: i32, reply_json: QString);
        /// `{"device", "deviceName", "kind", "id", "isVjoy", "vjoyId"?, "direction"?, "vid"?,
        /// "pid"?, "extended"? (keys), "modifiers"? (keys: the held Ctrl/Shift/Alt, each
        /// like this)}`.
        #[qsignal]
        fn control_pressed(self: Pin<&mut PluginBridge>, json: QString);
        #[qsignal]
        fn press_refused(self: Pin<&mut PluginBridge>, text: QString);
        /// The open profile changed (or another one opened).
        #[qsignal]
        fn profile_changed(self: Pin<&mut PluginBridge>);
        /// `applyFiles` or `undoFiles` is done: its request id and its answer.
        #[qsignal]
        fn files_done(self: Pin<&mut PluginBridge>, request_id: i32, reply_json: QString);

        /// The factory's one setting of the plugin's id (not a QML property write).
        fn set_plugin_id_to(self: Pin<&mut PluginBridge>, value: QString);
        fn get_name(self: &PluginBridge) -> QString;
        fn get_version(self: &PluginBridge) -> QString;
        fn get_profile_running(self: &PluginBridge) -> bool;
        fn get_can_undo(self: &PluginBridge) -> bool;
        fn get_busy(self: &PluginBridge) -> bool;

        /// Sends `method` with `args_json` to the plugin; the request id (`answered` carries it).
        #[qinvokable]
        fn call(self: Pin<&mut PluginBridge>, method: &QString, args_json: &QString) -> i32;
        /// Listens for the next control press. `kinds`: a JSON array or comma list of
        /// `axis`, `button`, `hat`, `key`, `mouse`; empty = axis, button and hat. Esc is the
        /// popup's cancel and is never reported as a press.
        #[qinvokable]
        fn press_control(self: Pin<&mut PluginBridge>, kinds: &QString);
        #[qinvokable]
        fn cancel_press(self: Pin<&mut PluginBridge>);
        #[qinvokable]
        fn preview_bindings(self: &PluginBridge, json: &QString) -> QString;
        #[qinvokable]
        fn add_bindings(self: Pin<&mut PluginBridge>, json: &QString) -> QString;
        #[qinvokable]
        fn undo(self: Pin<&mut PluginBridge>) -> QString;
        /// `{"current", "all"}`.
        #[qinvokable]
        fn modes(self: &PluginBridge) -> QString;
        /// `[{"id", "buttons", "axes", "hats"}]`.
        #[qinvokable]
        fn vjoy_devices(self: &PluginBridge) -> QString;
        #[qinvokable]
        fn linked_bindings(self: &PluginBridge) -> QString;
        #[qinvokable]
        fn open_data_folder(self: &PluginBridge);
        /// `{ok, text}`: opens an existing folder in Explorer; a missing path is refused.
        #[qinvokable]
        fn open_path(self: &PluginBridge, path: &QString) -> QString;
        /// True when `path` is an existing folder.
        #[qinvokable]
        fn path_exists(self: &PluginBridge, path: &QString) -> bool;
        /// `{"targets": [{"vjoy", "kind", "id"}]}`: where a heard control (the
        /// `controlPressed` JSON) sends to in the open profile's `mode`.
        #[qinvokable]
        fn control_targets(self: &PluginBridge, control_json: &QString, mode: &QString) -> QString;
        /// `{"bindings": [{"device", "input", "mode", "bindingIndex"}]}`.
        #[qinvokable]
        fn find_uses(self: &PluginBridge, command: &QString) -> QString;
        /// Shows one binding of `findUses` in the open profile.
        #[qinvokable]
        fn go_to_binding(self: &PluginBridge, json: &QString);
        /// `{ok, text, removed}`; Undo undoes it.
        #[qinvokable]
        fn remove_bindings(self: Pin<&mut PluginBridge>, command: &QString) -> QString;
        /// `[{"guid", "name", "vid", "pid", "plugged"}]`.
        #[qinvokable]
        fn devices(self: &PluginBridge) -> QString;
        /// The facts for one stick (`VVVVPPPP`) for recommendations.
        #[qinvokable]
        fn control_facts(self: &PluginBridge, vid_pid: &QString) -> QString;
        /// S47: what feeds each vJoy output of the open profile, and whether each feeding
        /// stick is plugged in now (`{ok, building, outputs}`).
        #[qinvokable]
        fn vjoy_feeds(self: &PluginBridge) -> QString;
        /// Writes `{files: [{path, bytes_b64, expectHash}], label}` off the window thread; the
        /// request id (`filesDone` carries it with `{ok, backup, error?}`).
        #[qinvokable]
        fn apply_files(self: Pin<&mut PluginBridge>, plan_json: &QString) -> i32;
        /// Puts the last written files back off the window thread; the request id
        /// (`filesDone` carries it with `{ok, text}`).
        #[qinvokable]
        fn undo_files(self: Pin<&mut PluginBridge>) -> i32;
    }

    impl cxx_qt::Threading for PluginBridge {}
    impl cxx_qt::Initialize for PluginBridge {}
}

use std::pin::Pin;
use std::sync::atomic::{AtomicI32, Ordering};
use std::sync::{Arc, Mutex, Once};

use cxx_qt::{CxxQtThread, CxxQtType, Threading};
use cxx_qt_lib::QString;
use gremlin_core::sync::lock;
use serde_json::{json, Value};

use crate::input_listener::relay::{self, Done, InputListener};
use crate::input_listener::Heard;
use crate::plugins_port::{self, PortEvent};

/// Said when a press is asked for while the profile runs.
pub const PRESS_REFUSED_RUNNING: &str =
    "Stop the profile first: while it runs, the press would also do what it is bound to.";
const NO_HOST: &str = "The plugins are not available.";

/// Rust state behind `PluginBridge`.
#[derive(Default)]
pub struct PluginBridgeRust {
    plugin_id: QString,
    /// The listener while a press is awaited.
    listener: Option<Arc<InputListener>>,
}

/// Handles to the bridges that exist (a handle fails once its bridge is deleted).
static LIVE: Mutex<Vec<CxxQtThread<qobject::PluginBridge>>> = Mutex::new(Vec::new());

fn follow_port() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        plugins_port::listen(Box::new(|event| {
            lock(&LIVE).retain(|handle| {
                handle
                    .queue(move |mut bridge| match event {
                        PortEvent::ProfileChanged => {
                            bridge.as_mut().profile_changed();
                            bridge.as_mut().can_undo_changed();
                        }
                        PortEvent::RunningChanged => bridge.profile_running_changed(),
                        PortEvent::UndoChanged => bridge.can_undo_changed(),
                        PortEvent::Changed => bridge.plugin_id_changed(),
                        PortEvent::NoticesChanged => {}
                    })
                    .is_ok()
            });
            true
        }));
    });
}

impl cxx_qt::Initialize for qobject::PluginBridge {
    fn initialize(self: Pin<&mut Self>) {
        follow_port();
        lock(&LIVE).push(self.qt_thread());
    }
}

/// The request ids of the windows' calls.
fn next_request_id() -> i32 {
    static NEXT: AtomicI32 = AtomicI32::new(1);
    NEXT.fetch_add(1, Ordering::SeqCst)
}

/// A bridge's id is set once (by the factory): an empty id takes `new`, a set one keeps.
fn may_set_id(current: &str, new: &str) -> bool {
    current.is_empty() && !new.is_empty()
}

/// A new `PluginBridge` for the plugin `id` as a `QObject*` address (0 when it couldn't be
/// made); the window it is given to owns it.
pub fn new_address(id: &str) -> usize {
    qobject::new_plugin_bridge(&QString::from(id)) as usize
}

fn text(value: &str) -> QString {
    QString::from(value)
}

/// The Windows scan codes of Ctrl, Shift and Alt (left, right: the extended flag).
const MODIFIER_SCANS: [i64; 4] = [0x1D, 0x2A, 0x36, 0x38];
/// Esc: the popup's cancel, never a press.
const ESC_SCAN: i64 = 0x01;
const PRESS_KINDS: [&str; 5] = ["axis", "button", "hat", "key", "mouse"];
const DEFAULT_KINDS: [&str; 3] = ["axis", "button", "hat"];

/// The kinds `pressControl` listens to: a JSON array or a comma list; unknown names dropped;
/// empty (or nothing known) = axis, button and hat.
fn parse_kinds(text: &str) -> Vec<String> {
    let names: Vec<String> = match serde_json::from_str::<Value>(text) {
        Ok(Value::Array(items)) => items
            .iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect(),
        _ => text.split(',').map(|n| n.trim().to_owned()).collect(),
    };
    let mut kinds: Vec<String> = Vec::new();
    for name in names {
        if PRESS_KINDS.contains(&name.as_str()) && !kinds.contains(&name) {
            kinds.push(name);
        }
    }
    if kinds.is_empty() {
        kinds = DEFAULT_KINDS.map(str::to_owned).to_vec();
    }
    kinds
}

fn is_key(heard: &Heard) -> bool {
    heard.event_type == "key"
}

fn is_esc(heard: &Heard) -> bool {
    is_key(heard) && heard.identifier.first() == Some(&ESC_SCAN)
}

fn is_modifier(heard: &Heard) -> bool {
    is_key(heard)
        && heard
            .identifier
            .first()
            .is_some_and(|scan| MODIFIER_SCANS.contains(scan))
}

/// The press to report from what was heard: the last input that is not a held modifier key
/// (else the last), with the other held modifier keys as its modifiers. None when nothing was
/// heard or Esc was (Esc is never a press).
fn choose_press(inputs: &[Heard]) -> Option<(Heard, Vec<Heard>)> {
    if inputs.is_empty() || inputs.iter().any(is_esc) {
        return None;
    }
    let main = inputs
        .iter()
        .rposition(|h| !is_modifier(h))
        .unwrap_or(inputs.len() - 1);
    let modifiers = if is_key(&inputs[main]) {
        inputs
            .iter()
            .enumerate()
            .filter(|(i, h)| *i != main && is_modifier(h))
            .map(|(_, h)| h.clone())
            .collect()
    } else {
        Vec::new()
    };
    Some((inputs[main].clone(), modifiers))
}

/// What the program knows of a heard input's device.
struct DeviceFacts {
    name: String,
    vjoy: Option<u32>,
    ids: Option<(u16, u16)>,
}

fn device_facts(guid: &str) -> DeviceFacts {
    match plugins_port::port() {
        Some(p) => DeviceFacts {
            name: p.device_name(guid),
            vjoy: p.vjoy_number(guid),
            ids: p.device_ids(guid),
        },
        None => DeviceFacts {
            name: String::new(),
            vjoy: None,
            ids: None,
        },
    }
}

/// `controlPressed`'s JSON for a heard input and the facts of its device.
fn pressed_json_with(heard: &Heard, facts: &DeviceFacts) -> Value {
    let mut out = json!({
        "device": heard.guid,
        "deviceName": facts.name,
        "kind": heard.event_type,
        "id": heard.identifier.first().copied().unwrap_or(0),
        "isVjoy": facts.vjoy.is_some(),
    });
    if let Value::Object(map) = &mut out {
        if let Some(n) = facts.vjoy {
            map.insert("vjoyId".into(), json!(n));
        }
        // A pressed hat names its direction (15 S16, PLG-HAT-PRESS).
        if let Some(direction) = &heard.direction {
            map.insert("direction".into(), json!(direction));
        }
        // The stick's own numbers: the plugin names a physical stick by them (G8, S27).
        if let Some((vid, pid)) = facts.ids {
            map.insert("vid".into(), json!(vid));
            map.insert("pid".into(), json!(pid));
        }
        // A key's scan code is `id`; its extended flag tells right Ctrl/Alt and the pad keys.
        if is_key(heard) {
            map.insert(
                "extended".into(),
                json!(heard.identifier.get(1).copied().unwrap_or(0) != 0),
            );
        }
    }
    out
}

/// `controlPressed`'s JSON for a heard input.
fn pressed_json(heard: &Heard) -> Value {
    pressed_json_with(heard, &device_facts(&heard.guid))
}

/// The JSON of a chosen press: the main input and, for a key, its held modifiers.
fn press_report(main: &Heard, modifiers: &[Heard]) -> Value {
    let mut out = pressed_json(main);
    if is_key(main) {
        if let Value::Object(map) = &mut out {
            let held: Vec<Value> = modifiers.iter().map(pressed_json).collect();
            map.insert("modifiers".into(), Value::Array(held));
        }
    }
    out
}

impl qobject::PluginBridge {
    fn id(&self) -> String {
        self.plugin_id.to_string()
    }

    /// Only the first id counts: the factory sets it, nothing changes it after.
    fn set_plugin_id_to(mut self: Pin<&mut Self>, value: QString) {
        if !may_set_id(&self.plugin_id.to_string(), &value.to_string()) {
            return;
        }
        self.as_mut().rust_mut().plugin_id = value;
        self.plugin_id_changed();
    }

    fn get_name(&self) -> QString {
        let info = plugins_port::port().and_then(|p| p.info(&self.id()));
        text(&info.map(|i| i.name).unwrap_or_default())
    }

    fn get_version(&self) -> QString {
        let info = plugins_port::port().and_then(|p| p.info(&self.id()));
        text(&info.map(|i| i.version).unwrap_or_default())
    }

    fn get_profile_running(&self) -> bool {
        plugins_port::port().is_some_and(|p| p.profile_running())
    }

    fn get_can_undo(&self) -> bool {
        plugins_port::port().is_some_and(|p| p.can_undo(&self.id()))
    }

    fn get_busy(&self) -> bool {
        plugins_port::port().is_some_and(|p| p.busy(&self.id()))
    }

    fn call(mut self: Pin<&mut Self>, method: &QString, args_json: &QString) -> i32 {
        let request = next_request_id();
        let thread = self.qt_thread();
        let answer = Box::new(move |reply: String| {
            let queued = thread.queue(move |mut bridge| {
                bridge
                    .as_mut()
                    .answered(request, QString::from(reply.as_str()));
                bridge.busy_changed();
            });
            if queued.is_err() {
                ::log::debug!(target: "system", "PluginBridge: the window is gone");
            }
        });
        match plugins_port::port() {
            Some(port) => {
                port.call(
                    &self.id(),
                    u64::try_from(request).unwrap_or(0),
                    &method.to_string(),
                    &args_json.to_string(),
                    answer,
                );
            }
            None => answer(
                json!({"id": request, "ok": false, "error": {"code": "off", "text": NO_HOST}})
                    .to_string(),
            ),
        }
        self.as_mut().busy_changed();
        request
    }

    fn press_control(mut self: Pin<&mut Self>, kinds: &QString) {
        let kinds = parse_kinds(&kinds.to_string());
        let with_keys = kinds.iter().any(|k| k == "key");
        if self.get_profile_running() {
            self.as_mut().profile_running_changed();
            self.press_refused(text(PRESS_REFUSED_RUNNING));
            return;
        }
        self.as_mut().cancel_press();
        let thread = self.qt_thread();
        // The queue's closure is `Send`: the handle goes behind a lock (`Done` is `Sync`).
        let thread = Mutex::new(thread);
        let done: Done = Arc::new(move |inputs: Vec<Heard>| {
            let Some((heard, modifiers)) = choose_press(&inputs) else {
                return; // Esc held, or Esc heard: nothing pressed.
            };
            let json = press_report(&heard, &modifiers).to_string();
            let queued = lock(&thread).queue(move |mut bridge| {
                bridge.as_mut().rust_mut().listener = None;
                bridge.control_pressed(QString::from(json.as_str()));
            });
            if queued.is_err() {
                ::log::debug!(target: "system", "PluginBridge: the window is gone");
            }
        });
        let Some(listener) = relay::make(done) else {
            self.press_refused(text("The input listener is not available."));
            return;
        };
        if let Err(error) = listener.set_event_types(&kinds) {
            ::log::error!(target: "system", "PluginBridge: the listened types: {error}");
        }
        // Keys are heard with their held modifiers (Ctrl+K); the others one at a time.
        let _ = listener.set_multiple_inputs(with_keys);
        let _ = listener.set_enabled(true);
        self.as_mut().rust_mut().listener = Some(listener);
    }

    fn cancel_press(mut self: Pin<&mut Self>) {
        if let Some(listener) = self.as_mut().rust_mut().listener.take() {
            let _ = listener.set_enabled(false);
        }
    }

    fn preview_bindings(&self, json: &QString) -> QString {
        let answer = match plugins_port::port() {
            Some(port) => port.preview_bindings(&self.id(), &json.to_string()),
            None => json!({"ok": false, "refused": NO_HOST}).to_string(),
        };
        text(&answer)
    }

    fn add_bindings(self: Pin<&mut Self>, json: &QString) -> QString {
        let answer = match plugins_port::port() {
            Some(port) => port.add_bindings(&self.id(), &json.to_string()),
            None => json!({"ok": false, "refused": NO_HOST, "undo": false}).to_string(),
        };
        self.can_undo_changed();
        text(&answer)
    }

    fn undo(self: Pin<&mut Self>) -> QString {
        let answer = match plugins_port::port() {
            Some(port) => port.undo(&self.id()),
            None => json!({"ok": false, "text": NO_HOST}).to_string(),
        };
        self.can_undo_changed();
        text(&answer)
    }

    fn modes(&self) -> QString {
        text(
            &plugins_port::port()
                .map(|p| p.modes())
                .unwrap_or_else(|| json!({"current": "", "all": []}).to_string()),
        )
    }

    fn vjoy_devices(&self) -> QString {
        text(
            &plugins_port::port()
                .map(|p| p.vjoy_devices())
                .unwrap_or_else(|| "[]".to_owned()),
        )
    }

    fn linked_bindings(&self) -> QString {
        text(
            &plugins_port::port()
                .map(|p| p.linked_bindings(&self.id()))
                .unwrap_or_else(|| "[]".to_owned()),
        )
    }

    fn control_targets(&self, control_json: &QString, mode: &QString) -> QString {
        text(
            &plugins_port::port()
                .map(|p| p.control_targets(&control_json.to_string(), &mode.to_string()))
                .unwrap_or_else(|| json!({"targets": []}).to_string()),
        )
    }

    fn find_uses(&self, command: &QString) -> QString {
        text(
            &plugins_port::port()
                .map(|p| p.find_uses(&command.to_string()))
                .unwrap_or_else(|| json!({"bindings": []}).to_string()),
        )
    }

    fn go_to_binding(&self, json: &QString) {
        if let Some(port) = plugins_port::port() {
            port.go_to_binding(&json.to_string());
        }
    }

    fn remove_bindings(self: Pin<&mut Self>, command: &QString) -> QString {
        let answer = match plugins_port::port() {
            Some(port) => port.remove_bindings(&self.id(), &command.to_string()),
            None => json!({"ok": false, "text": NO_HOST, "removed": 0}).to_string(),
        };
        self.can_undo_changed();
        text(&answer)
    }

    fn devices(&self) -> QString {
        text(
            &plugins_port::port()
                .map(|p| p.devices())
                .unwrap_or_else(|| "[]".to_owned()),
        )
    }

    fn control_facts(&self, vid_pid: &QString) -> QString {
        text(
            &plugins_port::port()
                .map(|p| p.control_facts(&vid_pid.to_string()))
                .unwrap_or_else(|| "{}".to_owned()),
        )
    }

    fn vjoy_feeds(&self) -> QString {
        text(
            &plugins_port::port()
                .map(|p| p.vjoy_feeds())
                .unwrap_or_else(|| "{}".to_owned()),
        )
    }

    /// An answer that comes back on the window thread as `filesDone(request, reply)`.
    fn files_answer(&self, request: i32) -> plugins_port::Answer {
        let thread = self.qt_thread();
        Box::new(move |reply: String| {
            let queued = thread.queue(move |mut bridge| {
                bridge
                    .as_mut()
                    .files_done(request, QString::from(reply.as_str()));
                bridge.can_undo_changed();
            });
            if queued.is_err() {
                ::log::debug!(target: "system", "PluginBridge: the window is gone");
            }
        })
    }

    fn apply_files(self: Pin<&mut Self>, plan_json: &QString) -> i32 {
        let request = next_request_id();
        let answer = self.files_answer(request);
        match plugins_port::port() {
            Some(port) => port.apply_files(&self.id(), &plan_json.to_string(), answer),
            None => answer(json!({"ok": false, "error": NO_HOST}).to_string()),
        }
        request
    }

    fn undo_files(self: Pin<&mut Self>) -> i32 {
        let request = next_request_id();
        let answer = self.files_answer(request);
        match plugins_port::port() {
            Some(port) => port.undo_files(&self.id(), answer),
            None => answer(json!({"ok": false, "text": NO_HOST}).to_string()),
        }
        request
    }

    fn open_data_folder(&self) {
        if let Some(port) = plugins_port::port() {
            port.open_data_folder(&self.id());
        }
    }

    fn open_path(&self, path: &QString) -> QString {
        let answer = match plugins_port::port() {
            Some(port) => port.open_path(&path.to_string()),
            None => json!({"ok": false, "text": NO_HOST}).to_string(),
        };
        text(&answer)
    }

    fn path_exists(&self, path: &QString) -> bool {
        plugins_port::port().is_some_and(|p| p.path_exists(&path.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn heard(kind: &str, direction: Option<&str>) -> Heard {
        Heard {
            guid: "{ABC}".to_owned(),
            event_type: kind.to_owned(),
            identifier: vec![1],
            direction: direction.map(str::to_owned),
        }
    }

    /// PLG-HAT-PRESS: a pressed hat's `controlPressed` carries its direction, other controls
    /// carry none. Fails on the old code: `Heard` had no direction, so the JSON never had one.
    #[test]
    fn a_pressed_hat_names_its_direction() {
        let hat = pressed_json(&heard("hat", Some("north-east")));
        assert_eq!(hat["kind"], "hat");
        assert_eq!(hat["direction"], "north-east");
        let button = pressed_json(&heard("button", None));
        assert!(button.get("direction").is_none(), "{button}");
    }

    fn key(scan: i64, extended: i64) -> Heard {
        Heard {
            guid: "{KB}".to_owned(),
            event_type: "key".to_owned(),
            identifier: vec![scan, extended],
            direction: None,
        }
    }

    fn facts(ids: Option<(u16, u16)>) -> DeviceFacts {
        DeviceFacts {
            name: "Stick".to_owned(),
            vjoy: None,
            ids,
        }
    }

    /// G8/S27: a press on a stick carries its vendor and product number (the plugin writes
    /// `VVVVPPPP`); a device without them carries none. Fails on the old code: `controlPressed`
    /// had no `vid`/`pid`.
    #[test]
    fn a_pressed_stick_carries_its_vid_and_pid() {
        let stick = pressed_json_with(&heard("button", None), &facts(Some((0x231D, 0x0200))));
        assert_eq!(stick["vid"], 0x231D);
        assert_eq!(stick["pid"], 0x0200);
        let none = pressed_json_with(&heard("button", None), &facts(None));
        assert!(
            none.get("vid").is_none() && none.get("pid").is_none(),
            "{none}"
        );
    }

    /// G8: `pressControl(kinds)` takes a JSON array or a comma list, drops unknown names and
    /// falls back to axis, button, hat. Fails on the old code: no `kinds` and no key or mouse.
    #[test]
    fn the_press_kinds_are_read_from_text() {
        assert_eq!(parse_kinds(r#"["key","mouse"]"#), ["key", "mouse"]);
        assert_eq!(parse_kinds("button, key ,bogus,key"), ["button", "key"]);
        assert_eq!(parse_kinds(""), ["axis", "button", "hat"]);
        assert_eq!(parse_kinds("[\"nope\"]"), ["axis", "button", "hat"]);
    }

    /// G8 Rebind: Ctrl held then K pressed reports K with Ctrl as a modifier; a key press
    /// names its extended flag. Fails on the old code: only the first input was reported.
    #[test]
    fn a_key_press_reports_its_held_modifiers() {
        let inputs = [key(0x1D, 0), key(0x25, 0)];
        let (main, modifiers) = choose_press(&inputs).expect("a press");
        assert_eq!(main.identifier[0], 0x25);
        assert_eq!(modifiers.len(), 1);
        let report = press_report(&main, &modifiers);
        assert_eq!(report["kind"], "key");
        assert_eq!(report["extended"], false);
        assert_eq!(report["modifiers"][0]["id"], 0x1D);
        let right_alt = pressed_json_with(&key(0x38, 1), &facts(None));
        assert_eq!(right_alt["extended"], true);
    }

    /// A plugin's window can't make its bridge speak as another plugin: the id is set once.
    /// Fails on the old code: there was no `may_set_id` (and `pluginId` was writable from
    /// QML, so any id could be set at any time).
    #[test]
    fn the_plugin_id_is_set_once() {
        assert!(may_set_id("", "elite-dangerous"));
        assert!(!may_set_id("elite-dangerous", "other"));
        assert!(!may_set_id("", ""));
    }

    /// G8: Esc is the popup's cancel and never a press, alone or with other keys; nothing
    /// heard is no press. Fails on the old code: whatever came first was reported.
    #[test]
    fn esc_is_never_reported_as_a_press() {
        assert!(choose_press(&[key(ESC_SCAN, 0)]).is_none());
        assert!(choose_press(&[key(0x1D, 0), key(ESC_SCAN, 0)]).is_none());
        assert!(choose_press(&[]).is_none());
        let button = choose_press(&[heard("button", None)]).expect("a press");
        assert!(button.1.is_empty());
    }
}
