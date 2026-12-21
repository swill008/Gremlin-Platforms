// SPDX-License-Identifier: GPL-3.0-only

//! The profile settings' models: `StartupModeModel`, `ProfileSettingsModel`,
//! `VJoyInputOrOutputModel`, `OutputVJoyListModel` and `OutputVJoyInitialValuesModel` (rules
//! in [`crate::profile_qml::settings`]).

use super::*;

// ---- StartupModeModel ---------------------------------------------------------------------

/// Rust state behind `StartupModeModel`.
#[derive(Default)]
pub struct StartupModeModelRust {
    st: StartupModes,
}

const LABEL_VALUE: [&str; 2] = ["label", "value"];

impl cxx_qt::Initialize for qobject::StartupModeModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(p) = port() {
            self.as_mut().rust_mut().st = StartupModes::new(p.as_ref());
        }
        qobject::profile_follow_startup(&self);
    }
}

impl qobject::StartupModeModel {
    pub(super) fn get_current_selection_index(&self) -> i32 {
        port().map_or(0, |p| self.st.current_index(p.as_ref()))
    }

    pub(super) fn set_current_selection_index(mut self: Pin<&mut Self>, index: i32) {
        let Some(p) = port() else { return };
        match self.st.set_current_index(p.as_ref(), index) {
            Ok(outs) => replay(outs, |_| self.as_mut().selection_changed()),
            Err(e) => raised("currentSelectionIndex", &e),
        }
    }

    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.names().len())
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&LABEL_VALUE, role)) else {
            return QVariant::default();
        };
        match (role, self.st.names().get(row)) {
            ("label", Some(name)) => text(name),
            ("value", Some(_)) => QVariant::from(&count(row)),
            _ => QVariant::default(),
        }
    }

    pub(super) fn role_names(&self) -> QHashRoles {
        roles(&LABEL_VALUE)
    }

    pub(super) fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        let name = name.to_string();
        if name != "profileChanged" && name != "modesChanged" {
            return;
        }
        let Some(p) = port() else { return };
        self.as_mut().begin_reset_model();
        let outs = self.as_mut().rust_mut().st.reset(p.as_ref());
        self.as_mut().end_reset_model();
        replay(outs, |_| self.as_mut().selection_changed());
    }
}

// ---- ProfileSettingsModel -----------------------------------------------------------------

/// Rust state behind `ProfileSettingsModel` (none: every answer reads the profile).
#[derive(Default)]
pub struct ProfileSettingsModelRust;

impl cxx_qt::Initialize for qobject::ProfileSettingsModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::profile_follow_settings(&self);
    }
}

impl qobject::ProfileSettingsModel {
    pub(super) fn get_macro_default_delay(&self) -> f64 {
        port().map_or(0.0, |p| ProfileSettings.macro_default_delay(p.as_ref()))
    }

    pub(super) fn set_macro_default_delay(mut self: Pin<&mut Self>, delay: f64) {
        let Some(p) = port() else { return };
        let outs = ProfileSettings.set_macro_default_delay(p.as_ref(), delay);
        replay(outs, |_| self.as_mut().settings_changed());
    }

    pub(super) fn get_macro_delay_from_options(&self) -> bool {
        port().is_none_or(|p| ProfileSettings.macro_delay_from_options(p.as_ref()))
    }

    pub(super) fn set_macro_delay_from_options(mut self: Pin<&mut Self>, follow: bool) {
        let Some(p) = port() else { return };
        let outs = ProfileSettings.set_macro_delay_from_options(p.as_ref(), follow);
        replay(outs, |_| self.as_mut().settings_changed());
    }

    pub(super) fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        let name = name.to_string();
        if name == "profileChanged" || name == "configChanged" {
            replay(ProfileSettings.changed(), |_| {
                self.as_mut().settings_changed()
            });
        }
    }
}

// ---- VJoyInputOrOutputModel ---------------------------------------------------------------

/// Rust state behind `VJoyInputOrOutputModel`.
#[derive(Default)]
pub struct VJoyInputOrOutputModelRust {
    st: VjoyModes,
}

const VJOY_ROLES: [&str; 2] = ["vid", "isInput"];

impl cxx_qt::Initialize for qobject::VJoyInputOrOutputModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(p) = port() {
            self.as_mut().rust_mut().st = VjoyModes::new(p.as_ref());
        }
        qobject::profile_follow_vjoy_modes(&self);
    }
}

