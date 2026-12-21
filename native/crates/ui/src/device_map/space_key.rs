// SPDX-License-Identifier: GPL-3.0-only

//! `DeviceMapSpaceKey`'s rule (`gremlin/ui/device_map_options.py`): whether Space is held down,
//! for Space + left-drag panning in Edit (07 S14). It only watches; every event still goes
//! where it went (the filter never accepts one). The Qt event filter that feeds it stays in
//! `src/space_key.cpp`, which hands in the event's type, key and auto-repeat flag.

/// `QEvent::KeyPress`.
pub const KEY_PRESS: i32 = 6;
/// `QEvent::KeyRelease`.
pub const KEY_RELEASE: i32 = 7;
/// `QEvent::ApplicationDeactivate`.
pub const APPLICATION_DEACTIVATE: i32 = 122;
/// `Qt::Key_Space`.
pub const KEY_SPACE: i32 = 0x20;

/// Whether Space is held.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct SpaceKey {
    held: bool,
}

impl SpaceKey {
    /// `_held`.
    pub fn held(&self) -> bool {
        self.held
    }

    /// `_set_held`: true when the value changed (Python then sent `heldChanged`).
    fn set_held(&mut self, value: bool) -> bool {
        if value == self.held {
            return false;
        }
        self.held = value;
        true
    }

    /// `eventFilter`: one event seen by the application's filter. Space pressed or released
    /// (not auto-repeated) sets `held`; the application losing focus clears it; anything else is
    /// ignored. True when `held` changed. The filter itself always answers false.
    pub fn event(&mut self, kind: i32, key: i32, auto_repeat: bool) -> bool {
        match kind {
            KEY_PRESS | KEY_RELEASE => {
                if key == KEY_SPACE && !auto_repeat {
                    return self.set_held(kind == KEY_PRESS);
                }
                false
            }
            APPLICATION_DEACTIVATE => self.set_held(false),
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    /// The steps in `testdata/space_key_golden.json` were run through the real
    /// `DeviceMapSpaceKey.eventFilter` (saved answers, kept by hand) over fake events.
    const GOLDEN: &str = include_str!("testdata/space_key_golden.json");

    #[test]
    fn every_step_matches_the_python_filter() {
        let golden: Value = serde_json::from_str(GOLDEN).unwrap();
        let steps = golden["steps"].as_array().unwrap();
        assert!(steps.len() > 25);
        let mut rules = SpaceKey::default();
        for (n, step) in steps.iter().enumerate() {
            let kind = step["type"].as_i64().unwrap() as i32;
            let key = step["key"].as_i64().unwrap() as i32;
            let repeat = step["repeat"].as_bool().unwrap();
            let changed = rules.event(kind, key, repeat);
            let signals = step["signals"].as_array().unwrap();
            assert_eq!(rules.held(), step["held"].as_bool().unwrap(), "step {n}");
            assert_eq!(usize::from(changed), signals.len(), "step {n}");
            if changed {
                assert_eq!(signals[0].as_bool().unwrap(), rules.held(), "step {n}");
            }
            // The filter answers false for every event.
            assert!(!step["returned"].as_bool().unwrap(), "step {n}");
        }
    }

    #[test]
    fn the_event_numbers_are_qts() {
        let golden: Value = serde_json::from_str(GOLDEN).unwrap();
        let steps = golden["steps"].as_array().unwrap();
        let number = |name: &str| {
            steps
                .iter()
                .find(|s| s["name"] == name)
                .map(|s| s["type"].as_i64().unwrap() as i32)
                .unwrap()
        };
        assert_eq!(number("press"), KEY_PRESS);
        assert_eq!(number("release"), KEY_RELEASE);
        assert_eq!(number("deactivate"), APPLICATION_DEACTIVATE);
        assert_eq!(
            steps.iter().find(|s| s["name"] == "press").unwrap()["key"]
                .as_i64()
                .unwrap() as i32,
            KEY_SPACE
        );
    }
}
