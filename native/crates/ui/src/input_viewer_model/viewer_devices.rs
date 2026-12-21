// SPDX-License-Identifier: GPL-3.0-only

//! `ViewerDeviceModel`: the Device Mapping Editor's device list.

use super::*;

// ---- ViewerDeviceModel ----

type VariantMap = QMap<QMapPair_QString_QVariant>;

/// Rust state behind `ViewerDeviceModel`.
#[derive(Default)]
pub struct ViewerDeviceModelRust {
    list: ViewerList,
}

impl cxx_qt::Initialize for qobject::ViewerDeviceModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::viewer_register_editor_devices(&self);
        // Python read once when the model was made.
        self.reload();
    }
}

impl qobject::ViewerDeviceModel {
    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        self.list.row_count() as i32
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        variant(row_of(index.row()).and_then(|row| self.list.data(row, role)))
    }

    pub(super) fn role_names(&self) -> QHash<QHashPair_i32_QByteArray> {
        roles_of(&win::VIEWER_ROLES)
    }

    pub(super) fn reload(mut self: Pin<&mut Self>) {
        self.as_mut().begin_reset_model();
        self.as_mut().rust_mut().list.set(Vec::new());
        let rows = gremlin_core::trace_response::timed("dev.list", || {
            backend().map(|be| ViewerList::read(be.as_ref()))
        });
        self.as_mut().rust_mut().list.set(rows.unwrap_or_default());
        self.end_reset_model();
    }

    pub(super) fn list_rows(&self) -> QList<QVariant> {
        gremlin_core::trace_response::timed("dev.list_rows", || self.list_rows_now())
    }

    fn list_rows_now(&self) -> QList<QVariant> {
        let mut out = QList::<QVariant>::default();
        for row in self.list.rows() {
            let mut map = VariantMap::default();
            map.insert(
                QString::from("guid"),
                QVariant::from(&QString::from(row.guid.as_str())),
            );
            map.insert(
                QString::from("name"),
                QVariant::from(&QString::from(row.name.as_str())),
            );
            map.insert(
                QString::from("pairLabel"),
                QVariant::from(&QString::from(row.pair_label.as_str())),
            );
            map.insert(QString::from("mapped"), QVariant::from(&row.mapped));
            map.insert(QString::from("connected"), QVariant::from(&row.connected));
            map.insert(
                QString::from("label"),
                QVariant::from(&QString::from(row.label().as_str())),
            );
            out.append(QVariant::from(&map));
        }
        out
    }

    pub(super) fn available(&self, guid: &QString, name: &QString) -> bool {
        gremlin_core::trace_response::timed("dev.plugged_in", || {
            backend().is_some_and(|be| be.plugged_in(&guid.to_string(), &name.to_string()))
        })
    }
}
