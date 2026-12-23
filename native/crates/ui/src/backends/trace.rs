// SPDX-License-Identifier: GPL-3.0-only

//! The Trace tab (01 S146-S150), Rust backend: [`RustTraceBackend`] is [`TraceEnv`]
//! over the tracer (`core::trace::Tracer`: ticks, switches, the view, the file, its size and
//! Axis lines; the size is set on Options › Logs, S248). Devices cross as `str(uuid)`.
//!
//! The one port is [`TraceTargets`]: the joystick devices (plugged in, and those not plugged
//! in that still have trace settings) and where each control goes in the open profile
//! (`trace_targets`; their owners are the device list and the profile, J1 groups C and D).
//!
//! Notes: none. A saved text that is not a number reads as refused,
//! as the old reader did (`python_float`).

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use gremlin_core::clock::Clock;
use gremlin_core::pyfloat::python_float;
use gremlin_core::sync::lock;
use gremlin_core::trace::{self as core_trace, DeviceKey, Kind, OscArea, Row, Tracer};
use gremlin_core::trace_memory::{MemoryPart, QtCategory};
use gremlin_core::trace_response::Part as ResponsePart;
use gremlin_os_win::process_paths;

#[cfg(test)]
use crate::trace_window::FILE_NAME;
use crate::trace_window::{Device, DeviceCounts, Line, Ticks, TraceEnv};

/// The connected joystick devices and where their controls go.
pub trait TraceTargets: Send + Sync {
    /// Per joystick device (not the keyboard), sorted by name: the plugged-in ones, and those
    /// not plugged in that still have trace settings (`connected: false`, 01 S146 (3)).
    fn connected_devices(&self) -> Vec<Device>;
    /// `{(kind, index): "→ vJoy 3 X"}` for the device (`uid` is `str(uuid)`).
    fn targets(&self, device: &str) -> HashMap<(String, i32), String>;
}

/// The Trace tab over the tracer.
pub struct RustTraceBackend {
    tracer: Tracer,
    targets: Arc<dyn TraceTargets>,
    clock: Arc<dyn Clock>,
    offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>,
    /// The last Clear Log's result, put here by the trace's writer when it is done and taken by
    /// the tab's next refresh.
    clear_result: Arc<Mutex<Option<String>>>,
}

impl RustTraceBackend {
    pub fn new(tracer: Tracer, targets: Arc<dyn TraceTargets>, clock: Arc<dyn Clock>) -> Self {
        Self {
            tracer,
            targets,
            clock,
            offset: Arc::new(process_paths::local_offset),
            clear_result: Arc::default(),
        }
    }

    /// The same backend reading the local zone from `offset` (tests).
    pub fn with_offset(mut self, offset: Arc<dyn Fn(i64) -> Option<i32> + Send + Sync>) -> Self {
        self.offset = offset;
        self
    }

    /// trace.log's path (tests; the file's lines are on disk when this returns).
    #[cfg(test)]
    fn path(&self) -> std::path::PathBuf {
        self.tracer.file_sync();
        self.tracer
            .file_path()
            .unwrap_or_else(|| std::path::PathBuf::from(FILE_NAME))
    }
}

/// The uuid text, or none when it is not one (such a device reads as
/// nothing selected and ignored writes to it).
fn key(device: &str) -> Option<DeviceKey> {
    core_trace::parse_uuid(device)
}

fn kind_of(kind: &str) -> Option<Kind> {
    match kind {
        "axis" => Some(Kind::Axis),
        "button" => Some(Kind::Button),
        "hat" => Some(Kind::Hat),
        _ => None,
    }
}

fn secs(time: std::time::SystemTime) -> f64 {
    match time.duration_since(std::time::UNIX_EPOCH) {
        Ok(after) => after.as_secs_f64(),
        Err(before) => -before.duration().as_secs_f64(),
    }
}

impl TraceEnv for RustTraceBackend {
    fn enabled(&self) -> bool {
        self.tracer.enabled()
    }

