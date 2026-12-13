// SPDX-License-Identifier: GPL-3.0-only

//! The Home OSC card's line, Rust backend (J2-W2A; 09 D-09-OSC-CARD-LINE): [`CardBackend`]
//! over the OSC manager (`gremlin_os_win::osc_manager`). Python: `rust_install._OscCardBackend`
//! read `OscRuntime().listenInfo()` and a relay forwarded the runtime's `listenChanged` and
//! `incoming` signals to the Rust card model.
//!
//! As the Python backend connected "at the first read" (the old model's constructor did),
//! the signals are followed from the first `listen_info` call. Both signals arrive on the
//! thread that raised them (the listener's, the port changer's); the card model takes them
//! on its own thread (`osc_card_model::listen_changed` / `message` queue when not on the
//! Qt thread), so the sink here is only a call.

use std::sync::{Arc, Mutex};

use gremlin_core::sync::lock;
use gremlin_os_win::osc_manager::{ListenInfo as ManagerInfo, ListenState, OscManager};

use super::osc_py::first_json;
use crate::osc_monitor_window::{CardBackend, ListenInfo};

/// A message for the card: the address, the first value tagged and the sender's host.
pub type MessageSink = Arc<dyn Fn(&str, &str, Option<&str>) + Send + Sync>;

/// Where the runtime's signals go: the card model's entry points.
#[derive(Clone)]
pub struct CardSink {
    /// `listenChanged`.
    pub listen_changed: Arc<dyn Fn() + Send + Sync>,
    /// `incoming`: the address, the first value tagged (`osc_first_value_json`) and the
    /// sender's host.
    pub message: MessageSink,
}

/// The card's owner side: the OSC manager.
pub struct RustOscCardBackend {
    manager: OscManager,
    sink: CardSink,
    /// The two signal subscriptions, made at the first read.
    followed: Mutex<Option<(u64, u64)>>,
}

impl RustOscCardBackend {
    pub fn new(manager: OscManager, sink: CardSink) -> Self {
        Self {
            manager,
            sink,
            followed: Mutex::new(None),
        }
    }

    fn follow(&self) {
        let mut followed = lock(&self.followed);
        if followed.is_some() {
            return;
        }
        let signals = self.manager.shared().signals();
        let changed = Arc::clone(&self.sink.listen_changed);
        let listen = signals.on_listen_changed(Arc::new(move || changed()));
        let message = Arc::clone(&self.sink.message);
        let incoming = signals.on_incoming(Arc::new(move |address, args, peer| {
            message(address, &first_json(args), Some(&peer.ip().to_string()));
        }));
        *followed = Some((listen, incoming));
    }
}

impl Drop for RustOscCardBackend {
    fn drop(&mut self) {
        let followed = lock(&self.followed).take();
        if let Some((listen, incoming)) = followed {
            let signals = self.manager.shared().signals();
            signals.remove(listen);
            signals.remove(incoming);
        }
    }
}

/// `osc_listen_json`: the manager's `listenInfo()` as the card reads it (texts).
fn info_of(info: &ManagerInfo) -> ListenInfo {
    ListenInfo {
        state: Some(
            match info.state {
                ListenState::Listening => "listening",
                ListenState::Failed => "failed",
                ListenState::Closed => "closed",
            }
            .to_owned(),
        ),
        host: info.host.clone(),
        port: info.port.to_string(),
        reason: (!info.reason.is_empty()).then(|| info.reason.clone()),
    }
}

impl CardBackend for RustOscCardBackend {
    fn listen_info(&self) -> ListenInfo {
        self.follow();
        info_of(&self.manager.listen_info())
    }
}

/// Installs the backend over `manager`; the signals go to the card models.
#[cfg(feature = "qt_base")]
pub fn install(manager: OscManager) {
    let sink = CardSink {
        listen_changed: Arc::new(crate::osc_card_model::listen_changed),
        message: Arc::new(crate::osc_card_model::message),
    };
    crate::osc_monitor_window::set_card_backend(Arc::new(RustOscCardBackend::new(manager, sink)));
}

#[cfg(test)]
mod tests;
