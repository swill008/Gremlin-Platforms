// SPDX-License-Identifier: GPL-3.0-only

//! The modes' models: `ModeListModel` and `ModeHierarchyModel` (rules in
//! [`crate::profile_qml::modes`]).

use super::*;

// ---- ModeListModel ------------------------------------------------------------------------

/// Rust state behind `ModeListModel`.
#[derive(Default)]
pub struct ModeListModelRust {
    st: ModeList,
}

const MODE_ROLES: [&str; 3] = ["name", "parentName", "depth"];

impl cxx_qt::Initialize for qobject::ModeListModel {
    fn initialize(mut self: Pin<&mut Self>) {
        if let Some(p) = port() {
            self.as_mut().rust_mut().st = ModeList::new(p.as_ref());
        }
        qobject::profile_follow_mode_list(&self);
    }
}

impl qobject::ModeListModel {
    pub(super) fn row_count(&self, _parent: &QModelIndex) -> i32 {
        count(self.st.rows().len())
    }

    pub(super) fn data(&self, index: &QModelIndex, role: i32) -> QVariant {
        let (Some(row), Some(role)) = (row_of(index), role_of(&MODE_ROLES, role)) else {
            return QVariant::default();
        };
        let Some(r) = self.st.rows().get(row) else {
            return QVariant::default();
        };
        match role {
            "name" => text(&r.name),
            "parentName" => text(&r.parent_name),
            _ => QVariant::from(&r.depth),
        }
    }

    pub(super) fn role_names(&self) -> QHashRoles {
        roles(&MODE_ROLES)
    }

    pub(super) fn on_profile_notice(mut self: Pin<&mut Self>, name: &QString, _index: i32) {
        let name = name.to_string();
        if name != "profileChanged" && name != "modesChanged" {
            return;
        }
        let Some(p) = port() else { return };
        self.as_mut().begin_reset_model();
        let _ = self.as_mut().rust_mut().st.reset(p.as_ref());
        self.as_mut().end_reset_model();
    }
}

// ---- ModeHierarchyModel -------------------------------------------------------------------

/// Rust state behind `ModeHierarchyModel` (none: the Undo steps are the open profile's).
#[derive(Default)]
pub struct ModeHierarchyModelRust;

impl cxx_qt::Initialize for qobject::ModeHierarchyModel {
    fn initialize(self: Pin<&mut Self>) {
        qobject::profile_follow_mode_hierarchy(&self);
    }
}

impl qobject::ModeHierarchyModel {
    fn emit(mut self: Pin<&mut Self>, outs: Vec<Out>) {
        replay(outs, |_| self.as_mut().modes_changed());
    }

    fn emit_result(self: Pin<&mut Self>, slot: &str, outs: Result<Vec<Out>, SlotError>) {
        match outs {
            Ok(outs) => self.emit(outs),
            Err(e) => raised(slot, &e),
        }
    }

    pub(super) fn get_undo_tip(&self) -> QString {
        port().map_or_else(QString::default, |p| {
            QString::from(ModeHierarchy.undo_tip(p.as_ref()).as_str())
        })
    }

    pub(super) fn get_redo_tip(&self) -> QString {
        port().map_or_else(QString::default, |p| {
            QString::from(ModeHierarchy.redo_tip(p.as_ref()).as_str())
        })
    }

    pub(super) fn get_last_change(&self) -> QString {
        port().map_or_else(QString::default, |p| {
            QString::from(ModeHierarchy.last_change(p.as_ref()).as_str())
        })
    }

    pub(super) fn get_undone(&self) -> QString {
        port().map_or_else(QString::default, |p| {
            QString::from(ModeHierarchy.undone(p.as_ref()).as_str())
        })
    }

    pub(super) fn name_taken(&self, name: &QString, ignore: &QString) -> bool {
        port().is_some_and(|p| {
            ModeHierarchy.name_taken(p.as_ref(), &name.to_string(), &ignore.to_string())
        })
    }

    pub(super) fn new_mode(self: Pin<&mut Self>, name: &QString) {
        let Some(p) = port() else { return };
        let outs = ModeHierarchy.new_mode(p.as_ref(), &name.to_string());
        self.emit_result("newMode", outs);
    }

    pub(super) fn rename_mode(self: Pin<&mut Self>, old_name: &QString, new_name: &QString) {
        let Some(p) = port() else { return };
        let outs =
            ModeHierarchy.rename_mode(p.as_ref(), &old_name.to_string(), &new_name.to_string());
        self.emit_result("renameMode", outs);
    }

    pub(super) fn binding_count(&self, name: &QString) -> i32 {
        port().map_or(0, |p| {
            ModeHierarchy.binding_count(p.as_ref(), &name.to_string())
        })
    }

    pub(super) fn delete_mode(self: Pin<&mut Self>, name: &QString) {
        let Some(p) = port() else { return };
        let outs = ModeHierarchy.delete_mode(p.as_ref(), &name.to_string());
        self.emit_result("deleteMode", outs);
    }

    pub(super) fn undo(self: Pin<&mut Self>) {
        let Some(p) = port() else { return };
        self.emit(ModeHierarchy.undo(p.as_ref()));
    }

    pub(super) fn redo(self: Pin<&mut Self>) {
        let Some(p) = port() else { return };
        self.emit(ModeHierarchy.redo(p.as_ref()));
    }

    pub(super) fn set_mode_parent(self: Pin<&mut Self>, mode: &QString, parent: &QString) {
        let Some(p) = port() else { return };
        let outs = ModeHierarchy.set_parent(p.as_ref(), &mode.to_string(), &parent.to_string());
        self.emit_result("setParent", outs);
    }

    pub(super) fn valid_parents(&self, name: &QString) -> QList<QVariant> {
        let mut out = QList::<QVariant>::default();
        let Some(p) = port() else { return out };
        match ModeHierarchy.valid_parents(p.as_ref(), &name.to_string()) {
            Ok(names) => {
                for value in names {
                    let mut map = VariantMap::default();
                    map.insert(QString::from("value"), text(&value));
                    out.append(QVariant::from(&map));
                }
            }
            Err(e) => raised("validParents", &e),
        }
        out
    }

    pub(super) fn on_profile_notice(self: Pin<&mut Self>, name: &QString, _index: i32) {
        if name.to_string() == "profileChanged" {
            self.emit(ModeHierarchy.on_profile_changed());
        }
    }
}
