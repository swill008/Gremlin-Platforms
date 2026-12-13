// SPDX-License-Identifier: GPL-3.0-only

//! Options > This profile (04 S50-S54): the Startup Mode list (`StartupModeModel`), the
//! macro delay (`ProfileSettingsModel`), the vJoy Behavior switches
//! (`VJoyInputOrOutputModel`) and the vJoy Initial Values (`OutputVJoyListModel`, one
//! `OutputVJoyInitialValuesModel` per output vJoy), from `gremlin/ui/profile.py`. The vJoy
//! devices are the vJoy output module's (GL-253, 04 R13), through the port.

use gremlin_core::notices::{Notice, Topic};
use gremlin_core::profile_model::LAST_ACTIVE;
use gremlin_core::references::{axis_long_name, IdKey};

use super::{edit_refused, with_open, Out, ProfilePort, SlotError};

const SELECTION: Out = Out::Signal("selectionChanged");
const SETTINGS: Out = Out::Signal("settingsChanged");

fn index_error() -> SlotError {
    SlotError {
        class: "IndexError",
        text: "list index out of range".to_owned(),
    }
}

/// `StartupModeModel`: "Last Active", then the modes (`mode_names()`, sorted).
#[derive(Debug, Default)]
pub struct StartupModes {
    names: Vec<String>,
}

fn startup_names(port: &dyn ProfilePort) -> Vec<String> {
    let mut names = vec![LAST_ACTIVE.to_owned()];
    names.extend(with_open(port, |m| m.mode_names()).unwrap_or_default());
    names
}

impl StartupModes {
    pub fn new(port: &dyn ProfilePort) -> Self {
        Self {
            names: startup_names(port),
        }
    }

    /// `_reset` (on `profileChanged` and `modesChanged`).
    pub fn reset(&mut self, port: &dyn ProfilePort) -> Vec<Out> {
        self.names = startup_names(port);
        vec![Out::Reset, SELECTION]
    }

    /// The rows' `label`; a row's `value` is its number.
    pub fn names(&self) -> &[String] {
        &self.names
    }

    /// `currentSelectionIndex`: a Startup Mode that isn't listed shows as Last Active
    /// (D-04-LAST-ACTIVE).
    pub fn current_index(&self, port: &dyn ProfilePort) -> i32 {
        let name = with_open(port, |m| m.settings().startup_mode.clone()).unwrap_or_default();
        self.names
            .iter()
            .position(|n| *n == name)
            .map_or(0, |i| i32::try_from(i).unwrap_or(0))
    }

    /// The `currentSelectionIndex` setter.
    pub fn set_current_index(
        &self,
        port: &dyn ProfilePort,
        index: i32,
    ) -> Result<Vec<Out>, SlotError> {
        let name = usize::try_from(index)
            .ok()
            .and_then(|i| self.names.get(i))
            .ok_or_else(index_error)?
            .clone();
        // Startup Mode is a profile edit: nothing changes while a Run is going (04 S49).
        if edit_refused(port) {
            return Ok(Vec::new());
        }
        let changed = with_open(port, |m| {
            if m.settings().startup_mode == name {
                return false;
            }
            m.edit_settings(|s| s.startup_mode = name.clone());
            true
        });
        Ok(if changed == Some(true) {
            vec![SELECTION]
        } else {
            Vec::new()
        })
    }
}

/// `ProfileSettingsModel`: the profile's macro delay, or the Options default it follows.
#[derive(Debug, Default)]
pub struct ProfileSettings;

impl ProfileSettings {
    /// `_reset` (on `profileChanged`) and the Options change (`configChanged`).
    pub fn changed(&self) -> Vec<Out> {
        vec![SETTINGS]
    }

    /// `macroDefaultDelay`: the delay macros use.
    pub fn macro_default_delay(&self, port: &dyn ProfilePort) -> f64 {
        let options = port.options_macro_delay();
        with_open(port, |m| m.settings().effective_macro_delay(options)).unwrap_or(options)
    }

    /// The `macroDefaultDelay` setter: gives the profile its own delay (it stops following
    /// Options). Negative values are ignored.
    pub fn set_macro_default_delay(&self, port: &dyn ProfilePort, delay: f64) -> Vec<Out> {
        if edit_refused(port) {
            return Vec::new();
        }
        let changed = with_open(port, |m| {
            if delay < 0.0 || m.settings().macro_default_delay == Some(delay) {
                return false;
            }
            m.edit_settings(|s| s.macro_default_delay = Some(delay));
            true
        });
        if changed == Some(true) {
            vec![SETTINGS]
        } else {
            Vec::new()
        }
    }

    /// `macroDelayFromOptions`.
    pub fn macro_delay_from_options(&self, port: &dyn ProfilePort) -> bool {
        with_open(port, |m| m.settings().macro_default_delay.is_none()).unwrap_or(true)
    }

    /// The `macroDelayFromOptions` setter: leaving Options keeps today's value as the
    /// profile's own start.
    pub fn set_macro_delay_from_options(&self, port: &dyn ProfilePort, follow: bool) -> Vec<Out> {
        if edit_refused(port) {
            return Vec::new();
        }
        let options = port.options_macro_delay();
        let changed = with_open(port, |m| {
            let settings = m.settings();
            if follow == settings.macro_default_delay.is_none() {
                return false;
            }
            let value = if follow {
                None
            } else {
                Some(settings.effective_macro_delay(options))
            };
            m.edit_settings(|s| s.macro_default_delay = value);
            true
        });
        if changed == Some(true) {
            vec![SETTINGS]
        } else {
            Vec::new()
        }
    }
}

