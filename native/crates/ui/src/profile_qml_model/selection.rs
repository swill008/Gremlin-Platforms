// SPDX-License-Identifier: GPL-3.0-only

//! `LabelValueSelectionModel`, the action editors' pick lists (rules in
//! [`crate::profile_qml::selection`]).

use super::*;

// ---- LabelValueSelectionModel -------------------------------------------------------------

/// Rust state behind `LabelValueSelectionModel`.
#[derive(Default)]
pub struct LabelValueSelectionModelRust {
    st: Selection,
}

const SELECTION_ROLES: [&str; 4] = ["label", "value", "bootstrap", "imageIcon"];

impl cxx_qt::Initialize for qobject::LabelValueSelectionModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(Init::Selection(s)) = take_init() {
            self.as_mut().rust_mut().st = s;
        }
    }
}

impl qobject::LabelValueSelectionModel {
    pub(super) fn get_current_value(&self) -> QString {
        QString::from(self.st.current_value().as_str())
    }

    pub(super) fn set_current_value(mut self: Pin<&mut Self>, value: &QString) {
        let outs = self
            .as_mut()
            .rust_mut()
            .st
            .set_current_value(&value.to_string());
        replay(outs, |_| self.as_mut().selection_changed());
    }

    pub(super) fn get_current_selection_index(&self) -> i32 {
        self.st.current_index()
    }

    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.row_count())
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&SELECTION_ROLES, role)) else {
            return QVariant::default();
        };
        let Some((label, value, bootstrap, icon)) = self.st.row(row) else {
            return QVariant::default();
        };
        text(match role {
            "label" => label,
            "value" => value,
            "bootstrap" => bootstrap,
            _ => icon,
        })
    }

    pub(super) fn role_names(&self) -> QHashRoles {
        roles(&SELECTION_ROLES)
    }
}
