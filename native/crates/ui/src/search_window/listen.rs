// SPDX-License-Identifier: GPL-3.0-only

//! The Search window's Listen: wait for a stick control, a key or an OSC message and search for it.

use super::{quoted, Changes, SearchBackend, SearchWindow};

/// A heard Listen event, as the backend resolved it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Heard {
    pub is_key: bool,
    /// `common.input_to_ui_string(kind, identifier)`.
    pub label: String,
    /// `pairing.device_label(guid)`.
    pub device: String,
}

/// How a Listen start went: the backend then hooks its listeners.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ListenStart {
    /// False when it was already listening (nothing to do).
    pub started: bool,
    /// Hook the OSC runtime's `incoming` (it is listening).
    pub hook_osc: bool,
}

/// `heard_text`: a Listen event as (what was heard, search text). `label` is the input's
/// shown text (`common.input_to_ui_string`), `device` the device's label
/// (`pairing.device_label`, unused for a key).
pub fn heard_text(is_key: bool, label: &str, device: &str) -> (String, String) {
    if is_key {
        return (label.to_owned(), format!("key:{}", quoted(label)));
    }
    (
        format!("{device} {label}"),
        format!("device:{} {}", quoted(device), quoted(label)),
    )
}

impl SearchWindow {
    /// `listen`: wait for a stick control, a key or an OSC message; the first one fills the
    /// box. `osc_listening` is whether the OSC runtime says it is listening.
    pub fn listen(&mut self, osc_listening: bool) -> (ListenStart, Changes) {
        if self.listening {
            return (
                ListenStart {
                    started: false,
                    hook_osc: false,
                },
                Changes::default(),
            );
        }
        self.listening = true;
        self.heard = String::new();
        self.listen_error = String::new();
        if osc_listening {
            self.osc_hooked = true;
        } else {
            self.listen_error =
                "OSC isn't listening, because Listen for OSC messages is off".into();
        }
        (
            ListenStart {
                started: true,
                hook_osc: osc_listening,
            },
            Changes {
                listen: true,
                ..Changes::default()
            },
        )
    }

    /// `stopListen`: (whether the OSC hook is to be unhooked, signals).
    pub fn stop_listen(&mut self) -> (bool, Changes) {
        if !self.listening {
            return (false, Changes::default());
        }
        self.listening = false;
        let unhook = std::mem::replace(&mut self.osc_hooked, false);
        (
            unhook,
            Changes {
                listen: true,
                ..Changes::default()
            },
        )
    }

    /// Stops listening, says what was heard and searches for it. The first
    /// value is whether to unhook OSC.
    fn heard_it(&mut self, be: &dyn SearchBackend, heard: &str, text: &str) -> (bool, Changes) {
        let (unhook, mut changes) = self.stop_listen();
        self.heard = format!("Heard: {heard}");
        changes.listen = true;
        changes.merge(self.search_for(be, text));
        (unhook, changes)
    }

    /// The listener ended with `inputs` (empty: Esc held, cancelled).
    pub fn on_listened(&mut self, be: &dyn SearchBackend, inputs: &[Heard]) -> (bool, Changes) {
        if !self.listening {
            return (false, Changes::default());
        }
        let Some(first) = inputs.first() else {
            return self.stop_listen();
        };
        let (heard, text) = heard_text(first.is_key, &first.label, &first.device);
        self.heard_it(be, &heard, &text)
    }

    /// An OSC address was heard: while listening, searches for it.
    pub fn on_osc(&mut self, be: &dyn SearchBackend, address: &str) -> (bool, Changes) {
        if self.listening && !address.is_empty() {
            return self.heard_it(
                be,
                &format!("OSC {address}"),
                &format!("osc:{}", quoted(address)),
            );
        }
        (false, Changes::default())
    }
}
