// SPDX-License-Identifier: GPL-3.0-only

//! What the Calibration, OSC Server and OSC Feedback screens ask of the program (J3
//! BACKEND-WIRING group 6): their ports over the engine, the module files' owner, OSC's file
//! owner, the notice hub and the Qt clipboard, and the one call that installs the three
//! backends ([`install`]). Python: `rust_install._CalibrationBackend`, `_OscServerBackend`
//! and `_OscFeedbackBackend` over `gremlin.modules.*`, `osc_discovery` and `action_state`.

use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use gremlin_core::config::Config;
use gremlin_core::modules::GateSources;
use gremlin_core::notices::{Delivery, NoticeHub, SubscriptionId, Topic};
use gremlin_core::notices::{Notice, Origin};
use gremlin_core::owners::{ConfigOwner, Doc, OscFilesOwner};
use gremlin_core::sync::lock;
use gremlin_core::trace;
use gremlin_os_win::osc_discovery::mdns::{MdnsTransport, SystemHost};
use gremlin_os_win::osc_discovery::{
    Announcement, Browser, Discovery, Session, Settings, Sink, Transport,
};
use gremlin_os_win::osc_manager::OscManager;
use gremlin_ui::backends::calibration::{self, CalibrationWorld};
use gremlin_ui::backends::osc_feedback::{self, LogicalControls, StatefulActions, VjoyIds};
use gremlin_ui::backends::osc_server::{self, Clipboard, DiscoveryPort, RealDiscovery};
use gremlin_ui_shim::app_ffi::app_shim;
use serde_json::Value;

use crate::osc_host::AppOscHost;
use crate::runtime::{Part, Runtime, Step};
use crate::test_mode::Engine;

// ---- Calibration ----------------------------------------------------------------------

/// Calibration's world: the engine's connected sticks and axes, the module files' folder and
/// the input modules (`hardware.device_info`, `store.modules_dir`,
/// `EventListener.reload_calibration`).
pub(crate) struct EngineCalibrationWorld {
    engine: Arc<Engine>,
}

impl EngineCalibrationWorld {
    pub(crate) fn new(engine: Arc<Engine>) -> Self {
        Self { engine }
    }
}

impl CalibrationWorld for EngineCalibrationWorld {
    fn modules_dir(&self) -> PathBuf {
        self.engine.modules_dir()
    }

    fn sources(&self) -> GateSources {
        self.engine.gate_sources()
    }

    fn axes(&self, guid: &str) -> Option<Vec<u32>> {
        self.engine.stick_axes(guid)
    }

    fn reload_calibration(&self, _guid: &str, _axis_id: u32) {
        // The module layer swaps every curve at once, so the saved axis is not named.
        self.engine.reload_calibrations();
    }
}

// ---- OSC Feedback ---------------------------------------------------------------------

/// Feedback's three ports over the engine: the Logical Device's controls, the vJoy devices
/// and the open profile's stateful actions.
pub(crate) struct EngineFeedbackPorts {
    engine: Arc<Engine>,
}

impl EngineFeedbackPorts {
    pub(crate) fn new(engine: Arc<Engine>) -> Self {
        Self { engine }
    }
}

impl LogicalControls for EngineFeedbackPorts {
    fn controls(&self) -> Vec<Doc> {
        self.engine.logical_controls()
    }
}

impl VjoyIds for EngineFeedbackPorts {
    fn ids(&self) -> Result<Vec<i64>, String> {
        Ok(self.engine.vjoy_device_ids())
    }
}

impl StatefulActions for EngineFeedbackPorts {
    fn actions(&self) -> Option<Vec<(String, String)>> {
        self.engine.stateful_actions()
    }
}

// ---- OSC Server -----------------------------------------------------------------------

/// `QGuiApplication.clipboard().setText` through the Qt shim. Tests that call it assert the
/// off-screen platform first (a test once cleared the user's real clipboard).
pub(crate) struct QtClipboard;

impl Clipboard for QtClipboard {
    fn set_text(&self, text: &str) -> bool {
        app_shim::app_clipboard_set_text(text)
    }
}

/// Test mode's network: sessions open and nothing leaves this PC (nothing is announced,
/// nothing is found).
pub(crate) struct OffTransport;

struct OffSession;
struct OffBrowser;

impl Transport for OffTransport {
    fn open(&self) -> Result<Box<dyn Session>, String> {
        Ok(Box::new(OffSession))
    }
}

