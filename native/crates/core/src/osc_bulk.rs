// SPDX-License-Identifier: GPL-3.0-only

//! Bulk capture in the Add window (Python `gremlin/ui/osc_bulk.py`, D-09-OSC-INPUT, S19, S151):
//! every new address heard while Bulk capture listens becomes an input with the window's
//! settings. A message that repeats within [`DEBOUNCE_S`] (same address, any case, and same
//! values) is ignored, and so is an address an input already answers (counted, and shown as
//! "skipped" by the window).
//!
//! [`BulkCapture`] is the page-only state the model kept (`_bulk_settings`, `_bulk_mode`,
//! `_last_bulk_addr`, `_last_bulk_time`, `_bulk_skipped`); [`OscDevice::bulk_learned`] is
//! `on_bulk_learned`. The Listen itself (`OscRuntime().listen_bulk(owner=model)`, one message
//! per packet, only for the window that started it) is the manager's
//! (`gremlin_os_win::osc_manager::OscManager::listen_bulk`); the model that owns this state
//! starts it, hands each message heard here, and shows `commandCaptured` and `bulkSkipped`.
//! Time is the clock the caller gives (Python `clock.monotonic`).

use serde_json::{Map, Value};

use crate::clock::Clock;
use crate::osc::{self, py_str};
use crate::osc_device::OscDevice;
#[cfg(test)]
use crate::osc_device_model::normalize_settings;
use crate::osc_device_model::AddOutcome;
use crate::osc_rows::RowError;
use crate::py_repr::format_g;
use crate::pytext;
use crate::trace::{OscArea, OscOpts};

/// `_DEBOUNCE_S`.
pub const DEBOUNCE_S: f64 = 0.3;

/// What one message heard by Bulk capture came to.
#[derive(Debug, Clone, PartialEq)]
pub enum BulkOutcome {
    /// The same message again within [`DEBOUNCE_S`]: nothing done.
    Repeat,
    /// An input already answers this address: counted as skipped.
    Answered,
    /// `commandCaptured(address, shown)` is said, and the input is asked for (`created`: the
    /// model's `createConfiguredInput` / `createMappedInput` answer; an error is a type name the
    /// program does not know, which Python let rise out of `on_bulk_learned`).
    Captured {
        shown: String,
        created: Result<AddOutcome, RowError>,
    },
}

/// One Bulk capture: from `start_bulk` until the window stops listening.
#[derive(Debug, Clone)]
pub struct BulkCapture {
    /// The Add window's map; `None` for an old caller's type string.
    settings: Option<Map<String, Value>>,
    /// "Axis" or "Button" (an old caller's own string when it gave no map).
    mode: String,
    last: Option<(String, Vec<osc::Value>)>,
    last_time: f64,
    skipped: i64,
}

/// Python's `==` on two received values: numbers (and bools) by value, the rest as they are.
fn same_value(a: &osc::Value, b: &osc::Value) -> bool {
    let num = |v: &osc::Value| match v {
        osc::Value::True => Some(1.0),
        osc::Value::False => Some(0.0),
        osc::Value::Int(_)
        | osc::Value::Int64(_)
        | osc::Value::Rgba(_)
        | osc::Value::Float(_)
        | osc::Value::Double(_) => osc::number(v).or(Some(f64::NAN)),
        _ => None,
    };
    match (num(a), num(b)) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

fn same_payload(a: &[osc::Value], b: &[osc::Value]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| same_value(x, y))
}

impl BulkCapture {
    /// `start_bulk(model, settings)`: `settings` is the window's map; an old caller's type
    /// string (`legacy_mode`, "Button" / "Axis") still works when there is none.
    pub fn start(settings: Option<&Map<String, Value>>, legacy_mode: &str) -> Self {
        let (settings, mode) = match settings {
            Some(map) => {
                let kind = if map.get("mode").and_then(Value::as_str) == Some("axis") {
                    "Axis"
                } else {
                    "Button"
                };
                (Some(map.clone()), kind.to_owned())
            }
            None => {
                let mode = if legacy_mode.is_empty() {
                    "Button"
                } else {
                    legacy_mode
                };
                (None, mode.to_owned())
            }
        };
        Self {
            settings,
            mode,
            last: None,
            last_time: 0.0,
            skipped: 0,
        }
    }

