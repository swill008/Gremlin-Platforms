// SPDX-License-Identifier: GPL-3.0-only

//! `UIState` (H25 part b): the current device, input, mode, tab and room of the main window
//! (QML context property `backend.uiState`). Moved from `gremlin/ui/backend.py`; the rules are
//! [`crate::main_window::ui_state::UiStateRules`]. Made by Python (`gremlin/ui/ui_state.py`)
//! with the Backend as its parent. Python's two signals (device change event, profile changed)
//! reach every live model through `gremlin_ui.ui_state_deliver(kind)`, now in the sender's
//! thread (queued from another), as the Python connections did.
//!
//! The identifier objects the pages hand in are kept as guarded pointers (C++ handles): the
//! rules compare their three parts (read from the identifier's `fields` property) and the
//! getter gives back the very object. With none set for the device a new parentless identifier
//! the QML engine frees is made per read, as Python's new `InputIdentifier()` was.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("cxx-qt-lib/qstringlist.h");
        type QStringList = cxx_qt_lib::QStringList;
        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;
        include!("gremlin_ui_ui_state.h");

        #[cxx_name = "gremlin_ui_new_ui_state"]
        fn new_ui_state(parent: usize) -> *mut UIState;
        #[cxx_name = "gremlin_ui_ui_state_register"]
        fn ui_state_register(state: &UIState);
        #[cxx_name = "gremlin_ui_ui_state_deliver"]
        fn ui_state_deliver(kind: i32);
        #[cxx_name = "gremlin_ui_keep_object"]
        fn ui_keep_object(address: usize) -> u64;
        #[cxx_name = "gremlin_ui_kept_variant"]
        fn ui_kept_variant(handle: u64) -> QVariant;
        #[cxx_name = "gremlin_ui_variant_object"]
        fn ui_variant_object(value: &QVariant) -> usize;
        #[cxx_name = "gremlin_ui_object_fields"]
        fn ui_object_fields(address: usize) -> QStringList;
        #[cxx_name = "gremlin_ui_fresh_identifier"]
        fn ui_fresh_identifier() -> QVariant;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qml_uncreatable]
        #[qproperty(QString, logical_device_guid, READ = get_logical_device_guid, CONSTANT)]
        #[qproperty(QString, osc_device_guid, READ = get_osc_device_guid, CONSTANT)]
        #[qproperty(QString, current_device, READ = get_current_device, NOTIFY = device_changed)]
        #[qproperty(QVariant, current_input, READ = get_current_input, NOTIFY = input_changed)]
        #[qproperty(i32, current_input_index, READ = get_current_input_index, NOTIFY = input_changed)]
        #[qproperty(QString, current_input_guid, READ = get_current_input_guid, NOTIFY = input_changed)]
        #[qproperty(QString, state_text, READ = get_state_text, NOTIFY = input_changed)]
        #[qproperty(QString, current_mode, READ = get_current_mode, NOTIFY = mode_changed)]
        #[qproperty(QString, current_tab, READ = get_current_tab, NOTIFY = tab_changed)]
        #[qproperty(QString, current_room, READ = get_current_room, NOTIFY = room_changed)]
        type UIState = super::UIStateRust;

        #[qsignal]
        fn device_changed(self: Pin<&mut UIState>);
        #[qsignal]
        fn input_changed(self: Pin<&mut UIState>);
        #[qsignal]
        fn mode_changed(self: Pin<&mut UIState>);
        #[qsignal]
        fn tab_changed(self: Pin<&mut UIState>);
        #[qsignal]
        fn room_changed(self: Pin<&mut UIState>);

        fn get_logical_device_guid(self: &UIState) -> QString;
        fn get_osc_device_guid(self: &UIState) -> QString;
        fn get_current_device(self: &UIState) -> QString;
        fn get_current_input(self: &UIState) -> QVariant;
        fn get_current_input_index(self: &UIState) -> i32;
        fn get_current_input_guid(self: &UIState) -> QString;
        fn get_state_text(self: &UIState) -> QString;
        fn get_current_mode(self: &UIState) -> QString;
        fn get_current_tab(self: &UIState) -> QString;
        fn get_current_room(self: &UIState) -> QString;

        #[qinvokable]
        fn set_current_device(self: Pin<&mut UIState>, device_name: &QString);
        /// `input` is the identifier object (a QVariant holding it) or null.
        #[qinvokable]
        fn set_current_input(self: Pin<&mut UIState>, input: &QVariant, index: i32);
        #[qinvokable]
        fn clear_keyboard_input(self: Pin<&mut UIState>);
        #[qinvokable]
        fn set_current_mode(self: Pin<&mut UIState>, mode_name: &QString);
        #[qinvokable]
        fn set_current_tab(self: Pin<&mut UIState>, tab: &QString);
        #[qinvokable]
        fn set_current_room(self: Pin<&mut UIState>, room: &QString);
        /// Python's `signal.deviceChangeEvent`.
        #[qinvokable]
        fn device_change(self: Pin<&mut UIState>);
        /// Python's `signal.profileChanged`: `_device_change`, then `clearKeyboardInput`.
        #[qinvokable]
        fn profile_changed(self: Pin<&mut UIState>);
    }

    impl cxx_qt::Initialize for UIState {}
}

