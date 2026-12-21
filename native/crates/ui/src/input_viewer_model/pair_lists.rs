// SPDX-License-Identifier: GPL-3.0-only

//! The vJoy Viewer's lists: the source modules with vJoy wires (`ModulePairDeviceModel`) and
//! one card's mapped axes and buttons (`ModulePairAxisModel`, `ModulePairButtonModel`).

use super::*;

// ---- ModulePairDeviceModel ----

/// Rust state behind `ModulePairDeviceModel`.
#[derive(Default)]
pub struct ModulePairDeviceModelRust {
    list: DeviceList,
    pub(super) count: i32,
}

impl cxx_qt::Initialize for qobject::ModulePairDeviceModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_devices(&self);
        // Python read once when the model was made.
        self.reload();
    }
}

impl qobject::ModulePairDeviceModel {
    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.list.row_count() as i32
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        variant(row_of(index.row()).and_then(|row| self.list.data(row, role)))
    }

    pub(super) fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&win::DEVICE_ROLES)
    }

    pub(super) fn reload(mut self: Pin<&mut Self>) {
        // Python cleared the rows at the start of the reset and read the sources after.
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().list.set(Vec::new());
        let rows = backend().map(|be| DeviceList::read(be.as_ref()));
        self.as_mut().rust_mut().list.set(rows.unwrap_or_default());
        self.as_mut().end_reset_model();
        let count = self.list.row_count() as i32;
        self.as_mut().rust_mut().count = count;
        self.count_changed();
    }
}

// ---- ModulePairAxisModel and ModulePairButtonModel ----

/// The two mapped models are the same code over one kind.
macro_rules! mapped_model {
    ($qt:ident, $rust:ident, $kind:expr) => {
        /// Rust state behind the mapped model.
        pub struct $rust {
            list: MappedList,
            pub(super) guid: QString,
            pub(super) device_name: QString,
            pub(super) count: i32,
            /// A read is queued for the burst of notices.
            soon: bool,
        }

        impl Default for $rust {
            fn default() -> Self {
                Self {
                    list: MappedList::new($kind),
                    guid: QString::default(),
                    device_name: QString::default(),
                    count: 0,
                    soon: false,
                }
            }
        }

        impl qobject::$qt {
            pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
                self.list.row_count() as i32
            }

            pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
                variant(row_of(index.row()).and_then(|row| self.list.data(row, role)))
            }

            pub(super) fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
                roles_of(&win::MAPPED_ROLES)
            }

            pub(super) fn reload(mut self: Pin<&mut Self>) {
                self.as_mut().begin_reset_model();
                let rows = backend().map(|be| self.list.read(be.as_ref()));
                self.as_mut().rust_mut().list.set(rows.unwrap_or_default());
                self.as_mut().end_reset_model();
                let count = self.list.row_count() as i32;
                self.as_mut().rust_mut().count = count;
                self.count_changed();
            }

            /// A notice came: read once for the burst (Python's zero-length single-shot timer).
            pub(super) fn reload_soon(mut self: Pin<&mut Self>) {
                if self.soon {
                    return;
                }
                self.as_mut().rust_mut().soon = true;
                let handle = self.qt_thread();
                let _ = handle.queue(|mut model| {
                    model.as_mut().rust_mut().soon = false;
                    model.reload();
                });
            }

            pub(super) fn set_guid(mut self: Pin<&mut Self>, guid: &QString) {
                if !self.as_mut().rust_mut().list.set_guid(&guid.to_string()) {
                    return;
                }
                self.as_mut().rust_mut().guid = guid.clone();
                self.as_mut().reload();
                self.guid_changed();
            }

            pub(super) fn set_device_name(mut self: Pin<&mut Self>, name: &QString) {
                if !self
                    .as_mut()
                    .rust_mut()
                    .list
                    .set_device_name(&name.to_string())
                {
                    return;
                }
                self.as_mut().rust_mut().device_name = name.clone();
                self.as_mut().reload();
                self.device_name_changed();
            }
        }
    };
}

mapped_model!(ModulePairAxisModel, ModulePairAxisModelRust, Kind::Axis);
mapped_model!(
    ModulePairButtonModel,
    ModulePairButtonModelRust,
    Kind::Button
);

impl cxx_qt::Initialize for qobject::ModulePairAxisModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_axes(&self);
    }
}

impl cxx_qt::Initialize for qobject::ModulePairButtonModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_buttons(&self);
    }
}
