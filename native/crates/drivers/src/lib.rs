// SPDX-License-Identifier: GPL-3.0-only

//! Driver wrappers (dill, vJoy, ViGEm, HidHide) over libloading. Unsafe code lives here.
//!
//! The structures the DLLs exchange ([`abi`]), the function declarations and a loader per
//! DLL ([`dill`], [`vjoy`], [`vigem`]); `test/golden_files/driver_abi.json` is the
//! reference for every layout and declaration. The driver edges are traits
//! ([`source::JoystickSource`], [`vjoy_output::VJoyOutput`], [`xbox_output::XboxOutput`])
//! with a DLL implementation and a test-mode fake ([`fakes`]); dill's callbacks only fill
//! the bounded queue in [`events`].

#[macro_use]
mod dll;

pub mod abi;
pub mod device_paths;
pub mod dill;
pub mod events;
pub mod fakes;
pub mod hat;
pub mod hidhide;
pub mod hidhide_setup;
pub mod hidhide_watch;
pub mod plugin_dll;
pub mod source;
pub mod tester_probe;
pub mod vigem;
pub mod vjoy;
pub mod vjoy_output;
pub mod xbox_output;
pub mod xbox_own_pads;
pub mod xbox_pad;

pub use dll::DllError;

#[cfg(test)]
mod golden_tests;
// Opens the real HidHide driver and XInput DLL through Windows-only modules.
#[cfg(all(test, windows))]
mod real_mode_tests;
#[cfg(test)]
mod test_log; // ERR-G4: the one log capture of this crate's tests // GUARD-FIX: the real driver ports refuse while real mode is off
