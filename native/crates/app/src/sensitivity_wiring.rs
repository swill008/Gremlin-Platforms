// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's program side (PACK-SENS piece F): what the window's backend
//! asks of the program, over the engine and the open profile.
//!
//! Two worlds, one per half of the window:
//! - [`AppWindowWorld`] answers the Qt side (`gremlin_ui::sensitivity_world::WindowWorld`): the
//!   Run's edit lock, the claimed input module's events (`InputModuleRuntime().event` and
//!   `.key_event`) and the input cache's last axis value (`input_cache`).
//! - [`AppSensitivityWorld`] answers the backend
//!   (`gremlin_ui::backends::sensitivity::SensitivityWorld`): the open profile through
//!   [`AppLayoutWorld`], the stick's shown name (`device_aliases.shown_name`), a key's name
//!   (`keyboard.key_from_code`), the Precision button's state (`inputs`), the system log and
//!   the WINDOW trace.
//!
//! [`install_program`] makes the window's backend over both and installs it.

use std::sync::{Arc, Mutex, Weak};

use gremlin_core::clock::Clock;
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_core::keys::{KeyLayout as CoreKeyLayout, KeyTables};
use gremlin_core::layout_world::LayoutWorld;
use gremlin_core::library_profiles::OpenProfile;
use gremlin_core::profile_model::ProfileModel;
use gremlin_core::trace;
use gremlin_core::usages::UsageFacts;
use gremlin_ui::action_editor_backend as editors;
use gremlin_ui::backends::sensitivity::{SensitivityRust, SensitivityWorld};
use gremlin_ui::sensitivity_backend;
use gremlin_ui::sensitivity_world::{FeedEvent, SensitivityQt, SensitivityWindow, WindowWorld};

use crate::device_names::AppInputNames;
use crate::layout_world::AppLayoutWorld;
use crate::profile_host::ProfileHost;
use crate::test_mode::Engine;

/// A key's id as the engine's key listener gives it: the scan code, extended in bit 16
/// (`modules.key_id`).
const EXTENDED_BIT: i64 = 1 << 16;
/// The Esc key's scan code (the Press... capture's cancel; `keyboard.key_from_name("esc")`).
const ESC_SCAN: i64 = 0x01;

/// The Qt side's questions answered over the engine.
pub(crate) struct AppWindowWorld {
    engine: Weak<Engine>,
}

impl AppWindowWorld {
    pub(crate) fn new(engine: &Arc<Engine>) -> Self {
        Self {
            engine: Arc::downgrade(engine),
        }
    }
}

/// `_SensRelay.on_event`: the joystick events the window hears, none made by the program
/// itself: any stick button, and each axis (the window picks its own).
fn feed_of(event: &Event) -> Option<FeedEvent> {
    if event.synthetic {
        return None;
    }
    let InputId::Index(id) = event.identifier else {
        return None;
    };
    match (event.event_type, event.value) {
        (InputType::JoystickButton, InputValue::Button(pressed)) => Some(FeedEvent::Button {
            device: event.device_guid.clone(),
            id: i64::from(id),
            pressed,
        }),
        (InputType::JoystickAxis, InputValue::Axis(value)) => Some(FeedEvent::Axis {
            device: event.device_guid.clone(),
            axis: i64::from(id),
            value,
        }),
        _ => None,
    }
}

/// `_SensRelay.on_key`: a key of the Keyboard module's claim that the program did not send.
fn key_feed_of(ident: i64, pressed: bool, synthetic: bool) -> Option<FeedEvent> {
    if synthetic {
        return None;
    }
    let scan = ident & 0xFFFF;
    let extended = ident & EXTENDED_BIT != 0;
    Some(FeedEvent::Key {
        scan,
        extended,
        pressed,
        esc: scan == ESC_SCAN && !extended,
    })
}

impl WindowWorld for AppWindowWorld {
    fn editing_locked(&self) -> bool {
        self.engine.upgrade().is_some_and(|e| e.run_active())
    }