use std::cell::RefCell;
use std::collections::HashMap;
use std::pin::Pin;
use std::rc::Rc;

use cxx_qt::CxxQtType;
use cxx_qt_lib::{QString, QVariant};
use gremlin_core::event::UUID_LOGICAL_DEVICE;
use gremlin_core::modules::UUID_OSC;

use crate::input_identifier_model::decode_fields;
use crate::main_window::device::uuid_text;
use crate::main_window::hosts::facts;
use crate::main_window::ui_state::{CurrentInput, UiEmit, UiFacts, UiStateRules};
use crate::main_window::MainError;

/// The physical devices, from the installed device lists.
struct Facts;

impl UiFacts for Facts {
    fn physical_devices(&self) -> Result<Vec<String>, MainError> {
        facts()
            .source()
            .physical_devices()
            .map(|rows| rows.into_iter().map(|r| uuid_text(&r.guid)).collect())
    }

    fn has_module(&self, guid: &str) -> Result<bool, MainError> {
        facts().source().has_module(guid)
    }
}

/// Rust state behind `UIState`.
pub struct UIStateRust {
    /// Shared with the `Backend` model that made this one (its rules read the current mode, tab,
    /// room and input; see [`shared_rules`]).
    rules: Rc<RefCell<UiStateRules>>,
}

impl Default for UIStateRust {
    fn default() -> Self {
        Self {
            rules: Rc::new(RefCell::new(UiStateRules::new())),
        }
    }
}

thread_local! {
    /// The rules of every live `UIState`, by the object's address.
    static SHARED: RefCell<HashMap<usize, Rc<RefCell<UiStateRules>>>> =
        RefCell::new(HashMap::new());
}

/// The rules of the `UIState` at `address` (the `Backend` model works on the same ones).
pub fn shared_rules(address: usize) -> Option<Rc<RefCell<UiStateRules>>> {
    SHARED.with(|map| map.borrow().get(&address).cloned())
}

impl cxx_qt::Initialize for qobject::UIState {
    fn initialize(self: Pin<&mut Self>) {
        let address = &*self as *const Self as usize;
        let rules = Rc::clone(&self.rust().rules);
        SHARED.with(|map| map.borrow_mut().insert(address, rules));
        qobject::ui_state_register(&self);
    }
}

impl qobject::UIState {
    /// Sends the signals the rules queued, in order.
    fn flush(mut self: Pin<&mut Self>) {
        let emits = self.as_mut().rust().rules.borrow_mut().take_emits();
        for emit in emits {
            match emit {
                UiEmit::DeviceChanged => self.as_mut().device_changed(),
                UiEmit::InputChanged => self.as_mut().input_changed(),
                UiEmit::ModeChanged => self.as_mut().mode_changed(),
                UiEmit::TabChanged => self.as_mut().tab_changed(),
                UiEmit::RoomChanged => self.as_mut().room_changed(),
            }
        }
    }

    fn get_logical_device_guid(&self) -> QString {
        QString::from(UUID_LOGICAL_DEVICE)
    }

    fn get_osc_device_guid(&self) -> QString {
        QString::from(UUID_OSC)
    }

    fn get_current_device(&self) -> QString {
        QString::from(self.rust().rules.borrow().current_device().as_str())
    }

    fn get_current_input(&self) -> QVariant {
        match self.rust().rules.borrow().current_input() {
            CurrentInput::Set(handle) => qobject::ui_kept_variant(handle),
            CurrentInput::Fresh => qobject::ui_fresh_identifier(),
        }
    }

