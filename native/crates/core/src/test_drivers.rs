// SPDX-License-Identifier: GPL-3.0-only

//! Test mode's fake driver states (13 S47, `test.set_driver`): which of the drivers the
//! driver checks read as installed, missing or old instead of the PC's registry. Set only by
//! the test-mode call (both programs' test modes) over the start's seed (`seed_installed`: all
//! three installed); empty outside test mode, so the real registry is read. Process-local: the Device Helper process never sees it.

use std::collections::BTreeMap;
use std::sync::Mutex;

use crate::sync::lock;

/// A fake driver state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Installed,
    Missing,
    Old,
}

impl State {
    pub fn parse(text: &str) -> Option<State> {
        match text {
            "installed" => Some(State::Installed),
            "missing" => Some(State::Missing),
            "old" => Some(State::Old),
            _ => None,
        }
    }
}

/// The version an "old" driver reads as: older than every bundled version.
pub const OLD_VERSION: &str = "0.1";

/// `test.set_driver`'s driver names and the driver checks' keys.
pub fn driver_key(name: &str) -> Option<&'static str> {
    match name {
        "hidhide" => Some("hidhide"),
        "vjoy" => Some("vjoy"),
        "vigem" => Some("vigembus"),
        _ => None,
    }
}

static STATES: Mutex<BTreeMap<&'static str, State>> = Mutex::new(BTreeMap::new());

/// Sets the state of driver `key` (a driver check key: "vjoy", "vigembus", "hidhide").
pub fn set(key: &'static str, state: State) {
    lock(&STATES).insert(key, state);
}

/// Test mode's start (13 S47, D-AUDIT-Q6-13): the three fake drivers (vJoy, ViGEmBus, HidHide)
/// are installed, so Tools > Drivers agrees with Xbox Setup, HidHide and Device Information.
/// A state already set (`test.set_driver`) is kept.
pub fn seed_installed() {
    let mut states = lock(&STATES);
    for key in ["vjoy", "vigembus", "hidhide"] {
        states.entry(key).or_insert(State::Installed);
    }
}

/// The fake state of driver `key`, None when the real registry is read.
pub fn get(key: &str) -> Option<State> {
    lock(&STATES).get(key).copied()
}

/// The installed version a fake state reads as: the bundled version, "" or [`OLD_VERSION`].
pub fn version(state: State, bundled: &str) -> String {
    match state {
        State::Installed => bundled.to_owned(),
        State::Missing => String::new(),
        State::Old => OLD_VERSION.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_states_and_versions() {
        assert_eq!(driver_key("vigem"), Some("vigembus"));
        assert_eq!(driver_key("vigembus"), None);
        assert_eq!(State::parse("old"), Some(State::Old));
        assert_eq!(State::parse("new"), None);
        assert_eq!(version(State::Installed, "1.22.0"), "1.22.0");
        assert_eq!(version(State::Missing, "1.22.0"), "");
        assert_eq!(version(State::Old, "1.22.0"), "0.1");
        assert_eq!(get("no-such-driver"), None);
        set("hidhide", State::Missing);
        assert_eq!(get("hidhide"), Some(State::Missing));
    }
}
