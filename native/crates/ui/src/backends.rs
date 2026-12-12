// SPDX-License-Identifier: GPL-3.0-only

//! J2: the Rust backends of the screens, one file per screen in `backends/`, each
//! implementing that screen's trait over the J1 owners (`claude/plans/rust-port-j0-contract.md`
//! section 6). Qt-free: a backend holds owners and ports, and the model's global
//! `set_backend` takes it. Every owner it needs is a trait object, so the tests run over fakes.

// J2-W1B: Options rows, Options window, Scripts.
pub mod option;
pub mod options_window;
pub mod scripts;

// J2-W4A: Reset Devices, Drivers, HidHide, Update, What's New.
pub mod drivers;
pub mod hidhide;
pub mod reset_devices;
pub mod update;
pub mod whats_new;

#[cfg(test)]
mod test_support;
