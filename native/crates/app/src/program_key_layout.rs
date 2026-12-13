// SPDX-License-Identifier: GPL-3.0-only

//! The program's one keyboard layout: this PC's Windows layout, in normal and in test mode
//! alike (D-J3-TEST-KEY-LAYOUT; reading it is read-only and presses no key, so test mode may).
//! Every reader of the layout (the editors, Macro, Condition, Map to Keyboard, scripts, the
//! engine, History) takes it from here; `program_owners` hands the same one to the editors.

use std::sync::Arc;

use gremlin_core::keys::KeyLayout;

/// The program's keyboard layout (`os_win`'s `WinKeyLayout`, read on every call).
pub(crate) fn key_layout() -> Arc<dyn KeyLayout + Send + Sync> {
    Arc::new(gremlin_os_win::key_layout::WinKeyLayout)
}
