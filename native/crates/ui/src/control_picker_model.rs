// SPDX-License-Identifier: GPL-3.0-only

//! `ControlPicker`: Map to Logical Device's control list, a child object of the editor's model
//! (Python `action_plugins/map_to_logical_device/model.py`, `editor.controlPicker`). QML reads
//! `choices`, `index`, `cantSendText` and `missingLabel` (all notify `changed`) and calls
//! `pick(row)`; `refresh()` sends `changed`.
//!
//! The rules are the family's [`MapToLogicalDeviceCalls::picker`] (over
//! [`crate::action_editor_backend::map_to_logical_device::picker_state`]); the object keeps
//! only its editor's handle. It
//! follows the identifier (the editor's `picker.changed` effect) and, through
//! [`changed_all`], the Logical Device's controls and what can't be sent (the program's
//! notices).

// cxx-qt's generated bridge code holds `unsafe` blocks and `extern` blocks; this file has no
// hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("gremlin_ui_control_picker.h");

        /// The editor's picker, made when it has none; its address (0: no parent).
        #[cxx_name = "gremlin_ui_new_control_picker"]
        fn new_control_picker(parent: usize, handle: u64) -> usize;
        /// Sends `changed` to every picker now.
        #[cxx_name = "gremlin_ui_control_pickers_changed"]
        fn control_pickers_changed();
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qproperty(QStringList, choices, READ = get_choices, NOTIFY = changed)]
        #[qproperty(i32, index, READ = get_index, NOTIFY = changed)]
        #[qproperty(QString, cant_send_text, READ = get_cant_send_text, NOTIFY = changed)]
        #[qproperty(QString, missing_label, READ = get_missing_label, NOTIFY = changed)]
        type ControlPicker = super::ControlPickerRust;

        #[qsignal]
        fn changed(self: Pin<&mut ControlPicker>);

        /// The list changed (Python's slot of the same name).
        #[qinvokable]
        fn refresh(self: Pin<&mut ControlPicker>);
        /// The row chosen: the action drives that control.
        #[qinvokable]
        fn pick(self: Pin<&mut ControlPicker>, index: i32);

        fn get_choices(self: &ControlPicker) -> QStringList;
        fn get_index(self: &ControlPicker) -> i32;
        fn get_cant_send_text(self: &ControlPicker) -> QString;
        fn get_missing_label(self: &ControlPicker) -> QString;

        /// The editor this picker belongs to (set by the factory).
        fn set_handle(self: Pin<&mut ControlPicker>, handle: u64);
    }
}

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QStringList};

use crate::action_editor_backend::editor_call;
use crate::action_editor_backend::map_to_logical_device::{MapToLogicalDeviceCalls, PickerState};
use crate::action_editor_host::Handle;

/// Rust state behind `ControlPicker`.
#[derive(Default)]
pub struct ControlPickerRust {
    handle: Handle,
}

/// What the editor's picker shows (None: the call failed, logged, or the editor's binding is
/// gone).
fn state_of(handle: Handle) -> Option<PickerState> {
    editor_call(handle, "pickerState", |cx| {
        cx.backend.family::<MapToLogicalDeviceCalls>()?.picker(cx)
    })
}

impl qobject::ControlPicker {
    fn get_choices(&self) -> QStringList {
        let mut list = QStringList::default();
        for text in state_of(self.rust().handle)
            .map(|state| state.choices)
            .unwrap_or_default()
        {
            list.append(QString::from(text.as_str()));
        }
        list
    }

    fn get_index(&self) -> i32 {
        state_of(self.rust().handle)
            .and_then(|state| i32::try_from(state.index).ok())
            .unwrap_or(-1)
    }

    fn get_cant_send_text(&self) -> QString {
        QString::from(
            state_of(self.rust().handle)
                .map(|state| state.cant_send_text)
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn get_missing_label(&self) -> QString {
        QString::from(
            state_of(self.rust().handle)
                .map(|state| state.missing_label)
                .unwrap_or_default()
                .as_str(),
        )
    }

    fn set_handle(mut self: Pin<&mut Self>, handle: u64) {
        self.as_mut().rust_mut().handle = handle;
    }

    fn refresh(self: Pin<&mut Self>) {
        self.changed();
    }

    fn pick(self: Pin<&mut Self>, index: i32) {
        let handle = self.rust().handle;
        let target = state_of(handle).and_then(|state| {
            usize::try_from(index)
                .ok()
                .and_then(|row| state.targets.get(row).copied())
        });
        if let Some((kind, id)) = target {
            crate::action_editor_models::set_logical_target(handle, kind.name(), id);
        }
    }
}

/// The editor's control picker (made when it has none), a child of the QObject at `parent`;
/// its address (0: no parent).
pub fn picker_address(parent: usize, handle: Handle) -> usize {
    qobject::new_control_picker(parent, handle)
}

/// `signal.logicalDeviceModified` and `signal.cantSendChanged`: every picker's list may read
/// differently now. Main thread only.
pub fn changed_all() {
    qobject::control_pickers_changed();
}

#[cfg(test)]
mod tests; // the object in QML, off-screen
