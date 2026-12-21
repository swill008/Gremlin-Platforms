// SPDX-License-Identifier: GPL-3.0-only

//! Response Curve's world: the live dot's input feed (`rc_connect_feed`,
//! `action_plugins/response_curve/model.py` `_FeedHandler`). An attached editor on an axis
//! input hears that input's axis values from the input module feed (`InputModuleRuntime().event`:
//! only what an input module claims, not the raw hardware stream); each goes, on the main
//! thread, to the editor's live dot.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, Weak};

use gremlin_core::event::{normalize_guid, Event, InputId, InputType, InputValue};
use gremlin_core::profile_model::ItemRef;
use gremlin_ui::action_editor_backend::response_curve::CurveWorld;
use gremlin_ui::action_editor_backend::Record;
use gremlin_ui::action_editor_host::Handle;
use gremlin_ui::profile_qml::{with_open, ProfilePort};

use super::objects::EditorObjects;
use crate::test_mode::Engine;

/// The input an open editor follows: its (device, axis number).
type Feeds = Mutex<HashMap<Handle, (String, u32)>>;

/// The live feeds of the open Response Curve editors.
pub(crate) struct AppCurveWorld {
    profile: Arc<dyn ProfilePort>,
    feeds: Arc<Feeds>,
}

impl AppCurveWorld {
    /// Hears the input module feed (`InputModuleRuntime().event`: the events the input modules
    /// claim, after their gate), as Python's `_connect_feed` does. The engine's feed cannot
    /// drop a listener, so the one listener lives as long as the engine and finds the open
    /// editors in `feeds`; a let-go editor's entry is removed.
    pub(crate) fn new(
        profile: Arc<dyn ProfilePort>,
        engine: Weak<Engine>,
        objects: Arc<dyn EditorObjects>,
    ) -> Self {
        let feeds = Arc::new(Feeds::default());
        if let Some(engine) = engine.upgrade() {
            let heard = Arc::clone(&feeds);
            engine.follow_module_events(Arc::new(move |event| {
                let hits: Vec<(Handle, f64)> = heard
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .iter()
                    .filter_map(|(handle, (device, number))| {
                        axis_value(event, device, *number).map(|value| (*handle, value))
                    })
                    .collect();
                for (handle, value) in hits {
                    // Emitted on the input thread: queued to the main-thread editor.
                    let target = Arc::clone(&objects);
                    let at = Arc::clone(&objects);
                    at.post(Box::new(move || target.live_value(handle, value)));
                }
            }));
        }
        Self { profile, feeds }
    }

    /// The input the editor sits on: (device, number); None for anything but an axis.
    fn axis_of(&self, record: &Record) -> Option<(String, u32)> {
        with_open(&*self.profile, |model| {
            let item = match &record.at.item {
                ItemRef::Input(key) => model.input(key).cloned(),
                ItemRef::Draft(draft) => model.draft(*draft).map(|d| d.item().clone()),
            }?;
            (InputType::from_name(&item.input_type).ok() == Some(InputType::JoystickAxis))
                .then(|| item.input_id.trim().parse::<u32>().ok())
                .flatten()
                .map(|id| (normalize_guid(&item.device_id), id))
        })
        .flatten()
    }
}

/// `_on_event`: this input's axis value, not one the program made itself.
fn axis_value(event: &Event, device: &str, number: u32) -> Option<f64> {
    if event.synthetic || event.event_type != InputType::JoystickAxis {
        return None;
    }
    if event.identifier != InputId::Index(number) || normalize_guid(&event.device_guid) != device {
        return None;
    }
    match event.value {
        InputValue::Axis(value) => Some(value),
        _ => None,
    }
}

impl CurveWorld for AppCurveWorld {
    fn connect_feed(&self, record: &Record) {
        let Some(axis) = self.axis_of(record) else {
            return;
        };
        // A second connect for the editor replaces the first: one listener per editor.
        self.feeds
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(record.handle, axis);
    }

    fn disconnect_feed(&self, handle: Handle) {
        let _ = self
            .feeds
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&handle);
    }
}

#[cfg(test)]
mod tests;
