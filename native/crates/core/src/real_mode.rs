// SPDX-License-Identifier: GPL-3.0-only

//! Real mode: the one process-wide switch that lets the real-world ports act (elevated
//! launches, Windows restart, driver calls, device disable/enable, display off, raw input,
//! hooks, `SendInput`, the Run key, starting programs).
//!
//! Off by default. Only a program's `main` turns it on, and only in normal mode: never in
//! test mode (`--test-api`), never in a test, never in a library. Every real port asks
//! [`refused`] first and refuses when it says so. A test executable started directly (not
//! through `cargo test`) has `cfg(test)` off in its dependencies and no `CARGO_MANIFEST_DIR`,
//! but real mode is still off, so the ports still refuse (incident 2026-12-12: such a run
//! reached a real elevated `pnputil`).

use std::sync::atomic::{AtomicBool, Ordering};

static ENABLED: AtomicBool = AtomicBool::new(false);

/// The text a refusing port gives.
pub const REFUSED_TEXT: &str = "real ports are off (not the real program, or a test)";

/// Turns real mode on for this process, for good. Call it only from a program's `main` in
/// normal mode (`test/unit/test_real_mode_guard.py` checks this).
pub fn enable() {
    ENABLED.store(true, Ordering::SeqCst);
}

/// True once [`enable`] ran in this process.
pub fn enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

/// True when a real port must refuse: real mode is off, or anything says this is a test
/// (`cfg(test)` of this crate, or cargo's `CARGO_MANIFEST_DIR` in the environment). The
/// caller adds its own crate's `cfg!(test)`.
pub fn refused() -> bool {
    cfg!(test) || off_or_cargo()
}

/// [`refused`] without this crate's `cfg(test)`: what a dependency crate's port sees.
fn off_or_cargo() -> bool {
    !enabled() || std::env::var_os("CARGO_MANIFEST_DIR").is_some()
}

#[cfg(test)]
mod tests;
