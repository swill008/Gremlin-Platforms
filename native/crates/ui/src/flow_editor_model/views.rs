// SPDX-License-Identifier: GPL-3.0-only

//! The bodies of the View dropdown's invokables (LG18 89 a-99 a; the View contract 2.4): the
//! looking calls Show Only the Picked Control, Show Everything and a Setup row's click, and
//! switching, opening, closing and checking views. Each calls one rule of `flow_editor_window`
//! (`views.rs`); every text is made there.

use std::pin::Pin;

use cxx_qt::CxxQtType;
use cxx_qt_lib::QString;

use super::{qobject, qs, Rules};

impl qobject::FlowEditor {
    pub(super) fn get_views_json(&self) -> QString {
        qs(&self.read(Rules::views_json))
    }

    pub(super) fn show_control(
        self: Pin<&mut Self>,
        device: &QString,
        control: &QString,
        mode: &QString,
    ) -> QString {
        let (device, control, mode) = (device.to_string(), control.to_string(), mode.to_string());
        self.step(|r| r.show_control(&device, &control, &mode))
    }

    pub(super) fn show_everything(self: Pin<&mut Self>) -> QString {
        self.step(Rules::show_everything)
    }

    pub(super) fn setup_select(self: Pin<&mut Self>, row: &QString) -> QString {
        let row = row.to_string();
        self.step(|r| r.setup_select(&row))
    }

    pub(super) fn switch_view(self: Pin<&mut Self>, view: &QString, x: i32, y: i32) -> QString {
        let view = view.to_string();
        self.step(|r| r.switch_view(&view, (x, y)))
    }

    pub(super) fn open_view(self: Pin<&mut Self>, row: &QString, x: i32, y: i32) -> QString {
        let row = row.to_string();
        self.step(|r| r.open_view(&row, (x, y)))
    }

    pub(super) fn close_view(self: Pin<&mut Self>, view: &QString) -> QString {
        let view = view.to_string();
        self.step(|r| r.close_view(&view))
    }

    pub(super) fn check(self: Pin<&mut Self>, row: &QString, state: &QString) -> QString {
        let (row, state) = (row.to_string(), state.to_string());
        self.step(|r| r.check(&row, &state))
    }

    /// A pan end tells no signal: the pan is QML's, and a `changed` would make the window read
    /// the chart and every panel again.
    pub(super) fn keep_pan(mut self: Pin<&mut Self>, x: i32, y: i32) {
        if let Some(rules) = self.as_mut().rust_mut().rules.as_mut() {
            rules.keep_pan((x, y));
        }
    }
}
