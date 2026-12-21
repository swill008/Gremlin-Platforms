// SPDX-License-Identifier: GPL-3.0-only

//! What a call made, sent after its lock: the events, the recorders and the trace lines.

use super::rows::Row;
use super::{g, AppOscHost, Inner, Out, Recorded, Recorder, Sink};
use gremlin_core::event::{Event, InputId, InputValue};
use gremlin_core::modules::UUID_OSC;
use gremlin_core::sync::lock;
use gremlin_core::trace::{OscArea, OscOpts};
use std::sync::Arc;

impl AppOscHost {
    // ---- Sending what a call made, after its lock ----

    pub(super) fn flush(&self, out: Out) {
        if !out.records.is_empty() {
            let recorders: Vec<Recorder> = lock(&self.inner)
                .state
                .recorders
                .iter()
                .map(|(_, r)| Arc::clone(r))
                .collect();
            for (uid, what) in &out.records {
                for recorder in &recorders {
                    recorder(uid, *what);
                }
            }
        }
        let now = if out.now {
            lock(&self.sink_now).clone()
        } else {
            None
        };
        for event in out.events {
            let deliver = {
                let mut sink = lock(&self.sink);
                match &mut *sink {
                    Sink::Collect(events) => {
                        events.push(event);
                        continue;
                    }
                    Sink::Deliver(deliver) => now.clone().unwrap_or_else(|| Arc::clone(deliver)),
                    Sink::None => continue,
                }
            };
            deliver(event);
        }
    }

    // ---- Trace ----

    pub(super) fn trace(
        &self,
        text: impl FnOnce() -> String,
        rate: bool,
        blocked: bool,
        key: &str,
    ) {
        if self.tracer.osc_on(OscArea::Inputs) {
            self.tracer.osc(
                OscArea::Inputs,
                &text(),
                OscOpts {
                    blocked,
                    rate,
                    key: Some(key),
                    ..OscOpts::default()
                },
            );
        }
    }

    pub(super) fn not_running(&self, row: &Row) {
        self.trace(
            || format!("{}: not running (no event)", row.name()),
            false,
            true,
            &row.uid,
        );
    }

    // ---- The Run's input state (D-09-OSC-INPUT) ----

    pub(super) fn event(&self, row: &Row, value: InputValue, mode: &str, synthetic: bool) -> Event {
        let (event_type, identifier) = (row.input_type, InputId::Index(row.id));
        let mut event = Event::new(event_type, identifier, UUID_OSC, value);
        event.mode = mode.to_owned();
        event.synthetic = synthetic;
        event
    }

    pub(super) fn record(inner: &mut Inner, out: &mut Out, row: &Row, what: Recorded) {
        if !inner.state.recorders.is_empty() {
            out.records.push((row.uid.clone(), what));
        }
    }

    pub(super) fn send_button(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        pressed: bool,
        mode: &str,
        synthetic: bool,
    ) {
        inner.state.buttons.insert(row.uid.clone(), pressed);
        self.trace(
            || {
                format!(
                    "event {} {}{}",
                    row.name(),
                    if pressed { "pressed" } else { "released" },
                    if synthetic { " (played)" } else { "" }
                )
            },
            true,
            false,
            &format!("{} event", row.uid),
        );
        out.events
            .push(self.event(row, InputValue::Button(pressed), mode, synthetic));
    }

    pub(super) fn send_axis(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        value: f64,
        mode: &str,
        synthetic: bool,
    ) {
        inner.state.axes.insert(row.uid.clone(), value);
        self.trace(
            || {
                format!(
                    "event {} value {}{}",
                    row.name(),
                    g(value),
                    if synthetic { " (played)" } else { "" }
                )
            },
            true,
            false,
            &format!("{} event", row.uid),
        );
        out.events
            .push(self.event(row, InputValue::Axis(value), mode, synthetic));
    }

    pub(super) fn emit_button(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        pressed: bool,
        mode: &str,
    ) {
        Self::record(inner, out, row, Recorded::Button(pressed));
        if !inner.state.running {
            self.not_running(row);
            return;
        }
        self.send_button(inner, out, row, pressed, mode, false);
    }

    pub(super) fn emit_axis(
        &self,
        inner: &mut Inner,
        out: &mut Out,
        row: &Row,
        value: f64,
        mode: &str,
    ) {
        Self::record(inner, out, row, Recorded::Axis(value));
        if !inner.state.running {
            self.not_running(row);
            return;
        }
        self.send_axis(inner, out, row, value, mode, false);
    }
}