/// A vJoy device as the vJoy output module lists it (`_VJoyDevice`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VjoyDevice {
    pub vjoy_id: i64,
    pub axis_ids: Vec<i64>,
}

fn vjoy_devices(port: &dyn ProfilePort) -> Vec<VjoyDevice> {
    let mut all: Vec<VjoyDevice> = port
        .vjoy_axes()
        .into_iter()
        .map(|(vjoy_id, axis_ids)| VjoyDevice { vjoy_id, axis_ids })
        .collect();
    all.sort_by_key(|d| d.vjoy_id);
    all
}

fn is_input(port: &dyn ProfilePort, vid: i64) -> bool {
    with_open(port, |m| m.settings().is_vjoy_input(vid)).unwrap_or(false)
}

/// `VJoyInputOrOutputModel`: each vJoy device, used as an input or an output.
#[derive(Debug, Default)]
pub struct VjoyModes {
    devices: Vec<VjoyDevice>,
}

impl VjoyModes {
    pub fn new(port: &dyn ProfilePort) -> Self {
        Self {
            devices: vjoy_devices(port),
        }
    }

    /// `_reset` (on `profileChanged`).
    pub fn reset(&mut self, port: &dyn ProfilePort) -> Vec<Out> {
        self.devices = vjoy_devices(port);
        vec![Out::Reset]
    }

    pub fn devices(&self) -> &[VjoyDevice] {
        &self.devices
    }

    /// Role `isInput`.
    pub fn is_input(&self, port: &dyn ProfilePort, row: usize) -> Option<bool> {
        let d = self.devices.get(row)?;
        Some(is_input(port, d.vjoy_id))
    }

    /// `setData(row, value, "isInput")`: device lists and claims follow `profileChanged`;
    /// while a Run goes it does nothing (04 S49, D-04-NO-PROFILE-EDITS-RUNNING-VJOY).
    pub fn set_is_input(
        &self,
        port: &dyn ProfilePort,
        row: usize,
        value: bool,
    ) -> Result<Vec<Out>, SlotError> {
        let vid = self.devices.get(row).ok_or_else(index_error)?.vjoy_id;
        if edit_refused(port) {
            return Ok(Vec::new());
        }
        with_open(port, |m| {
            // Python assigns `vjoy_as_input[vid] = value` every time: a device set to output
            // that wasn't listed takes its place in the order then (Python's dict did), an
            // unchanged entry changes nothing.
            let entry = m
                .settings()
                .vjoy_as_input
                .iter()
                .find(|(v, _)| *v == vid)
                .copied();
            if entry == Some((vid, value)) {
                return;
            }
            m.edit_settings(|s| s.set_vjoy_as_input(vid, value));
        });
        Ok(vec![Out::Notice(Notice::Plain(Topic::ProfileChanged))])
    }
}

/// `OutputVJoyListModel`: the vJoy devices used as outputs (each row has its
/// `initialValuesModel`, made again only on a reset, upstream 9602a510).
#[derive(Debug, Default)]
pub struct OutputVjoys {
    devices: Vec<VjoyDevice>,
}

fn output_devices(port: &dyn ProfilePort) -> Vec<VjoyDevice> {
    vjoy_devices(port)
        .into_iter()
        .filter(|d| !is_input(port, d.vjoy_id))
        .collect()
}

impl OutputVjoys {
    pub fn new(port: &dyn ProfilePort) -> Self {
        Self {
            devices: output_devices(port),
        }
    }

    /// `_reset` (on `profileChanged`); the Qt object makes the rows' models again.
    pub fn reset(&mut self, port: &dyn ProfilePort) -> Vec<Out> {
        self.devices = output_devices(port);
        vec![Out::Reset]
    }

    pub fn devices(&self) -> &[VjoyDevice] {
        &self.devices
    }
}

/// `OutputVJoyInitialValuesModel`: one output vJoy's axes and their start values.
#[derive(Debug, Clone, Default)]
pub struct InitialValues {
    device: Option<VjoyDevice>,
}

impl InitialValues {
    pub fn new(device: VjoyDevice) -> Self {
        Self {
            device: Some(device),
        }
    }

    pub fn row_count(&self) -> usize {
        self.device.as_ref().map_or(0, |d| d.axis_ids.len())
    }

    /// Role `label`: the axis' long name (`common.input_to_ui_string(JoystickAxis, id)`).
    pub fn label(&self, row: usize) -> Option<String> {
        let aid = *self.device.as_ref()?.axis_ids.get(row)?;
        Some(axis_long_name(&IdKey::Num(aid)))
    }

    /// Role `value` (`get_initial_vjoy_axis_value`).
    pub fn value(&self, port: &dyn ProfilePort, row: usize) -> Option<f64> {
        let d = self.device.as_ref()?;
        let aid = *d.axis_ids.get(row)?;
        Some(
            with_open(port, |m| {
                m.settings().initial_vjoy_axis_value(d.vjoy_id, aid)
            })
            .unwrap_or(0.0),
        )
    }

    /// `setData(row, value, "value")` (`set_initial_vjoy_axis_value`); false for a row it
    /// doesn't have.
    pub fn set_value(&self, port: &dyn ProfilePort, row: usize, value: f64) -> bool {
        if edit_refused(port) {
            return true;
        }
        let Some(d) = self.device.as_ref() else {
            return false;
        };
        let Some(&aid) = d.axis_ids.get(row) else {
            return false;
        };
        let vid = d.vjoy_id;
        with_open(port, |m| {
            m.edit_settings(|s| s.set_initial_vjoy_axis_value(vid, aid, value));
        });
        true
    }
}
