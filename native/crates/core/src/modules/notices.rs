// SPDX-License-Identifier: GPL-3.0-only

//! Notices and the trace tap.

use std::sync::{Arc, Mutex};

use super::claims::Kind;
use crate::sync::lock;
use crate::trace::{self, Tracer};

// ---- Notices and trace taps ----------------------------------------------------------------

/// Something the module layer tells the program to show (the app shows it; no UI here).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Notice {
    /// `signal.display_error(title, detail)`: a vJoy another program holds
    /// (`output._open_vjoy`), told once per Run per device.
    Error { title: String, detail: String },
    /// `signal.cantSendChanged` (`output.notify_cant_send`): what can't be sent may have
    /// changed (claims saved, a vJoy turned off or back on, Run started or stopped). It
    /// may come many times in a burst; the claim cache is already dropped. The app sends
    /// it on once per burst on its main thread, as Python's notice does, and also calls
    /// [`OutputModule::notify_cant_send`] for the program's own signals: configChanged,
    /// profileChanged, oscServerSettingsChanged, oscDeviceReloaded, logicalDeviceModified,
    /// logicalDeviceReloaded, a device change.
    CantSendChanged,
}

/// Where the program wants [`Notice`]s sent. Called outside every lock of the module layer.
pub type NoticeSink = Arc<dyn Fn(&Notice) + Send + Sync>;

/// A ticked input's name for the trace's control column (Python `trace.control_label`:
/// the short device name plus "X Axis" / "Button n" / "Hat n"); the app knows the names.
pub type ControlLabeler = Arc<dyn Fn(trace::DeviceKey, trace::Kind, u32) -> String + Send + Sync>;

/// `trace.control_label` with no labeler set: the device by the one rule's own steps that
/// need no live state (a built-in's name, else its id), then the control ("<id> Z Axis").
pub fn default_control_label(device: trace::DeviceKey, kind: trace::Kind, index: u32) -> String {
    let id = trace::uuid_text(device);
    let control = crate::references::control_word(&id, kind.text(), &index.to_string());
    let name = crate::references::builtin_name(&id).map_or(id, str::to_owned);
    format!("{name} {control}")
}

/// The program's control names, for output that has no module of its own to ask (the mouse):
/// the latest [`TraceTap::set_labeler`].
pub(super) static GLOBAL_LABELER: Mutex<Option<ControlLabeler>> = Mutex::new(None);

/// The control column for the current input when the caller has no tap: the program's names,
/// else [`default_control_label`].
pub fn global_control_label(device: trace::DeviceKey, kind: trace::Kind, index: u32) -> String {
    let labeler = lock(&GLOBAL_LABELER).clone();
    labeler.map_or_else(
        || default_control_label(device, kind, index),
        |l| l(device, kind, index),
    )
}

/// The tracer and control names the module layer's trace lines use; clones share it.
/// Without [`TraceTap::set_tracer`] the program's own tracer ([`trace::global`]).
#[derive(Clone, Default)]
pub struct TraceTap {
    inner: Arc<Mutex<TapState>>,
}

#[derive(Default)]
pub(super) struct TapState {
    pub(super) tracer: Option<Tracer>,
    pub(super) labeler: Option<ControlLabeler>,
}

impl TraceTap {
    pub fn set_tracer(&self, tracer: Tracer) {
        lock(&self.inner).tracer = Some(tracer);
    }

    pub fn set_labeler(&self, labeler: ControlLabeler) {
        *lock(&GLOBAL_LABELER) = Some(Arc::clone(&labeler));
        lock(&self.inner).labeler = Some(labeler);
    }

    /// The tracer: the one set, else the program's own.
    pub(crate) fn tracer(&self) -> Tracer {
        lock(&self.inner)
            .tracer
            .clone()
            .unwrap_or_else(|| trace::global().clone())
    }

    /// The control column for a stick input (the one set, else [`default_control_label`]).
    pub(crate) fn label(&self, device: trace::DeviceKey, kind: trace::Kind, index: u32) -> String {
        let labeler = lock(&self.inner).labeler.clone();
        labeler.map_or_else(
            || default_control_label(device, kind, index),
            |l| l(device, kind, index),
        )
    }

    /// Runs `f` with the tracer (never while a lock is held).
    pub(super) fn with<R>(&self, f: impl FnOnce(&Tracer, &ControlLabeler) -> R) -> R {
        let (tracer, labeler) = {
            let state = lock(&self.inner);
            (state.tracer.clone(), state.labeler.clone())
        };
        let labeler = labeler.unwrap_or_else(|| Arc::new(default_control_label));
        match &tracer {
            Some(t) => f(t, &labeler),
            None => f(trace::global(), &labeler),
        }
    }
}
