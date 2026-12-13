// SPDX-License-Identifier: GPL-3.0-only

//! The Calibration window, Rust backend (J2-W2A; 03): [`CalibrationBackend`] over the module
//! files' owner ([`ModuleStoreOwner`]: the write with its History entry), the settings owner
//! ([`ConfigOwner`]: the older program data's curves) and [`CalibrationWorld`], what only the
//! program knows (the module files' folder, the connected sticks and their axes, applying a
//! saved curve at once). Python: `rust_install._CalibrationBackend` over
//! `gremlin.modules.calibration`, `store`, `hardware` and `event_handler`.
//!
//! The rules of which sticks are listed (`calibration._source_modules`) are core's module
//! lookup ([`gremlin_core::modules`]) read fresh on every call, as the Python module did.
//!
//! The live feed (Python's `joystick_event` and `device_change_event` connections) is
//! [`CalibrationFeed`]: the runtime hands it each joystick event and each device change, and
//! it passes on what the Calibration models show (hardware axes only, GL-244).

use std::path::PathBuf;
use std::sync::Arc;

use gremlin_core::config::Value as ConfigValue;
use gremlin_core::fingerprint::id_key;
use gremlin_core::modules::{
    for_device_in, guid_key, is_internal_input_name, read_folders, read_modules, Claim, Curve,
    GateSources, Module, MODULE_FILE,
};
use gremlin_core::owners::{ConfigOwner, Doc, ModuleStoreOwner};
use gremlin_core::pytext::lower;
use gremlin_core::references::{axis_long_name, IdKey};
use serde_json::{json, Value};

use crate::calibration::{AxisInfo, CalibrationBackend, DeviceInfo, ModuleRow};

/// What only the program knows (the app implements it over its device list, its module
/// folder and its input handling).
pub trait CalibrationWorld: Send + Sync {
    /// The module files' folder (`store.modules_dir()`).
    fn modules_dir(&self) -> PathBuf;
    /// The connected devices and what the folder lookup knows of them
    /// (`device_initialization.physical_devices`, twin names, aliases).
    fn sources(&self) -> GateSources;
    /// The axes of a connected stick, in the device's order (`hardware.device_info`'s
    /// `axis_map[i].axis_index`); `None` when the stick is not connected.
    fn axes(&self, guid: &str) -> Option<Vec<u32>>;
    /// Uses a saved curve at once (`EventListener.reload_calibration`).
    fn reload_calibration(&self, guid: &str, axis_id: u32);
}

/// Who writes the module file in History (`store.update_path`'s `who`).
pub const WHO: &str = "Calibration";

pub struct RustCalibrationBackend {
    world: Arc<dyn CalibrationWorld>,
    modules: Arc<dyn ModuleStoreOwner>,
    config: Arc<dyn ConfigOwner>,
}

/// One listed stick, with the module file's facts the writes need.
struct Source {
    row: ModuleRow,
    /// `registry.for_device`'s module.
    module: Module,
}

impl RustCalibrationBackend {
    pub fn new(
        world: Arc<dyn CalibrationWorld>,
        modules: Arc<dyn ModuleStoreOwner>,
        config: Arc<dyn ConfigOwner>,
    ) -> Self {
        Self {
            world,
            modules,
            config,
        }
    }

    /// `_source_modules`: the input modules of connected sticks, one row per stick.
    fn sources(&self) -> Vec<Source> {
        let dir = self.world.modules_dir();
        let modules = read_modules(&dir);
        let folders = read_folders(&dir);
        let context = self.world.sources().context();
        let mut found: Vec<(&gremlin_core::modules::ConnectedDevice, &Module, bool)> = Vec::new();
        for stick in &context.sticks {
            let Some(module) =
                for_device_in(&modules, &folders, &context, &stick.name, &stick.guid)
            else {
                continue;
            };
            // No module, or an output one: Run passes none of its inputs; Keyboard, OSC
            // and Logical Device files can't be calibrated (03 S90b).
            if module.is_output() || is_internal_input_name(&module.slug) {
                continue;
            }
            let rebind = guid_key(&module.bound_guid) != guid_key(&stick.guid);
            found.push((stick, module, rebind));
        }
        let mut per_file: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
        for (_, module, _) in &found {
            *per_file.entry(module.slug.as_str()).or_default() += 1;
        }
        let mut sources: Vec<Source> = found
            .iter()
            .map(|(stick, module, rebind)| {
                let shared = per_file[module.slug.as_str()] > 1;
                let name = if shared || module.name.is_empty() {
                    stick.name.clone()
                } else {
                    module.name.clone()
                };
                Source {
                    row: ModuleRow {
                        name,
                        slug: module.slug.clone(),
                        key: String::new(),
                        guid: stick.guid.clone(),
                        path: module.dir.join(MODULE_FILE).to_string_lossy().into_owned(),
                        rebind: *rebind,
                    },
                    module: (*module).clone(),
                }
            })
            .collect();
        sources.sort_by(|a, b| {
            (lower(&a.row.name), &a.row.guid).cmp(&(lower(&b.row.name), &b.row.guid))
        });
        // The first stick on a file is picked by its folder name; another one on the same
        // file by "slug@id".
        let mut seen: Vec<String> = Vec::new();
        for source in &mut sources {
            source.row.key = if seen.contains(&source.row.slug) {
                format!("{}@{}", source.row.slug, guid_key(&source.row.guid))
            } else {
                source.row.slug.clone()
            };
            seen.push(source.row.slug.clone());
        }
        sources
    }

