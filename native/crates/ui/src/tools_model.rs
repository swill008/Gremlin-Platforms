// SPDX-License-Identifier: GPL-3.0-only

//! `Tools`: the Auto Mapping Tool dialog's `createMappings` and `lastOverwriteUsedInputs` (08
//! S96-S98); `DialogAutoMappingTool.qml` (`import Gremlin.Backend`). The rules are in
//! [`crate::tools_window`]; a mapper that raises is logged and the slot gives an empty text (a Rust
//! slot cannot raise into QML, RUST-H8-SLOT-RAISE). `createMappings` takes all seven arguments (QML
//! passes them all).

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code, clippy::too_many_arguments)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qmap.h");
        type QMap_QString_QVariant = cxx_qt_lib::QMap<cxx_qt_lib::QMapPair_QString_QVariant>;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type Tools = super::ToolsRust;

        /// Makes the 1:1 actions and returns the feedback text.
        #[qinvokable]
        fn create_mappings(
            self: &Tools,
            mode: &QString,
            source_modules: &QMap_QString_QVariant,
            dest_modules: &QMap_QString_QVariant,
            overwrite: bool,
            repeat: bool,
            claim_outputs: bool,
            toolbar_mode: &QString,
        ) -> QString;

        /// Whether Undo this run can still take the last run back (08 S97).
        #[qinvokable]
        fn can_undo_run(self: &Tools) -> bool;

        /// Undo this run: the run's History entry, Restore to before this change; the answer,
        /// `{text, code}` (`code` "busy" while History is still writing, else "").
        #[qinvokable]
        fn undo_run(self: &Tools) -> QMap_QString_QVariant;

        /// Whether the last Create ran with Overwrite on (when the tool remembers it).
        #[qinvokable]
        fn last_overwrite_used_inputs(self: &Tools) -> bool;
    }
}

use cxx_qt_lib::{QMap, QMapPair_QString_QVariant, QString};

use crate::tools_window as win;

/// Rust state behind `Tools` (none: the program's state is the backend's).
#[derive(Default)]
pub struct ToolsRust;

fn pairs(map: &QMap<QMapPair_QString_QVariant>) -> Vec<(String, bool)> {
    map.iter()
        .map(|(k, v)| (k.to_string(), v.value::<bool>().unwrap_or(false)))
        .collect()
}

impl qobject::Tools {
    #[allow(clippy::too_many_arguments)]
    fn create_mappings(
        &self,
        mode: &QString,
        source_modules: &QMap<QMapPair_QString_QVariant>,
        dest_modules: &QMap<QMapPair_QString_QVariant>,
        overwrite: bool,
        repeat: bool,
        claim_outputs: bool,
        toolbar_mode: &QString,
    ) -> QString {
        let Some(be) = win::backend() else {
            log::error!("Tools: createMappings has no backend");
            return QString::default();
        };
        // The backend is called with nothing of this object borrowed.
        match win::create_mappings(
            be.as_ref(),
            &mode.to_string(),
            &pairs(source_modules),
            &pairs(dest_modules),
            overwrite,
            repeat,
            claim_outputs,
            &toolbar_mode.to_string(),
        ) {
            Ok(text) => QString::from(text.as_str()),
            Err(text) => {
                log::error!("Tools: createMappings raised: {text}");
                QString::default()
            }
        }
    }

    fn can_undo_run(&self) -> bool {
        win::backend().is_some_and(|be| win::can_undo_run(be.as_ref()))
    }

    fn undo_run(&self) -> QMap<QMapPair_QString_QVariant> {
        let Some(be) = win::backend() else {
            log::error!("Tools: undoRun has no backend");
            return QMap::default();
        };
        crate::qjson::map_of(&win::undo_run_answer(be.as_ref()))
    }

    fn last_overwrite_used_inputs(&self) -> bool {
        match win::backend() {
            Some(be) => win::last_overwrite_used_inputs(be.as_ref()),
            None => false,
        }
    }
}
