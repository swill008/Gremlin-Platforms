// SPDX-License-Identifier: GPL-3.0-only

//! The input modules at run time: claims and calibration for the input thread.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use super::calibration::{CalibrationFallback, Calibrations};
use super::claims::{guid_key, Kind};
use super::files::read_modules;
use super::folders::read_folders;
use super::gate::{GateSources, InputGate};
use super::notices::TraceTap;
use crate::event::{InputId, InputType};
use crate::sync::lock;
use crate::trace;

// ---- The input modules at run time ---------------------------------------------------------

/// What a reload reads again: the program gives the folder, the connected devices as they
/// are now, and the older program data's curves.
#[derive(Clone)]
pub(super) struct Configured {
    pub(super) folder: PathBuf,
    pub(super) sources: Arc<dyn Fn() -> GateSources + Send + Sync>,
    pub(super) fallback: Option<CalibrationFallback>,
}

/// The input modules as the input thread uses them: the gate and the curves, swapped whole
/// at a reload so a reader never sees half of one (`InputModuleRuntime.reload`).
#[derive(Clone, Default)]
pub struct InputModules {
    pub(super) current: Arc<Mutex<Arc<(InputGate, Calibrations)>>>,
    configured: Arc<Mutex<Option<Configured>>>,
    /// Axes that have had a value since the program started (`Axis.seen`).
    pub(super) seen: Arc<Mutex<HashSet<(String, u32)>>>,
    pub(super) tap: TraceTap,
}

impl InputModules {
    pub fn new() -> Self {
        Self::default()
    }

    /// The tracer and control names for the dropped-input line.
    pub fn trace_tap(&self) -> &TraceTap {
        &self.tap
    }

    /// Reads the module files in `folder` again (`reload`, `_init_joysticks`).
    pub fn reload(
        &self,
        folder: &Path,
        sources: &GateSources,
        fallback: Option<CalibrationFallback>,
    ) {
        let modules = read_modules(folder);
        let folders = read_folders(folder);
        let gate = InputGate::build_with(&modules, &folders, sources);
        let curves = Calibrations::build_with(&modules, &folders, &sources.context(), fallback);
        *lock(&self.current) = Arc::new((gate, curves));
    }

    /// Tells the module layer what the program's reload triggers re-read: the modules
    /// `folder`, the connected devices (asked again at every reload) and the older program
    /// data's curves. Reads once now (`InputModuleRuntime.__init__` ends with `reload()`).
    pub fn configure(
        &self,
        folder: &Path,
        sources: Arc<dyn Fn() -> GateSources + Send + Sync>,
        fallback: Option<CalibrationFallback>,
    ) {
        *lock(&self.configured) = Some(Configured {
            folder: folder.to_path_buf(),
            sources,
            fallback,
        });
        self.reload_configured();
    }

    /// Reads everything again as [`InputModules::configure`] said (what Python's `reload`
    /// slot does); false before `configure`.
    pub fn reload_configured(&self) -> bool {
        let Some(configured) = lock(&self.configured).clone() else {
            return false;
        };
        let sources = (configured.sources)();
        self.reload(&configured.folder, &sources, configured.fallback);
        true
    }

    /// `signal.configChanged`: a setting or the older program data changed.
    pub fn on_config_changed(&self) -> bool {
        self.reload_configured()
    }

    /// `signal.profileChanged`: the profile changed (its vJoy read-back settings).
    pub fn on_profile_changed(&self) -> bool {
        self.reload_configured()
    }

    /// `EventListener().device_change_event`: a stick was plugged in or removed (even with
    /// device changes set to Ignore it gets its module's claims).
    pub fn on_device_change(&self) -> bool {
        self.reload_configured()
    }

    fn snapshot(&self) -> Arc<(InputGate, Calibrations)> {
        Arc::clone(&lock(&self.current))
    }

    /// A raw axis value of the device as -1..1, calibrated (before the gate, as Python).
    /// The axis counts as seen from now on.
    pub fn calibrate(&self, device_guid: &str, axis: u32, raw: i64) -> f64 {
        lock(&self.seen).insert((guid_key(device_guid), axis));
        self.snapshot().1.apply(device_guid, axis, raw)
    }

