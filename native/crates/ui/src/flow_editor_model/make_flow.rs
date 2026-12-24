// SPDX-License-Identifier: GPL-3.0-only

//! The bodies of the Save as Flow, Import Flow… and Export Flow… invokables (16 S177-S187):
//! an inherent `impl qobject::FlowEditor` block, which may sit in any module of the crate; the
//! bridge in `flow_editor_model.rs` keeps only the declarations. Each calls one rule of
//! `flow_editor_window::make_flow`; every text is made there.

use std::pin::Pin;

use cxx_qt_lib::QString;

use super::{qobject, qs, Rules};

impl qobject::FlowEditor {
    pub(super) fn get_save_flow_reason(&self) -> QString {
        qs(&self.read(Rules::save_flow_reason))
    }

    pub(super) fn save_flow_form(&self) -> QString {
        qs(&self.read(Rules::save_flow_form))
    }

    pub(super) fn save_flow(
        self: Pin<&mut Self>,
        name: &QString,
        description: &QString,
        level: &QString,
        clash: &QString,
    ) -> QString {
        let args = [name, description, level, clash].map(QString::to_string);
        self.step(|r| r.save_flow(&args[0], &args[1], &args[2], &args[3]))
    }

    pub(super) fn import_flows(self: Pin<&mut Self>, paths_json: &QString) -> QString {
        let paths = paths_json.to_string();
        self.step(|r| r.import_flows(&paths))
    }

    pub(super) fn export_flow(&self, key: &QString, path: &QString) -> QString {
        let (key, path) = (key.to_string(), path.to_string());
        qs(&self.read(|r| r.export_flow(&key, &path)))
    }

    pub(super) fn export_name(&self, key: &QString) -> QString {
        let key = key.to_string();
        qs(&self.read(|r| r.export_name(&key)))
    }
}