    fn follow_input(&self, handler: Arc<dyn Fn(FeedEvent) + Send + Sync>) {
        let Some(engine) = self.engine.upgrade() else {
            return;
        };
        let events = Arc::clone(&handler);
        engine.follow_module_events(Arc::new(move |event| {
            if let Some(feed) = feed_of(event) {
                events(feed);
            }
        }));
        engine.follow_key_events(Arc::new(move |ident, pressed, synthetic| {
            if let Some(feed) = key_feed_of(ident, pressed, synthetic) {
                handler(feed);
            }
        }));
    }

    fn cached_live(&self, device: &str, axis: i64) -> Option<f64> {
        let axis = u32::try_from(axis).ok()?;
        self.engine.upgrade()?.cached_axis(device, axis)
    }

    fn activity_owner(&self) -> usize {
        gremlin_ui::backends::edit_lock::backend().map_or(0, |lock| lock.owner())
    }
}

/// The backend's questions answered over the open profile and the engine.
pub(crate) struct AppSensitivityWorld {
    layout: AppLayoutWorld,
    engine: Weak<Engine>,
    /// The open profile's owner: a device is named by the one naming rule (02 S151).
    profile: Arc<ProfileHost>,
    keys: Arc<Mutex<KeyTables>>,
    key_layout: Arc<dyn CoreKeyLayout + Send + Sync>,
}

impl OpenProfile for AppSensitivityWorld {
    fn with(&self, f: &mut dyn FnMut(Option<&mut ProfileModel>)) {
        self.layout.with(f);
    }

    fn announce(&self) {
        self.layout.announce();
    }
}

impl LayoutWorld for AppSensitivityWorld {
    fn editing_locked(&self) -> bool {
        self.layout.editing_locked()
    }

    fn facts(&self) -> Option<Arc<dyn UsageFacts + Send + Sync>> {
        self.layout.facts()
    }

    fn input_name(&self, device: &str, kind: InputType, id: i64) -> Option<String> {
        self.layout.input_name(device, kind, id)
    }

    fn show_notification(&self, title: &str, text: &str) {
        self.layout.show_notification(title, text);
    }

    fn actions_changed(&self) {
        self.layout.actions_changed();
    }

    fn active_mode(&self) -> String {
        self.layout.active_mode()
    }

    fn paused(&self) -> bool {
        self.layout.paused()
    }

    fn logical_uids(&self) -> Vec<(InputType, i64, String)> {
        self.layout.logical_uids()
    }
}

impl SensitivityWorld for AppSensitivityWorld {
    fn shown_name(&self, device: &str) -> Option<String> {
        Some(self.profile.device_name(device, ""))
    }

    fn key_name(&self, scan: i64, extended: bool) -> String {
        let Ok(scan) = u32::try_from(scan) else {
            return String::new();
        };
        let mut tables = self.keys.lock().unwrap_or_else(|e| e.into_inner());
        tables
            .key_from_code(&*self.key_layout, scan, extended)
            .map(|key| key.name().to_owned())
            .unwrap_or_default()
    }

    fn button_state(&self, device: &str, input_id: i64, switched: bool) -> bool {
        let (Some(engine), Ok(id)) = (self.engine.upgrade(), u32::try_from(input_id)) else {
            return false;
        };
        engine.stick_button_state(device, id, switched)
    }

    fn key_state(&self, scan: i64, extended: bool, switched: bool) -> bool {
        let (Some(engine), Ok(scan)) = (self.engine.upgrade(), u32::try_from(scan)) else {
            return false;
        };
        engine.key_state(scan, extended, switched)
    }

    fn log_info(&self, text: &str) {
        log::info!(target: "system", "{text}");
    }

    fn window_trace(&self, text: &str) {
        trace::global().window("Sensitivity", text);
    }
}