impl Session for OffSession {
    fn register(&mut self, announcement: &Announcement) -> Result<String, String> {
        Ok(announcement.name.clone())
    }
    fn unregister(&mut self, _name: &str) -> Result<(), String> {
        Ok(())
    }
    fn browse(&mut self, _service_type: &str, _sink: Sink) -> Result<Box<dyn Browser>, String> {
        Ok(Box::new(OffBrowser))
    }
    fn close(&mut self) -> Result<(), String> {
        Ok(())
    }
}

impl Browser for OffBrowser {
    fn cancel(&mut self) -> Result<(), String> {
        Ok(())
    }
}

/// `osc_discovery.apply_settings`' reading of OSC's server settings: `announce`, `port`,
/// `host`, `find_devices` (Python truthiness; `int(server.get("port") or 0)`).
pub(crate) fn settings_of(server: &Doc) -> Settings {
    let truthy = |key: &str| match server.get(key) {
        None | Some(Value::Null) => false,
        Some(Value::Bool(b)) => *b,
        Some(Value::Number(n)) => n.as_f64().is_none_or(|f| f != 0.0),
        Some(Value::String(s)) => !s.is_empty(),
        Some(Value::Array(a)) => !a.is_empty(),
        Some(Value::Object(o)) => !o.is_empty(),
    };
    let port = match server.get("port") {
        Some(Value::Number(n)) => n.as_i64().or_else(|| n.as_f64().map(|f| f.trunc() as i64)),
        Some(Value::String(s)) => s.trim().parse().ok(),
        _ => None,
    }
    .unwrap_or(0);
    let host = match server.get("host") {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    };
    Settings {
        announce: truthy("announce"),
        port,
        host,
        find_devices: truthy("find_devices"),
    }
}

/// OSC discovery over `transport`: its file's switches, and `oscDevicesFound` on the hub when
/// the list changes.
pub(crate) fn make_discovery(
    transport: Arc<dyn Transport>,
    files: Arc<dyn OscFilesOwner>,
    hub: Arc<dyn NoticeHub>,
) -> Discovery {
    Discovery::new(
        transport,
        Arc::new(SystemHost),
        Arc::new(move || {
            files
                .read_server()
                .map(|server| settings_of(&server))
                .map_err(|e| e.to_string())
        }),
        Arc::new(move || {
            hub.send(Notice::Plain(Topic::OscDevicesFound), Origin::Rust);
        }),
    )
}

/// The runtime's OSC discovery step (S7 at quit, step 83 at start): follows OSC's server
/// settings while the program runs. Off in test mode (`start(true)` does nothing).
pub(crate) struct DiscoveryPart {
    discovery: Discovery,
    hub: Arc<dyn NoticeHub>,
    test_mode: bool,
    subscription: Mutex<Option<SubscriptionId>>,
}

impl DiscoveryPart {
    pub(crate) fn new(discovery: Discovery, hub: Arc<dyn NoticeHub>, test_mode: bool) -> Self {
        Self {
            discovery,
            hub,
            test_mode,
            subscription: Mutex::new(None),
        }
    }
}

impl Part for DiscoveryPart {
    /// `osc_discovery.start()`: connects `oscServerSettingsChanged` and applies the settings.
    fn start(&self) -> Result<(), String> {
        if !self.test_mode {
            let mut held = lock(&self.subscription);
            if held.is_none() {
                let discovery = self.discovery.clone();
                *held = Some(self.hub.subscribe(
                    Topic::OscServerSettingsChanged,
                    Delivery::Auto,
                    Arc::new(move |_| discovery.apply_settings()),
                ));
            }
        }
        self.discovery.start(self.test_mode);
        Ok(())
    }

    /// `osc_discovery.shutdown()`.
    fn stop(&self, limit: Duration) -> Result<(), String> {
        let id = lock(&self.subscription).take();
        if let Some(id) = id {
            self.hub.unsubscribe(id);
        }
        self.discovery.shutdown(limit);
        Ok(())
    }
}

/// The runtime's OSC always-listen step (S6 at quit, step 87 at start): the port is open
/// whenever "Listen for OSC messages" is on and the program is open (09 S172a), and follows
/// OSC's file: a changed host, port or allow-list rebinds (`oscServerSettingsChanged` ->
/// `sync_bind`), read afresh each time (`server_settings()`); the open profile's OSC inputs
/// follow the file too (`ProfileModel::refresh_osc_items`, the profile host's own hooks).
pub(crate) struct OscListenPart {
    host: Arc<AppOscHost>,
    manager: OscManager,
    hub: Arc<dyn NoticeHub>,
    subscriptions: Mutex<Vec<SubscriptionId>>,
}