    /// `module_for_slug`: the row picked by its key (folder name, or "slug@id").
    fn source_for(&self, slug: &str) -> Option<Source> {
        let want = lower(slug.trim());
        if want.is_empty() {
            return None;
        }
        self.sources()
            .into_iter()
            .find(|s| lower(&s.row.key) == want)
    }

    /// `_from_config`: the older program data's curve, else the default.
    fn older_data_curve(&self, guid: &str, axis_id: u32) -> Curve {
        let Some(canonical) = canonical_guid(guid) else {
            return Curve::default();
        };
        let (group, name) = (canonical.to_uppercase(), axis_id.to_string());
        // `Configuration.get_calibration`: `exists` first, so an axis with no older data is not
        // a "No parameter with key" error line (02 S38).
        if !self.config.exists("calibration", &group, &name) {
            return Curve::default();
        }
        match self.config.value("calibration", &group, &name) {
            Ok(ConfigValue::Json(raw)) => Curve::from_value(&raw).unwrap_or_default(),
            _ => Curve::default(),
        }
    }
}

/// `str(uuid.UUID(text))`: lower case with dashes; `None` where Python raises `ValueError`.
pub fn canonical_guid(text: &str) -> Option<String> {
    let hex = text
        .replace("urn:", "")
        .replace("uuid:", "")
        .trim_matches(|c| c == '{' || c == '}')
        .replace('-', "");
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let hex = hex.to_lowercase();
    Some(format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    ))
}

impl CalibrationBackend for RustCalibrationBackend {
    fn modules(&self) -> Vec<ModuleRow> {
        self.sources().into_iter().map(|s| s.row).collect()
    }

    fn device_id_key(&self, name: &str, guid: &str) -> String {
        let vjoys = self.world.sources().vjoys;
        id_key(name, guid, &|g: &str| {
            vjoys.iter().any(|(_, id)| guid_key(id) == guid_key(g))
        })
    }

    fn open(&self, slug: &str) -> Option<DeviceInfo> {
        let source = self.source_for(slug)?;
        let guid = canonical_guid(&source.row.guid)?;
        let axes = self.world.axes(&source.row.guid)?;
        Some(DeviceInfo {
            guid,
            axes: axes
                .into_iter()
                .map(|axis_id| AxisInfo {
                    axis_id,
                    label: axis_long_name(&IdKey::Num(i64::from(axis_id))),
                })
                .collect(),
        })
    }

    fn claimed_axes(&self, slug: &str) -> Option<Vec<u32>> {
        let source = self.source_for(slug)?;
        if source.row.path.is_empty() {
            return None;
        }
        let doc = self
            .modules
            .read_path(std::path::Path::new(&source.row.path));
        // BTreeSet: sorted.
        Some(Claim::read(&doc).axes.into_iter().collect())
    }

    fn saved_curve(&self, slug: &str, guid: &str, axis_id: u32) -> Curve {
        let Some(source) = self.source_for(slug) else {
            return self.older_data_curve(guid, axis_id);
        };
        // `_stored_axis` calls `.get` on the file's calibration entry: one that is not a
        // table (and not empty) raises, and the adapter reads that as the default curve.
        let doc = self
            .modules
            .read_path(std::path::Path::new(&source.row.path));
        let broken = match doc.get("calibration") {
            None | Some(Value::Null) | Some(Value::Object(_)) => false,
            Some(Value::Array(a)) => !a.is_empty(),
            Some(Value::String(t)) => !t.is_empty(),
            Some(Value::Bool(b)) => *b,
            Some(Value::Number(n)) => n.as_f64().is_none_or(|f| f != 0.0),
        };
        if broken {
            return Curve::default();
        }
        source
            .module
            .calibration
            .get(&axis_id)
            .copied()
            .unwrap_or_else(|| self.older_data_curve(guid, axis_id))
    }