    fn get_current_input_index(&self) -> i32 {
        self.rust().rules.borrow().current_input_index() as i32
    }

    fn get_current_input_guid(&self) -> QString {
        QString::from(
            self.rust()
                .rules
                .borrow()
                .current_input_guid()
                .unwrap_or(""),
        )
    }

    fn get_current_mode(&self) -> QString {
        QString::from(self.rust().rules.borrow().current_mode())
    }

    fn get_current_tab(&self) -> QString {
        QString::from(self.rust().rules.borrow().current_tab())
    }

    fn get_current_room(&self) -> QString {
        QString::from(self.rust().rules.borrow().current_room())
    }

    fn set_current_device(mut self: Pin<&mut Self>, device_name: &QString) {
        self.as_mut()
            .rust()
            .rules
            .borrow_mut()
            .set_current_device(&device_name.to_string());
        self.flush();
    }

    fn set_current_input(mut self: Pin<&mut Self>, input: &QVariant, index: i32) {
        let address = qobject::ui_variant_object(input);
        let given = if address == 0 {
            None
        } else {
            let fields: Vec<String> = qobject::ui_object_fields(address)
                .iter()
                .map(|s| s.to_string())
                .collect();
            decode_fields(&fields).map(|rules| (qobject::ui_keep_object(address), rules))
        };
        self.as_mut()
            .rust()
            .rules
            .borrow_mut()
            .set_current_input(given, i64::from(index));
        self.flush();
    }

    fn clear_keyboard_input(mut self: Pin<&mut Self>) {
        self.as_mut()
            .rust()
            .rules
            .borrow_mut()
            .clear_keyboard_input();
        self.flush();
    }

    fn set_current_mode(mut self: Pin<&mut Self>, mode_name: &QString) {
        self.as_mut()
            .rust()
            .rules
            .borrow_mut()
            .set_current_mode(&mode_name.to_string());
        self.flush();
    }

    // A page switch (Response Times): the signals `flush` sends make the page Loaders load
    // their pages in this call, so the call is the time from the command to the new page.
    fn set_current_tab(mut self: Pin<&mut Self>, tab: &QString) {
        let tab = tab.to_string();
        gremlin_core::trace_response::timed_detail("page.switch", page_name(&tab), || {
            self.as_mut()
                .rust()
                .rules
                .borrow_mut()
                .set_current_tab(&tab);
            self.flush();
        });
    }

    fn set_current_room(mut self: Pin<&mut Self>, room: &QString) {
        let room = room.to_string();
        gremlin_core::trace_response::timed_detail("page.switch", page_name(&room), || {
            self.as_mut()
                .rust()
                .rules
                .borrow_mut()
                .set_current_room(&room);
            self.flush();
        });
    }

    fn device_change(mut self: Pin<&mut Self>) {
        let result = self
            .as_mut()
            .rust()
            .rules
            .borrow_mut()
            .device_change(&Facts);
        if let Err(e) = result {
            facts().report(&e);
        }
        self.flush();
    }

    fn profile_changed(mut self: Pin<&mut Self>) {
        // Two slots in the order they were connected: `_device_change`, then
        // `clearKeyboardInput`; the first raising does not stop the second.
        let result = self
            .as_mut()
            .rust()
            .rules
            .borrow_mut()
            .device_change(&Facts);
        if let Err(e) = result {
            facts().report(&e);
        }
        self.as_mut()
            .rust()
            .rules
            .borrow_mut()
            .clear_keyboard_input();
        self.flush();
    }

    /// `str(state)`.
    fn get_state_text(&self) -> QString {
        QString::from(self.rust().rules.borrow().to_text().as_str())
    }
}

/// A new `UIState` as a `QObject*` address, owned by the QObject at `parent` (0: none).
pub fn new_address(parent: usize) -> usize {
    qobject::new_ui_state(parent) as usize
}

/// Python's signal `kind` (0 device change event, 1 profile changed).
pub fn deliver(kind: i32) {
    qobject::ui_state_deliver(kind);
}

/// The page a room or tab id opens, as the glossary names it (an id it does not know is shown
/// as it is).
fn page_name(id: &str) -> &str {
    match id {
        "" | "status" => "Home",
        "physical" => "Device Bindings",
        "logical" => "Logical Device",
        "osc" => "OSC",
        "keyboard" => "Keyboard",
        "configuration" => "Configuration",
        other => other,
    }
}
