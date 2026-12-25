// SPDX-License-Identifier: GPL-3.0-only

//! The real ports of the information calls, over the program's owners: Health's results
//! (`main_health`), History, the Search backend, the Device Library backend, the Drivers
//! backend, OSC's traffic log and sender, the plugins' notices, and the main window's
//! unsaved-changes rule.

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::control::{CallError, Code};
use gremlin_core::history::{Entry, History, RestoreResult};
use gremlin_core::osc::{py_str, Value as OscValue};
use gremlin_core::output::{OscRequest, OscSender};
use gremlin_core::owners::ConfigOwner;
use gremlin_core::search_query::Labels;
use gremlin_helper::drivers::VJoyDevice;
use gremlin_ui::backends::device_library::{LibraryOwners, RustLibraryBackend};
use gremlin_ui::device_library_ops::Backend;
use gremlin_ui::search_window::SearchBackend;
use serde_json::{json, Value};

use super::{
    DriversPort, EditState, EntryFacts, HealthCheck, HealthPort, HealthRow, HistoryPort,
    LibraryPort, OscEntry, OscPort, Parts, SearchPort, SearchSnapshot,
};
use crate::test_mode::Engine;

impl Parts {
    /// The program's pieces. Search, Health and the Drivers backend are the ones the program
    /// installed (read when a call runs); `backend` is the main window's `Backend` address (0
    /// before `Main.qml` is up).
    pub(crate) fn program(
        config: Arc<dyn ConfigOwner>,
        history: Option<Arc<History>>,
        backend: usize,
        engine: Arc<Engine>,
        library: Option<Arc<dyn LibraryOwners>>,
        modules_dir: Option<PathBuf>,
        test_mode: bool,
    ) -> Self {
        let mut parts = Parts::new(config, test_mode);
        parts.state = Some(Arc::new(ProgramState {
            backend,
            engine: Arc::clone(&engine),
        }));
        parts.health = Some(Arc::new(ProgramHealth));
        parts.history = history.map(|h| Arc::new(ProgramHistory(h)) as Arc<dyn HistoryPort>);
        parts.search = Some(Arc::new(ProgramSearch));
        parts.library = library.map(|owners| {
            Arc::new(ProgramLibrary(RustLibraryBackend::new(owners))) as Arc<dyn LibraryPort>
        });
        parts.modules_dir = modules_dir;
        parts.drivers = Some(Arc::new(ProgramDrivers));
        parts.osc = Some(Arc::new(ProgramOsc(engine)));
        parts
    }
}

/// The main window's unsaved-changes rule and the engine's Run.
struct ProgramState {
    backend: usize,
    engine: Arc<Engine>,
}

impl EditState for ProgramState {
    fn unsaved(&self) -> bool {
        if self.backend == 0 {
            return false;
        }
        gremlin_ui::backend_model::call_address(self.backend, "contains_unsaved", &json!([]))
            .get("ok")
            .and_then(Value::as_bool)
            .unwrap_or(false)
    }

    fn run_active(&self) -> bool {
        self.engine.run_active()
    }

    fn window_up(&self) -> bool {
        self.backend != 0
    }
}

/// Health's results and the plugins' notices.
struct ProgramHealth;

impl HealthPort for ProgramHealth {
    fn rows(&self) -> Result<Vec<HealthRow>, CallError> {
        let health = crate::main_health::program_health().ok_or_else(super::not_ready)?;
        let found = health
            .open_findings()
            .map_err(|text| CallError::new(text, Code::NotReady))?;
        // 04 S111 (L25 a): a mode's parts no binding reaches, its "in <mode>" row.
        let on_modes = health
            .mode_findings()
            .into_iter()
            .map(|(mode, f)| HealthRow {
                binding: json!({
                    "input": gremlin_ui::backends::health::mode_row_label(&mode),
                    "mode": mode,
                }),
                checks: vec![HealthCheck {
                    check: f.check.to_owned(),
                    why: f.why,
                }],
            });
        Ok(found
            .into_iter()
            .map(|(row, findings)| HealthRow {
                binding: json!({
                    "device": row.device_name,
                    "device_guid": row.device_guid,
                    "mode": row.mode,
                    "input_type": row.input_type,
                    "input": row.input_label,
                    "input_id": row.input_id.to_value(),
                    "action": row.action_name,
                    "text": row.text,
                    "index": row.binding_index,
                }),
                checks: findings
                    .into_iter()
                    .map(|f| HealthCheck {
                        check: f.check.to_owned(),
                        why: f.why,
                    })
                    .collect(),
            })
            .chain(on_modes)
            .collect())
    }