    /// What the model's `setCaptureSettings` is given at the start (the window's map as
    /// `normalize_settings` reads it); `None` when the caller gave no map.
    #[cfg(test)]
    pub fn capture_settings(&self) -> Option<Map<String, Value>> {
        self.settings.as_ref().map(normalize_settings)
    }

    /// `bulk_skipped(model)`: addresses this Bulk capture skipped because an input already
    /// answers them.
    pub fn skipped(&self) -> i64 {
        self.skipped
    }

    fn data_mode(&self) -> bool {
        self.settings
            .as_ref()
            .and_then(|s| s.get("cmd_mode"))
            .and_then(Value::as_str)
            == Some("data")
    }
}

impl OscDevice {
    /// `_answered(model, address, payload)`: an existing input (exact or pattern) already
    /// answers this address (S151). A data-mode capture adds one input per value, so there
    /// only an input answering these values counts.
    fn bulk_answered(&self, bulk: &BulkCapture, address: &str, payload: &[osc::Value]) -> bool {
        self.with_rows(|rows| {
            if bulk.data_mode() {
                !rows.matches(address, payload).is_empty()
            } else {
                !rows.answered_by(address).is_empty()
            }
        })
    }

    /// `_create_captured(model, address, payload)`.
    fn bulk_create(
        &self,
        bulk: &BulkCapture,
        address: &str,
        payload: &[osc::Value],
    ) -> Result<AddOutcome, RowError> {
        let Some(settings) = &bulk.settings else {
            return self.create_mapped_input(&bulk.mode, address);
        };
        let data: Vec<Value> = if bulk.data_mode() {
            payload.iter().map(|a| Value::from(py_str(a))).collect()
        } else {
            Vec::new()
        };
        let mut given = settings.clone();
        given.insert("address".into(), Value::from(address));
        given.insert("data".into(), Value::Array(data));
        Ok(self.create_configured_input(&given))
    }

    /// `on_bulk_learned(model, address, payload)`: a message heard while the model's Bulk
    /// capture listens (the model has checked it owns the Listen). A repeat within the
    /// debounce or an address an input already answers is skipped; otherwise it becomes an
    /// input.
    pub fn bulk_learned(
        &self,
        bulk: &mut BulkCapture,
        clock: &dyn Clock,
        address: &str,
        payload: &[osc::Value],
    ) -> BulkOutcome {
        let now = clock.monotonic().as_secs_f64();
        let folded = pytext::casefold(address);
        let repeat = bulk
            .last
            .as_ref()
            .is_some_and(|(a, p)| *a == folded && same_payload(p, payload))
            && now - bulk.last_time < DEBOUNCE_S;
        if repeat {
            self.tracer.osc(
                OscArea::Setup,
                &format!(
                    "Bulk skipped {address} (repeat within {} s)",
                    format_g(DEBOUNCE_S)
                ),
                OscOpts {
                    rate: true,
                    key: Some(&format!("bulk-repeat {address}")),
                    ..OscOpts::default()
                },
            );
            return BulkOutcome::Repeat;
        }
        bulk.last = Some((folded, payload.to_vec()));
        bulk.last_time = now;
        if self.bulk_answered(bulk, address, payload) {
            bulk.skipped += 1;
            // Trace only (E6): one line per skip filled the system log.
            self.tracer.osc(
                OscArea::Setup,
                &format!("Bulk skipped {address} (already answered)"),
                OscOpts {
                    rate: true,
                    key: Some(&format!("bulk-answered {address}")),
                    ..OscOpts::default()
                },
            );
            return BulkOutcome::Answered;
        }
        let shown = payload.iter().map(py_str).collect::<Vec<_>>().join(", ");
        let created = self.bulk_create(bulk, address, payload);
        BulkOutcome::Captured { shown, created }
    }
}

#[cfg(test)]
mod tests;