impl qobject::VJoyInputOrOutputModel {
    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.devices().len())
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&VJOY_ROLES, role)) else {
            return QVariant::default();
        };
        let Some(d) = self.st.devices().get(row) else {
            return QVariant::default();
        };
        match role {
            "vid" => QVariant::from(&i32::try_from(d.vjoy_id).unwrap_or(0)),
            _ => port()
                .and_then(|p| self.st.is_input(p.as_ref(), row))
                .map_or_else(QVariant::default, |b| QVariant::from(&b)),
        }
    }

    pub(super) fn set_data(
        self: Pin<&mut Self>,
        index: &QModelIndex,
        value: &QVariant,
        role: i32,
    ) -> bool {
        if role_of(&VJOY_ROLES, role) != Some("isInput") {
            return false;
        }
        let (Some(row), Some(p)) = (row_of(index), port()) else {
            return false;
        };
        let on = value.value::<bool>().unwrap_or(false);
        match self.st.set_is_input(p.as_ref(), row, on) {
            Ok(outs) => {
                // The notices come back here (profileChanged resets this model too).
                replay(outs, |_| {});
                true
            }
            Err(e) => {
                raised("setData", &e);
                false
            }
        }
    }

    pub(super) fn role_names(&self) -> QHashRoles {
        roles(&VJOY_ROLES)
    }

    pub(super) fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        if name.to_string() != "profileChanged" {
            return;
        }
        let Some(p) = port() else { return };
        self.as_mut().begin_reset_model();
        let _ = self.as_mut().rust_mut().st.reset(p.as_ref());
        self.as_mut().end_reset_model();
    }
}

// ---- OutputVJoyListModel ------------------------------------------------------------------

/// Rust state behind `OutputVJoyListModel`: one initial values model per row, made again
/// only on a reset (upstream 9602a510).
#[derive(Default)]
pub struct OutputVJoyListModelRust {
    st: OutputVjoys,
    children: Vec<usize>,
}

const OUTPUT_ROLES: [&str; 2] = ["vjoyId", "initialValuesModel"];

impl qobject::OutputVJoyListModel {
    fn make_children(mut self: Pin<&mut Self>) {
        let me = qobject::profile_address_vjoy_outputs(&self);
        let devices = self.st.devices().to_vec();
        let made: Vec<usize> = devices
            .into_iter()
            .map(|d| make_child("OutputVJoyInitialValuesModel", me, Init::InitialValues(d)))
            .collect();
        self.as_mut().rust_mut().children = made;
    }

    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.devices().len())
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&OUTPUT_ROLES, role)) else {
            return QVariant::default();
        };
        match role {
            "vjoyId" => self
                .st
                .devices()
                .get(row)
                .map_or_else(QVariant::default, |d| {
                    QVariant::from(&i32::try_from(d.vjoy_id).unwrap_or(0))
                }),
            _ => self
                .children
                .get(row)
                .map_or_else(QVariant::default, |a| qobject::profile_object_variant(*a)),
        }
    }

    pub(super) fn role_names(&self) -> QHashRoles {
        roles(&OUTPUT_ROLES)
    }

    pub(super) fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        if name.to_string() != "profileChanged" {
            return;
        }
        let Some(p) = port() else { return };
        self.as_mut().begin_reset_model();
        let _ = self.as_mut().rust_mut().st.reset(p.as_ref());
        for old in std::mem::take(&mut self.as_mut().rust_mut().children) {
            gremlin_ui_shim::app_ffi::app_shim::object_delete_later(old);
        }
        self.as_mut().make_children();
        self.as_mut().end_reset_model();
    }
}

impl cxx_qt::Initialize for qobject::OutputVJoyListModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(p) = port() {
            self.as_mut().rust_mut().st = OutputVjoys::new(p.as_ref());
        }
        self.as_mut().make_children();
        qobject::profile_follow_vjoy_outputs(&self);
    }
}

// ---- OutputVJoyInitialValuesModel ---------------------------------------------------------

/// Rust state behind `OutputVJoyInitialValuesModel`.
#[derive(Default)]
pub struct OutputVJoyInitialValuesModelRust {
    st: InitialValues,
}

impl cxx_qt::Initialize for qobject::OutputVJoyInitialValuesModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::InitialValues(d)) = take_init() {
            self.as_mut().rust_mut().st = InitialValues::new(d);
        }
    }
}

impl qobject::OutputVJoyInitialValuesModel {
    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.row_count())
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&LABEL_VALUE, role)) else {
            return QVariant::default();
        };
        match role {
            "label" => self
                .st
                .label(row)
                .map_or_else(QVariant::default, |l| text(&l)),
            _ => port()
                .and_then(|p| self.st.value(p.as_ref(), row))
                .map_or_else(QVariant::default, |v| QVariant::from(&v)),
        }
    }

    pub(super) fn set_data(
        self: Pin<&mut Self>,
        index: &QModelIndex,
        value: &QVariant,
        role: i32,
    ) -> bool {
        if role_of(&LABEL_VALUE, role) != Some("value") {
            return false;
        }
        let (Some(row), Some(p), Some(v)) = (row_of(index), port(), value.value::<f64>()) else {
            return false;
        };
        self.st.set_value(p.as_ref(), row, v)
    }

    pub(super) fn role_names(&self) -> QHashRoles {
        roles(&LABEL_VALUE)
    }
}
