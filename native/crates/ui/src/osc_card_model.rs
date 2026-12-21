// SPDX-License-Identifier: GPL-3.0-only

//! `OscCardStatus`: the Home OSC card's second line (09 D-09-OSC-CARD-LINE) and
//! `OscSettingsInfo`: the Add window's Listening text. Moved from
//! `gremlin/ui/osc_card_status.py` and `osc_settings_info.py`; the rules are in
//! [`crate::osc_monitor_window`]. Python's runtime signals reach the card through
//! `gremlin_ui.osc_card_listen_changed` and `osc_card_message` (main thread); the two timers
//! (back to "Listening on ..." after 3 s, the 250 ms throttle) run on `gremlin_core::clock`
//! and come back to the model's thread.

// cxx-qt's generated bridge code holds `unsafe` blocks, `extern` blocks and `export_name`;
// this file has no hand-written unsafe.
#![allow(unsafe_code)]

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;
        include!("gremlin_ui_osc_monitor.h");

        /// Lists a card for direct delivery (`osc_live.cpp`).
        #[cxx_name = "gremlin_ui_osc_card_register"]
        fn osc_card_register(model: &OscCardStatus);
        /// Calls every listed card's `_onListen` (kind 0) or `_onMessage` (kind 1) now;
        /// false when this is not their thread.
        #[cxx_name = "gremlin_ui_osc_card_deliver"]
        fn osc_card_deliver(kind: i32, text: &QString) -> bool;
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, text, READ, NOTIFY = changed)]
        #[qproperty(bool, warn, READ, NOTIFY = changed)]
        type OscCardStatus = super::OscCardStatusRust;

        #[qsignal]
        fn changed(self: Pin<&mut OscCardStatus>);

        /// `_on_listen`: the runtime's listen state changed.
        #[qinvokable]
        #[cxx_name = "_onListen"]
        fn on_listen(self: Pin<&mut OscCardStatus>);

        /// `_on_message`: a message arrived (the line it shows).
        #[qinvokable]
        #[cxx_name = "_onMessage"]
        fn on_message(self: Pin<&mut OscCardStatus>, text: &QString);
    }

    #[auto_cxx_name]
    extern "RustQt" {
        #[qobject]
        #[qml_element]
        type OscSettingsInfo = super::OscSettingsInfoRust;

        /// The Listening box's text: the server settings and Targets list in OSC's file.
        #[qinvokable]
        fn summary(self: &OscSettingsInfo) -> QString;
    }

    impl cxx_qt::Threading for OscCardStatus {}
    impl cxx_qt::Initialize for OscCardStatus {}
}

use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;

use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::QString;
use gremlin_core::clock;

use crate::osc_monitor_window::{self as win, CardStatus, Effect};

/// Rust state behind `OscCardStatus`.
#[derive(Default)]
pub struct OscCardStatusRust {
    st: CardStatus,
    text: QString,
    warn: bool,
    /// Counts the back timer's starts and stops: a timer acts only for the latest.
    back: u64,
    throttle: u64,
}

/// Rust state behind `OscSettingsInfo`.
#[derive(Default)]
pub struct OscSettingsInfoRust;

/// Handles to the cards that exist (a handle fails once its model is deleted).
static LIVE: Mutex<Vec<cxx_qt::CxxQtThread<qobject::OscCardStatus>>> = Mutex::new(Vec::new());

thread_local! {
    /// Cards in the middle of reading the card backend (they can't be entered again at once).
    static IN_BACKEND_CALL: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// Marks the current thread as inside a card's call to the card backend until dropped: an
/// event that arrives meanwhile is queued, not delivered into the busy card.
struct InBackendCall;

impl InBackendCall {
    fn enter() -> InBackendCall {
        IN_BACKEND_CALL.with(|n| n.set(n.get() + 1));
        InBackendCall
    }
}

impl Drop for InBackendCall {
    fn drop(&mut self) {
        IN_BACKEND_CALL.with(|n| n.set(n.get() - 1));
    }
}

/// True when a card can take an event in the call (the Qt thread, not inside a backend call).
fn direct(kind: i32, text: &str) -> bool {
    IN_BACKEND_CALL.with(std::cell::Cell::get) == 0
        && qobject::osc_card_deliver(kind, &QString::from(text))
}

/// The runtime's listen state changed (Python's signal handler): on the Qt thread every card
/// reads it in the call; otherwise (or inside a backend call) it is queued.
pub fn listen_changed() {
    if direct(0, "") {
        return;
    }
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| handle.queue(|model| model.on_listen()).is_ok());
}

