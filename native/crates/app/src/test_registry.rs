// SPDX-License-Identifier: GPL-3.0-only

//! Test helper: the program's table of box kinds, installed as the program installs it
//! (`gremlin_actions::register_all` starts with `registry::install()`).
//!
//! Every app test that builds a profile model or reads kinds calls [`ensure_registry`] first.
//! Core's table is empty until one is installed, and the first install stays for the whole test
//! process: a test that skipped it saw an empty table only when no other test had installed one
//! yet, so its result depended on the order the tests ran in. The ui crate's tests call
//! `binding_pages::testkit::ensure_registry`, the same one line.

/// Installs the program's table of box kinds (a later call changes nothing).
pub(crate) fn ensure_registry() {
    gremlin_actions::registry::install();
}
