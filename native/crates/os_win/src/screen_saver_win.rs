// SPDX-License-Identifier: GPL-3.0-only

//! Screen Saver Mode's Windows side (program map 12): the real [`WindowsApi`] and
//! [`Listener`] the core crate's `screen_saver` module is written against. Python
//! `gremlin/screen_saver_mode.py` (`WindowsApi`, the device helpers and `InputClock`'s
//! window thread).
//!
//! * [`WinApi`]: Windows' screen saver file and wait (HKCU `Control Panel\Desktop`), the
//!   active power plan's display-off time (powrprof, AC or DC by the power source now), the
//!   idle time, the display-required flag, the locked, full-screen and screen-saver-running
//!   reads, starting the screen saver (`<file> /s`), the one power-off request, and the
//!   device names, parts, makers and physical ids (cfgmgr32, HID, raw input).
//! * [`RawListener`]: Raw Input (`RIDEV_INPUTSINK`) on a hidden top-level window with its own
//!   message loop on a program thread (`gremlin_core::threads`), the display-state
//!   notification, the keep-off re-send timer, the device-wait poll timer and the game
//!   controller usages. The window procedure only calls [`InputClock::note_input`] and the
//!   handlers set with [`RawListener::set_handlers`].
//!
//! * [`RealDisablerSeams`]: the Device Helper's elevated start (ShellExecuteExW "runas"),
//!   its pipe ([`crate::pipe`], link "helper"), the key file and Windows' device status
//!   (cfgmgr32) for `gremlin_core::screen_saver::disabler` (Python `gremlin/device_disable.py`
//!   `_real_launcher`, `_pipe_listener`, `_write_key`, `device_status`).
//!
//! Everything here only reads, except [`WinApi::start_screen_saver`],
//! [`WinApi::power_off_displays`] and [`RealDisablerSeams`]'s launch; tests never call those.

mod consts;
mod device_paths;
mod devnodes;
mod helper_seams;
mod hid;
mod raw_input;
mod raw_listener;
mod registry;
mod session;
mod text;
mod win_api;
mod window;

pub use self::consts::{START_WAIT, STOP_WAIT};
pub use self::device_paths::{
    device_part_of_path, instance_id_from_path, is_part, maker_of, physical_id_of_path,
    vid_pid_text,
};
pub use self::devnodes::{
    device_maker, device_name_of, device_status, physical_device, status_of_devnode,
    STATUS_FLAGS_PROPERTY,
};
pub use self::helper_seams::RealDisablerSeams;
pub use self::hid::hid_report_id;
pub use self::raw_input::{
    raw_device_path, raw_input_device_list, raw_input_kind, raw_input_note, raw_input_press,
    raw_input_wheel, RawNote,
};
pub use self::raw_listener::RawListener;
pub use self::session::{
    desktop_means_locked, display_state_on, foreground_is_own_pid, power_broadcast_display,
    power_off_message, screen_saver_runs,
};
pub use self::text::expand_vars;
pub use self::win_api::WinApi;
pub use self::window::{DisplayStateHandler, TimerHandler};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod py_text_tests {
    use super::registry::{timeout_seconds, RegData};

    #[test]
    fn timeout_text_is_read_as_python_int() {
        assert_eq!(
            timeout_seconds(Some(RegData::Text("\u{ff14}\u{ff12}".into()))),
            42
        );
        assert_eq!(timeout_seconds(Some(RegData::Text(" 6_0 ".into()))), 60);
    }
}