/// A message arrived (main thread): `first` is its first value tagged (`""` for none).
pub fn message(address: &str, first: &str, sender: Option<&str>) {
    let text = win::message_text(address, win::parse_first(first).as_ref(), sender);
    if direct(1, &text) {
        return;
    }
    let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
    live.retain(|handle| {
        let text = text.clone();
        handle.queue(move |model| model.take_message(text)).is_ok()
    });
}

/// Monotonic seconds, from the program's clock.
fn now() -> f64 {
    clock::program().monotonic().as_secs_f64()
}

impl cxx_qt::Initialize for qobject::OscCardStatus {
    fn initialize(mut self: Pin<&mut Self>) {
        {
            let mut live = LIVE.lock().unwrap_or_else(|e| e.into_inner());
            live.push(self.qt_thread());
        }
        qobject::osc_card_register(&self);
        let _call = InBackendCall::enter();
        // `_on_listen()` at the end of the constructor: no signal yet, nobody listens.
        let info = win::card_backend()
            .map(|b| b.listen_info())
            .unwrap_or_default();
        let mut state = self.as_mut().rust_mut();
        let _ = state.st.on_listen(&info);
        let text = QString::from(state.st.text());
        let warn = state.st.warn();
        state.text = text;
        state.warn = warn;
    }
}

impl qobject::OscCardStatus {
    /// Copies the line to its properties and tells QML when it changed.
    fn shown(mut self: Pin<&mut Self>, changed: bool) {
        if !changed {
            return;
        }
        let (text, warn) = (QString::from(self.st.text()), self.st.warn());
        {
            let mut state = self.as_mut().rust_mut();
            state.text = text;
            state.warn = warn;
        }
        self.changed();
    }

    fn effects(mut self: Pin<&mut Self>, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::StopTimers => {
                    let mut state = self.as_mut().rust_mut();
                    state.back += 1;
                    state.throttle += 1;
                }
                Effect::StopThrottle => self.as_mut().rust_mut().throttle += 1,
                Effect::StartBack => {
                    let stamp = {
                        let mut state = self.as_mut().rust_mut();
                        state.back += 1;
                        state.back
                    };
                    self.as_mut()
                        .after("OSC card back", win::BACK_MS, move |model| {
                            if model.back == stamp {
                                model.back_to_listening();
                            }
                        });
                }
                Effect::StartThrottle(ms) => {
                    let stamp = {
                        let mut state = self.as_mut().rust_mut();
                        state.throttle += 1;
                        state.throttle
                    };
                    self.as_mut()
                        .after("OSC card throttle", ms, move |mut model| {
                            if model.throttle == stamp {
                                let changed = model.as_mut().rust_mut().st.throttle_done(now());
                                model.shown(changed);
                            }
                        });
                }
            }
        }
    }

    /// Runs `f` on this model's thread after `ms`.
    fn after(
        self: Pin<&mut Self>,
        name: &str,
        ms: u64,
        f: impl FnOnce(Pin<&mut qobject::OscCardStatus>) + Send + 'static,
    ) {
        let handle = self.qt_thread();
        clock::program().call_after(
            name,
            Duration::from_millis(ms),
            Box::new(move || {
                // The card may be gone: nothing then.
                let _ = handle.queue(f);
            }),
        );
    }

    fn on_listen(mut self: Pin<&mut Self>) {
        let _call = InBackendCall::enter();
        let info = win::card_backend()
            .map(|b| b.listen_info())
            .unwrap_or_default();
        let (changed, effects) = self.as_mut().rust_mut().st.on_listen(&info);
        self.as_mut().effects(effects);
        self.shown(changed);
    }

    fn on_message(self: Pin<&mut Self>, text: &QString) {
        self.take_message(text.to_string());
    }

    fn take_message(mut self: Pin<&mut Self>, text: String) {
        let (changed, effects) = self.as_mut().rust_mut().st.on_message(text, now());
        self.as_mut().effects(effects);
        self.shown(changed);
    }

    fn back_to_listening(mut self: Pin<&mut Self>) {
        let (changed, effects) = self.as_mut().rust_mut().st.back_to_listening();
        self.as_mut().effects(effects);
        self.shown(changed);
    }
}

impl qobject::OscSettingsInfo {
    fn summary(&self) -> QString {
        let text = win::info_backend().map(|b| win::summary(&b.settings()));
        QString::from(text.unwrap_or_default().as_str())
    }
}
