// SPDX-License-Identifier: GPL-3.0-only

//! OSC's Module Setup Server section, Rust backend (J2-W3A; 09 S96, S97, S160,
//! D-09-OSC-FILE, D-09-OSC-DISCOVERY): [`ServerBackend`] over OSC's file owner, discovery,
//! this PC's addresses, the clipboard and the tracer. Python: `rust_install._OscServerBackend`
//! (with `osc_option.add_sender`, `remove_sender` and `read_pc_addresses`).
//!
//! The hub's `oscServerSettingsChanged`, `oscDeviceReloaded` and `oscDevicesFound` notices
//! reach every live model through [`RustOscServerBackend::subscribe`]; a notice that comes in
//! while a model is in a call of this backend waits for the model (`take_notices`).

use std::sync::Arc;

use gremlin_core::notices::{Delivery, NoticeHub, SubscriptionId, Topic};
use gremlin_core::osc_files::OscError;
use gremlin_core::owners::OscFilesOwner;
use gremlin_core::trace::{OscArea, OscOpts, Tracer};
use gremlin_os_win::osc_discovery::{self, HostInfo};
use serde_json::{Map, Value};

use super::osc_senders::{add_sender, remove_sender};
use crate::osc_server_window::{Found, Notice, SenderResult, ServerBackend};
use crate::py_value::py_int;

/// `osc_device_file.write_*`'s `who` for this section.
const WHO: &str = "OSC Module Setup";

/// What the Server section asks of discovery (`gremlin.osc_discovery`).
pub trait DiscoveryPort: Send + Sync {
    /// `set_announce(on, port)`: the host is left out, as the Python backend did. An Err is
    /// Python's exception from the call.
    fn set_announce(&self, on: bool, port: i64) -> Result<(), String>;
    fn set_find(&self, on: bool) -> Result<(), String>;
    /// `found()`: the devices found, sorted by name.
    fn found(&self) -> Vec<osc_discovery::Row>;
    /// `available()`: the discovery library can be used.
    fn available(&self) -> bool;
}

/// The real discovery: `mdns-sd` is built in, so it is always available.
pub struct RealDiscovery(pub osc_discovery::Discovery);

impl DiscoveryPort for RealDiscovery {
    fn set_announce(&self, on: bool, port: i64) -> Result<(), String> {
        self.0.set_announce(on, port, "");
        Ok(())
    }
    fn set_find(&self, on: bool) -> Result<(), String> {
        self.0.set_find(on);
        Ok(())
    }
    fn found(&self) -> Vec<osc_discovery::Row> {
        self.0.found()
    }
    fn available(&self) -> bool {
        true
    }
}

/// The clipboard (`QGuiApplication.clipboard().setText`).
pub trait Clipboard: Send + Sync {
    /// Puts text on the clipboard; false without a GUI application.
    fn set_text(&self, text: &str) -> bool;
}

/// The notices that came in during the last call (the model's `take_notices`).
pub type TakeNotices = Arc<dyn Fn() -> Vec<Notice> + Send + Sync>;
/// Tells every live model (`reload_all` / `found_all`).
pub type Tell = Arc<dyn Fn(Notice) + Send + Sync>;

/// `_failed(what, exc)` of the Python backends: the log line and the Setup trace line of a
/// write that did not go through (shared with the Feedback section).
pub fn write_failed(tracer: &Tracer, what: &str, why: &str) {
    log::error!(target: "system", "OSC: {what} not written: {why}");
    tracer.osc(
        OscArea::Setup,
        &format!("{what} not written: {why}"),
        OscOpts {
            warning: true,
            key: Some("write"),
            ..OscOpts::default()
        },
    );
}

pub struct RustOscServerBackend {
    files: Arc<dyn OscFilesOwner>,
    discovery: Option<Arc<dyn DiscoveryPort>>,
    host: Arc<dyn HostInfo>,
    clipboard: Arc<dyn Clipboard>,
    tracer: Tracer,
    take: TakeNotices,
}

