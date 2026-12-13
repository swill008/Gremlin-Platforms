// SPDX-License-Identifier: GPL-3.0-only

//! The Sensitivity window's program side (J3 PACK-SENS piece F): what
//! `gremlin_ui::sensitivity_world::WindowWorld` asks of the program, over the engine.
//! The Run's edit lock (`binding_summary.editing_locked`), the claimed input
//! module's events (`InputModuleRuntime().event` and `.key_event`) and the input cache's last
//! axis value (`input_cache`, `inputs.axis_value`).
//!
//! [`install_program`] builds the window's Qt side over this world; the program installs the
//! window's backend over it (`gremlin_ui::sensitivity_backend::install`, the one J3-WIRE line
//! in the program's start).

use std::sync::{Arc, Weak};

use gremlin_core::clock::Clock;
use gremlin_core::event::{Event, InputId, InputType, InputValue};
use gremlin_ui::sensitivity_world::{FeedEvent, SensitivityQt, WindowWorld};

use crate::test_mode::Engine;

/// A key's id as the engine's key listener gives it: the scan code, extended in bit 16
/// (`modules.key_id`).
const EXTENDED_BIT: i64 = 1 << 16;
/// The Esc key's scan code (the Press... capture's cancel; `keyboard.key_from_name("esc")`).
const ESC_SCAN: i64 = 0x01;

/// The window's questions answered over the engine.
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

/// The window's Qt side over the program: the world above, the program's clock for the two
/// timers, the Qt main thread for the model's calls. Main thread, before any QML loads; the
/// window's backend is made over the result and installed once.
// TEMP (TMP-550): removed at J3 (J3-WIRE calls this from the program's start; then the
// `dead_code` allow on `mod sensitivity_wiring` goes)
pub(crate) fn install_program(engine: &Arc<Engine>, clock: Arc<dyn Clock>) -> Arc<SensitivityQt> {
    SensitivityQt::new_real(Arc::new(AppWindowWorld::new(engine)), clock)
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
        // The extended Esc-numbered code is another key.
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
