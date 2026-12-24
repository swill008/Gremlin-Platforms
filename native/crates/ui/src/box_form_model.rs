// SPDX-License-Identifier: GPL-3.0-only

//! `BoxForm`: the form's editor object of one box draft (16 S127, S128; L15). The box settings
//! dialog puts `BoxForm { draft: n }` (`import Gremlin.Backend`) in its host and loads the form
//! from `action.qmlPath` with `{action: boxForm.action}`.
//!
//! Setting `draft` lets go of the old editor (`close_editor`, `delete_later`) and opens the new
//! one: [`RustEditorBackend::open_box_editor`](crate::action_editor_backend::RustEditorBackend::open_box_editor),
//! then the editor model of the box's kind with no Qt parent. `action` is that model as a
//! `QVariant` (null: none). The model lives as long as the dialog: the form's `Drop` lets go
//! the same way, so a dialog closed by its cross leaves no record. No thread: Qt thread only.
//! The rules stay in the backend; this file holds the bridge and a thin impl.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

use std::pin::Pin;

use cxx_qt::CxxQtType;

use gremlin_core::profile_model::library_ops::DraftId;

use crate::action_editor_backend::installed;
use crate::action_editor_host::Handle;

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(i64, draft, READ = draft_get, WRITE = draft_set, NOTIFY = action_changed)]
        #[qproperty(QVariant, action, READ = action_get, NOTIFY = action_changed)]
        type BoxForm = super::BoxFormRust;

        fn draft_get(self: &BoxForm) -> i64;
        fn draft_set(self: Pin<&mut BoxForm>, draft: i64);
        fn action_get(self: &BoxForm) -> QVariant;

        #[qsignal]
        fn action_changed(self: Pin<&mut BoxForm>);
    }
}

use cxx_qt_lib::QVariant;

/// Rust state behind `BoxForm`: the draft number, and the editor open for it.
#[derive(Default)]
pub struct BoxFormRust {
    draft: i64,
    /// The editor's handle and its model's address, while one is open.
    open: Option<(Handle, usize)>,
}

impl BoxFormRust {
    /// Lets go of the editor: the record, then the model once control is back in the event loop.
    fn let_go(&mut self) {
        if let Some((handle, address)) = self.open.take() {
            if let Some(backend) = installed() {
                backend.close_editor(handle);
            }
            crate::action_editor_models::delete_later(address);
        }
    }

    /// Opens the editor of draft number `number` (0: none); true when one opened.
    fn open_for(&mut self, number: i64) -> bool {
        let Ok(number) = u64::try_from(number) else {
            return false;
        };
        if number == 0 {
            return false;
        }
        let Some(backend) = installed() else {
            return false;
        };
        let Some(handle) = backend.open_box_editor(DraftId::from_number(number)) else {
            return false;
        };
        let tag = backend.record(handle).map(|r| r.tag).unwrap_or_default();
        let address = crate::action_editor_models::new_editor(&tag, handle, 0);
        if address == 0 {
            backend.close_editor(handle);
            return false;
        }
        self.open = Some((handle, address));
        true
    }
}

impl Drop for BoxFormRust {
    fn drop(&mut self) {
        self.let_go();
    }
}

impl qobject::BoxForm {
    fn draft_get(&self) -> i64 {
        self.rust().draft
    }

    fn draft_set(mut self: Pin<&mut Self>, draft: i64) {
        if self.rust().draft == draft && self.rust().open.is_some() {
            return;
        }
        {
            let mut rust = self.as_mut().rust_mut();
            rust.let_go();
            rust.draft = draft;
            let _ = rust.open_for(draft);
        }
        self.as_mut().action_changed();
    }

    fn action_get(&self) -> QVariant {
        match self.rust().open {
            Some((_, address)) => {
                crate::action_editor_models::qobject::editor_object_variant(address)
            }
            None => QVariant::default(),
        }
    }
}

#[cfg(test)]
mod tests;
