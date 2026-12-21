// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's backend as the program installs it: [`SensitivityRust`] (the
//! reads, the Precision button, the trace) wrapped with the Qt side ([`SensitivityQt`]), which
//! answers `created`, `set_layout`, `connect_feed`, `cached_live` and `timer`, and hands the
//! window's page and the curve editors' Qt objects to the inner backend. Every other call goes
//! to the inner backend as it is.

use std::sync::Arc;

use serde_json::Value;

use super::side::{QtPage, SensitivityQt};
use crate::action_editor_host::Handle;
use crate::backends::hardware_layout::{set_page_pending_edit, PendingEdit};
use crate::backends::sensitivity::{EditorViews, SensitivityPage, SensitivityRust};
use crate::editor_error::EditorError;
use crate::sensitivity_backend::SensitivityBackend;

/// The window's backend over the Qt side.
pub struct SensitivityWindow {
    inner: Arc<SensitivityRust>,
    qt: Arc<SensitivityQt>,
}

impl SensitivityWindow {
    /// Wraps `inner`; a destroyed window model drops its record in `inner` too.
    pub fn new(inner: Arc<SensitivityRust>, qt: Arc<SensitivityQt>) -> Arc<Self> {
        let forget = Arc::clone(&inner);
        qt.on_gone(Arc::new(move |handle| forget.forget(handle)));
        Arc::new(Self { inner, qt })
    }

    fn qt_call(&self, handle: u64, name: &str, args: &[Value]) -> Result<Value, EditorError> {
        self.qt
            .call(handle, name, args)
            .unwrap_or_else(|| Ok(Value::Null))
    }
}

/// `deviceName`, `itemInfo`, ... as the backend's page asks them: the page model's invokables.
impl SensitivityPage for QtPage {
    fn item_info(&self, key: &str) -> String {
        QtPage::item_info(self, key)
    }

    fn device_uuid(&self) -> String {
        QtPage::device_uuid(self)
    }

    fn layout_state(&self) -> String {
        QtPage::layout_state(self)
    }

    fn ordered_items(&self) -> String {
        QtPage::ordered_items(self)
    }

    fn can_delete(&self, key: &str) -> bool {
        QtPage::can_delete(self, key)
    }

    fn pane_dirty(&self) -> bool {
        QtPage::pane_dirty(self)
    }

    fn end_pane(&self) {
        QtPage::end_pane(self);
    }

    fn apply_edit(&self, key: &str, label: &str) -> bool {
        QtPage::apply_edit(self, key, label)
    }

    fn device_name(&self) -> String {
        QtPage::device_name(self)
    }

    /// `backend.pending_edit = edit` of the page model's own backend (the model's address
    /// the window got in `set_layout`).
    fn set_pending_edit(&self, edit: Option<PendingEdit>) {
        set_page_pending_edit(self.address(), edit);
    }
}

/// The curve editors' Qt objects of one window model.
struct QtViews {
    qt: Arc<SensitivityQt>,
    record: u64,
}

impl EditorViews for QtViews {
    fn open(&self, handle: Handle, color: &str) -> usize {
        self.qt.editor_object(self.record, handle, color)
    }

    fn dispose(&self, handle: Handle) {
        self.qt.drop_editor_object(self.record, handle);
    }
}

impl SensitivityBackend for SensitivityWindow {
    fn call(&self, handle: u64, name: &str, args: Vec<Value>) -> Result<Value, EditorError> {
        match name {
            "created" => {
                let answer = self.qt_call(handle, name, &args)?;
                self.inner.set_views(
                    handle,
                    Some(Arc::new(QtViews {
                        qt: Arc::clone(&self.qt),
                        record: handle,
                    })),
                );
                Ok(answer)
            }
            "set_layout" => {
                let answer = self.qt_call(handle, name, &args)?;
                let page = self.qt.page(handle);
                let page: Option<Arc<dyn SensitivityPage>> =
                    (page.address() != 0).then(|| Arc::new(page) as Arc<dyn SensitivityPage>);
                self.inner.set_page(handle, page);
                Ok(answer)
            }
            "connect_feed" | "cached_live" | "timer" => self.qt_call(handle, name, &args),
            "read" => {
                // The axis and its stick are what the feed filters by.
                let answer = self.inner.call(handle, name, args)?;
                self.qt.note_read(handle, &answer);
                Ok(answer)
            }
            _ => self.inner.call(handle, name, args),
        }
    }
}