    fn set_enabled(&self, on: bool) {
        self.tracer.set_enabled(on);
    }

    fn since(&self) -> Option<f64> {
        self.tracer.since().map(secs)
    }

    fn now(&self) -> f64 {
        secs(self.clock.now())
    }

    fn local_hms(&self, t: f64) -> String {
        let whole = t.floor();
        process_paths::unix_to_local(whole as i64, 0, &*self.offset).map_or_else(String::new, |l| {
            format!("{:02}:{:02}:{:02}", l.hour, l.minute, l.second)
        })
    }

    fn notice(&self) -> String {
        self.tracer.notice()
    }

    fn clear_notice(&self) {
        self.tracer.clear_notice();
    }

    // The four file numbers come from the tracer's writer thread (it reads the disk and keeps
    // them), so a poll of the tab never touches the disk on the window's thread.
    fn file_size(&self) -> u64 {
        self.tracer.file_facts().size
    }

    fn main_is_file(&self) -> bool {
        self.tracer.file_facts().main_is_file
    }

    fn older_is_file(&self) -> bool {
        self.tracer.file_facts().older_is_file
    }

    fn older_size(&self) -> Option<u64> {
        self.tracer.file_facts().older_size
    }

    fn max_mb(&self) -> i64 {
        i64::from(self.tracer.max_mb())
    }

    fn axis_rate(&self) -> f64 {
        self.tracer.axis_rate()
    }

    fn version(&self) -> i64 {
        i64::try_from(self.tracer.version()).unwrap_or(i64::MAX)
    }

    fn lines(&self) -> Vec<Line> {
        self.tracer
            .lines()
            .into_iter()
            .map(|l| (l.stamp, l.control, l.point, l.detail, l.warning))
            .collect()
    }

    fn keep_on(&self) -> bool {
        self.tracer.keep_on()
    }

    fn set_keep_on(&self, on: bool) {
        self.tracer.set_keep_on(on);
    }

    fn connected_devices(&self) -> Vec<Device> {
        self.targets.connected_devices()
    }

    fn device_counts(&self, plugged: &[String]) -> DeviceCounts {
        let plugged: Vec<DeviceKey> = plugged.iter().filter_map(|uid| key(uid)).collect();
        self.tracer.device_counts(&plugged)
    }

    fn targets(&self, device: &str) -> HashMap<(String, i32), String> {
        self.targets.targets(device)
    }

    fn device_ticks(&self, device: &str) -> Ticks {
        let Some(id) = key(device) else {
            return Ticks::default();
        };
        let found = self.tracer.device_ticks(id);
        let set = |from: &std::collections::BTreeSet<u32>| -> HashSet<i32> {
            from.iter().filter_map(|n| i32::try_from(*n).ok()).collect()
        };
        Ticks {
            all: found.all,
            axis: set(&found.axis),
            button: set(&found.button),
            hat: set(&found.hat),
        }
    }

    fn oos_ticked(&self, device: &str) -> bool {
        key(device).is_some_and(|id| self.tracer.oos_ticked(id))
    }

    fn hidhide_ticked(&self) -> bool {
        self.tracer.hidhide_ticked()
    }

    fn screen_saver_ticked(&self) -> bool {
        self.tracer.screen_saver_ticked()
    }

    fn window_ticked(&self) -> bool {
        self.tracer.window_ticked()
    }

    fn timing_ticked(&self) -> bool {
        self.tracer.timing_ticked()
    }

    fn osc_ticked(&self) -> Vec<String> {
        self.tracer
            .osc_ticked()
            .into_iter()
            .map(|a| a.key().to_owned())
            .collect()
    }

    fn set_device(&self, device: &str, on: bool) {
        if let Some(id) = key(device) {
            self.tracer.set_device(id, on);
        }
    }

    fn set_tick(&self, device: &str, kind: &str, index: i32, on: bool) {
        let (Some(id), Some(kind), Ok(index)) = (key(device), kind_of(kind), u32::try_from(index))
        else {
            return;
        };
        self.tracer.set_tick(id, kind, index, on);
    }