    /// A raw axis value as -1..1 with the device's curve, for a reader that is not an input
    /// event: the axis does not count as seen (the out-of-step watch's poll, 01 S150).
    pub fn calibrated(&self, device_guid: &str, axis: u32, raw: i64) -> f64 {
        self.snapshot().1.apply(device_guid, axis, raw)
    }

    /// `EventListener.axis_value`'s first read: an axis that has not moved since the
    /// program started is read from the driver once (a throttle resting at 80% is not
    /// centre, D-02-Q7). `Some(calibrated value)` the first time, for the caller to keep
    /// as the axis's value; `None` once the axis has had a value. `read_raw` asks the
    /// driver (`dill.get_axis`).
    pub fn first_axis_read(
        &self,
        device_guid: &str,
        axis: u32,
        read_raw: impl FnOnce() -> i64,
    ) -> Option<f64> {
        if !lock(&self.seen).insert((guid_key(device_guid), axis)) {
            return None;
        }
        Some(self.snapshot().1.apply(device_guid, axis, read_raw()))
    }

    /// Whether the axis has had a value (`Axis.seen`).
    pub fn axis_seen(&self, device_guid: &str, axis: u32) -> bool {
        lock(&self.seen).contains(&(guid_key(device_guid), axis))
    }

    /// Forgets which axes have had a value (the input state was built new).
    #[cfg(test)]
    pub fn forget_seen(&self) {
        lock(&self.seen).clear();
    }

    /// Whether the input's module passes it (`InputModuleRuntime.allows`).
    pub fn allows(&self, device_guid: &str, input_type: InputType, id: &InputId) -> bool {
        self.snapshot().0.allows(device_guid, input_type, id)
    }

    /// `InputModuleRuntime._on_hid`: whether a joystick event may enter the wiring; a
    /// ticked input that is dropped is traced ("not claimed, dropped", D-01-TRACE). Other
    /// event types are neither passed nor traced here.
    pub fn forward_joystick(&self, device_guid: &str, input_type: InputType, id: &InputId) -> bool {
        let kind = match input_type {
            InputType::JoystickAxis => trace::Kind::Axis,
            InputType::JoystickButton => trace::Kind::Button,
            InputType::JoystickHat => trace::Kind::Hat,
            _ => return false,
        };
        if self.allows(device_guid, input_type, id) {
            return true;
        }
        if let (InputId::Index(index), Some(device)) = (id, trace::parse_uuid(device_guid)) {
            self.tap.with(|tracer, labeler| {
                tracer.wiring(device, kind, *index, "not claimed, dropped", || {
                    labeler(device, kind, *index)
                });
            });
        }
        false
    }

    pub fn gate(&self) -> InputGate {
        self.snapshot().0.clone()
    }

    /// The user's name for an axis of a claimed device ("" when none): from the claims in
    /// memory, no file read, so a trace line may ask it on the input thread.
    pub fn axis_custom_name(&self, device_guid: &str, axis: u32) -> String {
        self.snapshot()
            .0
            .claim(device_guid)
            .map(|claim| claim.friendly(Kind::Axis, axis))
            .unwrap_or_default()
    }
}

/// `gate.dest_last_change`: the first output change worth showing on a Status card's last
/// line: a button that went on (above 0.5 from at most 0.5, a missing one counting as 0),
/// else an axis or hat that moved more than 0.04. None while either state is empty.
pub fn dest_last_change(
    previous: &[(Kind, u32, f64)],
    current: &[(Kind, u32, f64)],
) -> Option<(Kind, u32)> {
    const AXIS_EPS: f64 = 0.04;
    if previous.is_empty() || current.is_empty() {
        return None;
    }
    let was = |kind: Kind, id: u32| {
        previous
            .iter()
            .find(|(k, i, _)| *k == kind && *i == id)
            .map(|(_, _, v)| *v)
    };
    for &(kind, id, value) in current {
        if kind == Kind::Button && value > 0.5 && was(kind, id).unwrap_or(0.0) <= 0.5 {
            return Some((kind, id));
        }
    }
    for &(kind, id, value) in current {
        if matches!(kind, Kind::Axis | Kind::Hat) {
            if let Some(old) = was(kind, id) {
                if (value - old).abs() > AXIS_EPS {
                    return Some((kind, id));
                }
            }
        }
    }
    None
}