/// What the window's backend is made from.
pub(crate) struct SensitivityParts {
    pub engine: Arc<Engine>,
    /// The program's one open profile.
    pub profile: Arc<ProfileHost>,
    /// The program's key tables and the Windows key layout (test mode: the fake layout).
    pub keys: Arc<Mutex<KeyTables>>,
    pub key_layout: Arc<dyn CoreKeyLayout + Send + Sync>,
    /// A stick's own input names (the device database).
    pub input_names: Arc<AppInputNames>,
    /// The program's clock (the window's two timers).
    pub clock: Arc<dyn Clock>,
}

/// Makes the Sensitivity window's backend over the program and installs it
/// (`sensitivity_backend::install`): the window's model made by QML after this finds it.
/// Main thread, before any QML loads, after the action editors' backend is installed (the
/// window's curve data lives there); false (logged) when that one is missing.
pub(crate) fn install_program(parts: SensitivityParts) -> bool {
    let Some(detached) = editors::installed() else {
        log::error!(target: "system", "The Sensitivity window is not installed: the action editors' backend is not installed yet (install it first)");
        return false;
    };
    let SensitivityParts {
        engine,
        profile,
        keys,
        key_layout,
        input_names,
        clock,
    } = parts;
    let world = Arc::new(AppSensitivityWorld {
        layout: AppLayoutWorld::new(Arc::clone(&profile)).with_input_names(input_names),
        engine: Arc::downgrade(&engine),
        profile,
        keys,
        key_layout,
    });
    let inner = Arc::new(SensitivityRust::new(world, detached));
    let qt = SensitivityQt::new_real(Arc::new(AppWindowWorld::new(&engine)), clock);
    sensitivity_backend::install(SensitivityWindow::new(inner, qt));
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    const STICK: &str = "11111111-1111-4111-8111-111111111111";

    fn event(kind: InputType, id: u32, value: InputValue, synthetic: bool) -> Event {
        let mut event = Event::new(kind, InputId::Index(id), STICK, value);
        event.synthetic = synthetic;
        event
    }

    #[test]
    fn a_stick_button_and_an_axis_reach_the_window_and_the_programs_own_events_do_not() {
        assert_eq!(
            feed_of(&event(
                InputType::JoystickButton,
                3,
                InputValue::Button(true),
                false
            )),
            Some(FeedEvent::Button {
                device: STICK.to_owned(),
                id: 3,
                pressed: true
            })
        );
        assert_eq!(
            feed_of(&event(
                InputType::JoystickAxis,
                1,
                InputValue::Axis(0.5),
                false
            )),
            Some(FeedEvent::Axis {
                device: STICK.to_owned(),
                axis: 1,
                value: 0.5
            })
        );
        assert_eq!(
            feed_of(&event(
                InputType::JoystickAxis,
                1,
                InputValue::Axis(0.5),
                true
            )),
            None
        );
        // A hat is not the window's.
        assert_eq!(
            feed_of(&event(
                InputType::JoystickHat,
                1,
                InputValue::Button(true),
                false
            )),
            None
        );
    }

    #[test]
    fn a_key_id_splits_into_scan_code_and_extended_and_esc_is_found() {
        assert_eq!(
            key_feed_of(0x01, true, false),
            Some(FeedEvent::Key {
                scan: 1,
                extended: false,
                pressed: true,
                esc: true
            })
        );
        assert_eq!(
            key_feed_of(0x2C | EXTENDED_BIT, false, false),
            Some(FeedEvent::Key {
                scan: 0x2C,
                extended: true,
                pressed: false,
                esc: false
            })
        );
        // The extended key with Esc's scan code is another key.
        assert_eq!(
            key_feed_of(0x01 | EXTENDED_BIT, true, false),
            Some(FeedEvent::Key {
                scan: 1,
                extended: true,
                pressed: true,
                esc: false
            })
        );
        assert_eq!(key_feed_of(0x01, true, true), None);
    }
}