    fn set_oos(&self, device: &str, on: bool) {
        if let Some(id) = key(device) {
            self.tracer.set_oos(id, on);
        }
    }

    fn set_hidhide(&self, on: bool) {
        self.tracer.set_hidhide(on);
    }

    fn set_screen_saver(&self, on: bool) {
        self.tracer.set_screen_saver(on);
    }

    fn set_window(&self, on: bool) {
        self.tracer.set_window(on);
    }

    fn set_timing(&self, on: bool) {
        self.tracer.set_timing(on);
    }

    fn response_ticked(&self) -> Vec<String> {
        self.tracer
            .response_ticked()
            .into_iter()
            .map(|p| p.key().to_owned())
            .collect()
    }

    fn set_response(&self, part: &str, on: bool) {
        if let Some(part) = ResponsePart::from_key(part) {
            self.tracer.set_response(part, on);
        }
    }

    fn set_response_all(&self, on: bool) {
        self.tracer.set_response_all(on);
    }

    fn memory_ticked(&self) -> Vec<String> {
        self.tracer
            .memory_ticked()
            .into_iter()
            .map(|p| p.key().to_owned())
            .collect()
    }

    fn set_memory(&self, part: &str, on: bool) {
        if let Some(part) = MemoryPart::from_key(part) {
            self.tracer.set_memory(part, on);
        }
    }

    fn set_memory_all(&self, on: bool) {
        self.tracer.set_memory_all(on);
    }

    fn qt_categories_ticked(&self) -> Vec<String> {
        self.tracer
            .qt_categories_ticked()
            .into_iter()
            .map(|c| c.key().to_owned())
            .collect()
    }

    fn set_qt_category(&self, category: &str, on: bool) {
        if let Some(category) = QtCategory::from_key(category) {
            self.tracer.set_qt_category(category, on);
        }
    }

    fn set_qt_categories_all(&self, on: bool) {
        self.tracer.set_qt_categories_all(on);
    }

    fn qt_rules_outside(&self) -> bool {
        self.tracer.qt_rules_outside()
    }

    fn rows_ticked(&self) -> Vec<String> {
        self.tracer
            .rows_ticked()
            .into_iter()
            .map(|r| r.key().to_owned())
            .collect()
    }

    fn set_row(&self, row: &str, on: bool) {
        if let Some(row) = Row::from_key(row) {
            self.tracer.set_row(row, on);
        }
    }

    fn set_osc(&self, area: &str, on: bool) {
        if let Some(area) = OscArea::from_key(area) {
            self.tracer.set_osc(area, on);
        }
    }

    fn set_osc_all(&self, on: bool) {
        self.tracer.set_osc_all(on);
    }

    fn clear_view(&self) {
        self.tracer.clear_view();
    }

    fn clear_file(&self) {
        let result = Arc::clone(&self.clear_result);
        self.tracer.clear_file_then(move |done| {
            *lock(&result) = Some(done.err().unwrap_or_default());
        });
    }

    fn take_clear_result(&self) -> Option<String> {
        lock(&self.clear_result).take()
    }

    fn set_axis_rate(&self, text: &str) -> String {
        match python_float(text) {
            Some(number) if number.is_finite() => self.tracer.set_axis_rate(number).to_owned(),
            _ => self.tracer.set_axis_rate(f64::NAN).to_owned(),
        }
    }
}

/// The program's wiring: the Trace tab and the red frame use this backend from now on, and
/// every change of the tracer's settings tells them (`trace.on_change`, 01 S146 (2)).
#[cfg(feature = "qt_base")]
pub fn install(backend: Arc<RustTraceBackend>) {
    let tracer = backend.tracer.clone();
    crate::trace_model::set_backend(backend);
    tracer.on_change(crate::debug_mode_model::trace_changed);
}

#[cfg(test)]
mod tests;
