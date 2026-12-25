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
