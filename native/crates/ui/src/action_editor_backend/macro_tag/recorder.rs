// SPDX-License-Identifier: GPL-3.0-only

//! Macro: the recorder's side (events queued by the input listeners and handed to the
//! editor on the Qt thread).

use super::*;

impl MacroTag {
    /// What an input listener calls for an event (any thread): an event the program made
    /// itself (`synthetic`) is not recorded; the rest reaches the editor on the Qt thread
    /// (Python `_queue_event_recording`). `event` is the event as `recordEvent` takes it.
    pub fn queue_event(self: &Arc<Self>, handle: Handle, event: Value) {
        if event
            .get("synthetic")
            .and_then(Value::as_bool)
            .unwrap_or(false)
        {
            return;
        }
        let me = Arc::clone(self);
        self.world
            .post(Box::new(move || me.record_event(handle, event)));
    }

    /// What the OSC runtime calls for a message (any thread; Python
    /// `_queue_osc_recording`).
    pub fn queue_osc(self: &Arc<Self>, handle: Handle, uid: &str, kind: &str, value: Value) {
        let me = Arc::clone(self);
        let (uid, kind) = (uid.to_owned(), kind.to_owned());
        self.world
            .post(Box::new(move || me.record_osc(handle, uid, kind, value)));
    }

    pub(super) fn record_event(&self, handle: Handle, event: Value) {
        self.deliver(
            handle,
            Entry::Event(event.clone()),
            "recordEvent",
            vec![event],
        );
    }

    pub(super) fn record_osc(&self, handle: Handle, uid: String, kind: String, value: Value) {
        let number = if kind == "axis" {
            value.as_f64().unwrap_or(0.0)
        } else {
            f64::from(u8::from(truthy(&value)))
        };
        let args = vec![json!(uid), json!(kind), num(number)];
        self.deliver(handle, Entry::Osc(uid, kind, value), "recordOsc", args);
    }

    /// A queued event to the editor (Python `_deliver`). An editor deleted while recording
    /// still has its listeners: its rules decide.
    pub(super) fn deliver(&self, handle: Handle, entry: Entry, slot: &str, args: Vec<Value>) {
        let orphan = {
            let states = lock(&self.states);
            match states.get(&handle) {
                None => return,
                Some(s) => s.orphan,
            }
        };
        let token = self.tokens.fetch_add(1, Ordering::Relaxed);
        lock(&self.states)
            .entry(handle)
            .or_default()
            .events
            .insert(token, entry);
        let mut all = vec![json!(token)];
        all.extend(args.iter().cloned());
        let alive = self.world.invoke_editor(handle, slot, all);
        if let Some(s) = lock(&self.states).get_mut(&handle) {
            s.events.remove(&token);
        }
        if !alive && orphan {
            let (kind, payload) = if slot == "recordEvent" {
                ("event", args.first().cloned().unwrap_or(Value::Null))
            } else {
                ("osc", Value::Array(args))
            };
            self.world.orphan_record(handle, kind, payload);
        }
    }

    /// A queued event for the editor, as a test (or a listener that has the token) seeds
    /// it.
    #[cfg(test)]
    pub(super) fn seed_event(&self, handle: Handle, token: u64, entry: Entry) {
        self.with_state(handle, |s| {
            s.events.insert(token, entry);
        });
    }
}
