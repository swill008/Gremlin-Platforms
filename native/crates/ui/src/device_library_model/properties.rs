// SPDX-License-Identifier: GPL-3.0-only

//! The model's QML properties: each reads the state (and the backend) without effects.

use super::convert::{list_of, list_value, strings};
use super::*;

impl qobject::DeviceLibraryModel {
    pub(super) fn get_rows(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| list_of(&st.lib.rows))
    }
    pub(super) fn get_selected(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.selected.as_str())
        })
    }
    pub(super) fn get_details(&self) -> VariantMap {
        self.read(VariantMap::default(), |st, be| {
            map_value(&st.lib.details(&mut ops::BackendReads(be)))
        })
    }
    pub(super) fn get_filters(&self) -> VariantMap {
        self.read(VariantMap::default(), |st, _| {
            map_value(&st.lib.filters_map())
        })
    }
    pub(super) fn get_search_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.search.as_str())
        })
    }
    pub(super) fn get_status_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.status_text().as_str())
        })
    }
    pub(super) fn get_revision(&self) -> i32 {
        self.ops.try_borrow().map_or(0, |st| st.revision())
    }
    pub(super) fn get_folder_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.lib.folder_text().as_str())
        })
    }
    pub(super) fn get_busy(&self) -> bool {
        self.ops.try_borrow().is_ok_and(|st| st.busy())
    }
    pub(super) fn get_selected_keys(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| strings(&st.lib.picked))
    }
    pub(super) fn get_busy_keys(&self) -> QList<QVariant> {
        self.read(QList::default(), |st, _| strings(st.busy_keys()))
    }
    pub(super) fn get_undo_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.steps.undo_text().as_str())
        })
    }
    pub(super) fn get_redo_text(&self) -> QString {
        self.read(QString::default(), |st, _| {
            QString::from(st.steps.redo_text().as_str())
        })
    }
    pub(super) fn get_part_list(&self) -> QList<QVariant> {
        list_value(&win::part_list())
    }
    pub(super) fn get_planning(&self) -> bool {
        self.ops.try_borrow().is_ok_and(|st| st.planning())
    }
    /// The list's share of the window's divider (S3), kept with the other window layout.
    pub(super) fn get_split_ratio(&self) -> f64 {
        let share = self
            .backend
            .as_ref()
            .and_then(|be| {
                be.call(
                    "split_ratio",
                    vec![json!("deviceLibrary"), json!(win::SPLIT_DEFAULT)],
                )
                .ok()
            })
            .and_then(|v| v.as_f64())
            .unwrap_or(win::SPLIT_DEFAULT);
        win::clamp_split(share)
    }
}
