// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: playing what the rules recorded (signals, trace lines, editor
//! changes) with no borrow held.

use super::*;

impl qobject::SensitivityWindowModel {
    pub(super) fn handle(&self) -> u64 {
        self.rust().handle
    }

    // ---- replay ------------------------------------------------------------------------

    /// Plays what the rules recorded, in order, with no borrow of the state held.
    pub(super) fn drain(mut self: Pin<&mut Self>) {
        loop {
            let events = {
                let mut state = self.as_mut().rust_mut();
                state.rules.trace.clear();
                state.rules.editors.clear();
                state.rules.signals = win::Signals::default();
                std::mem::take(&mut state.rules.events)
            };
            if events.is_empty() {
                break;
            }
            let handle = self.handle();
            let mut lines: Vec<String> = Vec::new();
            for event in events {
                if let Ev::Trace(line) = event {
                    lines.push(line);
                    continue;
                }
                trace_lines(handle, std::mem::take(&mut lines));
                match event {
                    Ev::Trace(_) => {}
                    Ev::Changed => self.as_mut().emit_changed(),
                    Ev::Live => self.as_mut().emit_live(),
                    Ev::History => self.as_mut().history_changed(),
                    Ev::Running => self.as_mut().running_changed(),
                    Ev::Poll(on) => self.as_mut().poll_timer(on),
                    Ev::Editor(change) => self.as_mut().editor_change(change),
                }
            }
            trace_lines(handle, lines);
        }
    }

    /// `changed.emit()`: the editors' feed (connected first) and then the listeners.
    pub(super) fn emit_changed(mut self: Pin<&mut Self>) {
        self.as_mut().feed_editors();
        self.as_mut().changed();
    }

    /// `liveChanged.emit()`.
    pub(super) fn emit_live(mut self: Pin<&mut Self>) {
        self.as_mut().feed_live();
        self.as_mut().live_changed();
    }

    pub(super) fn emit_all(mut self: Pin<&mut Self>) {
        self.as_mut().emit_changed();
        self.as_mut().running_changed();
        self.as_mut().emit_live();
    }

    /// `_sync_poll`'s timer: started or stopped only when it is not already so.
    pub(super) fn poll_timer(self: Pin<&mut Self>, on: bool) {
        let handle = self.handle();
        let active = be_bool(
            handle,
            "_sync_poll",
            "timer",
            vec![json!("poll"), json!("active")],
        );
        if on && !active {
            be(
                handle,
                "_sync_poll",
                "timer",
                vec![json!("poll"), json!("start")],
            );
        } else if !on && active {
            be(
                handle,
                "_sync_poll",
                "timer",
                vec![json!("poll"), json!("stop")],
            );
        }
    }

    /// `_feed_editors`: each Advanced editor shows the other curve faint when Precision mode is
    /// on, then the live dot.
    pub(super) fn feed_editors(mut self: Pin<&mut Self>) {
        for slot in Slot::ALL {
            let Some(editor) = self.rust().editors[index(slot)] else {
                continue;
            };
            let extra = match self.rust().rules.extra_curve(slot) {
                Ok(extra) => extra,
                Err(e) => {
                    // The connected slot stops here; the emitter goes on.
                    log_raise("_feed_editors", e);
                    return;
                }
            };
            let mut list = QList::<QVariant>::default();
            if let Some((points, color)) = extra {
                let rows: Vec<Value> = points.iter().map(|(x, y)| json!([x, y])).collect();
                list.append(variant_of(&json!({"points": rows, "color": color})));
            }
            invoke_editor(
                editor.address,
                "setExtraCurves",
                vec![QVariant::from(&list)],
            );
        }
        self.as_mut().feed_live();
    }

    /// `_feed_live`: the filled dot on the curve in use, hollow on the other.
    pub(super) fn feed_live(self: Pin<&mut Self>) {
        let in_use = self.rust().rules.in_use();
        let live = self.rust().rules.live_value();
        for slot in Slot::ALL {
            let Some(editor) = self.rust().editors[index(slot)] else {
                continue;
            };
            invoke_editor(
                editor.address,
                "setLiveInUse",
                vec![QVariant::from(&(slot == in_use))],
            );
            invoke_editor(editor.address, "setLive", vec![QVariant::from(&live)]);
        }
    }

    pub(super) fn editor_change(mut self: Pin<&mut Self>, change: EditorEvent) {
        let handle = self.handle();
        match change {
            EditorEvent::New(slot) => {
                let Some(adv) = self.rust().rules.advanced(slot).cloned() else {
                    return;
                };
                let Some(made) = be(
                    handle,
                    "_set_advanced",
                    "editor_new",
                    vec![json!(slot.name()), adv_json(&adv)],
                ) else {
                    return;
                };
                let editor = EditorRef {
                    address: int_of(&made, "address") as usize,
                    handle: int_of(&made, "handle") as u64,
                };
                let mut state = self.as_mut().rust_mut();
                state.editors[index(slot)] = Some(editor);
                let mut handles = state.kept_handles.get();
                handles[index(slot)] = editor.handle;
                state.kept_handles.set(handles);
            }
            EditorEvent::Drop(slot) => {
                let mut state = self.as_mut().rust_mut();
                state.editors[index(slot)] = None;
                let mut handles = state.kept_handles.get();
                handles[index(slot)] = 0;
                state.kept_handles.set(handles);
                be(
                    handle,
                    "_drop_editor",
                    "editor_drop",
                    vec![json!(slot.name())],
                );
            }
            EditorEvent::RestoreKept(slot, kept) => {
                let Some(editor) = self.rust().editors[index(slot)] else {
                    return;
                };
                let Some(Value::Array(items)) = kept else {
                    return;
                };
                let items: Vec<(String, Value)> = items
                    .into_iter()
                    .filter_map(|pair| {
                        Some((pair.get(0)?.as_str()?.to_owned(), pair.get(1)?.clone()))
                    })
                    .collect();
                if let Err(e) = editors_rs::rc_restore_kept(editor.handle, items) {
                    log::error!("restoreKept raised: {}", e.text);
                }
            }
        }
    }
}