impl RustOscServerBackend {
    pub fn new(
        files: Arc<dyn OscFilesOwner>,
        discovery: Option<Arc<dyn DiscoveryPort>>,
        host: Arc<dyn HostInfo>,
        clipboard: Arc<dyn Clipboard>,
        tracer: Tracer,
        take: TakeNotices,
    ) -> Self {
        Self {
            files,
            discovery,
            host,
            clipboard,
            tracer,
            take,
        }
    }

    /// `_failed`: a failed write is logged and traced.
    fn failed(&self, what: &str, why: &str) {
        write_failed(&self.tracer, what, why);
    }

    /// A call that raised something that is not a written-file error: the slot logs it
    /// and the call reads as nothing.
    fn raised(slot: &str, error: &OscError) {
        match error {
            OscError::Overflow(why) => log::error!("{slot} raised: OverflowError: {why}"),
            OscError::Hook(why) => log::error!("{slot} raised: {why}"),
        }
    }

    fn quietly<T>(slot: &str, result: Result<T, OscError>, default: T) -> T {
        result.unwrap_or_else(|e| {
            Self::raised(slot, &e);
            default
        })
    }

    /// Makes every live model read again on the hub's notices
    /// (`signal.oscServerSettingsChanged`, `oscDeviceReloaded`, `oscDevicesFound`).
    pub fn subscribe(hub: &Arc<dyn NoticeHub>, tell: Tell) -> Vec<SubscriptionId> {
        [
            (Topic::OscServerSettingsChanged, Notice::Reload),
            (Topic::OscDeviceReloaded, Notice::Reload),
            (Topic::OscDevicesFound, Notice::Found),
        ]
        .into_iter()
        .map(|(topic, notice)| {
            let tell = Arc::clone(&tell);
            hub.subscribe(topic, Delivery::Auto, Arc::new(move |_| tell(notice)))
        })
        .collect()
    }
}

fn sender_result(result: OscResultSender) -> SenderResult {
    match result {
        Ok((ok, why)) => SenderResult {
            ok,
            why,
            error: false,
        },
        Err(()) => SenderResult {
            ok: false,
            why: String::new(),
            error: true,
        },
    }
}

type OscResultSender = Result<(bool, String), ()>;

impl ServerBackend for RustOscServerBackend {
    fn take_notices(&self) -> Vec<Notice> {
        (self.take)()
    }

    fn read_server(&self) -> Map<String, Value> {
        Self::quietly(
            "OscServerModel.reload",
            self.files.read_server(),
            Map::new(),
        )
    }

    fn read_targets(&self) -> Vec<Map<String, Value>> {
        Self::quietly(
            "OscServerModel.reload",
            self.files.read_targets(),
            Vec::new(),
        )
    }

    fn write_server(&self, settings: &Map<String, Value>) -> bool {
        match self.files.write_server(settings, WHO) {
            Ok(_) => true,
            Err(OscError::Hook(why)) => {
                self.failed("server settings", &why);
                false
            }
            Err(error) => {
                Self::raised("OscServerModel.setValue", &error);
                false
            }
        }
    }

    fn write_targets(&self, targets: &[Map<String, Value>]) -> bool {
        match self.files.write_targets(targets, WHO) {
            Ok(_) => true,
            Err(OscError::Hook(why)) => {
                self.failed("targets", &why);
                false
            }
            Err(error) => {
                Self::raised("OscServerModel.addTarget", &error);
                false
            }
        }
    }

    fn new_id(&self) -> String {
        Self::quietly(
            "OscServerModel.addTarget",
            self.files.new_id(),
            String::new(),
        )
    }

    fn add_sender(&self, text: &str) -> SenderResult {
        match add_sender(self.files.as_ref(), text) {
            Ok(answer) => sender_result(Ok(answer)),
            Err(OscError::Hook(why)) => {
                self.failed("allowed senders", &why);
                sender_result(Err(()))
            }
            Err(error) => {
                Self::raised("OscServerModel.addSender", &error);
                SenderResult {
                    ok: false,
                    why: String::new(),
                    error: false,
                }
            }
        }
    }

