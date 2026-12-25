// SPDX-License-Identifier: GPL-3.0-only

//! The bodies of the chart's right-click row invokables (LG17 78 a, 79 a; 16 S386-S390): Cut,
//! Copy, Paste Here, Copy and Paste Format of a box, Copy and Paste Settings, Select Same Kind,
//! Show in Setup and New Frame from Selection. Each calls one rule of `flow_editor_window`
//! (`clipboard.rs`, `frames.rs`); every text is made there.

use std::pin::Pin;

use cxx_qt_lib::QString;

use super::{qobject, qs, Rules};

impl qobject::FlowEditor {
    pub(super) fn get_clipboard_json(&self) -> QString {
        qs(&self.read(|r| r.clipboard_json().to_string()))
    }

    pub(super) fn copy_selection(self: Pin<&mut Self>) -> QString {
        self.step(Rules::copy_selection)
    }

    pub(super) fn cut_selection(self: Pin<&mut Self>) -> QString {
        self.step(Rules::cut_selection)
    }

    pub(super) fn paste_here(self: Pin<&mut Self>, x: i32, y: i32) -> QString {
        self.step(|r| r.paste_here(x, y))
    }

    pub(super) fn copy_box_format(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.copy_box_format(&id))
    }

    pub(super) fn paste_box_format(self: Pin<&mut Self>, ids: &QString) -> QString {
        let ids = ids.to_string();
        self.step(|r| r.paste_box_format(&ids))
    }

    pub(super) fn copy_box_settings(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.copy_box_settings(&id))
    }

    pub(super) fn paste_box_settings(self: Pin<&mut Self>, ids: &QString) -> QString {
        let ids = ids.to_string();
        self.step(|r| r.paste_box_settings(&ids))
    }

    pub(super) fn select_same_kind(self: Pin<&mut Self>, id: &QString) -> QString {
        let id = id.to_string();
        self.step(|r| r.select_same_kind(&id))
    }

    pub(super) fn show_in_setup(self: Pin<&mut Self>, row: &QString) -> QString {
        let row = row.to_string();
        self.step(|r| r.show_in_setup(&row))
    }

    pub(super) fn frame_from_selection(self: Pin<&mut Self>) -> QString {
        self.step(Rules::frame_from_selection)
    }
}

/// A control's row "<device>/<control>" as Show in Setup names it, in its two parts.
fn split_row(row: &QString) -> (String, String) {
    let row = row.to_string();
    let (device, control) = row.split_once('/').unwrap_or((&row, ""));
    (device.to_owned(), control.to_owned())
}

impl qobject::FlowEditor {
    /// Rename… on a control (LG19): `text` is the name; blank, or its system name, clears it.
    pub(super) fn rename_control(self: Pin<&mut Self>, row: &QString, text: &QString) -> QString {
        let ((device, control), text) = (split_row(row), text.to_string());
        self.step(|r| r.rename_control(&device, &control, &text))
    }

    pub(super) fn clear_control_name(self: Pin<&mut Self>, row: &QString) -> QString {
        let (device, control) = split_row(row);
        self.step(|r| r.clear_control_name(&device, &control))
    }

    pub(super) fn control_name(&self, row: &QString) -> QString {
        let (device, control) = split_row(row);
        qs(&self.read(|r| r.control_name(&device, &control)))
    }

    /// Another window changed a name the map draws (Device Bindings, Keyboard, Configure Module,
    /// a save): the chart is made again.
    pub(super) fn names_changed(self: Pin<&mut Self>) {
        self.step(|r| {
            r.refresh();
            String::new()
        });
    }
}
