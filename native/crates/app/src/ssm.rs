// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode in test mode. Python test mode builds the mode from its saved
//! settings (off: nothing runs, 12 S2) and the control API's `state.screen_saver_mode` is
//! its status (`control_api._screen_saver_state`). Here the Windows reads are fakes (no
//! screen saver, no waits, nothing in front) and the listener starts nothing, so the mode
//! stays off and nothing reaches the PC.

use std::sync::Arc;

use gremlin_core::clock::Clock;
use gremlin_core::screen_saver::{
    InputClock, Listener, NoOutput, ScreenSaverMode, SsmTrace, WindowsApi,
};
use gremlin_core::trace;
use serde_json::Value;

/// Windows as a PC with no screen saver, Windows waits of "never" and no input.
struct FakeWindows;

impl WindowsApi for FakeWindows {
    fn screen_saver_path(&self) -> Result<String, String> {
        Ok(String::new())
    }
    fn screen_saver_wait_s(&self) -> Result<i64, String> {
        Ok(0)
    }
    fn display_off_wait_s(&self) -> Result<i64, String> {
        Ok(0)
    }
    fn windows_idle_s(&self) -> f64 {
        0.0
    }
    fn display_required(&self) -> bool {
        false
    }
    fn screen_saver_running(&self) -> bool {
        false
    }
    fn foreground_is_own(&self) -> bool {
        false
    }
    fn fullscreen_busy(&self) -> bool {
        false
    }
    fn locked(&self) -> bool {
        false
    }
    fn start_screen_saver(&self, _path: &str) -> Result<bool, String> {
        Ok(false)
    }
    fn power_off_displays(&self) -> Result<(), String> {
        Ok(())
    }
    fn foreground_program(&self) -> String {
        String::new()
    }
    fn device_name(&self, _handle: u64) -> String {
        String::new()
    }
    fn device_physical_id(&self, _handle: u64) -> String {
        String::new()
    }
}

/// A listener that never listens (no raw input window in test mode).
struct NoListener;

impl Listener for NoListener {
    fn start(&self) -> Result<(), String> {
        Ok(())
    }
    fn stop(&self) {}
    fn listening(&self) -> bool {
        false
    }
    fn hooks_enabled(&self) -> bool {
        false
    }
    fn arm_timer(&self, _delay_s: f64) -> bool {
        false
    }
    fn arm_poll_timer(&self, _delay_s: f64) -> bool {
        false
    }
    fn watch_controllers(&self, _on: bool) -> bool {
        false
    }
}

/// The mode on fakes, off (default settings).
pub fn build(clock: Arc<dyn Clock>) -> ScreenSaverMode {
    ScreenSaverMode::new(
        Arc::clone(&clock),
        Arc::new(FakeWindows),
        Arc::new(InputClock::new(clock)),
        Arc::new(NoListener),
        None,
        Arc::new(NoOutput),
        SsmTrace::tracer(trace::global()),
    )
}

/// `state.screen_saver_mode`: the mode's status as Python's `dataclasses.asdict`.
pub fn state(mode: &ScreenSaverMode) -> Value {
    mode.status().to_json()
}

#[cfg(test)]
mod tests {
    use super::*;
    use gremlin_core::clock::VirtualClock;

    const KEYS: [&str; 29] = [
        "enabled",
        "listening",
        "idle_s",
        "windows_idle_s",
        "saver_wait_s",
        "saver_windows_wait_s",
        "saver_from_windows",
        "saver_fired",
        "saver_remaining_s",
        "saver_problem",
        "off_wait_s",
        "off_windows_wait_s",
        "off_from_windows",
        "off_fired",
        "off_remaining_s",
        "off_problem",
        "keeping_off",
        "wakes",
        "wake_count",
        "waiting_for_devices",
        "last_away",
        "hold",
        "hold_program",
        "hold_device",
        "problem",
        "last_reset_by",
        "last_reset_kind",
        "last_reset_age_s",
        "program_input_per_min",
    ];

    #[test]
    fn state_has_pythons_keys_in_order_and_the_mode_is_off() {
        let mode = build(Arc::new(VirtualClock::starting_now()));
        let v = state(&mode);
        let keys: Vec<&str> = v.as_object().unwrap().keys().map(String::as_str).collect();
        assert_eq!(keys, KEYS.to_vec());
        assert_eq!(v["enabled"], false);
        assert_eq!(v["listening"], false);
        assert_eq!(v["last_away"], Value::Null);
    }
}
