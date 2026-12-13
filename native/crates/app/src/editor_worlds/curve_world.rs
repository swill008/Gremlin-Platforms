// SPDX-License-Identifier: GPL-3.0-only

//! Response Curve's world: the live dot's input feed (`rc_connect_feed`,
//! `action_plugins/response_curve/model.py` `_FeedHandler`). An attached editor on an axis
//! input hears that input's axis values from the engine's input path; each goes, on the main
//! thread, to the editor's live dot.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use gremlin_core::event::{normalize_guid, Event, InputId, InputType, InputValue};
use gremlin_core::profile_model::ItemRef;
use gremlin_ui::action_editor_backend::response_curve::CurveWorld;
use gremlin_ui::action_editor_backend::Record;
use gremlin_ui::action_editor_host::Handle;
use gremlin_ui::profile_qml::{with_open, ProfilePort};

use super::objects::EditorObjects;
use crate::program_bus::{Guard, Kind, ProgramBus};

/// The live feeds of the open Response Curve editors.
pub(crate) struct AppCurveWorld {
    profile: Arc<dyn ProfilePort>,
    bus: Arc<ProgramBus>,
    objects: Arc<dyn EditorObjects>,
    feeds: Mutex<HashMap<Handle, Guard>>,
}

impl AppCurveWorld {
    pub(crate) fn new(
        profile: Arc<dyn ProfilePort>,
        bus: Arc<ProgramBus>,
        objects: Arc<dyn EditorObjects>,
    ) -> Self {
        Self {
            profile,
            bus,
            objects,
            feeds: Mutex::new(HashMap::new()),
        }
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
        let Some((device, number)) = self.axis_of(record) else {
            return;
        };
        let handle = record.handle;
        let objects = Arc::clone(&self.objects);
        let guard = self.bus.connect_kind(
            Kind::Joystick,
            Arc::new(move |event| {
                if let Some(value) = axis_value(event, &device, number) {
                    // Emitted on the input path's thread: queued to the main-thread editor.
                    let objects = Arc::clone(&objects);
                    let at = Arc::clone(&objects);
                    at.post(Box::new(move || objects.live_value(handle, value)));
                }
            }),
        );
        // A replaced feed disconnects as its guard drops.
        self.feeds
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(handle, guard);
    }

    fn disconnect_feed(&self, handle: Handle) {
        // Its guard drops here: the feed disconnects.
        let _ = self
            .feeds
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(&handle);
    }
}

#[cfg(test)]
mod tests;
