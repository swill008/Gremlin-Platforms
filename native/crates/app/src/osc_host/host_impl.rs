// SPDX-License-Identifier: GPL-3.0-only

//! `AppOscHost` as the OSC manager's host (`OscHost`): what the manager asks on each message.

use super::rows::Row;
use super::{AppOscHost, Incoming, Out, Recorded};
use gremlin_core::input_thread::InputThread;
use gremlin_core::notices::{Notice, Origin};
use gremlin_core::osc::Value;
use gremlin_core::sync::lock;
use gremlin_os_win::osc_manager::{OscHost, OscRow};
use gremlin_os_win::osc_net::OscServerSettings;
use std::collections::BTreeSet;
use std::net::SocketAddr;

impl OscHost for AppOscHost {
    /// `showError`: "The program couldn't start the OSC listener." and a bind failure reach the window.
    fn show_error(&self, title: &str, detail: &str) {
        let hub = lock(&self.notices).clone();
        if let Some(hub) = hub {
            hub.send(
                Notice::ShowError {
                    message: title.to_owned(),
                    details: detail.to_owned(),
                },
                Origin::Rust,
            );
        }
    }

    fn incoming(&self, address: &str, args: &[Value], peer: SocketAddr) {
        let hearers: Vec<Incoming> = lock(&self.incoming)
            .iter()
            .map(|(_, h)| h.clone())
            .collect();
        for hear in hearers {
            hear(address, args, peer);
        }
    }

    fn settings(&self) -> OscServerSettings {
        lock(&self.inner).settings.clone()
    }

    fn profile_uses_osc(&self) -> bool {
        lock(&self.inner).uses_osc
    }

    fn matches(&self, address: &str, args: &[Value]) -> Vec<OscRow> {
        let inner = lock(&self.inner);
        inner
            .rows
            .matches(address, args)
            .into_iter()
            .map(Row::for_manager)
            .collect()
    }

    fn answered_by(&self, address: &str) -> Vec<OscRow> {
        let inner = lock(&self.inner);
        inner
            .rows
            .answered_by(address)
            .into_iter()
            .map(Row::for_manager)
            .collect()
    }

    fn current_mode(&self) -> String {
        (self.mode)()
    }

    fn apply(&self, row: &OscRow, args: &[Value], mode: &str, address: &str) {
        let mut out = Out {
            now: true,
            ..Out::default()
        };
        {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            let Some(row) = inner.rows.by_uid(&row.uid).cloned() else {
                return;
            };
            self.apply_row(inner, &mut out, &row, args, mode, address);
        }
        self.flush(out);
    }

    /// `osc_feedback.handle_incoming`: the sync address is Feedback's.
    fn handle_sync(&self, address: &str, _args: &[Value], peer: std::net::SocketAddr) -> bool {
        // Taken out first: Feedback is never called with the host's locks held.
        let feedback = lock(&self.feedback).upgrade();
        feedback.is_some_and(|f| f.handle_incoming(address, Some(peer)))
    }

    fn on_input_thread(&self) -> bool {
        lock(&self.input)
            .as_ref()
            .is_some_and(InputThread::is_input_thread)
    }

    fn post_inputs(&self, job: Box<dyn FnOnce() + Send>) {
        let input = lock(&self.input).clone();
        match input {
            // Dropped when the input thread has ended (quit), as Python's RuntimeError.
            Some(input) => {
                let _ = input.call(job);
            }
            None => job(),
        }
    }

    fn is_sync_address(&self, address: &str) -> bool {
        let feedback = lock(&self.feedback).upgrade();
        feedback.is_some_and(|f| f.is_sync_address(address))
    }

    fn note_matched(&self, row: &OscRow, args: &[Value], address: &str) {
        let mut guard = lock(&self.inner);
        let inner = &mut *guard;
        let Some(row) = inner.rows.by_uid(&row.uid).cloned() else {
            return;
        };
        inner
            .state
            .last_address
            .insert(row.uid.clone(), address.to_owned());
        self.note_live_in(inner, &row, args, false);
    }

    fn recording(&self) -> bool {
        !lock(&self.inner).state.recorders.is_empty()
    }

    fn held_count(&self) -> usize {
        let inner = lock(&self.inner);
        inner
            .state
            .held
            .keys()
            .map(|k| k.0.as_str())
            .collect::<BTreeSet<_>>()
            .len()
    }

    /// `release_held` / `_take_held`: auto-releases cancelled, held buttons dropped, one
    /// release per input however many addresses.
    fn release_held(&self) {
        let mut out = Out::default();
        {
            let mut guard = lock(&self.inner);
            let inner = &mut *guard;
            inner.state.enc_pending.clear();
            for (_, timer) in std::mem::take(&mut inner.state.timers) {
                timer.handle.cancel();
            }
            let held = std::mem::take(&mut inner.state.held);
            let mut released = BTreeSet::new();
            for ((uid, _), mode) in held {
                if !released.insert(uid.clone()) {
                    continue;
                }
                Self::note_button(inner, &uid, false);
                let Some(row) = inner.rows.by_uid(&uid).cloned() else {
                    continue;
                };
                Self::record(inner, &mut out, &row, Recorded::Button(false));
                if !inner.state.running {
                    self.not_running(&row);
                    continue;
                }
                self.send_button(inner, &mut out, &row, false, &mode, false);
            }
        }
        self.flush(out);
    }

    /// Stop: running ends, the Run's last values are dropped (`_osc_state("clear")`).
    fn run_stopped(&self) {
        let mut inner = lock(&self.inner);
        inner.state.running = false;
        inner.state.last.clear();
        inner.state.enc_format.clear();
        inner.state.enc_value.clear();
        inner.state.enc_ticks.clear();
        inner.state.axes.clear();
        inner.state.buttons.clear();
    }
}