    fn notices(&self) -> Vec<Value> {
        crate::plugin_host::notices::list()
            .into_iter()
            .map(|n| json!({"id": n.id, "plugin": n.plugin_id, "level": n.level, "text": n.text}))
            .collect()
    }
}

/// History.
struct ProgramHistory(Arc<History>);

impl HistoryPort for ProgramHistory {
    fn entries(&self, area: Option<&str>) -> Vec<Entry> {
        self.0.entries(area)
    }

    fn entry(&self, id: &str) -> Option<Entry> {
        self.0.entry(id)
    }

    fn describe(&self, entry: &Entry) -> EntryFacts {
        let d = self.0.describe(entry);
        EntryFacts {
            when: d.when,
            can_restore_before: d.can_restore_before,
            can_restore_after: d.can_restore_after,
            danger: d.danger,
        }
    }

    fn restore(&self, id: &str, which: &str, outside_ok: bool) -> RestoreResult {
        self.0.restore(id, which, outside_ok)
    }
}

/// The installed Search backend's labels as an owned `Labels`.
struct BackendLabels(Arc<dyn SearchBackend>);

impl Labels for BackendLabels {
    fn input_label(&self, input_type: i64, input_id: &Value) -> Option<String> {
        self.0.labels().input_label(input_type, input_id)
    }

    fn device_name(&self, guid: &Value) -> String {
        self.0.labels().device_name(guid)
    }
}

/// Search.
struct ProgramSearch;

impl SearchPort for ProgramSearch {
    fn snapshot(&self) -> Option<SearchSnapshot> {
        let backend = gremlin_ui::search_window::backend()?;
        let status = backend.status()?;
        let rows = backend.rows();
        Some(SearchSnapshot {
            rows,
            status,
            labels: Box::new(BackendLabels(backend)),
        })
    }
}

/// The Device Library window's backend.
struct ProgramLibrary(Arc<RustLibraryBackend>);

impl LibraryPort for ProgramLibrary {
    fn call(&self, method: &str, args: Vec<Value>) -> Result<Value, String> {
        self.0.call(method, args).map_err(|failure| failure.text)
    }
}

/// The Drivers window's backend.
struct ProgramDrivers;

impl DriversPort for ProgramDrivers {
    fn versions(&self) -> Result<Vec<(String, String)>, String> {
        let backend = gremlin_ui::drivers_window::backend()
            .ok_or_else(|| "The Drivers page isn't ready yet.".to_owned())?;
        backend.installed_versions().map_err(|e| e.text)
    }

    fn vjoy_devices(&self) -> Result<Vec<VJoyDevice>, String> {
        let backend = gremlin_ui::drivers_window::backend()
            .ok_or_else(|| "The Drivers page isn't ready yet.".to_owned())?;
        backend.vjoy_devices().map_err(|e| e.text)
    }
}

/// An OSC value as `[type, text]`, as the Monitor shows it.
fn osc_arg_json(value: &OscValue) -> Value {
    match value {
        OscValue::True => json!(["b", "true"]),
        OscValue::False => json!(["b", "false"]),
        OscValue::Int(_) | OscValue::Int64(_) | OscValue::Rgba(_) => json!(["i", py_str(value)]),
        OscValue::Float(_) | OscValue::Double(_) => json!(["f", py_str(value)]),
        OscValue::Str(text) => json!(["s", text]),
        OscValue::Blob(bytes) => json!(["y", bytes.len()]),
        other => json!(["o", py_str(other)]),
    }
}

/// OSC's traffic log and the Send OSC action's sender.
struct ProgramOsc(Arc<Engine>);

impl OscPort for ProgramOsc {
    fn recent(&self) -> Vec<OscEntry> {
        let manager = self.0.osc_manager();
        let kept = manager.shared().traffic().recent();
        kept.into_iter()
            .map(|e| OscEntry {
                seq: e.seq,
                time: e.time,
                direction: e.direction.name(),
                address: e.address,
                args: e.args.iter().map(osc_arg_json).collect(),
                peer: e.peer,
                matched: e.matched,
            })
            .collect()
    }

    fn listening(&self) -> bool {
        self.0.osc_manager().is_open()
    }

    fn send(&self, request: OscRequest) -> Result<(), String> {
        let mut host = self.0.host();
        if OscSender::send(&mut host, request) {
            Ok(())
        } else {
            Err(OscSender::refusal(&host).unwrap_or_else(|| "The message wasn't sent.".to_owned()))
        }
    }
}
