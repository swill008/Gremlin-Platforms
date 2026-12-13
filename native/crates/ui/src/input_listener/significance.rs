// SPDX-License-Identifier: GPL-3.0-only

//! `JoystickInputSignificant` (`gremlin/device_helpers.py`): whether a hardware event is
//! significant enough to act on. Python has one instance for the whole program (a singleton);
//! the input listener and the main window's input highlight both ask it, so an axis one of them
//! has seen is known to the other. [`program`] is that instance.
//!
//! An axis counts when it moved more than a third from where it was last seen; the first value
//! seen, and the first after 5 s of silence, only start the record. A button always counts; a
//! hat counts unless it is centred. Any other type is not significant.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use gremlin_core::event::{Event, HatDirection, InputKey, InputType, InputValue};
use gremlin_core::sync::lock;

/// An axis must move more than this from where it was last seen to count.
const AXIS_STEP: f64 = 0.33;
/// An axis not heard from for this long is seen anew.
const AXIS_FORGET: Duration = Duration::from_secs(5);

/// Each axis' last significant value and when it was seen (`_event_registry`,
/// `_time_registry`).
#[derive(Default)]
pub struct Significance {
    seen: Mutex<HashMap<InputKey, (f64, Duration)>>,
}

/// The program's one instance (Python's singleton).
pub fn program() -> Arc<Significance> {
    static ONE: OnceLock<Arc<Significance>> = OnceLock::new();
    Arc::clone(ONE.get_or_init(Arc::default))
}

impl Significance {
    /// `should_process(event)`; `now` is the program clock's monotonic time.
    pub fn should_process(&self, event: &Event, now: Duration) -> bool {
        match (event.event_type, event.value) {
            (InputType::JoystickAxis, InputValue::Axis(value)) => self.axis(event, value, now),
            (InputType::JoystickButton, _) => true,
            (InputType::JoystickHat, InputValue::Hat(direction)) => {
                direction != HatDirection::Center
            }
            _ => false,
        }
    }

    /// `_process_axis`.
    fn axis(&self, event: &Event, value: f64, now: Duration) -> bool {
        let mut seen = lock(&self.seen);
        match seen.get_mut(&event.key()) {
            // Nothing recent: seen anew, not significant.
            Some((last, at)) if *at + AXIS_FORGET < now => {
                *last = value;
                *at = now;
                false
            }
            Some((last, at)) => {
                *at = now;
                if (*last - value).abs() > AXIS_STEP {
                    *last = value;
                    true
                } else {
                    false
                }
            }
            None => {
                seen.insert(event.key(), (value, now));
                false
            }
        }
    }
}

#[cfg(test)]
mod parity_tests;

#[cfg(test)]
mod tests;
