// SPDX-License-Identifier: GPL-3.0-only

//! Program events for plugins (15; gripe list 2 item 16): a plugin whose manifest lists
//! `events` hears, while it is on (window open or not), `event {...}` on its thread:
//!
//! - `{"kind": "running", "running": bool}`: the profile started or stopped running (and
//!   once when the plugin starts, so it need not ask);
//! - `{"kind": "devices", "plugged": [...], "unplugged": [...]}`: devices came or went, each
//!   `{guid, name, vid, pid}`, from [`HostWorld::devices`](super::HostWorld::devices) compared
//!   with the list before (taken when the host starts, so nothing is told at start);
//! - `{"kind": "profile"}`: another profile was opened.
//!
//! The host hears running and profile through `plugins_port::listen` and devices from the
//! engine's device listener (`shell/program.rs`). Nothing here holds a host lock while it
//! pushes; the worker coalesces (the newest event of a kind wins). An event a plugin takes no
//! more of is a PLUGIN line while the Plugin activity row is selected (15 S55).

use std::sync::{Arc, Weak};

use gremlin_ui::plugins_port::{self, PortEvent};
use serde_json::{json, Value};

use gremlin_core::trace;

use super::PluginHost;
use crate::plugin_trace;

/// The host hears the port's running and profile changes until it is gone.
pub(crate) fn listen(host: &Arc<PluginHost>) {
    let weak: Weak<PluginHost> = Arc::downgrade(host);
    plugins_port::listen(Box::new(move |event| {
        let Some(host) = weak.upgrade() else {
            return false;
        };
        on_port_event(&host, event);
        true
    }));
}

/// A port event, as plugins hear it (others are not theirs).
pub(crate) fn on_port_event(host: &PluginHost, event: PortEvent) {
    match event {
        PortEvent::RunningChanged => {
            let running = host.world().profile_running();
            send(
                host,
                "running",
                json!({"kind": "running", "running": running}),
            );
        }
        PortEvent::ProfileChanged => send(host, "profile", json!({"kind": "profile"})),
        _ => {}
    }
}

/// The devices changed: plugged and unplugged against the list before; nothing when equal.
pub(crate) fn devices_changed(host: &PluginHost) {
    let now = device_list(&host.world().devices());
    let before = host.swap_devices(now.clone());
    let (plugged, unplugged) = device_diff(&before, &now);
    if plugged.is_empty() && unplugged.is_empty() {
        return;
    }
    send(
        host,
        "devices",
        json!({"kind": "devices", "plugged": plugged, "unplugged": unplugged}),
    );
}

/// `[{guid, name, vid, pid}]` of the world's device list (plugged ones only).
pub(crate) fn device_list(devices: &Value) -> Vec<Value> {
    devices
        .as_array()
        .into_iter()
        .flatten()
        .filter(|d| d.get("plugged").and_then(Value::as_bool).unwrap_or(true))
        .map(|d| json!({"guid": d["guid"], "name": d["name"], "vid": d["vid"], "pid": d["pid"]}))
        .collect()
}

fn guid_of(device: &Value) -> String {
    device["guid"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_lowercase()
}

/// (plugged, unplugged): by guid.
pub(crate) fn device_diff(before: &[Value], now: &[Value]) -> (Vec<Value>, Vec<Value>) {
    let plugged = now
        .iter()
        .filter(|d| !before.iter().any(|b| guid_of(b) == guid_of(d)))
        .cloned()
        .collect();
    let unplugged = before
        .iter()
        .filter(|b| !now.iter().any(|d| guid_of(d) == guid_of(b)))
        .cloned()
        .collect();
    (plugged, unplugged)
}

/// `event` to every plugin that is on and listed `kind` in its manifest.
fn send(host: &PluginHost, kind: &str, args: Value) {
    for worker in host.workers_hearing(kind) {
        if !worker.push("event", args.clone()) {
            plugin_trace::dropped(
                trace::global(),
                worker.name(),
                || format!("event {kind}"),
                "the plugin takes no more calls",
            );
        }
    }
}
