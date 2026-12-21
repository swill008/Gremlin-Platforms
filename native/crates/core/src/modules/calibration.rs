// SPDX-License-Identifier: GPL-3.0-only

//! Axis calibration: the curve and the per-device calibrations.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::claims::{guid_key, py_int, py_truthy};
use super::device::DeviceContext;
use super::files::Module;
use super::folders::{folders_of, for_device_in, FolderEntry};
use super::gate::ConnectedDevice;
use super::names::is_internal_input_name;
use crate::sync::lock;

// ---- Calibration ---------------------------------------------------------------------------

/// One axis's calibration (`calibration.py` tuples: low, center low, center high, high,
/// with center).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Curve {
    pub low: i64,
    pub center_low: i64,
    pub center_high: i64,
    pub high: i64,
    pub with_center: bool,
}

impl Default for Curve {
    /// DirectInput's range with a centre (`calibration._DEFAULT`).
    fn default() -> Self {
        Self {
            low: -32768,
            center_low: 0,
            center_high: 0,
            high: 32767,
            with_center: true,
        }
    }
}

/// Why a curve can't be used (`calibration.curve_problem`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CurveProblem {
    /// Low not below high.
    Range,
    /// The centre outside low..high.
    Center,
}

impl Curve {
    pub fn problem(&self) -> Option<CurveProblem> {
        if self.low >= self.high {
            return Some(CurveProblem::Range);
        }
        if self.with_center
            && !(self.low <= self.center_low
                && self.center_low <= self.center_high
                && self.center_high <= self.high)
        {
            return Some(CurveProblem::Center);
        }
        None
    }

    /// A stored curve (`calibration._as_tuple`); `None` when it is not a usable one.
    pub fn from_value(raw: &Value) -> Option<Self> {
        let items = raw.as_array().filter(|a| a.len() >= 5)?;
        let curve = Self {
            low: py_int(&items[0])?,
            center_low: py_int(&items[1])?,
            center_high: py_int(&items[2])?,
            high: py_int(&items[3])?,
            with_center: py_truthy(&items[4]),
        };
        curve.problem().is_none().then_some(curve)
    }

    /// A raw axis value as -1..1 (`util.with_center_calibration` /
    /// `util.no_center_calibration`).
    pub fn apply(&self, raw: i64) -> f64 {
        let value = raw.clamp(self.low, self.high.max(self.low));
        let f = |n: i64| n as f64;
        if self.with_center {
            if value < self.center_low {
                f(value - self.center_low) / f(self.center_low - self.low)
            } else if value <= self.center_high {
                0.0
            } else {
                f(value - self.center_high) / f(self.high - self.center_high)
            }
        } else if self.high <= self.low {
            -1.0
        } else {
            f(value - self.low) / f(self.high - self.low) * 2.0 - 1.0
        }
    }
}

/// A raw axis value with the default curve (`util.with_default_center_calibration`).
pub fn default_calibration(raw: i64) -> f64 {
    Curve::default().apply(raw)
}

/// Older program data's curve for (device id, axis), when it has one
/// (`Configuration.get_calibration`); the module file wins over it.
pub type CalibrationFallback = Arc<dyn Fn(&str, u32) -> Option<Curve> + Send + Sync>;

/// The curves of the connected sticks, by device (`event_handler._calibrations`).
#[derive(Clone, Default)]
pub struct Calibrations {
    pub(super) curves: HashMap<String, BTreeMap<u32, Curve>>,
    pub(super) fallback: Option<CalibrationFallback>,
    /// The older data's curve of each (device, axis) asked so far: read once, then kept
    /// (Python `calibration.py` caches its curves); a reload builds a new, empty one.
    resolved: Arc<Mutex<HashMap<(String, u32), Curve>>>,
    /// The (device, axis) pairs already logged as having no calibration data (Python
    /// `log_once`, "calibration" key); a reload builds a new, empty set.
    no_data_logged: Arc<Mutex<HashSet<(String, u32)>>>,
}

impl Calibrations {
    /// Each connected stick's curves from its input module (`calibration._source_modules`,
    /// `values_for_device`): none for a stick without one, an output module, or Keyboard,
    /// OSC and Logical Device files. The sticks are the connected devices; no aliases or
    /// twin names are known (see [`Calibrations::build_with`]).
    pub fn build(
        modules: &[Module],
        sticks: &[ConnectedDevice],
        fallback: Option<CalibrationFallback>,
    ) -> Self {
        let ctx = DeviceContext {
            sticks: sticks.to_vec(),
            ..DeviceContext::default()
        };
        Self::build_with(modules, &folders_of(modules), &ctx, fallback)
    }

    /// [`Calibrations::build`] with the device folders and what is known of the connected
    /// devices (`ctx.sticks` are the ones calibrated).
    pub fn build_with(
        modules: &[Module],
        folders: &[FolderEntry],
        ctx: &DeviceContext,
        fallback: Option<CalibrationFallback>,
    ) -> Self {
        let mut curves = HashMap::new();
        for stick in &ctx.sticks {
            let Some(module) = for_device_in(modules, folders, ctx, &stick.name, &stick.guid)
            else {
                continue;
            };
            if module.is_output() || is_internal_input_name(&module.slug) {
                continue;
            }
            curves.insert(guid_key(&stick.guid), module.calibration.clone());
        }
        Self {
            curves,
            fallback,
            resolved: Arc::default(),
            no_data_logged: Arc::default(),
        }
    }

    /// The curve of one axis: the module file's, else the older data's (read once per
    /// device and axis, then kept), else the default.
    pub fn curve(&self, device_guid: &str, axis: u32) -> Curve {
        if let Some(curve) = self
            .curves
            .get(&guid_key(device_guid))
            .and_then(|c| c.get(&axis))
        {
            return *curve;
        }
        let Some(older) = &self.fallback else {
            self.log_no_data(device_guid, axis);
            return Curve::default();
        };
        let key = (guid_key(device_guid), axis);
        if let Some(curve) = lock(&self.resolved).get(&key) {
            return *curve;
        }
        // Asked outside the lock: the fallback reads the Config.
        let found = older(device_guid, axis).filter(|c| c.problem().is_none());
        if found.is_none() {
            self.log_no_data(device_guid, axis);
        }
        let curve = found.unwrap_or_default();
        lock(&self.resolved).insert(key, curve);
        curve
    }

    /// The default centred curve is used: say so once per axis, at Info (Python
    /// `_apply_calibration` with `log_once`).
    fn log_no_data(&self, device_guid: &str, axis: u32) {
        let first = lock(&self.no_data_logged).insert((guid_key(device_guid), axis));
        if first {
            log::info!(target: "system", "No calibration data for {device_guid} - Axis {axis}");
        }
    }

    /// A raw axis value of the device as -1..1 (`_apply_calibration`).
    pub fn apply(&self, device_guid: &str, axis: u32, raw: i64) -> f64 {
        self.curve(device_guid, axis).apply(raw)
    }
}
