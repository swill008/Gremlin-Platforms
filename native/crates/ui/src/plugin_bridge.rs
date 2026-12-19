// SPDX-License-Identifier: GPL-3.0-only

//! `PluginBridge`: the one object a plugin's window sees, as its context property `plugin`
//! (15 S8, S9, S16; CONTRACT section 5). Made by the program for each plugin window
//! ([`new_address`]), owned by that window. Calls go to the plugin's own thread and answer
//! through `answered` on the Qt thread; binding requests, Undo, modes, vJoy devices and the
//! linked bindings are the program's plugin host, read through [`crate::plugins_port`].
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
        #[qproperty(QString, plugin_id, READ, WRITE = set_plugin_id_to, NOTIFY = plugin_id_changed)]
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
        /// `{"device", "deviceName", "kind", "id", "isVjoy", "vjoyId"?, "direction"?}`.
        #[qsignal]
        fn control_pressed(self: Pin<&mut PluginBridge>, json: QString);
        #[qsignal]
        fn press_refused(self: Pin<&mut PluginBridge>, text: QString);
        /// The open profile changed (or another one opened).
        #[qsignal]
        fn profile_changed(self: Pin<&mut PluginBridge>);

        fn set_plugin_id_to(self: Pin<&mut PluginBridge>, value: QString);
        fn get_name(self: &PluginBridge) -> QString;
        fn get_version(self: &PluginBridge) -> QString;
        fn get_profile_running(self: &PluginBridge) -> bool;
        fn get_can_undo(self: &PluginBridge) -> bool;
        fn get_busy(self: &PluginBridge) -> bool;

        /// Sends `method` with `args_json` to the plugin; the request id (`answered` carries it).
        #[qinvokable]
        fn call(self: Pin<&mut PluginBridge>, method: &QString, args_json: &QString) -> i32;
        /// Listens for the next control press on any device.
        #[qinvokable]
        fn press_control(self: Pin<&mut PluginBridge>);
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

/// A new `PluginBridge` for the plugin `id` as a `QObject*` address (0 when it couldn't be
/// made); the window it is given to owns it.
pub fn new_address(id: &str) -> usize {
    qobject::new_plugin_bridge(&QString::from(id)) as usize
}

fn text(value: &str) -> QString {
    QString::from(value)
}

/// `controlPressed`'s JSON for a heard input.
fn pressed_json(heard: &Heard) -> Value {
    let port = plugins_port::port();
    let name = port
        .as_ref()
        .map(|p| p.device_name(&heard.guid))
        .unwrap_or_default();
    let vjoy = port.as_ref().and_then(|p| p.vjoy_number(&heard.guid));
    let mut out = json!({
        "device": heard.guid,
        "deviceName": name,
        "kind": heard.event_type,
        "id": heard.identifier.first().copied().unwrap_or(0),
        "isVjoy": vjoy.is_some(),
    });
    if let (Some(n), Value::Object(map)) = (vjoy, &mut out) {
        map.insert("vjoyId".into(), json!(n));
    }
    // A pressed hat names its direction (15 S16, PLG-HAT-PRESS).
    if let (Some(direction), Value::Object(map)) = (&heard.direction, &mut out) {
        map.insert("direction".into(), json!(direction));
    }
    out
}

impl qobject::PluginBridge {
    fn id(&self) -> String {
        self.plugin_id.to_string()
    }

    fn set_plugin_id_to(mut self: Pin<&mut Self>, value: QString) {
        if self.plugin_id == value {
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

    fn press_control(mut self: Pin<&mut Self>) {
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
            let Some(heard) = inputs.first().cloned() else {
                return; // Esc held: nothing pressed.
            };
            let json = pressed_json(&heard).to_string();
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
        let types = ["axis", "button", "hat"].map(str::to_owned);
        if let Err(error) = listener.set_event_types(&types) {
            ::log::error!(target: "system", "PluginBridge: the listened types: {error}");
        }
        let _ = listener.set_multiple_inputs(false);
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

    fn open_data_folder(&self) {
        if let Some(port) = plugins_port::port() {
            port.open_data_folder(&self.id());
        }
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
}