impl OscListenPart {
    pub(crate) fn new(host: Arc<AppOscHost>, manager: OscManager, hub: Arc<dyn NoticeHub>) -> Self {
        Self {
            host,
            manager,
            hub,
            subscriptions: Mutex::new(Vec::new()),
        }
    }
}

impl Part for OscListenPart {
    /// `_osc_open_always()`; `oscServerSettingsChanged`, `oscDeviceModified` and
    /// `oscDeviceReloaded` read the file again and rebind.
    fn start(&self) -> Result<(), String> {
        {
            let mut held = lock(&self.subscriptions);
            if held.is_empty() {
                for topic in [
                    Topic::OscServerSettingsChanged,
                    Topic::OscDeviceModified,
                    Topic::OscDeviceReloaded,
                ] {
                    let host = Arc::clone(&self.host);
                    let manager = self.manager.clone();
                    held.push(self.hub.subscribe(
                        topic,
                        Delivery::Auto,
                        Arc::new(move |_| {
                            host.reload();
                            manager.sync_bind();
                        }),
                    ));
                }
            }
        }
        self.host.reload();
        self.manager.open_always();
        Ok(())
    }

    /// `close_always()` at quit: the port closes unless something else still holds it.
    fn stop(&self, _limit: Duration) -> Result<(), String> {
        let subscriptions = std::mem::take(&mut *lock(&self.subscriptions));
        for id in subscriptions {
            self.hub.unsubscribe(id);
        }
        self.manager.close_always();
        Ok(())
    }
}

// ---- The install ----------------------------------------------------------------------

/// Installs the Calibration, OSC Server and OSC Feedback backends over the runtime's owners
/// (Python `install_defaults`), and adds OSC discovery's part to the runtime. `test_mode`:
/// the fake network (nothing leaves this PC).
pub(crate) fn install(
    runtime: &Runtime,
    config: &Arc<Config>,
    notices: &Arc<dyn NoticeHub>,
    test_mode: bool,
) {
    let Some(engine) = runtime.engine() else {
        return;
    };
    let config_owner = Arc::clone(config) as Arc<dyn ConfigOwner>;
    if let Some(modules) = runtime.module_store() {
        let world = Arc::new(EngineCalibrationWorld::new(Arc::clone(engine)));
        let feed = calibration::install(world, Arc::clone(modules), config_owner);
        engine.set_calibration_feed(feed);
    }
    let Some(files) = runtime.osc_files() else {
        return;
    };
    let files: Arc<dyn OscFilesOwner> = Arc::clone(files) as Arc<dyn OscFilesOwner>;
    let transport: Arc<dyn Transport> = if test_mode {
        Arc::new(OffTransport)
    } else {
        Arc::new(MdnsTransport)
    };
    // OSC's own errors reach the window (`showError`), and its port follows the program.
    engine.osc_host().set_notices(Arc::clone(notices));
    runtime.add_part(
        Step::OscAlwaysListen,
        Arc::new(OscListenPart::new(
            engine.osc_host(),
            engine.osc_manager(),
            Arc::clone(notices),
        )),
    );
    let discovery = make_discovery(transport, Arc::clone(&files), Arc::clone(notices));
    runtime.add_part(
        Step::OscDiscovery,
        Arc::new(DiscoveryPart::new(
            discovery.clone(),
            Arc::clone(notices),
            test_mode,
        )),
    );
    osc_server::install(
        Arc::clone(&files),
        Some(Arc::new(RealDiscovery(discovery)) as Arc<dyn DiscoveryPort>),
        Arc::new(SystemHost),
        Arc::new(QtClipboard),
        trace::global().clone(),
        notices,
    );
    let ports = Arc::new(EngineFeedbackPorts::new(Arc::clone(engine)));
    osc_feedback::install(
        files,
        Arc::clone(&ports) as Arc<dyn LogicalControls>,
        Arc::clone(&ports) as Arc<dyn VjoyIds>,
        ports as Arc<dyn StatefulActions>,
        trace::global().clone(),
        notices,
    );
}

#[cfg(test)]
mod tests;
