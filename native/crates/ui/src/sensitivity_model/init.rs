// SPDX-License-Identifier: GPL-3.0-only

//! `SensitivityWindowModel`: the model's start (`__init__`).

use super::*;

impl cxx_qt::Initialize for qobject::SensitivityWindowModel {
    fn initialize(mut self: Pin<&mut Self>) {
        let handle = NEXT.fetch_add(1, Ordering::Relaxed);
        let address = &*self as *const qobject::SensitivityWindowModel as usize;
        self.as_mut().rust_mut().handle = handle;
        // `__init__`: Run state, the feed relays.
        let Some(made) = be(
            handle,
            "SensitivityWindowModel",
            "created",
            vec![json!(address)],
        ) else {
            return;
        };
        let running = made
            .get("running")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let mut state = self.as_mut().rust_mut();
        state.rules.set_running(running);
        let kept = Rc::clone(&state.kept_handles);
        state.rules.set_kept_source(Box::new(move |slot| {
            let wanted = kept.get()[index(slot)];
            if wanted == 0 {
                return None;
            }
            editors_rs::rc_kept_curves(wanted)
                .map(|items| Value::Array(items.into_iter().map(|(n, c)| json!([n, c])).collect()))
        }));
        // The rules call this while the state is borrowed. That is accepted: the backend call
        // only reads the input state (`inputs.button_pressed` and the like) and cannot reach
        // this model, so nothing can re-enter it while the borrow is held.
        state.rules.set_button_test(Box::new(move |ident, works| {
            be_bool(
                handle,
                "_poll_precision",
                "button_test",
                vec![json!(ident), json!(works.name())],
            )
        }));
        // The base snapshot `__init__` takes (kept curves read where the editors are).
        state.rules.clear_history();
        state.rules.events.clear();
    }
}