    fn write_axes(&self, slug: &str, axes: &[(u32, Curve)]) -> bool {
        // A curve the next load would drop is not written (the file would keep values
        // that are never used).
        if axes.iter().any(|(_, curve)| curve.problem().is_some()) {
            return false;
        }
        let Some(source) = self.source_for(slug) else {
            return false;
        };
        if axes.is_empty() {
            return false;
        }
        let rebind = source.row.rebind;
        let guid = source.row.guid.clone();
        let mut change = |doc: &mut Doc| -> bool {
            let mut calibration: Doc = match doc.get("calibration") {
                Some(Value::Object(map)) => map.clone(),
                None | Some(Value::Null) => Doc::new(),
                // `dict(value)` of anything else raises: nothing is written.
                Some(_) => return false,
            };
            for (axis_id, curve) in axes {
                calibration.insert(
                    axis_id.to_string(),
                    json!([
                        curve.low,
                        curve.center_low,
                        curve.center_high,
                        curve.high,
                        curve.with_center
                    ]),
                );
            }
            doc.insert("calibration".to_owned(), Value::Object(calibration));
            if rebind {
                // Found by name: the stick's id changed. Record it, as Module Setup does
                // on save, so the next session finds it directly.
                doc.insert("boundGuidLocal".to_owned(), Value::String(guid.clone()));
            }
            true
        };
        // Through the store: a damaged file is refused (and said) and left untouched; the
        // write is atomic and one History entry. A failed write is false.
        self.modules
            .update_path(
                std::path::Path::new(&source.row.path),
                &mut change,
                WHO,
                true,
            )
            .unwrap_or(false)
    }

    fn reload_calibration(&self, guid: &str, axis_id: u32) {
        self.world.reload_calibration(guid, axis_id);
    }

    fn module_file_path(&self, slug: &str) -> String {
        self.source_for(slug)
            .map(|s| s.row.path)
            .unwrap_or_default()
    }

    fn log(&self, _message: &str) {
        // `hardware_profile.persist_log` prints only while its switch `_persist_log` is
        // on, and nothing in the program turns it on.
    }
}

/// What the Calibration models take live: the entry points `axis_calibration_model` and
/// `module_calibration_model` have (their Qt side implements it under `qt_base`).
pub trait CalibrationSink: Send + Sync {
    /// A hardware axis moved: its stick, axis number and raw value.
    fn axis_event(&self, guid: &str, axis_id: u32, raw: i64);
    /// The connected sticks may have changed.
    fn devices_changed(&self);
}

/// A joystick event as `_calibration_axis_event` read it.
#[derive(Clone, Debug)]
pub struct JoystickEvent<'a> {
    pub device_guid: &'a str,
    /// The event is an axis (`InputType.JoystickAxis`).
    pub is_axis: bool,
    pub identifier: u32,
    /// Made by the program (refresh axes), not by the stick.
    pub synthetic: bool,
    /// The uncalibrated value (`event.raw_value`); `None` when the event has none.
    pub raw: Option<i64>,
}

/// The runtime's joystick and device-change events on their way to the Calibration models.
pub struct CalibrationFeed {
    sink: Arc<dyn CalibrationSink>,
}

impl CalibrationFeed {
    pub fn new(sink: Arc<dyn CalibrationSink>) -> Self {
        Self { sink }
    }

    /// `_calibration_axis_event`: hardware axes only (program-made events, such as refresh
    /// axes, are no movement of the stick, GL-244).
    pub fn joystick_event(&self, event: &JoystickEvent<'_>) {
        if event.synthetic || !event.is_axis {
            return;
        }
        if let Some(raw) = event.raw {
            self.sink
                .axis_event(event.device_guid, event.identifier, raw);
        }
    }

    /// `device_change_event`.
    pub fn device_change(&self) {
        self.sink.devices_changed();
    }
}

/// The two Calibration models' live entry points.
#[cfg(feature = "qt_base")]
struct ModelSink;

#[cfg(feature = "qt_base")]
impl CalibrationSink for ModelSink {
    fn axis_event(&self, guid: &str, axis_id: u32, raw: i64) {
        crate::axis_calibration_model::axis_event(guid, axis_id, raw);
    }
    fn devices_changed(&self) {
        crate::module_calibration_model::devices_changed();
        crate::axis_calibration_model::devices_changed();
    }
}

/// Installs the backend and returns the feed the runtime hands its events to.
#[cfg(feature = "qt_base")]
pub fn install(
    world: Arc<dyn CalibrationWorld>,
    modules: Arc<dyn ModuleStoreOwner>,
    config: Arc<dyn ConfigOwner>,
) -> CalibrationFeed {
    crate::calibration::set_backend(Arc::new(RustCalibrationBackend::new(
        world, modules, config,
    )));
    CalibrationFeed::new(Arc::new(ModelSink))
}

#[cfg(test)]
mod tests;
