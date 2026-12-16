// SPDX-License-Identifier: GPL-3.0-only

//! What Save Diagnostics reads from the program (J3; Python `gremlin/diagnostics.py`
//! `collect`, `devices`, `versions`, `_profile`, `_window_state`, `_recent_events`,
//! `_state_text`): the logs folder, the settings file, the Input Tester's folder, the device
//! list and the module files, the open profile, the trace's recent lines and snapshot. The
//! window state is the window plumbing's store text; the version facts
//! are D-J3-DIAG-VERSIONS (Qt and the embedded Python; no PySide6).

use std::path::{Path, PathBuf};
use std::sync::{Arc, Weak};

use gremlin_core::modules::read_modules;
use gremlin_core::profile_xml;
use gremlin_core::trace;
use gremlin_os_win::diagnostics::{
    self, DeviceRow, DiagSource, ModuleRow, ProfileFacts, PyError, VersionFacts,
};
use serde_json::Value;

use crate::runtime::devices::DeviceList;
use crate::test_mode::Engine;

/// `window_state.state_text()` (main thread); an `Err` is what Python caught.
pub(crate) type WindowStateFn = Arc<dyn Fn() -> Result<String, PyError> + Send + Sync>;

/// `window_state.state_text()`: the store's reader, which the window trace's install sets;
/// Python raised this error when no window trace was installed.
pub(crate) fn window_state() -> WindowStateFn {
    Arc::new(|| {
        gremlin_ui::window_plumbing::state::global()
            .state_text()
            .ok_or_else(|| PyError::new("RuntimeError", "window trace not installed"))
    })
}

/// The program's facts for Save Diagnostics.
pub(crate) struct ProgramDiagSource {
    pub logs: PathBuf,
    /// `Path(util.userprofile_path()) / "configuration.json"`.
    pub settings: PathBuf,
    /// `input_tester_link.tester_dir()`: `<data folder>/tester`.
    pub tester: PathBuf,
    pub modules: PathBuf,
    pub devices: Arc<DeviceList>,
    pub engine: Weak<Engine>,
    pub window_state: WindowStateFn,
    pub version: String,
}

/// `versions()`'s facts (D-J3-DIAG-VERSIONS: the Qt version, and the embedded Python's under
/// "python"; no PySide6 field). The Rust program is always the built program ("frozen").
pub(crate) fn version_facts(version: &str) -> VersionFacts {
    let (windows, build, edition) = diagnostics::windows_facts()
        .map_or((String::new(), None, None), |(w, b, e)| (w, Some(b), e));
    VersionFacts {
        version: version.to_owned(),
        windows,
        python: gremlin_scripting::python_version(),
        frozen: true,
        windows_build: build,
        windows_edition: edition,
        pyside: None,
        qt: Some(gremlin_ui_shim::qt_version()),
    }
}

impl DiagSource for ProgramDiagSource {
    fn logs_dir(&self) -> Result<PathBuf, PyError> {
        Ok(self.logs.clone())
    }

    fn settings_path(&self) -> Result<PathBuf, PyError> {
        Ok(self.settings.clone())
    }

    fn tester_dir(&self) -> Result<PathBuf, PyError> {
        Ok(self.tester.clone())
    }

    fn devices(&self) -> Value {
        let rows: Vec<DeviceRow> = self
            .devices
            .joystick_devices()
            .into_iter()
            .map(|d| DeviceRow {
                is_virtual: d.is_virtual(),
                name: d.name,
                guid: d.guid,
                vendor_id: i64::from(d.vendor_id),
                product_id: i64::from(d.product_id),
                axes: i64::try_from(d.axes.len()).unwrap_or(0),
                buttons: i64::from(d.button_count),
                hats: i64::from(d.hat_count),
            })
            .collect();
        let modules: Vec<ModuleRow> = read_modules(&self.modules)
            .into_iter()
            .map(|m| ModuleRow {
                is_output: m.is_output(),
                name: m.name,
                bound_guid: m.bound_guid,
                folder: m.slug,
                file_name: "module.json".to_owned(),
            })
            .collect();
        let listed = self.devices.joystick_devices();
        diagnostics::devices(&Ok(rows), &Ok(modules), &|guid: &str| {
            let wanted = trace::parse_uuid(guid);
            Ok(wanted.is_some() && listed.iter().any(|d| trace::parse_uuid(&d.guid) == wanted))
        })
    }

    fn versions(&self) -> Value {
        diagnostics::versions(&version_facts(&self.version))
    }

    fn profile(&self) -> Option<ProfileFacts> {
        let engine = self.engine.upgrade()?;
        let (path, profile) = engine.open_profile_with_path()?;
        Some(ProfileFacts {
            fpath: path,
            xml: Ok(profile_xml::write(&profile)),
        })
    }

    fn window_state(&self) -> Result<String, PyError> {
        (self.window_state)()
    }

    fn recent_lines(&self) -> Result<Vec<String>, PyError> {
        Ok(trace::global().recent_all_lines())
    }

    fn snapshot_text(&self) -> Result<String, PyError> {
        Ok(trace::global().snapshot_text())
    }

    fn log_exception(&self, text: &str) {
        ::log::error!(target: "system", "{text}");
    }
}

/// `<data folder>/tester` (`input_tester_link.tester_dir`).
pub(crate) fn tester_dir(data_folder: &Path) -> PathBuf {
    data_folder.join("tester")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_versions_entry_has_qt_and_the_embedded_python_and_no_pyside() {
        let v = diagnostics::versions(&version_facts("1.0.30"));
        assert_eq!(v["program"], "Gremlin-Platforms R2");
        assert_eq!(v["version"], "1.0.30");
        assert!(
            v["python"].as_str().is_some_and(|p| p.starts_with("3.")),
            "{v}"
        );
        assert!(v["qt"].as_str().is_some_and(|q| q.starts_with('6')), "{v}");
        assert_eq!(v["frozen"], true);
        assert!(v.get("pyside").is_none(), "{v}");
        assert!(
            v["windows"]
                .as_str()
                .is_some_and(|w| w.starts_with("Windows-")),
            "{v}"
        );
    }
}