    fn remove_sender(&self, entry: &str) -> SenderResult {
        match remove_sender(self.files.as_ref(), entry) {
            Ok(done) => sender_result(Ok((done, String::new()))),
            Err(OscError::Hook(why)) => {
                self.failed("allowed senders", &why);
                sender_result(Err(()))
            }
            Err(error) => {
                Self::raised("OscServerModel.removeSender", &error);
                SenderResult {
                    ok: false,
                    why: String::new(),
                    error: false,
                }
            }
        }
    }

    fn apply_discovery(&self, key: &str, port: &str, announce: bool, find: bool) -> bool {
        let Some(discovery) = &self.discovery else {
            return false;
        };
        if !matches!(key, "announce" | "find_devices" | "port") {
            return false;
        }
        // Discovery trouble never stops a save: it is logged, traced and reads false.
        let attempt = || -> Result<bool, String> {
            if matches!(key, "announce" | "port") {
                // `int(str(port))`
                let number = py_int(port)
                    .and_then(|n| n.small())
                    .ok_or_else(|| format!("invalid literal for int(): {port:?}"))?;
                discovery.set_announce(announce, number)?;
            }
            if key == "find_devices" {
                discovery.set_find(find)?;
                return Ok(true);
            }
            Ok(false)
        };
        attempt().unwrap_or_else(|_| {
            log::error!(target: "system", "OSC: discovery switch not applied");
            self.tracer.osc(
                OscArea::Setup,
                "discovery switch not applied",
                OscOpts {
                    warning: true,
                    key: Some("option"),
                    ..OscOpts::default()
                },
            );
            false
        })
    }

    fn found(&self) -> Vec<Found> {
        let Some(discovery) = &self.discovery else {
            return Vec::new();
        };
        discovery
            .found()
            .into_iter()
            .filter(|row| !row.host.is_empty())
            .map(|row| Found {
                name: if row.name.is_empty() {
                    row.host.clone()
                } else {
                    row.name
                },
                host: row.host,
                port: i64::from(row.port),
            })
            .collect()
    }

    fn discovery_available(&self) -> bool {
        self.discovery.as_ref().is_some_and(|d| d.available())
    }

    fn pc_addresses(&self) -> Vec<String> {
        // 0.0.0.0 means "all addresses": an app can't send to it.
        let own: Vec<String> = self
            .host
            .local_ipv4_addresses()
            .into_iter()
            .filter(|ip| ip != "127.0.0.1" && ip != "0.0.0.0")
            .collect();
        if own.is_empty() {
            vec!["127.0.0.1".to_owned()]
        } else {
            own
        }
    }

    fn copy_text(&self, text: &str) -> bool {
        self.clipboard.set_text(text)
    }
}

/// The program's wiring (J3): installs the backend and tells every live model on the hub's
/// notices. `clipboard` is the Qt clipboard (`QGuiApplication`), made by the app.
#[cfg(feature = "qt_base")]
pub fn install(
    files: Arc<dyn OscFilesOwner>,
    discovery: Option<Arc<dyn DiscoveryPort>>,
    host: Arc<dyn HostInfo>,
    clipboard: Arc<dyn Clipboard>,
    tracer: Tracer,
    hub: &Arc<dyn NoticeHub>,
) -> Vec<SubscriptionId> {
    let take: TakeNotices = Arc::new(crate::osc_server_model::take_notices);
    crate::osc_server_window::set_backend(Arc::new(RustOscServerBackend::new(
        files, discovery, host, clipboard, tracer, take,
    )));
    let tell: Tell = Arc::new(|notice| match notice {
        Notice::Reload => crate::osc_server_model::reload_all(),
        Notice::Found => crate::osc_server_model::found_all(),
    });
    RustOscServerBackend::subscribe(hub, tell)
}

#[cfg(test)]
mod tests;
