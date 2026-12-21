// SPDX-License-Identifier: GPL-3.0-only

//! The OSC Monitor, Rust backend (J2-W2A; 09 D-09-OSC-MONITOR, S138): [`MonitorBackend`] over
//! the OSC manager (the traffic log and the port holder), OSC's file owner (Allowed senders)
//! and the tracer. Python: `rust_install._OscMonitorBackend` read `osc_traffic`, `OscRuntime()`,
//! `osc_option.add_sender` and `trace.osc`.
//!
//! Each new message reaches the models through the sink, on the thread that noted it (the
//! listener's or a sender's): `osc_monitor_model::note` takes it in the call on the Qt
//! thread and queues it to every model from any other thread, so the models see the
//! messages in the order they were noted. Listening is counted as the Python backend did
//! (one traffic listener for any number of active models).

use std::sync::{Arc, Mutex};

use gremlin_core::osc_files::OscError;
use gremlin_core::owners::OscFilesOwner;
use gremlin_core::py_repr::float_repr;
use gremlin_core::sync::lock;
use gremlin_core::trace::{OscArea, OscOpts, Tracer};
use gremlin_os_win::osc_manager::OscManager;
use gremlin_os_win::osc_traffic::{Direction, Entry as TrafficEntry};
use serde_json::json;

use super::osc_py::arg_of;
use super::osc_senders::add_sender;
use crate::osc_monitor_window::{Arg, Entry, MonitorBackend};

/// The Monitor's message sink: the entry and its JSON text (the model's `note`).
pub type NoteSink = Arc<dyn Fn(&Entry, &str) + Send + Sync>;
/// The local zone's offset in seconds east of UTC at a Unix time (`time.localtime(t).tm_gmtoff`).
pub type LocalOffset = Arc<dyn Fn(f64) -> i64 + Send + Sync>;

/// `osc_option.add_sender`'s failure text for a file that can't be written.
/// What the OSC pages say when their file could not be written (gripe 93): the file and the
/// reason of the last failed write, in the one wording of `stores::plain_save_failure`.
pub fn not_written() -> String {
    gremlin_core::stores::last_write_failure_notice()
}

struct Listening {
    /// Active models that asked for messages.
    count: usize,
    /// The traffic listener, while any model listens.
    id: Option<u64>,
}

pub struct RustOscMonitorBackend {
    manager: OscManager,
    files: Arc<dyn OscFilesOwner>,
    tracer: Tracer,
    offset: LocalOffset,
    sink: NoteSink,
    listening: Mutex<Listening>,
}

impl RustOscMonitorBackend {
    pub fn new(
        manager: OscManager,
        files: Arc<dyn OscFilesOwner>,
        tracer: Tracer,
        offset: LocalOffset,
        sink: NoteSink,
    ) -> Self {
        Self {
            manager,
            files,
            tracer,
            offset,
            sink,
            listening: Mutex::new(Listening { count: 0, id: None }),
        }
    }
}

/// The Monitor's entry for a traffic entry (`osc_entry_json`).
pub fn entry_of(entry: &TrafficEntry, offset: &LocalOffset) -> Entry {
    Entry {
        seq: entry.seq,
        time: entry.time,
        utc_offset: offset(entry.time),
        outgoing: entry.direction == Direction::Out,
        address: entry.address.clone(),
        args: entry.args.iter().map(arg_of).collect(),
        peer: entry.peer.clone(),
        matched: entry.matched.clone(),
    }
}

/// The text `Entry::from_json` reads back (the model gets it with each message).
pub fn entry_json(entry: &Entry) -> String {
    let arg = |arg: &Arg| match arg {
        Arg::Bool(b) => json!(["b", b]),
        Arg::Int(n) => json!(["i", n]),
        Arg::Float(f) => json!(["f", float_repr(*f)]),
        Arg::Str(s) => json!(["s", s]),
        Arg::Bytes(len, number) => json!(["y", len, number.map(float_repr)]),
        Arg::Other(s) => json!(["o", s]),
    };
    json!({
        "seq": entry.seq,
        "time": entry.time,
        "utc_offset": entry.utc_offset,
        "direction": if entry.outgoing { "out" } else { "in" },
        "address": entry.address,
        "args": entry.args.iter().map(arg).collect::<Vec<_>>(),
        "peer": entry.peer,
        "matched": entry.matched,
    })
    .to_string()
}

impl MonitorBackend for RustOscMonitorBackend {
    fn recent(&self) -> Vec<Entry> {
        self.manager
            .shared()
            .traffic()
            .recent()
            .iter()
            .map(|e| entry_of(e, &self.offset))
            .collect()
    }

    fn listen(&self, on: bool) {
        let traffic = self.manager.shared().traffic();
        let mut listening = lock(&self.listening);
        if on {
            listening.count += 1;
            if listening.count == 1 {
                let (sink, offset) = (Arc::clone(&self.sink), Arc::clone(&self.offset));
                let id = traffic.add_listener(Arc::new(move |entry| {
                    let entry = entry_of(entry, &offset);
                    sink(&entry, &entry_json(&entry));
                }));
                listening.id = Some(id);
            }
        } else {
            listening.count = listening.count.saturating_sub(1);
            if listening.count == 0 {
                if let Some(id) = listening.id.take() {
                    traffic.remove_listener(id);
                }
            }
        }
    }

    fn hold_open(&self, token: &str) {
        self.manager.hold_open(token);
    }

    fn release_open(&self, token: &str) {
        self.manager.release_open(token);
    }

    fn paused_note(&self, address: &str) {
        self.tracer.osc(
            OscArea::Setup,
            &format!("Monitor paused: {address} not shown"),
            OscOpts {
                rate: true,
                key: Some("monitor-paused"),
                ..OscOpts::default()
            },
        );
    }

    fn clear(&self) {
        self.manager.shared().traffic().clear();
    }

    fn allow_sender(&self, host: &str) -> String {
        match add_sender(self.files.as_ref(), host) {
            Ok((true, _)) => String::new(),
            Ok((false, why)) => why,
            Err(error @ OscError::Overflow(_)) => {
                // An error that is not a written-file error goes up: the slot logs it.
                log::error!(
                    "OscMonitorModel.allowSender raised: {}",
                    super::osc_error::log_text(&error)
                );
                String::new()
            }
            Err(OscError::Hook(_)) => not_written(),
        }
    }
}

/// The Monitor's zone offset: the system's local time (`time.localtime(t).tm_gmtoff or 0`).
pub fn system_offset() -> LocalOffset {
    Arc::new(|time: f64| {
        gremlin_os_win::process_paths::local_offset(time.floor() as i64).map_or(0, i64::from)
    })
}

/// Installs the backend over `manager`; each message goes to the Monitor models.
#[cfg(feature = "qt_base")]
pub fn install(manager: OscManager, files: Arc<dyn OscFilesOwner>, tracer: Tracer) {
    let sink: NoteSink = Arc::new(crate::osc_monitor_model::note);
    crate::osc_monitor_window::set_monitor_backend(Arc::new(RustOscMonitorBackend::new(
        manager,
        files,
        tracer,
        system_offset(),
        sink,
    )));
}

#[cfg(test)]
mod tests;
